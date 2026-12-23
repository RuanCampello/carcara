use super::{
    Api, Result,
    assets::{Asset, Product},
    trades::{self, Created, Trade},
};
use axum::{Json, extract::State, http::StatusCode};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::fmt;

/// a CDB or alike to register along with the first money put into it
#[derive(Deserialize)]
pub struct NewFixedIncome {
    product: Product,
    issuer: String,
    #[serde(rename = "yield")]
    yields: Yield,
    rate: Decimal,
    matures_on: NaiveDate,
    /// days until a redemption is paid, or none when it only pays at maturity
    liquidity_days: Option<i32>,
    applied_on: NaiveDate,
    amount: Decimal,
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

pub async fn list(State(api): State<Api>) -> Result<Json<Vec<FixedIncome>>> {
    let registered = sqlx::query_as(
        "select id, ticker, name, class::text, product, matures_on, invested
        from asset
        join fixed_income on fixed_income.asset_id = id
        join lateral (
            select trim_scale(sum(case side when 'buy' then quantity else -quantity end)) as invested
            from trade
            where trade.asset_id = asset.id
        ) held on invested > 0
        where user_id = $1
        order by matures_on, name",
    )
    .bind(api.user_id)
    .fetch_all(&api.db)
    .await?;

    Ok(Json(registered))
}

pub async fn create(
    State(api): State<Api>,
    Json(new): Json<NewFixedIncome>,
) -> Result<(StatusCode, Json<Created>)> {
    new.validate()?;

    let (class, indexer, index_percent, fixed_rate) = match new.yields {
        Yield::CdiPercent => ("fixed_post", "cdi", new.rate, Decimal::ZERO),
        Yield::CdiPlus => ("fixed_post", "cdi", Decimal::ONE_HUNDRED, new.rate),
        Yield::IpcaPlus => ("fixed_inflation", "ipca", Decimal::ONE_HUNDRED, new.rate),
        Yield::Fixed => ("fixed_pre", "none", Decimal::ZERO, new.rate),
    };

    let mut transaction = api.db.begin().await?;
    let asset_id = sqlx::query_scalar(
        "insert into asset (user_id, class, name)
        values ($1, $2::asset_class, $3)
        returning id",
    )
    .bind(api.user_id)
    .bind(class)
    .bind(new.to_string())
    .fetch_one(&mut *transaction)
    .await?;

    sqlx::query(
        "insert into fixed_income
            (asset_id, product, issuer, indexer, index_percent, fixed_rate, matures_on, liquidity_days)
        values ($1, $2, $3, $4::fixed_indexer, $5, $6, $7, $8)",
    )
    .bind(asset_id)
    .bind(new.product)
    .bind(new.issuer.trim())
    .bind(indexer)
    .bind(index_percent)
    .bind(fixed_rate)
    .bind(new.matures_on)
    .bind(new.liquidity_days)
    .execute(&mut *transaction)
    .await?;

    let application = Trade::application(asset_id, new.applied_on, new.amount);
    let id = application.insert(&mut transaction, api.user_id).await?;
    transaction.commit().await?;

    Ok((StatusCode::CREATED, Json(Created { id })))
}

impl NewFixedIncome {
    fn validate(&self) -> std::result::Result<(), InvalidFixedIncome> {
        let ensure = |rule: bool, error| rule.then_some(()).ok_or(error);

        ensure(
            (1..=ISSUER_LIMIT).contains(&self.issuer.trim().chars().count()),
            InvalidFixedIncome::Issuer,
        )?;
        ensure(
            !self.rate.is_zero() && trades::fits(self.rate, RATE_LIMIT, 4),
            InvalidFixedIncome::Rate,
        )?;
        ensure(self.matures_on > self.applied_on, InvalidFixedIncome::Maturity)?;
        ensure(self.liquidity_days.is_none_or(|days| days >= 0), InvalidFixedIncome::Liquidity)
    }
}

/// the name of the asset, such as `CDB C6 Bank 104% CDI`
impl fmt::Display for NewFixedIncome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let issuer = self.issuer.trim();
        let rate = self.rate.normalize().to_string().replace('.', ",");

        write!(formatter, "{} {issuer} ", self.product)?;
        match self.yields {
            Yield::CdiPercent => write!(formatter, "{rate}% CDI"),
            Yield::CdiPlus => write!(formatter, "CDI + {rate}%"),
            Yield::IpcaPlus => write!(formatter, "IPCA + {rate}%"),
            Yield::Fixed => write!(formatter, "{rate}%"),
        }
    }
}
