#![allow(unsafe_code)]

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use windows::{
    core::{w, BOOL, BSTR, PCWSTR},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, POINT, RECT, WPARAM},
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED},
            Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD},
            Variant::VARIANT,
        },
        UI::{
            Accessibility::{
                CUIAutomation, IUIAutomation, IUIAutomationCacheRequest, IUIAutomationCondition,
                IUIAutomationElement, SetWinEventHook, TreeScope, TreeScope_Children,
                TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId,
                UIA_ButtonControlTypeId, UIA_ControlTypePropertyId, UnhookWinEvent, HWINEVENTHOOK,
            },
            Controls::WM_MOUSELEAVE,
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                DispatchMessageW, EnumChildWindows, FindWindowExW, FindWindowW, GetAncestor,
                GetCursorPos, GetWindow, GetWindowLongPtrW, GetWindowRect,
                GetWindowThreadProcessId, IsWindow, IsWindowVisible, MsgWaitForMultipleObjects,
                PeekMessageW, PostMessageW, SetForegroundWindow, SetLayeredWindowAttributes,
                SetParent, SetWindowLongPtrW, SetWindowPos, TrackPopupMenu, CHILDID_SELF,
                EVENT_OBJECT_CLOAKED, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED,
                GA_ROOT, GWL_EXSTYLE, GWL_STYLE, GW_CHILD, GW_HWNDNEXT, HMENU, HWND_TOP, LWA_ALPHA,
                MSG, OBJID_WINDOW, PM_REMOVE, QS_ALLINPUT, SWP_FRAMECHANGED, SWP_HIDEWINDOW,
                SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
                TPM_LEFTALIGN, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_NULL, WS_CAPTION,
                WS_CHILD, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
                WS_POPUP, WS_SYSMENU,
            },
        },
    },
};

use crate::{Placement, Space};

pub use windows::core::Error;
type Result<T> = windows::core::Result<T>;

const TRAY: PCWSTR = w!("TrayNotifyWnd");
const BUTTONS_OF_EXPLORER: PCWSTR = w!("Windows.UI.Composition.DesktopWindowContentBridge");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taskbar(isize);

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    bar: RECT,
    tray: Option<RECT>,
    pub dpi: u32,
}

impl Taskbar {
    pub fn find(display: u32) -> Option<Self> {
        let main = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.ok()?;
        let mut others: Vec<_> = children(None, w!("Shell_SecondaryTrayWnd")).collect();
        others.sort_by_key(|bar| window_rect(*bar).map_or(i32::MAX, |rect| rect.left));
        let other = usize::try_from(display).ok().and_then(|display| display.checked_sub(2));
        let chosen = other.and_then(|index| others.get(index).copied()).unwrap_or(main);
        Some(Self(chosen.0 as isize))
    }

    pub fn outline(self) -> Result<Outline> {
        let bar = handle(self.0);
        Ok(Outline {
            bar: window_rect(bar)?,
            tray: children(Some(bar), TRAY).next().and_then(|tray| window_rect(tray).ok()),
            dpi: unsafe { GetDpiForWindow(bar) }.max(96),
        })
    }

    pub fn adopt(self, window: isize) -> Result<()> {
        let window = handle(window);
        unsafe {
            let style = GetWindowLongPtrW(window, GWL_STYLE);
            let frame = WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
            let child = (style & !(frame.0 as isize)) | WS_CHILD.0 as isize;
            SetWindowLongPtrW(window, GWL_STYLE, child);
            SetParent(window, Some(handle(self.0)))?;
        }
        receive_clicks(window)
    }

    pub fn place(self, window: isize, to: Placement) -> Result<()> {
        let flags = SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe { SetWindowPos(handle(window), Some(HWND_TOP), to.x, 0, to.width, to.height, flags) }
    }

    pub fn hide(self, window: isize) -> Result<()> {
        let flags = SWP_HIDEWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER;
        unsafe { SetWindowPos(handle(window), None, 0, 0, 0, 0, flags) }
    }

