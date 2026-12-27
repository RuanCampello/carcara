use super::{Api, Error, Result, assets::Asset, positions::DECIMALS, trades};
use axum::Json;
use carcara_core::{
    accrual,
    position::{Change, Event, Position},
    treasury,
};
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
    CapitalReturn,
    Interest,
    Installment,
}

/// the tax on more than 50 thousand reais of dividends a month from one company is left out
/// what JCP pays since Lei Complementar 224/2025, going by the day of payment
const JCP_TAX: Decimal = Decimal::from_parts(175, 0, 0, false, 3);
const JCP_TAX_UNTIL_2025: Decimal = Decimal::from_parts(15, 0, 0, false, 2);

pub async fn list(api: Api) -> Result<Json<Vec<Income>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;

    Ok(Json(received(&mut connection, &events).await?))
}

/// of the assets in `events`, latest payment first, with those still without a day on top
pub async fn received(
    connection: &mut PgConnection,
    events: &BTreeMap<i64, Vec<Event>>,
) -> Result<Vec<Income>> {
    let payouts: Vec<Payout> = sqlx::query_as(
        "select asset.id, ticker, name, class::text, product, kind, record_date, pay_date,
            settled, trim_scale(per_unit) as per_unit
        from payout
        join asset on asset.id = payout.asset_id
        left join fixed_income on fixed_income.asset_id = asset.id
        where asset.id = any($1)
        order by pay_date desc nulls first, record_date desc, ticker, kind, per_unit",
    )
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;

    let mut income = Vec::new();
    for payout in payouts {
        let asset_id = payout.asset.id;
        let held = events[&asset_id].iter().filter(|event| event.on <= payout.record_date);
        let mut held: Vec<_> = held.copied().collect();
        let position = Position::from_events(held.clone())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if position.quantity().is_zero() {
            continue;
        }
        let tax = match payout.kind {
            Kind::Dividend | Kind::FiiIncome | Kind::CapitalReturn => Decimal::ZERO,
            Kind::Jcp => position.quantity() * payout.per_unit * payout.jcp_tax(),
            Kind::Interest => payout.income_tax(&mut held, Decimal::ZERO),
            Kind::Installment => {
                let left = events[&asset_id].iter().find_map(|event| match event.change {
                    Change::Installment { left }
                        if event.on.pred_opt() == Some(payout.record_date) =>
                    {
                        Some(Decimal::from(left.get()))
                    },
                    _ => None,
                });
                let average = position.cost() / position.quantity();
                let returned = left.map_or(Decimal::ZERO, |left| average / left);
                payout.income_tax(&mut held, returned)
            },
        };
        income.push(Income::new(payout, position.quantity(), tax));
    }

    Ok(income)
}

/// the part of JCP that is kept, by the day of payment
pub fn jcp_tax(paid_on: NaiveDate) -> Decimal {
    match paid_on.year() {
        ..2026 => JCP_TAX_UNTIL_2025,
        _ => JCP_TAX,
    }
}

impl Income {
    pub const fn record_date(&self) -> NaiveDate {
        self.record_date
    }

    pub const fn asset_id(&self) -> i64 {
        self.asset.id
    }

    /// or the record date, when all that is known is that it was paid
    pub const fn paid_on(&self) -> Option<NaiveDate> {
        if self.settled {
            Some(self.record_date)
        } else {
            self.pay_date
        }
    }

    pub fn net(&self) -> Decimal {
        self.gross - self.tax
    }

    fn new(payout: Payout, quantity: Decimal, tax: Decimal) -> Self {
        let tidy = |value: Decimal| value.round_dp(DECIMALS).normalize();
        let Payout { asset, kind, record_date, pay_date, settled, per_unit } = payout;
        let gross = quantity * per_unit;

        Self {
            asset,
            kind,
            record_date,
            pay_date,
            settled,
            per_unit,
            quantity: tidy(quantity),
            gross: tidy(gross),
            tax: tidy(tax),
        }
    }
}

impl Payout {
    fn jcp_tax(&self) -> Decimal {
        jcp_tax(self.pay_date.unwrap_or(self.record_date))
    }

    /// by how long each application stayed, on what a unit pays beyond the money it gives back
    fn income_tax(&self, held: &mut [Event], returned: Decimal) -> Decimal {
        let paid_on = self.pay_date.unwrap_or(self.record_date);
        let gain = (self.per_unit - returned).max(Decimal::ZERO);

        accrual::lots(held)
            .iter()
            .map(|lot| {
                let days = (paid_on - lot.applied_on).num_days();
                lot.principal * gain * treasury::income_tax(days)
            })
            .sum()
    }
}
