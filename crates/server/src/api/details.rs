use super::{
    Api, Result,
    corporate_events::{self, Applied},
    fixed_income,
    history::{self, AssetDay},
    income::{self, Income},
    trades::{self, Listed},
};
use crate::history::today;
use axum::{Json, extract::Path};
use carcara_core::accrual::{Indices, Terms, Yield};
use chrono::{Months, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;

/// everything about one asset the user has traded, empty for any other
#[derive(Serialize)]
pub struct Details {
    trades: Vec<Listed>,
    events: Vec<Applied>,
    income: Vec<Income>,
    history: Vec<AssetDay>,
    /// of the last 12 months
    closes: Vec<Close>,
    /// what a unit paid in the last 12 months, held then or not, before taxes
    paid_per_unit: f64,
    /// only of fixed income
    term: Option<Term>,
}

/// restated, like what a unit paid, as if every later split and bonus had already happened
#[derive(Serialize)]
struct Close {
    on: NaiveDate,
    price: f64,
    /// what one real put in it on the first day became, with what it paid put back in
    growth: f64,
    /// and what it became at the CDI
    cdi: f64,
}

#[derive(Serialize, sqlx::FromRow)]
struct Term {
    matures_on: NaiveDate,
    /// unknown when it only pays at maturity, and for the tesouro direto
    liquidity_days: Option<i32>,
}

/// from when a unit was worth `ratio` of what it had been
struct Split {
    ex_date: NaiveDate,
    ratio: f64,
}

pub async fn show(api: Api, Path(asset_id): Path<i64>) -> Result<Json<Details>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, Some(asset_id)).await?;
    let today = today();
    let since = today - Months::new(12);

    let splits: Vec<(NaiveDate, f64)> = sqlx::query_as(
        "select ex_date, denominator::float8 / numerator
        from corporate_event
        where asset_id = $1 and ex_date > $2",
    )
    .bind(asset_id)
    .bind(since)
    .fetch_all(&mut *connection)
    .await?;
    let splits: Vec<_> =
        splits.into_iter().map(|(ex_date, ratio)| Split { ex_date, ratio }).collect();

    let closes: Vec<(NaiveDate, f64)> = sqlx::query_as(
        "select quoted_on, close::float8
        from quote
        where asset_id = $1 and quoted_on >= $2
        order by quoted_on",
    )
    .bind(asset_id)
    .bind(since)
    .fetch_all(&mut *connection)
    .await?;

    let paid: Vec<(NaiveDate, f64)> = sqlx::query_as(
        "select record_date, per_unit::float8
        from payout
        where asset_id = $1 and record_date > $2 and record_date <= $3
            and kind in ('dividend', 'jcp', 'fii_income', 'interest')",
    )
    .bind(asset_id)
    .bind(since)
    .bind(today)
    .fetch_all(&mut *connection)
    .await?;

    let indices = Indices {
        cdi: fixed_income::points(&mut connection, "cdi", since).await?,
        ipca: Vec::new(),
    };
    let restated = |amounts: Vec<(NaiveDate, f64)>| -> Vec<_> {
        amounts
            .into_iter()
            .map(|(on, amount)| (on, restate(&splits, on, amount)))
            .collect()
    };
    let (closes, paid) = (restated(closes), restated(paid));

    let term = sqlx::query_as(
        "select matures_on, liquidity_days::int4 from fixed_income where asset_id = any($1)
        union all
        select matures_on, null from treasury_title where asset_id = any($1)",
    )
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_optional(&mut *connection)
    .await?;

    Ok(Json(Details {
        trades: trades::listed(&mut connection, api.user_id, Some(asset_id)).await?,
        income: income::received(&mut connection, &events).await?,
        history: history::of_asset(&mut connection, api.user_id, asset_id).await?,
        events: corporate_events::applied(&mut connection, api.user_id, &events).await?,
        paid_per_unit: paid.iter().map(|(_, paid)| paid).sum(),
        closes: grown(&closes, &paid, &indices),
        term,
    }))
}

/// a payout leaves the price on the first close after its record date
fn grown(closes: &[(NaiveDate, f64)], paid: &[(NaiveDate, f64)], indices: &Indices) -> Vec<Close> {
    let dates: Vec<_> = closes.iter().map(|(on, _)| *on).collect();
    let cdi = Terms {
        yields: Yield::Cdi { percent: Decimal::ONE_HUNDRED, spread: Decimal::ZERO },
        matures_on: NaiveDate::MAX,
    }
    .growth(&dates, indices);

    let mut growth = 1.0;
    let mut last = None;
    closes
        .iter()
        .zip(cdi)
        .map(|(&(on, price), cdi)| {
            if let Some((before, last)) = last.replace((on, price)) {
                let left = paid.iter().filter(|(record, _)| (before..on).contains(record));
                growth *= (price + left.map(|(_, paid)| paid).sum::<f64>()) / last;
            }
            Close { on, price, growth, cdi }
        })
        .collect()
}

fn restate(splits: &[Split], on: NaiveDate, amount: f64) -> f64 {
    let later = splits.iter().filter(|split| split.ex_date > on);
    amount * later.map(|split| split.ratio).product::<f64>()
}
