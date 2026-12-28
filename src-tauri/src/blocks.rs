use std::path::Path;

use percent_encoding::percent_decode_str;
use tauri::{
    http::{header, Request, Response, StatusCode},
    Manager, Runtime, UriSchemeContext,
};

use crate::library::Library;

pub const SCHEME: &str = "block";

const RUNTIME: &str = include_str!("../../blocks/lyra.js");
const ONLY_ITS_OWN_CODE: &str = "default-src 'none'; \
    script-src 'unsafe-inline' http://block.localhost block:; \
    style-src 'unsafe-inline'; \
    img-src data: blob: http://block.localhost block:; \
    font-src data: http://block.localhost block:; \
    base-uri 'none'; form-action 'none'; sandbox allow-scripts";
const BEFORE_EVERY_BLOCK: &str =
    r#"<!doctype html><meta charset="utf-8"><script src="lyra.js" crossorigin></script>"#;

const FILES: [(&str, &str); 9] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
    ("woff2", "font/woff2"),
    ("ttf", "font/ttf"),
    ("otf", "font/otf"),
];

pub fn serve<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
) -> Response<Vec<u8>> {
    let library = context.app_handle().state::<Library>();
    let name = percent_decode_str(request.uri().path().trim_start_matches('/')).decode_utf8_lossy();
    let (status, kind, body) = match find(&library, &name) {
        Some((kind, body)) => (StatusCode::OK, kind, body),
        None => (StatusCode::NOT_FOUND, "text/plain", Vec::new()),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let headers = response.headers_mut();
    for (name, value) in [
        (header::CONTENT_TYPE, kind),
        (header::CONTENT_SECURITY_POLICY, ONLY_ITS_OWN_CODE),
        (header::CACHE_CONTROL, "no-store"),
        (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
    ] {
        headers.insert(name, header::HeaderValue::from_static(value));
    }
    response
}

fn find(library: &Library, name: &str) -> Option<(&'static str, Vec<u8>)> {
    if name == "lyra.js" {
        return Some(("text/javascript", RUNTIME.into()));
    }
    if let Some(block) = name.strip_suffix(".html") {
        let html = library.blocks.read(block).ok()?;
        return Some(("text/html", format!("{BEFORE_EVERY_BLOCK}{html}").into()));
    }
    if name.contains(['/', '\\', ':']) {
        return None;
    }
    let extension = Path::new(name).extension()?.to_str()?.to_lowercase();
    let (_, kind) = FILES.iter().find(|(known, _)| *known == extension)?;
    Some((kind, std::fs::read(library.blocks.dir().join(name)).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_blocks_and_pictures_and_nothing_else() {
        let dir = tempfile::tempdir().expect("dir");
        let library = Library::open(dir.path());
        std::fs::write(library.blocks.dir().join("Của tôi.html"), "<b>hi</b>").expect("write");
        std::fs::write(library.blocks.dir().join("cat.GIF"), "gif").expect("write");
        std::fs::write(library.blocks.dir().join("notes.txt"), "mine").expect("write");
        std::fs::write(dir.path().join("cat.png"), "outside").expect("write");

        let (kind, html) = find(&library, "Của tôi.html").expect("own block");
        let html = String::from_utf8(html).expect("text");
        assert_eq!(kind, "text/html");
        assert!(html.ends_with("<b>hi</b>") && !html.contains('\n'), "{html}");
        assert!(find(&library, "record.html").is_some());
        assert_eq!(find(&library, "cat.GIF"), Some(("image/gif", b"gif".to_vec())));
        for name in ["notes.txt", "../cat.png", "..\\cat.png", "../settings.html", "nope.html", ""]
        {
            assert_eq!(find(&library, name), None, "{name}");
        }
    }
}
