use super::{Api, Error, Result, assets::Asset, trades};
use axum::{Json, extract::State};
use carcara_core::position::Position;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use std::collections::BTreeMap;

/// an asset the user holds now, valued at its last close
/// without a close there is no value or gain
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

#[derive(Clone, Copy, Serialize)]
struct Close {
    price: Decimal,
    on: NaiveDate,
}

/// an asset with its last close, if it has any
#[derive(sqlx::FromRow)]
struct QuotedAsset {
    #[sqlx(flatten)]
    asset: Asset,
    close: Option<Decimal>,
    quoted_on: Option<NaiveDate>,
}

const DECIMALS: u32 = 8;

pub async fn list(State(api): State<Api>) -> Result<Json<Vec<Holding>>> {
    let mut connection = api.db.acquire().await?;

    let mut held = BTreeMap::new();
    for (asset_id, events) in trades::events(&mut connection, api.user_id, None).await? {
        let position = Position::from_events(events)
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            held.insert(asset_id, position);
        }
    }

    let assets: Vec<QuotedAsset> = sqlx::query_as(
        "select id, ticker, name, class::text, close, quoted_on
        from asset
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

    let holdings = assets.into_iter().map(|quoted| {
        let position = held[&quoted.asset.id];
        Holding::new(position, quoted)
    });

    Ok(Json(holdings.collect()))
}

impl Holding {
    fn new(position: Position, quoted: QuotedAsset) -> Self {
        let tidy = |value: Decimal| value.round_dp(DECIMALS).normalize();
        let last_close = quoted
            .close
            .zip(quoted.quoted_on)
            .map(|(price, on)| Close { price: tidy(price), on });
        let value = last_close.map(|close| close.price * position.quantity());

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
