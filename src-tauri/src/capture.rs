#![allow(unsafe_code)]

use std::path::Path;

use tauri::WebviewWindow;
use webview2_com::{
    CapturePreviewCompletedHandler,
    Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
};
use windows::{
    core::{Result, HSTRING},
    Win32::{
        System::Com::{STGC_DEFAULT, STGM_CREATE, STGM_WRITE},
        UI::Shell::SHCreateStreamOnFileEx,
    },
};

pub fn save(
    window: &WebviewWindow,
    path: &Path,
    done: impl FnOnce(Result<()>) + Send + 'static,
) -> tauri::Result<()> {
    let path = HSTRING::from(path);
    window.with_webview(move |webview| {
        let start = || unsafe {
            let mode = (STGM_CREATE | STGM_WRITE).0;
            let file = SHCreateStreamOnFileEx(&path, mode, 0x80, true, None)?;
            let page = webview.controller().CoreWebView2()?;
            let format = COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
            let written = file.clone();
            let finished = CapturePreviewCompletedHandler::create(Box::new(move |result| {
                done(result.and_then(|()| written.Commit(STGC_DEFAULT)));
                Ok(())
            }));
            page.CapturePreview(format, &file, &finished)
        };
        if let Err(error) = start() {
            tracing::error!(%error, "could not take the picture");
        }
    })
}
