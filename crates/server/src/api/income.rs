use super::{Api, Error, Result, assets::Asset, positions::DECIMALS, trades};
use axum::Json;
use carcara_core::position::{Event, Position};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// what one payout meant for the user
#[derive(Serialize)]
pub struct Income {
    asset: Asset,
    kind: Kind,
    record_date: NaiveDate,
    pay_date: Option<NaiveDate>,
    /// already paid, even if no source tells the day
    settled: bool,
    per_unit: Decimal,
    quantity: Decimal,
    gross: Decimal,
    /// withheld before the money reaches the user
    tax: Decimal,
}

/// a payout of an asset the user has traded, held then or not
#[derive(sqlx::FromRow)]
struct Payout {
    #[sqlx(flatten)]
    asset: Asset,
    kind: Kind,
    record_date: NaiveDate,
    pay_date: Option<NaiveDate>,
    settled: bool,
    per_unit: Decimal,
}

#[derive(Clone, Copy, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "payout_kind", rename_all = "snake_case")]
enum Kind {
    Dividend,
    Jcp,
    FiiIncome,
}

/// what JCP pays since Lei Complementar 224/2025, going by the day of payment
const JCP_TAX: Decimal = Decimal::from_parts(175, 0, 0, false, 3);
const JCP_TAX_UNTIL_2025: Decimal = Decimal::from_parts(15, 0, 0, false, 2);

pub async fn list(api: Api) -> Result<Json<Vec<Income>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;

    Ok(Json(received(&mut connection, api.user_id, &events).await?))
}

/// latest payment first, with those still without a day on top
pub async fn received(
    connection: &mut PgConnection,
    user_id: i64,
    events: &BTreeMap<i64, Vec<Event>>,
) -> Result<Vec<Income>> {
    let payouts: Vec<Payout> = sqlx::query_as(
        "select asset.id, ticker, name, class::text, product, kind, record_date, pay_date,
            settled, trim_scale(per_unit) as per_unit
        from payout
        join asset on asset.id = payout.asset_id
        left join fixed_income on fixed_income.asset_id = asset.id
        where asset.id in (select asset_id from trade where user_id = $1)
        order by pay_date desc nulls first, record_date desc, ticker, kind, per_unit",
    )
    .bind(user_id)
    .fetch_all(connection)
    .await?;

    let mut income = Vec::new();
    for payout in payouts {
        let asset_id = payout.asset.id;
        let held = events[&asset_id].iter().filter(|event| event.on <= payout.record_date);
        let position = Position::from_events(held.copied().collect())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            income.push(Income::new(payout, position.quantity()));
        }
    }

    Ok(income)
}

impl Income {
    pub const fn record_date(&self) -> NaiveDate {
        self.record_date
    }

    pub const fn asset_id(&self) -> i64 {
        self.asset.id
    }

    pub fn net(&self) -> Decimal {
        self.gross - self.tax
    }

    fn new(payout: Payout, quantity: Decimal) -> Self {
        let tidy = |value: Decimal| value.round_dp(DECIMALS).normalize();
        let Payout { asset, kind, record_date, pay_date, settled, per_unit } = payout;
        let gross = quantity * per_unit;
        let paid_in = pay_date.unwrap_or(record_date).year();

        Self {
            asset,
            kind,
            record_date,
            pay_date,
            settled,
            per_unit,
            quantity: tidy(quantity),
            gross: tidy(gross),
            tax: tidy(gross * kind.tax(paid_in)),
        }
    }
}

impl Kind {
    /// leaves out the tax on more than 50 thousand reais of dividends a month from one company
    const fn tax(self, year: i32) -> Decimal {
        match self {
            Self::Jcp if year < 2026 => JCP_TAX_UNTIL_2025,
            Self::Jcp => JCP_TAX,
            Self::Dividend | Self::FiiIncome => Decimal::ZERO,
        }
    }
}
