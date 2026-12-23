//! The files the server hands to browsers: whatever is in the web-files
//! folder, or a page saying the remote isn't installed.

use axum::Router;
use axum::handler::HandlerWithoutStateExt;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use std::path::PathBuf;
use tower_http::services::ServeDir;

/// Makes `router` serve `web_files` for every address it has no route for.
/// A missing file gets a 404 page, which says the remote isn't installed
/// when the folder has no front page.
pub(crate) fn serve_files<State: Clone + Send + Sync + 'static>(
    router: Router<State>,
    web_files: PathBuf,
) -> Router<State> {
    let front_page = web_files.join("index.html");
    let missing = move || {
        let installed = front_page.is_file();
        async move { not_found(installed) }
    };
    router.fallback_service(ServeDir::new(web_files).not_found_service(missing.into_service()))
}

fn not_found(installed: bool) -> Response {
    let message = if installed {
        "Not found."
    } else {
        "OpenPresenter's remote isn't installed on this computer."
    };
    let page = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <title>OpenPresenter</title></head>\
         <body style=\"font-family:sans-serif;padding:2em\"><p>{message}</p></body></html>"
    );
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}
