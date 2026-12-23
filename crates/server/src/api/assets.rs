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

const MATCHES_PER_CLASS: i64 = 3;
const MATCHES_IN_ONE_CLASS: i64 = 20;

/// matches the start of the ticker or any part of the name
/// assets that stopped trading come last, and the class with the best match comes first
pub async fn search(
    State(api): State<Api>,
    Query(Search { query, class }): Query<Search>,
) -> Result<Json<Vec<Match>>> {
    let limit = match class.is_some() {
        true => MATCHES_IN_ONE_CLASS,
        _ => MATCHES_PER_CLASS,
    };

    let matched: Vec<MatchedAsset> = sqlx::query_as(
        "with found as (
            select id, ticker, name, class, close, quoted_on,
                (coalesce(quoted_on > current_date - 30, false),
                    coalesce(starts_with(ticker, upper($1)), false)) as score
            from asset
            left join lateral (
                select close, quoted_on
                from quote
                where asset_id = asset.id
                order by quoted_on desc
                limit 1
            ) last_quote on true
            where (user_id is null or user_id = $2)
                and ($3 is null or class::text = $3)
                and (starts_with(ticker, upper($1)) or strpos(upper(name), upper($1)) > 0)
        ),
        ranked as (
            select *,
                count(*) over (partition by class) as matches,
                row_number() over (partition by class order by score desc, ticker, name) as place,
                first_value(score) over (partition by class order by score desc) as class_score
            from found
        )
        select id, ticker, name, class::text, close, quoted_on, matches
        from ranked
        where place <= $4
        order by class_score desc, ranked.class, place",
    )
    .bind(query.trim())
    .bind(api.user_id)
    .bind(class)
    .bind(limit)
    .fetch_all(&api.db)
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
