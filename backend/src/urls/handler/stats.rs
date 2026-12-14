use axum::{Extension, Json, extract::{Path, State}, http::StatusCode, response::Response};
use uuid::Uuid;
use crate::util::error;

pub async fn it(
    State(state): State<crate::state::App>,
    Extension(user): Extension<crate::auth::dto::UserResponse>,
    Path(id): Path<Uuid>,
) -> Result<Json<i64>, Response> {
    let count = sqlx::query_scalar!(
        "SELECT click_count FROM short_links WHERE id = $1 AND user_id = $2",
        id,
        user.id
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|_| error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database failure".to_string(),
    ))?;

    match count {
        Some(x) => {
            let pending: i64 = state.links_cache.lock().unwrap()
                .values()
                .filter(|l| l.id == id)
                .map(|l| l.unrecorded_clicks as i64)
                .sum();
            Ok(Json(x + pending))
        }
        None => Err(error(
            StatusCode::NOT_FOUND,
            "Link not found".to_string(),
        )),
    }
}