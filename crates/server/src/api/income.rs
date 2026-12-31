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
use std::{cmp::Reverse, collections::BTreeMap};

/// what one payout, or one payment for lent shares, meant for the user
#[derive(Serialize)]
pub struct Income {
    asset: Asset,
    kind: Kind,
    /// lent shares have none, nor an amount per unit
    record_date: Option<NaiveDate>,
    pay_date: Option<NaiveDate>,
    /// already paid, even if no source tells the day
    settled: bool,
    per_unit: Option<Decimal>,
    quantity: Option<Decimal>,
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

#[derive(sqlx::FromRow)]
struct Lent {
    #[sqlx(flatten)]
    asset: Asset,
    paid_on: NaiveDate,
    gross: Decimal,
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
    Lending,
}

/// the tax on more than 50 thousand reais of dividends a month from one company is left out
/// what JCP pays since Lei Complementar 224/2025, going by the day of payment
const JCP_TAX: Decimal = Decimal::from_parts(175, 0, 0, false, 3);
const JCP_TAX_UNTIL_2025: Decimal = Decimal::from_parts(15, 0, 0, false, 2);

pub async fn list(api: Api) -> Result<Json<Vec<Income>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;

    Ok(Json(received(&mut connection, api.user_id, &events).await?))
}

/// of the assets in `events`, latest payment first, with those still without a day on top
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
        where asset.id = any($1)
        order by pay_date desc nulls first, record_date desc, ticker, kind, per_unit",
    )
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_all(&mut *connection)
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
            Kind::Lending => unreachable!("no asset pays it to everyone"),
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

    let lent: Vec<Lent> = sqlx::query_as(
        "select asset.id, ticker, name, class::text, product, paid_on, trim_scale(gross) as gross
        from income
        join asset on asset.id = income.asset_id
        left join fixed_income on fixed_income.asset_id = asset.id
        where income.user_id = $1 and kind = 'lending' and asset.id = any($2)
        order by income.id",
    )
    .bind(user_id)
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;
    // until the purchases are registered there is nothing for it to be a return of
    let lent = lent
        .into_iter()
        .filter(|lent| events[&lent.asset.id].iter().any(|event| event.on <= lent.paid_on));
    income.extend(lent.map(Income::from));
    income.sort_by_key(|income| Reverse(income.pay_date.unwrap_or(NaiveDate::MAX)));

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
    /// the first day whose price no longer has it, or on which it was paid if it never had
    pub fn counts_from(&self) -> NaiveDate {
        self.record_date
            .map(|date| date.succ_opt().expect("a day after"))
            .or(self.pay_date)
            .expect("what has no record date was paid")
    }

    pub const fn asset_id(&self) -> i64 {
        self.asset.id
    }

    /// or the record date, when all that is known is that it was paid
    pub const fn paid_on(&self) -> Option<NaiveDate> {
        if self.settled {
            self.record_date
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
            record_date: Some(record_date),
            pay_date,
            settled,
            per_unit: Some(per_unit),
            quantity: Some(tidy(quantity)),
            gross: tidy(gross),
            tax: tidy(tax),
        }
    }
}

impl From<Lent> for Income {
    fn from(Lent { asset, paid_on, gross }: Lent) -> Self {
        Self {
            asset,
            kind: Kind::Lending,
            record_date: None,
            pay_date: Some(paid_on),
            settled: false,
            per_unit: None,
            quantity: None,
            gross,
            // taxed as fixed income, by a contract that lasts days or a few weeks
            tax: (gross * treasury::income_tax(0)).normalize(),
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
