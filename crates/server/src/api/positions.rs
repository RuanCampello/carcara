use super::{
    Api, App, Error, Result,
    assets::{Asset, Close, QuotedAsset},
    fixed_income, trades,
};
use axum::{Json, extract::State};
use carcara_core::position::Position;
use rust_decimal::Decimal;
use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};

/// an asset the user holds now, valued at its last close, which for a coin is its price right now,
/// or, for fixed income, by what it accrued
/// without any of them there is no value or gain
#[derive(Serialize)]
pub struct Holding {
    asset: Asset,
    quantity: Decimal,
    average_price: Option<Decimal>,
    cost: Decimal,
    last_close: Option<Close>,
    value: Option<Decimal>,
    gain: Option<Decimal>,
}

pub const DECIMALS: u32 = 8;

pub async fn list(State(app): State<App>, api: Api) -> Result<Json<Vec<Holding>>> {
    let mut connection = api.db.acquire().await?;

    let mut events = trades::events(&mut connection, api.user_id, None).await?;
    let accrued = fixed_income::values(&mut connection, &mut events).await?;

    let mut held = BTreeMap::new();
    for (asset_id, events) in events {
        let position = Position::from_events(events)
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            held.insert(asset_id, position);
        }
    }

    let assets: Vec<QuotedAsset> = sqlx::query_as(
        "select id, ticker, name, class::text, product, close, quoted_on
        from asset
        left join fixed_income on fixed_income.asset_id = id
        left join lateral (
            select close, quoted_on
            from quote
            where asset_id = asset.id
            order by quoted_on desc
            limit 1
        ) last_quote on true
        where id = any($1)
        order by ticker, name",
    )
    .bind(held.keys().copied().collect::<Vec<_>>())
    .fetch_all(&mut *connection)
    .await?;

    // the prices may take a while, and the other requests may need the connection
    drop(connection);
    let prices = match assets.iter().any(|quoted| quoted.asset.coin().is_some()) {
        true => app.prices.get().await,
        false => Arc::default(),
    };

    let holdings = assets.into_iter().map(|quoted| {
        let position = held[&quoted.asset.id];
        let accrued = accrued.get(&quoted.asset.id).copied();
        let live = quoted.asset.coin().and_then(|coin| prices.get(coin)).copied();
        Holding::new(position, quoted, live, accrued)
    });

    Ok(Json(holdings.collect()))
}

impl Holding {
    fn new(
        position: Position,
        quoted: QuotedAsset,
        live: Option<Decimal>,
        accrued: Option<Decimal>,
    ) -> Self {
        let tidy = |value: Decimal| value.round_dp(DECIMALS).normalize();
        let last_close = live.map(Close::live).or_else(|| quoted.last_close());
        let value = accrued.or_else(|| last_close.map(|close| close.price * position.quantity()));

        Self {
            asset: quoted.asset,
            quantity: tidy(position.quantity()),
            average_price: position.average_price().map(tidy),
            cost: tidy(position.cost()),
            last_close,
            value: value.map(tidy),
            gain: value.map(|value| tidy(value - position.cost())),
        }
    }
}
