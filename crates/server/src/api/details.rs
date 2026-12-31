use super::{
    Api, Result,
    assets::Product,
    corporate_events::{self, Applied},
    fixed_income,
    history::{self, AssetDay},
    income::{self, Income},
    trades::{self, Listed},
};
use crate::history::today;
use axum::{Json, extract::Path};
use carcara_core::{
    accrual::{self, Indices, Terms, Yield},
    position::{Change, Event, Position},
    tax::Application,
};
use chrono::{Months, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::PgConnection;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, VecDeque},
};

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
    /// only of fixed income still held, if there is a way to tell
    redemption: Option<Redemption>,
}

/// restated, like what a unit paid, as if every later split and bonus had already happened
#[derive(Serialize)]
pub struct Close {
    on: NaiveDate,
    price: f64,
    /// what one real put in it on the first day became, with what it paid put back in
    pub growth: f64,
    /// and what it became at the CDI
    pub cdi: f64,
}

/// how an asset did over some time, held then or not
#[derive(Default)]
pub struct Lately {
    pub closes: Vec<Close>,
    /// before taxes
    pub paid_per_unit: f64,
}

#[derive(Serialize, sqlx::FromRow)]
struct Term {
    matures_on: NaiveDate,
    /// unknown when it only pays at maturity, and for the tesouro direto
    liquidity_days: Option<i32>,
}

/// what would be left after taxes if everything was redeemed today
#[derive(Serialize)]
struct Redemption {
    value: Decimal,
    taxes: Decimal,
    exempt: bool,
}

/// from when a unit was worth `ratio` of what it had been
struct Split {
    ex_date: NaiveDate,
    ratio: f64,
}

pub async fn show(api: Api, Path(asset_id): Path<i64>) -> Result<Json<Details>> {
    let mut connection = api.db.acquire().await?;
    let mut events = trades::events(&mut connection, api.user_id, Some(asset_id)).await?;
    let today = today();
    let since = today - Months::new(12);

    let Lately { closes, paid_per_unit } = lately(&mut connection, &[asset_id], since, today)
        .await?
        .remove(&asset_id)
        .unwrap_or_default();

    let term = sqlx::query_as(
        "select matures_on, liquidity_days::int4 from fixed_income where asset_id = any($1)
        union all
        select matures_on, null from treasury_title where asset_id = any($1)",
    )
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_optional(&mut *connection)
    .await?;

    let redemption = match events.get_mut(&asset_id) {
        Some(events) => Redemption::load(&mut connection, asset_id, events).await?,
        None => None,
    };

    Ok(Json(Details {
        trades: trades::listed(&mut connection, api.user_id, Some(asset_id)).await?,
        income: income::received(&mut connection, api.user_id, &events).await?,
        history: history::of_asset(&mut connection, api.user_id, asset_id).await?,
        events: corporate_events::applied(&mut connection, api.user_id, &events).await?,
        paid_per_unit,
        closes,
        term,
        redemption,
    }))
}

