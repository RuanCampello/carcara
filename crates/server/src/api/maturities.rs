use super::{Api, Error, Result, assets::Asset, fixed_income, trades};
use axum::Json;
use carcara_core::position::{Change, Event, Position};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// an asset that was still held when it matured, and what it paid back, before taxes
#[derive(Serialize)]
pub struct Matured {
    asset: Asset,
    on: NaiveDate,
    quantity: Decimal,
    /// `None` without the indices or the prices to tell
    amount: Option<Decimal>,
}

#[derive(sqlx::FromRow)]
struct LastPrice {
    #[sqlx(flatten)]
    asset: Asset,
    close: Option<Decimal>,
}

pub async fn list(api: Api) -> Result<Json<Vec<Matured>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;

    Ok(Json(received(&mut connection, &events).await?))
}

/// latest first
pub async fn received(
    connection: &mut PgConnection,
    events: &BTreeMap<i64, Vec<Event>>,
) -> Result<Vec<Matured>> {
    let mut before = BTreeMap::new();
    let mut held = BTreeMap::new();
    for (&asset_id, events) in events {
        let Some(maturity) = events.iter().find(|event| event.change == Change::Mature) else {
            continue;
        };
        let events: Vec<_> =
            events.iter().filter(|event| event.change != Change::Mature).copied().collect();
        let position = Position::from_events(events.clone())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            held.insert(asset_id, (maturity.on, position.quantity()));
            before.insert(asset_id, events);
        }
    }

    let accrued = fixed_income::values(connection, &mut before).await?;
    let prices: Vec<LastPrice> = sqlx::query_as(
        "select id, ticker, name, class::text, product, (
            select close from quote where asset_id = id order by quoted_on desc limit 1
        ) as close
        from asset
        left join fixed_income on fixed_income.asset_id = id
        where id = any($1)",
    )
    .bind(held.keys().copied().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;

    let mut matured: Vec<_> = prices
        .into_iter()
        .map(|LastPrice { asset, close }| {
            let (on, quantity) = held[&asset.id];
            let amount = accrued
                .get(&asset.id)
                .copied()
                .or_else(|| close.map(|close| close * quantity))
                .map(|amount| amount.round_dp(2).normalize());
            Matured { asset, on, quantity: quantity.normalize(), amount }
        })
        .collect();
    matured.sort_by_key(|matured| std::cmp::Reverse(matured.on));

    Ok(matured)
}

impl Matured {
    pub const fn on(&self) -> NaiveDate {
        self.on
    }

    pub const fn asset_id(&self) -> i64 {
        self.asset.id
    }

    pub fn amount(&self) -> Decimal {
        self.amount.unwrap_or_default()
    }
}
