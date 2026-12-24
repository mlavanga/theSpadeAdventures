//! The files of the game.
//!
//! The browser keeps them and asks each time whether they are still the newest ones, so a new version of the game never mixes with an old one.
//! A file may have packed copies beside it, `name.br` and `name.gz`. They are used if the browser can unpack them and if they are not older
//! than the file.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::header::{ACCEPT_ENCODING, CACHE_CONTROL, CONTENT_ENCODING, HOST, X_CONTENT_TYPE_OPTIONS};
use axum::http::{HeaderName, HeaderValue, Uri};
use axum::middleware::{Next, from_fn_with_state};
use axum::response::Response;
use tower_http::services::{ServeDir, ServeFile};

pub const START: &str = "index.html";
const PACKED: [&str; 2] = ["br", "gz"];

/// Length of a file before it was packed. `web/boot.js` shows with it how much of the download is done.
const FULL_LENGTH: HeaderName = HeaderName::from_static("x-full-length");
const OPENER_POLICY: HeaderName = HeaderName::from_static("cross-origin-opener-policy");
const EMBEDDER_POLICY: HeaderName = HeaderName::from_static("cross-origin-embedder-policy");

/// Everything in `web` and nothing outside of it, except names with a dot in front. Lists of folders are never shown.
pub fn router(web: &Path) -> Router {
    let files = ServeDir::new(web)
        .precompressed_br()
        .precompressed_gzip()
        .not_found_service(ServeFile::new(web.join("404.html")));
    let web: Arc<Path> = web.into();
    Router::new()
        .fallback_service(files)
        .layer(from_fn_with_state(web, dress))
}

async fn dress(State(web): State<Arc<Path>>, mut request: Request, next: Next) -> Response {
    if is_hidden(request.uri().path()) {
        *request.uri_mut() = Uri::from_static("/404");
    }
    let mut full_length = None;
    if let Some(file) = file(&web, request.uri().path())
        && let Ok(original) = tokio::fs::metadata(&file).await
    {
        full_length = Some(original.len());
        for kind in PACKED {
            let packed = tokio::fs::metadata(beside(&file, kind)).await;
            let times = (original.modified(), packed.and_then(|packed| packed.modified()));
            if matches!(times, (Ok(original), Ok(packed)) if packed < original) {
                request.headers_mut().remove(ACCEPT_ENCODING);
            }
        }
    }
    let is_isolated = request.headers().get(HOST).is_some_and(is_this_computer);
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    if let Some(length) = full_length.filter(|_| headers.contains_key(CONTENT_ENCODING)) {
        headers.insert(FULL_LENGTH, length.into());
    }
    if is_isolated {
        // They give the page a precise clock. Browsers accept them over plain HTTP only from their own computer and complain otherwise.
        headers.insert(OPENER_POLICY, HeaderValue::from_static("same-origin"));
        headers.insert(EMBEDDER_POLICY, HeaderValue::from_static("require-corp"));
    }
    response
}

/// The file behind a simple path. Whoever asks for something strange gets the unpacked file, if there is one.
fn file(web: &Path, path: &str) -> Option<PathBuf> {
    let path = path.trim_start_matches('/');
    let is_simple = !path.contains(['%', '\\', ':'])
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)));
    is_simple.then(|| web.join(if path.is_empty() { START } else { path }))
}

/// Such files belong to the tools that made the folder, not to the page.
fn is_hidden(path: &str) -> bool {
    let path = path
        .to_ascii_lowercase()
        .replace("%2e", ".")
        .replace("%2f", "/")
        .replace("%5c", "/");
    path.split('/').any(|part| part.starts_with('.'))
}

fn beside(file: &Path, kind: &str) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".");
    name.push(kind);
    name.into()
}

fn is_this_computer(host: &HeaderValue) -> bool {
    let host = host.to_str().unwrap_or_default();
    let name = host
        .rsplit_once(':')
        .filter(|(_, port)| port.bytes().all(|digit| digit.is_ascii_digit()))
        .map_or(host, |(name, _)| name);
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_simple_paths_are_looked_up() {
        let web = Path::new("web");
        assert_eq!(file(web, "/"), Some(web.join("index.html")));
        assert_eq!(
            file(web, "/gl/thespade_bg.wasm"),
            Some(web.join("gl").join("thespade_bg.wasm"))
        );
        for path in [
            "/../Cargo.toml",
            "/gl/../../x",
            "/%2e%2e/x",
            "/..\\x",
            "/c:/x",
            "/gl/./../../x",
        ] {
            assert_eq!(file(web, path), None, "{path}");
        }
    }

    #[test]
    fn this_computer_has_three_names() {
        for (host, is_here) in [
            ("localhost:8080", true),
            ("127.0.0.1:9", true),
            ("[::1]:8080", true),
            ("localhost", true),
            ("192.168.1.20:8080", false),
            ("localhost.example.com:8080", false),
        ] {
            assert_eq!(is_this_computer(&HeaderValue::from_static(host)), is_here, "{host}");
        }
    }
}
