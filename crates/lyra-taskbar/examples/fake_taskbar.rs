#![allow(unsafe_code)]
#![cfg_attr(not(windows), allow(unused))]

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    fake::run()
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod fake {
    use std::{
        cell::Cell,
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        time::{Duration, Instant},
    };

    use windows::{
        core::{w, Result, PCWSTR},
        Win32::{
            Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
            UI::{
                HiDpi::{
                    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
                },
                WindowsAndMessaging::*,
            },
        },
    };

    const MAIN: PCWSTR = w!("Shell_TrayWnd");
    const OTHER: PCWSTR = w!("Shell_SecondaryTrayWnd");
    const BUTTONS: PCWSTR = w!("Windows.UI.Composition.DesktopWindowContentBridge");
    const MAIN_WINDOW: PCWSTR = w!("StandInApp");

    thread_local! {
        static LATE: Cell<Option<(Instant, isize, i32)>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn handle(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
        DefWindowProcW(w, m, a, b)
    }

    fn window(class: PCWSTR, parent: Option<HWND>, at: RECT) -> Result<HWND> {
        let (extra, style) = match parent {
            Some(_) => (WINDOW_EX_STYLE(0), WS_CHILD | WS_CLIPSIBLINGS),
            None => (WS_EX_TOOLWINDOW, WS_POPUP | WS_CLIPCHILDREN),
        };
        let (width, height) = (at.right - at.left, at.bottom - at.top);
        unsafe {
            CreateWindowExW(
                extra,
                class,
                w!(""),
                style | WS_VISIBLE,
                at.left,
                at.top,
                width,
                height,
                parent,
                None,
                None,
                None,
            )
        }
    }

    fn across(left: i32, right: i32) -> RECT {
        RECT { left, top: 0, right, bottom: 48 }
    }

    fn make_bar(class: PCWSTR, width: i32, y: i32, tray: bool) -> Result<HWND> {
        let bar = window(class, None, RECT { left: 0, top: y, right: width, bottom: y + 48 })?;
        let row = window(BUTTONS, Some(bar), across(0, width))?;
        window(w!("Button"), Some(row), across(0, 44))?;
        window(w!("Button"), Some(row), across(44, width / 2))?;
        if tray {
            window(w!("TrayNotifyWnd"), Some(bar), across(width - 300, width))?;
        }
        Ok(bar)
    }

    fn describe(bar: HWND, name: &str, found: &mut Vec<String>) {
        let mut guest = None;
        while let Ok(window) = unsafe { FindWindowExW(Some(bar), guest, None, None) } {
            guest = Some(window);
            let mut title = [0_u16; 64];
            let length = unsafe { GetWindowTextW(window, &mut title) };
            if String::from_utf16_lossy(&title[..length as usize]) != "lyra widget" {
                continue;
            }
            let mut rect = RECT::default();
            let (extra, visible, first) = unsafe {
                let _ = GetWindowRect(window, &mut rect);
                (
                    GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
                    IsWindowVisible(window).as_bool(),
                    GetWindow(bar, GW_CHILD).ok() == Some(window),
                )
            };
            found.push(format!(
                r#"{{"on":"{name}","x":{},"y":{},"width":{},"height":{},"layered":{},"visible":{visible},"first":{first}}}"#,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                extra & WS_EX_LAYERED.0 != 0,
            ));
        }
    }

    fn obey(
        order: &str,
        main: &mut HWND,
        other: &mut Option<HWND>,
        width: i32,
        y: i32,
    ) -> Result<()> {
        let (order, number) = order.split_once(' ').unwrap_or((order, ""));
        let number: i32 = number.parse().unwrap_or(0);
        unsafe {
            match order {
                "restart" => {
                    DestroyWindow(*main)?;
                    std::thread::sleep(Duration::from_millis(700));
                    *main = make_bar(MAIN, width, y, true)?;
                }
                "tray" => {
                    let tray = FindWindowExW(Some(*main), None, w!("TrayNotifyWnd"), None)?;
                    MoveWindow(tray, width - number, 0, number, 48, true)?;
                }
                "app" => {
                    let row = FindWindowExW(Some(*main), None, BUTTONS, None)?;
                    window(w!("Button"), Some(row), across(width / 2, width / 2 + number))?;
                    let app = CreateWindowExW(
                        WINDOW_EX_STYLE(0),
                        MAIN_WINDOW,
                        w!("An app"),
                        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                        100,
                        100,
                        300,
                        200,
                        None,
                        None,
                        None,
                        None,
                    )?;
                    println!("{app:?}");
                }
                "settle" => {
                    let tray = FindWindowExW(Some(*main), None, w!("TrayNotifyWnd"), None)?;
                    MoveWindow(tray, width - 301, 0, 301, 48, true)?;
                    let row = FindWindowExW(Some(*main), None, BUTTONS, None)?.0 as isize;
                    LATE.set(Some((Instant::now() + Duration::from_millis(1_500), row, number)));
                }
                "cover" => {
                    let cover = window(w!("Static"), Some(*main), across(0, width))?;
                    SetWindowPos(cover, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE)?;
                }
                "plug" => *other = Some(make_bar(OTHER, width, 0, false)?),
                "unplug" => {
                    if let Some(bar) = other.take() {
                        DestroyWindow(bar)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn run() -> Result<()> {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
            for name in [MAIN, OTHER, BUTTONS, MAIN_WINDOW, w!("TrayNotifyWnd")] {
                let class = WNDCLASSW {
                    lpfnWndProc: Some(handle),
                    lpszClassName: name,
                    ..Default::default()
                };
                RegisterClassW(&class);
            }
        }
        let width = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let y = unsafe { GetSystemMetrics(SM_CYSCREEN) } - 48;
        let mut main = make_bar(MAIN, width, y, true)?;
        let mut other = None;
        let (send, orders) = std::sync::mpsc::channel::<(String, TcpStream)>();
        let listener = TcpListener::bind("127.0.0.1:9339").expect("a free port");
        std::thread::spawn(move || {
            for stream in listener.incoming().map_while(std::result::Result::ok) {
                let mut order = String::new();
                let _ = BufReader::new(&stream).read_line(&mut order);
                if send.send((order.trim().to_owned(), stream)).is_err() {
                    return;
                }
            }
        });
        loop {
            let mut message = MSG::default();
            unsafe {
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
            }
            if let Some((_, row, size)) = LATE.get().filter(|(at, _, _)| Instant::now() >= *at) {
                LATE.set(None);
                let row = HWND(row as *mut _);
                window(w!("Button"), Some(row), across(width / 2, width / 2 + size))?;
            }
            let Ok((order, mut reply)) = orders.try_recv() else {
                std::thread::sleep(Duration::from_millis(10));
                continue;
            };
            obey(&order, &mut main, &mut other, width, y)?;
            let mut found = Vec::new();
            describe(main, "main", &mut found);
            if let Some(other) = other {
                describe(other, "other", &mut found);
            }
            let text = format!(r#"{{"width":{width},"y":{y},"widgets":[{}]}}"#, found.join(","));
            let _ = reply.write_all(text.as_bytes());
        }
    }
}
