use super::{Api, Result};
use axum::{Json, http::header::CONTENT_DISPOSITION, response::IntoResponse};
use serde_json::Value;

/// everything the user registered, as a file
/// what comes from outside, such as prices and payouts, is left out
pub async fn download(api: Api) -> Result<impl IntoResponse> {
    let export: Value = sqlx::query_scalar(include_str!("export.sql"))
        .bind(api.user_id)
        .fetch_one(&api.db)
        .await?;

    Ok(([(CONTENT_DISPOSITION, "attachment; filename=\"carcara.json\"")], Json(export)))
}
