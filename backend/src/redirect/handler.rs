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

    // cache
    if let Ok(mut map) = state.links_cache.try_lock() {
        if let Some(link) = map.get_mut(&code) {
            let now = chrono::Utc::now();
            if link.expires_at.map_or(true, |e| e > now) {
                link.unrecorded_clicks += 1;
                link.last_used = now;
                let target = link.target.clone();
                drop(map);
                return Ok(redirect(&target));
            }
            map.remove(&code); // expired - fallthrough
        }
    }

    let hit = sqlx::query!(
        r#"
        UPDATE short_links
        SET click_count = click_count + 1,
            last_clicked_at = now()
        WHERE code = $1
            AND (expires_at IS NULL OR expires_at > now())
        RETURNING id, original_url, expires_at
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
        // add to the cache
        if let Ok(mut map) = state.links_cache.try_lock() {
            map.entry(code).or_insert_with(|| crate::urls::state::CachedLink {
                id: row.id,
                target: row.original_url.clone(),
                expires_at: row.expires_at,
                last_used: chrono::Utc::now(),
                unrecorded_clicks: 0,
            });
        }
        return Ok(redirect(&row.original_url));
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

fn redirect(target: &str) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Redirect::temporary(target)).into_response()
}