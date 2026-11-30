mod handler;

use axum::http::StatusCode;
use axum_auto_openapi::{Router, routing::get};

pub fn routes(_state: crate::state::App) -> Router<crate::state::App> {
    Router::new()
        .route(
            "/{code}",
            get(handler::it)
            .response::<()>(StatusCode::TEMPORARY_REDIRECT) // to not get cached by browsers to keep collecting statistics
            .response::<()>(404)
            .response::<()>(StatusCode::GONE)
        )
}