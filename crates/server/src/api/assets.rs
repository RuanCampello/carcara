use super::{Api, Result};
use axum::{
    Json,
    extract::{Query, State},
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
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

/// an asset with its last close, if it has any
#[derive(sqlx::FromRow)]
pub struct QuotedAsset {
    #[sqlx(flatten)]
    pub asset: Asset,
    close: Option<Decimal>,
    quoted_on: Option<NaiveDate>,
}

#[derive(Clone, Copy, Serialize)]
pub struct Close {
    pub price: Decimal,
    on: NaiveDate,
}

/// one search result, `matches` counts every result of its class, shown or not
#[derive(Serialize)]
pub struct Match {
    #[serde(flatten)]
    asset: Asset,
    last_close: Option<Close>,
    matches: i64,
}

#[derive(sqlx::FromRow)]
struct MatchedAsset {
    #[sqlx(flatten)]
    quoted: QuotedAsset,
    matches: i64,
}

#[derive(Deserialize)]
pub struct Search {
    query: String,
    class: Option<String>,
}

const MATCHES_PER_CLASS: i64 = 4;
const MATCHES_IN_ONE_CLASS: i64 = 20;

/// matches the ticker or the name, or the closest ones when nothing matches as typed
/// assets that stopped trading come last, and the class with the best match comes first
pub async fn search(
    State(api): State<Api>,
    Query(Search { query, class }): Query<Search>,
) -> Result<Json<Vec<Match>>> {
    let limit = match class.is_some() {
        true => MATCHES_IN_ONE_CLASS,
        _ => MATCHES_PER_CLASS,
    };

    let mut transaction = api.db.begin().await?;
    // PERFORMANCE: compiling this query takes 100 times longer than running it
    sqlx::query("set local jit = off").execute(&mut *transaction).await?;

    let matched: Vec<MatchedAsset> = sqlx::query_as(include_str!("search_assets.sql"))
        .bind(query.trim())
        .bind(api.user_id)
        .bind(class)
        .bind(limit)
        .fetch_all(&mut *transaction)
        .await?;

    Ok(Json(matched.into_iter().map(Match::from).collect()))
}

impl QuotedAsset {
    pub fn last_close(&self) -> Option<Close> {
        self.close
            .zip(self.quoted_on)
            .map(|(price, on)| Close { price: price.normalize(), on })
    }
}

impl From<MatchedAsset> for Match {
    fn from(MatchedAsset { quoted, matches }: MatchedAsset) -> Self {
        Self {
            last_close: quoted.last_close(),
            asset: quoted.asset,
            matches,
        }
    }
}