    pub fn keep_above_its_buttons(self, window: isize) -> Result<()> {
        let bar = handle(self.0);
        let explorer = process(bar);
        let mut above = unsafe { GetWindow(bar, GW_CHILD) }.ok();
        while let Some(sibling) = above.filter(|sibling| *sibling != handle(window)) {
            if unsafe { IsWindowVisible(sibling) }.as_bool() && process(sibling) == explorer {
                let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
                return unsafe { SetWindowPos(handle(window), Some(HWND_TOP), 0, 0, 0, 0, flags) };
            }
            above = unsafe { GetWindow(sibling, GW_HWNDNEXT) }.ok();
        }
        Ok(())
    }
}

pub struct Prober {
    automation: IUIAutomation,
    buttons: IUIAutomationCondition,
    bounds: IUIAutomationCacheRequest,
    rows: Option<(Taskbar, Vec<IUIAutomationElement>)>,
}

impl Prober {
    pub fn new() -> Result<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let automation: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
            let buttons = automation.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &UIA_ButtonControlTypeId.0.into(),
            )?;
            let bounds = automation.CreateCacheRequest()?;
            bounds.AddProperty(UIA_BoundingRectanglePropertyId)?;
            Ok(Self { automation, buttons, bounds, rows: None })
        }
    }

    pub fn measure(&mut self, taskbar: Taskbar) -> Result<Option<Space>> {
        let measured = self.read(taskbar);
        if measured.is_err() {
            self.rows = None;
        }
        measured
    }

    fn read(&mut self, taskbar: Taskbar) -> Result<Option<Space>> {
        let Outline { bar, tray, dpi } = taskbar.outline()?;
        let height = bar.bottom - bar.top;
        let vertical = height > bar.right - bar.left;
        if vertical {
            return Ok(None);
        }
        let tray_left = match tray {
            Some(tray) => tray.left,
            None => self.tray_without_a_window(taskbar)?.unwrap_or(bar.right),
        };
        let mut last_button = bar.left;
        for row in self.rows(taskbar)? {
            for button in self.bounds_of(&row, TreeScope_Children, &self.buttons)? {
                if button.left < tray_left {
                    last_button = last_button.max(button.right);
                }
            }
        }
        Ok(Some(Space { left: last_button - bar.left, right: tray_left - bar.left, height, dpi }))
    }

    fn rows(&mut self, taskbar: Taskbar) -> Result<Vec<IUIAutomationElement>> {
        if let Some((_, rows)) = self.rows.as_ref().filter(|(known, _)| *known == taskbar) {
            return Ok(rows.clone());
        }
        let row = self.with_id("TaskbarFrame")?;
        let mut rows = Vec::new();
        for window in children(Some(handle(taskbar.0)), BUTTONS_OF_EXPLORER) {
            let all = unsafe { self.automation.ElementFromHandle(window)? };
            let found = unsafe { all.FindFirst(TreeScope_Descendants, &row) };
            rows.push(found.unwrap_or(all));
        }
        if !rows.is_empty() {
            self.rows = Some((taskbar, rows.clone()));
        }
        Ok(rows)
    }

    fn tray_without_a_window(&self, taskbar: Taskbar) -> Result<Option<i32>> {
        let icons = self.with_id("SystemTrayIcon")?;
        let mut first = None;
        for window in children(Some(handle(taskbar.0)), BUTTONS_OF_EXPLORER) {
            let all = unsafe { self.automation.ElementFromHandle(window)? };
            let icons = self.bounds_of(&all, TreeScope_Descendants, &icons)?;
            first = icons.iter().map(|icon| icon.left).chain(first).min();
        }
        Ok(first)
    }

    fn with_id(&self, id: &str) -> Result<IUIAutomationCondition> {
        let id = VARIANT::from(BSTR::from(id));
        unsafe { self.automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id) }
    }

    fn bounds_of(
        &self,
        element: &IUIAutomationElement,
        scope: TreeScope,
        wanted: &IUIAutomationCondition,
    ) -> Result<Vec<RECT>> {
        unsafe {
            let found = element.FindAllBuildCache(scope, wanted, &self.bounds)?;
            (0..found.Length()?)
                .map(|index| found.GetElement(index)?.CachedBoundingRectangle())
                .collect()
        }
    }
}

