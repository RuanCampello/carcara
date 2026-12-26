use super::{
    Api, Result,
    assets::{Asset, Product},
    trades::{self, Created, Trade},
};
use crate::history;
use axum::{Json, http::StatusCode};
use carcara_core::{
    accrual::{self, Indices, Point, Terms},
    position::Event,
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// a CDB or alike to register along with the first money put into it
#[derive(Deserialize)]
pub struct NewFixedIncome {
    product: Product,
    #[serde(flatten)]
    agreement: Agreement,
    applied_on: NaiveDate,
    amount: Decimal,
}

/// what was agreed with whoever issued a CDB or alike
#[derive(Deserialize)]
pub struct Agreement {
    issuer: String,
    #[serde(rename = "yield")]
    yields: Yield,
    rate: Decimal,
    matures_on: NaiveDate,
    /// days until a redemption is paid, or none when it only pays at maturity
    liquidity_days: Option<i32>,
}

/// a registered asset that still has money in it
#[derive(Serialize, sqlx::FromRow)]
pub struct FixedIncome {
    #[sqlx(flatten)]
    asset: Asset,
    matures_on: NaiveDate,
    /// what was put in and not redeemed yet, without what it earned
    invested: Decimal,
}

/// what a registered asset pays, as stored
#[derive(sqlx::FromRow)]
struct Stored {
    asset_id: i64,
    indexer: String,
    index_percent: Decimal,
    fixed_rate: Decimal,
    matures_on: NaiveDate,
}

/// how `rate` turns into earnings
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Yield {
    CdiPercent,
    CdiPlus,
    IpcaPlus,
    Fixed,
}

/// the rule a registration broke, worded for the user
#[derive(Debug, thiserror::Error)]
pub enum InvalidFixedIncome {
    #[error("issuer must have from 1 to 60 characters")]
    Issuer,
    #[error("rate must be above 0 and below 1000, with up to 4 decimals")]
    Rate,
    #[error("matures_on must be after applied_on")]
    Maturity,
    #[error("liquidity_days must not be negative")]
    Liquidity,
}

const ISSUER_LIMIT: usize = 60;
const RATE_LIMIT: u64 = 1000;

pub async fn list(api: Api) -> Result<Json<Vec<FixedIncome>>> {
    let registered = sqlx::query_as(
        "select id, ticker, name, class::text, product, matures_on, invested
        from asset
        join fixed_income on fixed_income.asset_id = id
        join lateral (
            select trim_scale(sum(case side when 'buy' then quantity else -quantity end)) as invested
            from trade
            where trade.asset_id = asset.id
        ) held on invested > 0
        where user_id = $1 and matures_on > $2
        order by matures_on, name",
    )
    .bind(api.user_id)
    .bind(history::today())
    .fetch_all(&api.db)
    .await?;

    Ok(Json(registered))
}

pub async fn create(
    api: Api,
    Json(new): Json<NewFixedIncome>,
) -> Result<(StatusCode, Json<Created>)> {
    let mut transaction = api.db.begin().await?;
    let asset_id = new
        .agreement
        .register(&mut transaction, api.user_id, new.product, new.applied_on)
        .await?;
    let application = Trade::application(asset_id, new.applied_on, new.amount);
    let id = application.insert(&mut transaction, api.user_id).await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(Created { id })))
}

/// what each registered asset among these is worth today, gross of taxes
/// leaves out those lacking the indices to tell, and sorts the events of the registered ones
pub async fn values(
    connection: &mut PgConnection,
    events: &mut BTreeMap<i64, Vec<Event>>,
) -> sqlx::Result<BTreeMap<i64, Decimal>> {
    let asset_ids: Vec<_> = events.keys().copied().collect();
    let held: Vec<_> = terms(connection, &asset_ids)
        .await?
        .into_iter()
        .filter_map(|(asset_id, terms)| {
            let lots = accrual::lots(events.get_mut(&asset_id)?);
            (!lots.is_empty()).then_some((asset_id, terms, lots))
        })
        .collect();
    let Some(since) = held.iter().map(|(_, _, lots)| lots[0].applied_on).min() else {
        return Ok(BTreeMap::new());
    };
    let inflation_since = held
        .iter()
        .filter(|(_, terms, _)| matches!(terms.yields, accrual::Yield::Ipca { .. }))
        .map(|(_, _, lots)| lots[0].applied_on)
        .min();

    let mut indices = Indices {
        cdi: points(connection, "cdi", since).await?,
        ..Indices::default()
    };
    if let Some(since) = inflation_since {
        let month = since.with_day(1).expect("every month has a 1st");
        indices.ipca = points(connection, "ipca", month).await?;
    }

    Ok(held
        .into_iter()
        .filter_map(|(asset_id, terms, lots)| Some((asset_id, terms.value(&lots, &indices)?)))
        .collect())
}

/// how each registered asset among these earns
pub async fn terms(
    connection: &mut PgConnection,
    asset_ids: &[i64],
) -> sqlx::Result<BTreeMap<i64, Terms>> {
    let registered: Vec<Stored> = sqlx::query_as(
        "select asset_id, indexer::text, index_percent, fixed_rate, matures_on
        from fixed_income
        where asset_id = any($1)",
    )
    .bind(asset_ids)
    .fetch_all(connection)
    .await?;

    Ok(registered
        .iter()
        .filter_map(|stored| Some((stored.asset_id, stored.terms()?)))
        .collect())
}

