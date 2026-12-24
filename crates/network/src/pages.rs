//! The files the server hands to browsers while hosting the web remote:
//! whatever is in the web-files folder. Without them, or while not
//! hosting, every request is refused with an empty 404: the server has no
//! pages of its own.

use crate::server::Shared;
use axum::Router;
use axum::extract::{Request, State};
use axum::handler::HandlerWithoutStateExt;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tower_http::services::ServeDir;

/// Makes `router` serve `web_files` for every address it has no route for.
/// A missing file is refused.
pub(crate) fn serve_files<State: Clone + Send + Sync + 'static>(
    router: Router<State>,
    web_files: PathBuf,
) -> Router<State> {
    let missing = || async { refused() };
    router.fallback_service(ServeDir::new(web_files).not_found_service(missing.into_service()))
}

/// Lets a request through to the files only while hosting, and only once
/// they are downloaded.
pub(crate) async fn only_while_hosting(
    State(shared): State<Arc<Shared>>,
    request: Request,
    next: Next,
) -> Response {
    if shared.hosting.load(Ordering::Relaxed) && shared.web_files.join("index.html").is_file() {
        next.run(request).await
    } else {
        refused()
    }
}

fn refused() -> Response {
    StatusCode::NOT_FOUND.into_response()
}
