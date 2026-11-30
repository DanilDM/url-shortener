use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Redirect, Response},
};

use crate::util::error;

pub async fn it(
    State(state): State<crate::state::App>,
    Path(code): Path<String>,
) -> Result<Response, Response> {
    if code.len() != crate::CODE_LEN || !code.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(error(StatusCode::BAD_REQUEST, format!("Invalid link format, must be {0} alphanumeric symbols.", crate::CODE_LEN)));
    }

    let hit = sqlx::query!(
        r#"
        UPDATE short_links
        SET click_count = click_count + 1,
            last_clicked_at = now()
        WHERE code = $1
            AND (expires_at IS NULL OR expires_at > now())
        RETURNING original_url
        "#,
        code
    )
    .fetch_optional(&state.db)
    .await
    .map_err(|_| error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database failure".to_string(),
    ))?;

    if let Some(row) = hit {
        return Ok((
            [(header::CACHE_CONTROL, "no-store")],
            Redirect::temporary(&row.original_url),
        )
            .into_response());
    }

    let exists = sqlx::query_scalar!(
        r#"SELECT EXISTS(SELECT 1 FROM short_links WHERE code = $1) AS "exists!""#,
        code
    )
    .fetch_one(&state.db)
    .await
    .map_err(|_| error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database failure".to_string(),
    ))?;

    if exists {
        Err(error(StatusCode::GONE, "Link is no longer available".to_string()))
    } else {
        Err(error(StatusCode::NOT_FOUND, "Link not found".to_string()))
    }
}