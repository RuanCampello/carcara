use super::{Api, Error, Result, assets::Asset};
use crate::{history, updates};
use axum::{Json, extract::Path, http::StatusCode};
use carcara_core::{
    position::{Change, Event, Position},
    treasury::{Kind, Title},
};
use carcara_importers::{negotiation::Negotiation, spreadsheet};
use chrono::{NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgConnection, Postgres, Transaction};
use std::{collections::BTreeMap, num::NonZeroU32};

/// a buy or a sell of one asset, as sent by the user and as stored
#[derive(Deserialize, sqlx::FromRow)]
pub struct Trade {
    pub asset_id: i64,
    pub side: Side,
    pub traded_on: NaiveDate,
    pub quantity: Decimal,
    pub price: Decimal,
    #[serde(default)]
    pub fees: Decimal,
}

#[derive(Serialize)]
pub struct Created {
    pub id: i64,
}

/// a stored trade along with what was traded
#[derive(Serialize, sqlx::FromRow)]
pub struct Listed {
    #[sqlx(rename = "trade_id")]
    id: i64,
    #[sqlx(flatten)]
    asset: Asset,
    side: Side,
    traded_on: NaiveDate,
    quantity: Decimal,
    price: Decimal,
    fees: Decimal,
}

/// a split, reverse split or bonus: every `denominator` units become `numerator`
#[derive(sqlx::FromRow)]
struct Split {
    asset_id: i64,
    ex_date: NaiveDate,
    numerator: i32,
    denominator: i32,
    unit_cost: Decimal,
}

/// when an asset is paid back, and how if it is a title of the tesouro direto
#[derive(sqlx::FromRow)]
struct Maturity {
    asset_id: i64,
    matures_on: NaiveDate,
    kind: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "trade_side", rename_all = "snake_case")]
pub enum Side {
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
    #[error("this asset only comes in whole units")]
    Fraction,
    #[error("this asset matured before traded_on")]
    Matured,
    #[error("price must be from 0 to below 100 million, with up to 8 decimals")]
    Price,
    #[error("fees must be from 0 to below 100 million, with up to 2 decimals")]
    Fees,
}

/// keep every cost far from the largest number a `Decimal` can hold
const QUANTITY_LIMIT: u64 = 10_000_000_000;
pub const PRICE_LIMIT: u64 = 100_000_000;

pub async fn list(api: Api) -> Result<Json<Vec<Listed>>> {
    let mut connection = api.db.acquire().await?;

    Ok(Json(listed(&mut connection, api.user_id, None).await?))
}

/// latest first, of every asset or of one
pub async fn listed(
    connection: &mut PgConnection,
    user_id: i64,
    asset_id: Option<i64>,
) -> sqlx::Result<Vec<Listed>> {
    sqlx::query_as(
        "select trade.id as trade_id, asset.id, ticker, name, class::text, product, side, traded_on,
            trim_scale(quantity) as quantity, trim_scale(price) as price,
            trim_scale(fees) as fees
        from trade
        join asset on asset.id = trade.asset_id
        left join fixed_income on fixed_income.asset_id = asset.id
        where trade.user_id = $1 and ($2 is null or asset.id = $2)
        order by traded_on desc, trade.id desc",
    )
    .bind(user_id)
    .bind(asset_id)
    .fetch_all(connection)
    .await
}

