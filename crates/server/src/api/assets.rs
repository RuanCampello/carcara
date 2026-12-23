use super::{Api, Result};
use axum::{
    Json,
    extract::{Query, State},
};
use serde::{Deserialize, Serialize};

/// something that can be held, such as a stock or a FII
/// `ticker` is empty for assets without one, such as a CDB
#[derive(Serialize, sqlx::FromRow)]
pub struct Asset {
    pub id: i64,
    ticker: Option<String>,
    name: String,
    class: String,
}

#[derive(Deserialize)]
pub struct Search {
    query: String,
}

/// matches the start of the ticker or any part of the name, tickers first
pub async fn search(
    State(api): State<Api>,
    Query(Search { query }): Query<Search>,
) -> Result<Json<Vec<Asset>>> {
    let assets = sqlx::query_as(
        "select id, ticker, name, class::text
        from asset
        where (user_id is null or user_id = $2)
            and (starts_with(ticker, upper($1)) or strpos(upper(name), upper($1)) > 0)
        order by starts_with(ticker, upper($1)) desc nulls last, ticker, name
        limit 20",
    )
    .bind(query.trim())
    .bind(api.user_id)
    .fetch_all(&api.db)
    .await?;

    Ok(Json(assets))
}
