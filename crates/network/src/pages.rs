//! The files the server hands to browsers while hosting the web remote:
//! whatever is in the web-files folder, or a page saying the remote isn't
//! installed or isn't turned on.

use crate::server::Shared;
use axum::Router;
use axum::extract::{Request, State};
use axum::handler::HandlerWithoutStateExt;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{Html, IntoResponse, Response};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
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
        let message = if front_page.is_file() {
            "Not found."
        } else {
            "OpenPresenter's web remote isn't installed on this computer."
        };
        async move { not_found(message) }
    };
    router.fallback_service(ServeDir::new(web_files).not_found_service(missing.into_service()))
}

/// Lets a request through to the files only while hosting.
pub(crate) async fn only_while_hosting(
    State(shared): State<Arc<Shared>>,
    request: Request,
    next: Next,
) -> Response {
    if shared.hosting.load(Ordering::Relaxed) {
        next.run(request).await
    } else {
        not_found("OpenPresenter isn't hosting its web remote.")
    }
}

fn not_found(message: &str) -> Response {
    let page = format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <title>OpenPresenter</title></head>\
         <body style=\"font-family:sans-serif;padding:2em\"><p>{message}</p></body></html>"
    );
    (StatusCode::NOT_FOUND, Html(page)).into_response()
}