pub async fn lately(
    connection: &mut PgConnection,
    asset_ids: &[i64],
    since: NaiveDate,
    today: NaiveDate,
) -> sqlx::Result<BTreeMap<i64, Lately>> {
    let rows: Vec<(i64, NaiveDate, f64)> = sqlx::query_as(
        "select asset_id, ex_date, denominator::float8 / numerator
        from corporate_event
        where asset_id = any($1) and ex_date > $2",
    )
    .bind(asset_ids)
    .bind(since)
    .fetch_all(&mut *connection)
    .await?;
    let mut splits: BTreeMap<i64, Vec<Split>> = BTreeMap::new();
    for (asset_id, ex_date, ratio) in rows {
        splits.entry(asset_id).or_default().push(Split { ex_date, ratio });
    }

    let closes: Vec<(i64, NaiveDate, f64)> = sqlx::query_as(
        "select asset_id, quoted_on, close::float8
        from quote
        where asset_id = any($1) and quoted_on >= $2
        order by quoted_on",
    )
    .bind(asset_ids)
    .bind(since)
    .fetch_all(&mut *connection)
    .await?;

    let paid: Vec<(i64, NaiveDate, f64)> = sqlx::query_as(
        "select asset_id, record_date, per_unit::float8
        from payout
        where asset_id = any($1) and record_date > $2 and record_date <= $3
            and kind in ('dividend', 'jcp', 'fii_income', 'interest')",
    )
    .bind(asset_ids)
    .bind(since)
    .bind(today)
    .fetch_all(&mut *connection)
    .await?;

    let given: Vec<(i64, NaiveDate, f64)> = sqlx::query_as(
        "select asset_id, ex_date - 1, worth::float8 from allotment
        where asset_id = any($1) and kind = 'shares' and ex_date > $2
        union all
        select asset_id, record_date, per_unit::float8 from payout
        where asset_id = any($1) and kind in ('capital_return', 'installment') and record_date > $2",
    )
    .bind(asset_ids)
    .bind(since)
    .fetch_all(&mut *connection)
    .await?;

    let indices = Indices {
        cdi: fixed_income::points(connection, "cdi", since).await?,
        ipca: Vec::new(),
    };
    let restated = |amounts: Vec<(i64, NaiveDate, f64)>| {
        let mut by_asset: BTreeMap<i64, Vec<(NaiveDate, f64)>> = BTreeMap::new();
        for (asset_id, on, amount) in amounts {
            let splits = splits.get(&asset_id).map(Vec::as_slice).unwrap_or_default();
            by_asset.entry(asset_id).or_default().push((on, restate(splits, on, amount)));
        }
        by_asset
    };
    let (mut closes, mut paid, mut given) = (restated(closes), restated(paid), restated(given));

    Ok(asset_ids
        .iter()
        .map(|id| {
            let closes = closes.remove(id).unwrap_or_default();
            let mut left = paid.remove(id).unwrap_or_default();
            let paid_per_unit = left.iter().map(|(_, paid)| paid).sum();
            left.append(&mut given.remove(id).unwrap_or_default());
            (*id, Lately { closes: grown(&closes, &left, &indices), paid_per_unit })
        })
        .collect())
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

impl Redemption {
    async fn load(
        connection: &mut PgConnection,
        asset_id: i64,
        events: &mut [Event],
    ) -> sqlx::Result<Option<Self>> {
        let product: Option<Product> =
            sqlx::query_scalar("select product from fixed_income where asset_id = $1")
                .bind(asset_id)
                .fetch_optional(&mut *connection)
                .await?;
        let applications = match product {
            Some(_) => registered(connection, asset_id, events).await?,
            None => treasury(connection, asset_id, events).await?,
        };
        let Some(applications) = applications.filter(|applications| !applications.is_empty())
        else {
            return Ok(None);
        };

        let exempt = match product {
            Some(Product::Lci | Product::Lca | Product::Cri | Product::Cra) => true,
            Some(Product::Cdb) | None => false,
            // the ones for infrastructure are exempt, which was not asked when registering them
            Some(Product::Debenture) => return Ok(None),
        };
        let today = today();
        let taxes = match exempt {
            true => Decimal::ZERO,
            false => applications.iter().map(|application| application.taxes(today)).sum(),
        };
        let gross: Decimal = applications.iter().map(|application| application.value).sum();

        Ok(Some(Self {
            value: (gross - taxes).round_dp(2),
            taxes: taxes.round_dp(2),
            exempt,
        }))
    }
}

/// `None` without the indices to tell what it is worth
async fn registered(
    connection: &mut PgConnection,
    asset_id: i64,
    events: &mut [Event],
) -> sqlx::Result<Option<Vec<Application>>> {
    let lots = accrual::lots(events);
    let terms = fixed_income::terms(connection, &[asset_id]).await?;
    let Some((oldest, terms)) = lots.front().zip(terms.get(&asset_id)) else {
        return Ok(None);
    };
    let indices = fixed_income::indices(connection, oldest.applied_on).await?;

    Ok(lots
        .into_iter()
        .map(|lot| {
            let value = terms.value(&VecDeque::from([lot]), &indices)?;
            Some(Application { on: lot.applied_on, cost: lot.principal, value })
        })
        .collect())
}

/// `None` without a price, or once it paid back a part, whose cost is not known by application
async fn treasury(
    connection: &mut PgConnection,
    asset_id: i64,
    events: &[Event],
) -> sqlx::Result<Option<Vec<Application>>> {
    let close: Option<Decimal> = sqlx::query_scalar(
        "select close from quote
        join treasury_title using (asset_id)
        where asset_id = $1
        order by quoted_on desc
        limit 1",
    )
    .bind(asset_id)
    .fetch_optional(connection)
    .await?;
    let whole = !events.iter().any(|event| matches!(event.change, Change::Installment { .. }));
    let Some(close) = close.filter(|_| whole) else {
        return Ok(None);
    };

    // sales take the oldest units first, so what is held came from the newest purchases
    let position = Position::from_events(events.to_vec()).unwrap_or_default();
    let mut left = position.quantity();
    let mut bought: Vec<_> = events
        .iter()
        .filter_map(|event| match event.change {
            Change::Buy { quantity, price, fees } => Some((event.on, quantity, price, fees)),
            _ => None,
        })
        .collect();
    bought.sort_by_key(|(on, ..)| Reverse(*on));

    Ok(Some(
        bought
            .into_iter()
            .map_while(|(on, quantity, price, fees)| {
                let kept = quantity.min(left);
                left -= kept;
                let cost = kept * price + fees * kept / quantity;
                (!kept.is_zero()).then_some(Application { on, cost, value: kept * close })
            })
            .collect(),
    ))
}

fn restate(splits: &[Split], on: NaiveDate, amount: f64) -> f64 {
    let later = splits.iter().filter(|split| split.ex_date > on);
    amount * later.map(|split| split.ratio).product::<f64>()
}