thread_local! {
    static WINDOWS_CAME_OR_WENT: Cell<bool> = const { Cell::new(false) };
}

pub struct Watcher(Vec<HWINEVENTHOOK>);

impl Watcher {
    pub fn new() -> Self {
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        let hook = |first, last| unsafe {
            SetWinEventHook(first, last, None, Some(on_window), 0, 0, flags)
        };
        Self(vec![
            hook(EVENT_OBJECT_SHOW, EVENT_OBJECT_HIDE),
            hook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ])
    }

    pub fn wait(&self, time: Duration) -> bool {
        let end = Instant::now() + time;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return WINDOWS_CAME_OR_WENT.replace(false);
            }
            let left = u32::try_from(left.as_millis()).unwrap_or(u32::MAX).max(1);
            unsafe {
                MsgWaitForMultipleObjects(None, false, left, QS_ALLINPUT);
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
        }
    }
}

impl Default for Watcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        for hook in &self.0 {
            let _was_hooked = unsafe { UnhookWinEvent(*hook) };
        }
    }
}

extern "system" fn on_window(
    _: HWINEVENTHOOK,
    _: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW.0 || child != CHILDID_SELF as i32 {
        return;
    }
    let can_have_a_button = unsafe {
        GetAncestor(window, GA_ROOT) == window
            && GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
    };
    if can_have_a_button {
        WINDOWS_CAME_OR_WENT.set(true);
    }
}

fn receive_clicks(window: HWND) -> Result<()> {
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        SetWindowLongPtrW(window, GWL_EXSTYLE, style | WS_EX_LAYERED.0 as isize);
        SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA)
    }
}

pub fn show_menu(owner: isize, menu: isize, over: isize) -> Result<()> {
    let at = pointer();
    let owner = handle(owner);
    unsafe {
        let _is_in_front = SetForegroundWindow(owner);
        let menu = HMENU(menu as *mut _);
        let _was_chosen = TrackPopupMenu(menu, TPM_LEFTALIGN, at.x, at.y, None, owner, None);
        PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0))?;
    }
    let at = pointer();
    let widget = window_rect(handle(over))?;
    let is_over =
        (widget.left..widget.right).contains(&at.x) && (widget.top..widget.bottom).contains(&at.y);
    if !is_over {
        tell_that_the_pointer_left(handle(over));
    }
    Ok(())
}

fn pointer() -> POINT {
    let mut at = POINT::default();
    let known = unsafe { GetCursorPos(&mut at) };
    known.map(|()| at).unwrap_or_default()
}

fn tell_that_the_pointer_left(window: HWND) {
    unsafe extern "system" fn tell(page: HWND, _: LPARAM) -> BOOL {
        let _was_sent = unsafe { PostMessageW(Some(page), WM_MOUSELEAVE, WPARAM(0), LPARAM(0)) };
        true.into()
    }
    let _all_told = unsafe { EnumChildWindows(Some(window), Some(tell), LPARAM(0)) };
}

pub fn is_alive(window: isize) -> bool {
    unsafe { IsWindow(Some(handle(window))) }.as_bool()
}

pub fn is_light() -> bool {
    let mut value = 0_u32;
    let mut size = size_of::<u32>() as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    read.is_ok() && value != 0
}

fn handle(window: isize) -> HWND {
    HWND(window as *mut _)
}

fn children(parent: Option<HWND>, class: PCWSTR) -> impl Iterator<Item = HWND> {
    let mut last = None;
    std::iter::from_fn(move || {
        last = Some(unsafe { FindWindowExW(parent, last, class, None) }.ok()?);
        last
    })
}

fn process(window: HWND) -> u32 {
    let mut id = 0;
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut id)) };
    id
}

fn window_rect(window: HWND) -> Result<RECT> {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(window, &mut rect)? };
    Ok(rect)
}
