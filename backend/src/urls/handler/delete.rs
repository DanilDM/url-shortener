use axum::{Extension, extract::{Path, State}, http::StatusCode, response::Response};
use uuid::Uuid;
use crate::util::error;

pub async fn it(
    State(state): State<crate::state::App>,
    Extension(user): Extension<crate::auth::dto::UserResponse>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, Response> {
    let result = sqlx::query!(
        "DELETE FROM short_links WHERE id = $1 AND user_id = $2",
        id,
        user.id
    )
    .execute(&state.db)
    .await
    .map_err(|_| error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database failure".to_string(),
    ))?;

    if result.rows_affected() == 0 {
        Err(error(StatusCode::NOT_FOUND, "Link not found".to_string()))
    } else {
        state.links_cache.lock().unwrap().retain(|_, l| l.id != id);
        Ok(StatusCode::NO_CONTENT)
    }
}