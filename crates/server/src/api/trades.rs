use super::{Api, Error, Result};
use axum::{Json, extract::State, http::StatusCode};
use carcara_core::position::{Change, Event, Position};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::{collections::BTreeMap, num::NonZeroU32};

/// a buy or a sell of one asset, as sent by the user and as stored
#[derive(Deserialize, sqlx::FromRow)]
pub struct Trade {
    asset_id: i64,
    side: Side,
    traded_on: NaiveDate,
    quantity: Decimal,
    price: Decimal,
    #[serde(default)]
    fees: Decimal,
}

#[derive(Serialize)]
pub struct Created {
    id: i64,
}

/// a split or reverse split: every `denominator` units become `numerator`
#[derive(sqlx::FromRow)]
struct Split {
    asset_id: i64,
    ex_date: NaiveDate,
    numerator: i32,
    denominator: i32,
}

#[derive(Clone, Copy, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "trade_side", rename_all = "snake_case")]
enum Side {
    Buy,
    Sell,
}

/// the rule a trade broke, worded for the user
#[derive(Debug, thiserror::Error)]
pub enum InvalidTrade {
    #[error("traded_on is in the future")]
    Date,
    #[error("quantity must be above 0 and below 10 billion, with up to 8 decimals")]
    Quantity,
    #[error("price must be from 0 to below 100 million, with up to 8 decimals")]
    Price,
    #[error("fees must be from 0 to below 100 million, with up to 2 decimals")]
    Fees,
}

/// keep every cost far from the largest number a `Decimal` can hold
const QUANTITY_LIMIT: u64 = 10_000_000_000;
const PRICE_LIMIT: u64 = 100_000_000;

pub async fn create(
    State(api): State<Api>,
    Json(trade): Json<Trade>,
) -> Result<(StatusCode, Json<Created>)> {
    trade.validate()?;

    let mut transaction = api.db.begin().await?;
    // two sales at once could each fit the position but not both together
    sqlx::query("select from users where id = $1 for update")
        .bind(api.user_id)
        .execute(&mut *transaction)
        .await?;

    let id = sqlx::query_scalar(
        "insert into trade (user_id, asset_id, side, traded_on, quantity, price, fees)
        select $1, id, $3, $4, $5, $6, $7
        from asset
        where id = $2 and (user_id is null or user_id = $1)
        returning id",
    )
    .bind(api.user_id)
    .bind(trade.asset_id)
    .bind(trade.side)
    .bind(trade.traded_on)
    .bind(trade.quantity)
    .bind(trade.price)
    .bind(trade.fees)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(Error::UnknownAsset(trade.asset_id))?;

    for events in events(&mut transaction, api.user_id, Some(trade.asset_id)).await?.into_values() {
        Position::from_events(events)?;
    }
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// the trades and splits of each asset the user has traded, or of one asset
pub async fn events(
    connection: &mut PgConnection,
    user_id: i64,
    asset_id: Option<i64>,
) -> sqlx::Result<BTreeMap<i64, Vec<Event>>> {
    let trades: Vec<Trade> = sqlx::query_as(
        "select asset_id, side, traded_on, quantity, price, fees
        from trade
        where user_id = $1 and ($2 is null or asset_id = $2)",
    )
    .bind(user_id)
    .bind(asset_id)
    .fetch_all(&mut *connection)
    .await?;

    let splits: Vec<Split> = sqlx::query_as(
        "select asset_id, ex_date, numerator, denominator
        from corporate_event
        where kind in ('split', 'reverse_split')
            and asset_id in (select asset_id from trade where user_id = $1)
            and ($2 is null or asset_id = $2)",
    )
    .bind(user_id)
    .bind(asset_id)
    .fetch_all(&mut *connection)
    .await?;

    let trades = trades.into_iter().map(|trade| (trade.asset_id, trade.into()));
    let splits = splits.into_iter().map(|split| (split.asset_id, split.into()));
    let mut events: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (asset_id, event) in trades.chain(splits) {
        events.entry(asset_id).or_default().push(event);
    }

    Ok(events)
}

#[inline]
fn fits(value: Decimal, limit: u64, decimals: u32) -> bool {
    (Decimal::ZERO..limit.into()).contains(&value) && value.normalize().scale() <= decimals
}

impl Trade {
    fn validate(&self) -> Result<()> {
        let ensure = |rule: bool, error: InvalidTrade| rule.then_some(()).ok_or(error);

        ensure(self.traded_on <= Utc::now().date_naive(), InvalidTrade::Date)?;
        ensure(!self.quantity.is_zero(), InvalidTrade::Quantity)?;
        ensure(fits(self.quantity, QUANTITY_LIMIT, 8), InvalidTrade::Quantity)?;
        ensure(fits(self.price, PRICE_LIMIT, 8), InvalidTrade::Price)?;
        ensure(fits(self.fees, PRICE_LIMIT, 2), InvalidTrade::Fees)?;

        Ok(())
    }
}

impl From<Trade> for Event {
    fn from(trade: Trade) -> Self {
        let Trade { quantity, price, fees, .. } = trade;

        Self {
            on: trade.traded_on,
            change: match trade.side {
                Side::Buy => Change::Buy { quantity, price, fees },
                Side::Sell => Change::Sell { quantity },
            },
        }
    }
}

impl From<Split> for Event {
    fn from(split: Split) -> Self {
        let positive = |part: i32| {
            u32::try_from(part)
                .ok()
                .and_then(NonZeroU32::new)
                .expect("the schema only allows positive split ratios")
        };

        let change = Change::Split {
            numerator: positive(split.numerator),
            denominator: positive(split.denominator),
        };
        Self { on: split.ex_date, change }
    }
}
