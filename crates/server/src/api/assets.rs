use super::{Api, Result};
use crate::history;
use axum::{Json, extract::Query};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;

/// something that can be held, such as a stock or a FII
/// `ticker` is empty for assets without one, such as a CDB
#[derive(Serialize, sqlx::FromRow)]
pub struct Asset {
    pub id: i64,
    ticker: Option<String>,
    name: String,
    class: String,
    /// only for what the user registers, held as an amount of money instead of units
    product: Option<Product>,
}

/// fixed income that each user registers, as opposed to what trades at B3
#[derive(Debug, Clone, Copy, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Product {
    Cdb,
    Lci,
    Lca,
    Debenture,
    Cri,
    Cra,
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
    pub on: NaiveDate,
}

/// one search result, `matches` counts every result of its class, shown or not
#[derive(Serialize)]
pub struct Match {
    #[serde(flatten)]
    asset: Asset,
    last_close: Option<Close>,
    matches: i64,
    /// the ticker it used to have, when that is what was searched for
    former: Option<String>,
}

#[derive(sqlx::FromRow)]
struct MatchedAsset {
    #[sqlx(flatten)]
    quoted: QuotedAsset,
    matches: i64,
    former: Option<String>,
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
    api: Api,
    Query(Search { query, class }): Query<Search>,
) -> Result<Json<Vec<Match>>> {
    let limit = match class.as_deref() {
        // few enough to be listed whole
        Some("treasury" | "crypto") => i64::MAX,
        Some(_) => MATCHES_IN_ONE_CLASS,
        None => MATCHES_PER_CLASS,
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

impl Asset {
    /// its ticker, if it is a cryptocurrency
    pub fn coin(&self) -> Option<&str> {
        self.ticker.as_deref().filter(|_| self.class == "crypto")
    }
}

impl Close {
    /// what something that never stops trading is worth right now
    pub fn live(price: Decimal) -> Self {
        Self { price: price.normalize(), on: history::today() }
    }
}

impl QuotedAsset {
    pub fn last_close(&self) -> Option<Close> {
        self.close
            .zip(self.quoted_on)
            .map(|(price, on)| Close { price: price.normalize(), on })
    }
}

impl From<MatchedAsset> for Match {
    fn from(MatchedAsset { quoted, matches, former }: MatchedAsset) -> Self {
        Self {
            last_close: quoted.last_close(),
            asset: quoted.asset,
            matches,
            former,
        }
    }
}

impl fmt::Display for Product {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Cdb => "CDB",
            Self::Lci => "LCI",
            Self::Lca => "LCA",
            Self::Debenture => "Debênture",
            Self::Cri => "CRI",
            Self::Cra => "CRA",
        })
    }
}