pub async fn create(api: Api, Json(trade): Json<Trade>) -> Result<(StatusCode, Json<Created>)> {
    // two sales at once could each fit the position but not both together
    let mut transaction = api.lock().await?;
    let id = trade.insert(&mut transaction, api.user_id).await?;
    commit_covered(transaction, api.user_id, &[trade.asset_id]).await?;
    updates::WAKE.notify_one();

    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// stores every trade or, if one of them is refused, none
pub async fn create_all(api: Api, Json(trades): Json<Vec<Trade>>) -> Result<StatusCode> {
    let mut transaction = api.lock().await?;
    for trade in &trades {
        trade.insert(&mut transaction, api.user_id).await?;
    }
    let assets: Vec<_> = trades.iter().map(|trade| trade.asset_id).collect();
    commit_covered(transaction, api.user_id, &assets).await?;
    updates::WAKE.notify_one();

    Ok(StatusCode::CREATED)
}

pub async fn update(api: Api, Path(id): Path<i64>, Json(trade): Json<Trade>) -> Result<StatusCode> {
    trade.replace(api.lock().await?, api.user_id, id).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(api: Api, Path(id): Path<i64>) -> Result<StatusCode> {
    let mut transaction = api.lock().await?;
    let asset_id =
        sqlx::query_scalar("delete from trade where id = $1 and user_id = $2 returning asset_id")
            .bind(id)
            .bind(api.user_id)
            .fetch_optional(&mut *transaction)
            .await?
            .ok_or(Error::UnknownTrade(id))?;

    // an asset the user registered goes away with its last trade
    sqlx::query(
        "delete from asset
        where id = $1 and user_id = $2 and not exists (select from trade where asset_id = $1)",
    )
    .bind(asset_id)
    .bind(api.user_id)
    .execute(&mut *transaction)
    .await?;

    commit_covered(transaction, api.user_id, &[asset_id]).await?;

    Ok(StatusCode::NO_CONTENT)
}

/// the trades, splits and maturity of each asset the user has traded, or of one asset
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
        "select asset_id, ex_date, numerator, denominator,
            coalesce(corporate_event.unit_cost, detail.unit_cost, 0) as unit_cost
        from corporate_event
        left join corporate_event_detail as detail on event_id = id and user_id = $1
        where asset_id in (select asset_id from trade where user_id = $1)
            and ($2 is null or asset_id = $2)
        order by ex_date, kind",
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

    let today = history::today();
    let maturities: Vec<Maturity> = sqlx::query_as(
        "select asset_id, matures_on, kind
        from (
            select asset_id, matures_on, null as kind from fixed_income
            union all
            select asset_id, matures_on, kind from treasury_title
        ) maturity
        where asset_id = any($1)",
    )
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;
    for maturity in maturities {
        let events = events.get_mut(&maturity.asset_id).expect("only asked for these");
        maturity.apply(events, today);
    }

    Ok(events)
}

/// commits only if none of these assets is left sold below zero on any date
pub(super) async fn commit_covered(
    mut transaction: Transaction<'static, Postgres>,
    user_id: i64,
    asset_ids: &[i64],
) -> Result<()> {
    for &asset_id in asset_ids {
        for events in events(&mut transaction, user_id, Some(asset_id)).await?.into_values() {
            Position::from_events(events)?;
        }
    }
    transaction.commit().await?;

    Ok(())
}

/// of money, and above zero
pub fn ensure_amount(amount: Decimal) -> std::result::Result<(), InvalidTrade> {
    (!amount.is_zero() && fits(amount, PRICE_LIMIT, 2))
        .then_some(())
        .ok_or(InvalidTrade::Price)
}

#[inline]
pub fn fits(value: Decimal, limit: u64, decimals: u32) -> bool {
    (Decimal::ZERO..limit.into()).contains(&value) && value.normalize().scale() <= decimals
}

impl Trade {
    /// money put into an asset without units: each unit stands for one real
    pub const fn application(asset_id: i64, traded_on: NaiveDate, amount: Decimal) -> Self {
        Self {
            asset_id,
            side: Side::Buy,
            traded_on,
            quantity: amount,
            price: Decimal::ONE,
            fees: Decimal::ZERO,
        }
    }

    pub fn negotiated(asset_id: i64, negotiation: &Negotiation) -> Self {
        Self {
            asset_id,
            side: negotiation.side.into(),
            traded_on: negotiation.on,
            quantity: negotiation.quantity,
            price: negotiation.price,
            fees: Decimal::ZERO,
        }
    }

    /// the same for equal trades, whatever their fees
    pub fn describe(&self) -> String {
        let Self { asset_id, traded_on, quantity, price, .. } = self;
        let side = self.side.name();

        format!("{asset_id} {traded_on} {side} {} {}", quantity.normalize(), price.normalize())
    }

    /// gives the fingerprint to an equal trade that has none, or tells that there is no such trade
    pub async fn mark_typed(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        fingerprint: &str,
    ) -> sqlx::Result<bool> {
        let marked = sqlx::query(
            "update trade set fingerprint = $1
            where id = (
                select id from trade
                where user_id = $2 and asset_id = $3 and side = $4 and traded_on = $5
                    and quantity = $6 and price = $7 and fingerprint is null
                limit 1
            )",
        )
        .bind(fingerprint)
        .bind(user_id)
        .bind(self.asset_id)
        .bind(self.side)
        .bind(self.traded_on)
        .bind(self.quantity)
        .bind(self.price)
        .execute(connection)
        .await?;

        Ok(marked.rows_affected() > 0)
    }

    /// does not check whether a sale is covered
    pub(super) async fn insert(&self, connection: &mut PgConnection, user_id: i64) -> Result<i64> {
        self.validate()?;
        self.ensure_whole(connection).await?;
        self.ensure_alive(connection).await?;

        sqlx::query_scalar(
            "insert into trade (user_id, asset_id, side, traded_on, quantity, price, fees)
            select $1, id, $3, $4, $5, $6, $7
            from asset
            where id = $2 and (user_id is null or user_id = $1)
            returning id",
        )
        .bind(user_id)
        .bind(self.asset_id)
        .bind(self.side)
        .bind(self.traded_on)
        .bind(self.quantity)
        .bind(self.price)
        .bind(self.fees)
        .fetch_optional(connection)
        .await?
        .ok_or(Error::UnknownAsset(self.asset_id))
    }

    /// takes the place of a stored trade of the user, and commits
    pub(super) async fn replace(
        &self,
        mut transaction: Transaction<'static, Postgres>,
        user_id: i64,
        id: i64,
    ) -> Result<()> {
        self.validate()?;

        let old_asset_id =
            sqlx::query_scalar("select asset_id from trade where id = $1 and user_id = $2")
                .bind(id)
                .bind(user_id)
                .fetch_optional(&mut *transaction)
                .await?
                .ok_or(Error::UnknownTrade(id))?;
        self.ensure_whole(&mut transaction).await?;
        self.ensure_alive(&mut transaction).await?;

        let updated = sqlx::query(
            "update trade
            set asset_id = asset.id, side = $3, traded_on = $4, quantity = $5, price = $6, fees = $7
            from asset
            where trade.id = $8 and asset.id = $2 and (asset.user_id is null or asset.user_id = $1)",
        )
        .bind(user_id)
        .bind(self.asset_id)
        .bind(self.side)
        .bind(self.traded_on)
        .bind(self.quantity)
        .bind(self.price)
        .bind(self.fees)
        .bind(id)
        .execute(&mut *transaction)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(Error::UnknownAsset(self.asset_id));
        }

        commit_covered(transaction, user_id, &[old_asset_id, self.asset_id]).await
    }

    /// what is listed at B3 cannot be bought or sold by the fraction
    async fn ensure_whole(&self, connection: &mut PgConnection) -> Result<()> {
        if self.quantity.fract().is_zero() {
            return Ok(());
        }
        let listed = sqlx::query_scalar(
            "select exists (
                select from asset where id = $1 and class in ('stock', 'etf', 'fii', 'bdr')
            )",
        )
        .bind(self.asset_id)
        .fetch_one(connection)
        .await?;

        if listed {
            Err(InvalidTrade::Fraction.into())
        } else {
            Ok(())
        }
    }

    /// a sale can come after the maturity, as it may be when the money came
    async fn ensure_alive(&self, connection: &mut PgConnection) -> Result<()> {
        if matches!(self.side, Side::Sell) {
            return Ok(());
        }
        let matured = sqlx::query_scalar(
            "select exists (
                select from fixed_income where asset_id = $1 and matures_on <= $2
                union all
                select from treasury_title where asset_id = $1 and matures_on <= $2
            )",
        )
        .bind(self.asset_id)
        .bind(self.traded_on)
        .fetch_one(connection)
        .await?;

        if matured {
            Err(InvalidTrade::Matured.into())
        } else {
            Ok(())
        }
    }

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

impl Maturity {
    fn apply(self, events: &mut Vec<Event>, today: NaiveDate) {
        let Self { matures_on, kind, .. } = self;
        if let Some(kind) = kind {
            let kind = Kind::from_code(&kind).expect("only known kinds are stored");
            events.extend(Title { kind, matures_on }.events(today));
        }
        if matures_on <= today {
            // a redemption may be written some days late
            let last = events.iter().map(|event| event.on).max();
            let on = last.map_or(matures_on, |last| last.max(matures_on));
            events.push(Event { on, change: Change::Mature });
        }
    }
}

impl Side {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }
}

impl From<spreadsheet::Side> for Side {
    fn from(side: spreadsheet::Side) -> Self {
        match side {
            spreadsheet::Side::Buy => Self::Buy,
            spreadsheet::Side::Sell => Self::Sell,
        }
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
            unit_cost: split.unit_cost,
        };
        Self { on: split.ex_date, change }
    }
}