/// what is needed to accrue anything from a date on
pub async fn indices(connection: &mut PgConnection, since: NaiveDate) -> sqlx::Result<Indices> {
    let month = since.with_day(1).expect("every month has a 1st");

    Ok(Indices {
        cdi: points(connection, "cdi", since).await?,
        ipca: points(connection, "ipca", month).await?,
    })
}

/// the points of an index from a date on, and always its last one
pub async fn points(
    connection: &mut PgConnection,
    code: &str,
    since: NaiveDate,
) -> sqlx::Result<Vec<Point>> {
    let points: Vec<(NaiveDate, Decimal)> = sqlx::query_as(
        "select point_on, value
        from index_point
        where code = $1
            and point_on >= least($2, (select max(point_on) from index_point where code = $1))
        order by point_on",
    )
    .bind(code)
    .bind(since)
    .fetch_all(connection)
    .await?;

    Ok(points.into_iter().map(|(on, value)| Point { on, value }).collect())
}

impl Stored {
    /// `None` for an indexer that cannot be registered yet
    fn terms(&self) -> Option<Terms> {
        let yields = match self.indexer.as_str() {
            "cdi" => accrual::Yield::Cdi { percent: self.index_percent, spread: self.fixed_rate },
            "ipca" => accrual::Yield::Ipca { spread: self.fixed_rate },
            "none" => accrual::Yield::Fixed { rate: self.fixed_rate },
            _ => return None,
        };

        Some(Terms { yields, matures_on: self.matures_on })
    }
}

impl Agreement {
    /// stores the asset, without any money in it
    async fn register(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        product: Product,
        applied_on: NaiveDate,
    ) -> Result<i64> {
        self.validate(applied_on)?;

        let (class, indexer, index_percent, fixed_rate) = match self.yields {
            Yield::CdiPercent => ("fixed_post", "cdi", self.rate, Decimal::ZERO),
            Yield::CdiPlus => ("fixed_post", "cdi", Decimal::ONE_HUNDRED, self.rate),
            Yield::IpcaPlus => ("fixed_inflation", "ipca", Decimal::ONE_HUNDRED, self.rate),
            Yield::Fixed => ("fixed_pre", "none", Decimal::ZERO, self.rate),
        };
        let asset_id = sqlx::query_scalar(
            "insert into asset (user_id, class, name)
            values ($1, $2::asset_class, $3)
            returning id",
        )
        .bind(user_id)
        .bind(class)
        .bind(self.name(product))
        .fetch_one(&mut *connection)
        .await?;

        sqlx::query(
            "insert into fixed_income
                (asset_id, product, issuer, indexer, index_percent, fixed_rate, matures_on, liquidity_days)
            values ($1, $2, $3, $4::fixed_indexer, $5, $6, $7, $8)",
        )
        .bind(asset_id)
        .bind(product)
        .bind(self.issuer.trim())
        .bind(indexer)
        .bind(index_percent)
        .bind(fixed_rate)
        .bind(self.matures_on)
        .bind(self.liquidity_days)
        .execute(connection)
        .await?;

        Ok(asset_id)
    }

    /// the asset with everything equal, which is registered unless there is one
    pub(super) async fn find_or_register(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        product: Product,
        applied_on: NaiveDate,
    ) -> Result<i64> {
        let equal = sqlx::query_scalar(
            "select id from asset
            join fixed_income on asset_id = id
            where user_id = $1 and name = $2 and matures_on = $3
                and liquidity_days is not distinct from $4
            limit 1",
        )
        .bind(user_id)
        .bind(self.name(product))
        .bind(self.matures_on)
        .bind(self.liquidity_days)
        .fetch_optional(&mut *connection)
        .await?;

        match equal {
            Some(asset_id) => Ok(asset_id),
            None => self.register(connection, user_id, product, applied_on).await,
        }
    }

    fn validate(&self, applied_on: NaiveDate) -> std::result::Result<(), InvalidFixedIncome> {
        let ensure = |rule: bool, error| rule.then_some(()).ok_or(error);

        ensure(
            (1..=ISSUER_LIMIT).contains(&self.issuer.trim().chars().count()),
            InvalidFixedIncome::Issuer,
        )?;
        ensure(
            !self.rate.is_zero() && trades::fits(self.rate, RATE_LIMIT, 4),
            InvalidFixedIncome::Rate,
        )?;
        ensure(self.matures_on > applied_on, InvalidFixedIncome::Maturity)?;
        ensure(self.liquidity_days.is_none_or(|days| days >= 0), InvalidFixedIncome::Liquidity)
    }
    /// such as `CDB C6 Bank 104% CDI`
    fn name(&self, product: Product) -> String {
        let issuer = self.issuer.trim();
        let rate = self.rate.normalize().to_string().replace('.', ",");
        let yields = match self.yields {
            Yield::CdiPercent => format!("{rate}% CDI"),
            Yield::CdiPlus => format!("CDI + {rate}%"),
            Yield::IpcaPlus => format!("IPCA + {rate}%"),
            Yield::Fixed => format!("{rate}%"),
        };

        format!("{product} {issuer} {yields}")
    }
}
