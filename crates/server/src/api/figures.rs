use super::{
    Api, Error, Result,
    companies::{self, Shown},
    details::{self, Lately},
    history::{self, Past, Returned},
    income, trades,
};
use crate::history::today;
use axum::Json;
use carcara_core::{
    history::{sharpe, volatility},
    position::{Change, Position},
};
use chrono::{Months, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;

/// what the table of positions can tell, besides what things are worth
#[derive(Serialize)]
pub struct Told {
    assets: Vec<Figures>,
    past: Past,
}

/// what the table of positions can tell about an asset, besides what it is worth
#[derive(Serialize)]
pub struct Figures {
    asset_id: i64,
    time_weighted: f64,
    /// `None` when no rate explains what the money became
    money_weighted: Option<f64>,
    /// of the last 12 months, like the next two
    volatility: Option<f64>,
    sharpe: Option<f64>,
    /// what a unit paid, held then or not, before taxes
    paid_per_unit: f64,
    /// what the user was paid until today, after taxes
    received: Decimal,
    received_lately: Decimal,
    first_bought_on: Option<NaiveDate>,
    /// only of fixed income
    matures_on: Option<NaiveDate>,
    liquidity_days: Option<i32>,
    /// only of stocks
    indicators: Option<Shown>,
}

#[derive(sqlx::FromRow)]
struct Held {
    id: i64,
    ticker: Option<String>,
    is_stock: bool,
    matures_on: Option<NaiveDate>,
    liquidity_days: Option<i32>,
}

/// of each asset the user holds now
pub async fn list(api: Api) -> Result<Json<Told>> {
    let mut connection = api.db.acquire().await?;
    let today = today();
    let since = today - Months::new(12);

    let mut events = trades::events(&mut connection, api.user_id, None).await?;
    for (&asset_id, events) in &mut events {
        let position = Position::from_events(events.clone())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if position.quantity().is_zero() {
            events.clear();
        }
    }
    events.retain(|_, events| !events.is_empty());
    let asset_ids: Vec<_> = events.keys().copied().collect();

    let held: Vec<Held> = sqlx::query_as(
        "select id, ticker, class = 'stock' as is_stock, liquidity_days::int4,
            coalesce(fixed_income.matures_on, treasury_title.matures_on) as matures_on
        from asset
        left join fixed_income on fixed_income.asset_id = id
        left join treasury_title on treasury_title.asset_id = id
        where id = any($1)",
    )
    .bind(&asset_ids)
    .fetch_all(&mut *connection)
    .await?;
    let tickers: Vec<_> = held
        .iter()
        .filter(|held| held.is_stock)
        .filter_map(|held| held.ticker.as_deref())
        .collect();
    let mut indicators = companies::indicators(&mut connection, &tickers).await?;

    let (returns, past) = history::returns(&mut connection, api.user_id).await?;
    let mut lately = details::lately(&mut connection, &asset_ids, since, today).await?;
    let mut received: BTreeMap<i64, (Decimal, Decimal)> = BTreeMap::new();
    for income in income::received(&mut connection, api.user_id, &events).await? {
        let Some(paid_on) = income.paid_on().filter(|&on| on <= today) else {
            continue;
        };
        let (whole, last) = received.entry(income.asset_id()).or_default();
        *whole += income.net();
        if paid_on > since {
            *last += income.net();
        }
    }

    let figures = held.into_iter().map(|held| {
        let Returned { by_time, by_money } = returns.get(&held.id).copied().unwrap_or_default();
        let Lately { closes, paid_per_unit } = lately.remove(&held.id).unwrap_or_default();
        let (growth, cdi): (Vec<_>, Vec<_>) =
            closes.iter().map(|close| (close.growth, close.cdi)).unzip();
        let (received, received_lately) = received.get(&held.id).copied().unwrap_or_default();
        let bought = events[&held.id]
            .iter()
            .filter(|event| matches!(event.change, Change::Buy { .. }))
            .map(|event| event.on);

        Figures {
            asset_id: held.id,
            time_weighted: by_time,
            money_weighted: by_money,
            volatility: volatility(&growth),
            sharpe: sharpe(&growth, &cdi),
            paid_per_unit,
            received: received.round_dp(2),
            received_lately: received_lately.round_dp(2),
            first_bought_on: bought.min(),
            matures_on: held.matures_on,
            liquidity_days: held.liquidity_days,
            indicators: held.ticker.and_then(|ticker| indicators.remove(&ticker)),
        }
    });

    Ok(Json(Told { assets: figures.collect(), past }))
}
