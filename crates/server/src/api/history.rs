use super::{
    Api, Error, Result, assets::Asset, corporate_events, fixed_income, income, maturities, trades,
};
use axum::Json;
use carcara_core::{
    accrual::{Indices, Point, Terms, Yield},
    history::{self, Day, Pricing},
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use serde::Serialize;
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// the portfolio at the end of a day
#[derive(Serialize)]
pub struct Snapshot {
    on: NaiveDate,
    value: f64,
    cost: f64,
    /// money put in during the day, minus what was sold or paid out by the assets
    flow: f64,
    /// what one real became since the first trade, whatever was put in or taken out
    growth: f64,
    /// what the same real would be at the CDI
    cdi: f64,
    /// if the CDI of the day is not out yet, `cdi` is still the one of the last day it was
    cdi_published: bool,
    /// and in each index of B3, unless it started later
    ibovespa: Option<f64>,
    idiv: Option<f64>,
    ifix: Option<f64>,
}

/// one asset at the end of a day, told like the portfolio
#[derive(Serialize)]
pub struct AssetDay {
    on: NaiveDate,
    value: f64,
    flow: f64,
    growth: f64,
}

/// how much of what the portfolio returned came from an asset, where 0.05 is 5 points
#[derive(Serialize)]
pub struct Contribution {
    asset: Asset,
    points: f64,
}

/// what was held of each class on each business day since the first trade, with what was sold since
#[derive(Serialize, Default)]
pub struct Past {
    dates: Vec<NaiveDate>,
    /// what one real put in on the first day would be at the CDI
    cdi: Vec<f64>,
    classes: BTreeMap<String, Vec<ClassDay>>,
}

#[derive(Serialize, Clone, Copy, Default)]
struct ClassDay {
    value: f64,
    bought: f64,
    received: f64,
}

/// what an asset returned since its first trade
#[derive(Clone, Copy, Default)]
pub struct Returned {
    pub by_time: f64,
    /// `None` when no rate explains what the money became
    pub by_money: Option<f64>,
}

/// what the user moved in a day by trading an asset
#[derive(sqlx::FromRow)]
struct Moved {
    asset_id: i64,
    traded_on: NaiveDate,
    bought: f64,
    sold: f64,
}

/// each asset ever held, on each business day since the first trade
/// payouts count from the first price after the record date, which is lower by as much
struct Ledger {
    dates: Vec<NaiveDate>,
    assets: BTreeMap<i64, Vec<Day>>,
    costs: Vec<f64>,
    indices: Indices,
}

const CDI: Terms = Terms {
    yields: Yield::Cdi { percent: Decimal::ONE_HUNDRED, spread: Decimal::ZERO },
    matures_on: NaiveDate::MAX,
};

/// a snapshot for each business day since the first trade
pub async fn list(api: Api) -> Result<Json<Vec<Snapshot>>> {
    let mut connection = api.db.acquire().await?;
    let Some(ledger) = Ledger::load(&mut connection, api.user_id, None).await? else {
        return Ok(Json(Vec::new()));
    };
    let days = ledger.whole();
    let Ledger { dates, costs, indices, .. } = ledger;

    let growth = history::time_weighted(&days);
    let published = indices.cdi.last().map(|point| point.on);
    let cdi = CDI.growth(&dates, &indices);
    let ibovespa = benchmark(&mut connection, "ibovespa", &dates).await?;
    let idiv = benchmark(&mut connection, "idiv", &dates).await?;
    let ifix = benchmark(&mut connection, "ifix", &dates).await?;

    let snapshots = days.into_iter().enumerate().map(|(index, day)| Snapshot {
        on: dates[index],
        value: day.value,
        cost: costs[index],
        flow: day.bought - day.received,
        growth: growth[index],
        cdi: cdi[index],
        cdi_published: published.is_some_and(|last| dates[index] <= last),
        ibovespa: ibovespa[index],
        idiv: idiv[index],
        ifix: ifix[index],
    });

    Ok(Json(snapshots.collect()))
}

/// largest first
pub async fn contributions(api: Api) -> Result<Json<Vec<Contribution>>> {
    let mut connection = api.db.acquire().await?;
    let Some(ledger) = Ledger::load(&mut connection, api.user_id, None).await? else {
        return Ok(Json(Vec::new()));
    };
    let days = ledger.whole();
    let growth = history::time_weighted(&days);

    let assets: Vec<Asset> = sqlx::query_as(
        "select id, ticker, name, class::text, product
        from asset
        left join fixed_income on fixed_income.asset_id = id
        where id = any($1)",
    )
    .bind(ledger.assets.keys().copied().collect::<Vec<_>>())
    .fetch_all(&mut *connection)
    .await?;
    let mut contributions: Vec<_> = assets
        .into_iter()
        .map(|asset| Contribution {
            points: history::contributed(&ledger.assets[&asset.id], &days, &growth),
            asset,
        })
        .collect();
    contributions.sort_by(|a, b| b.points.total_cmp(&a.points));

    Ok(Json(contributions))
}

/// one asset on each business day since its first trade, empty if there was none
pub async fn of_asset(
    connection: &mut PgConnection,
    user_id: i64,
    asset_id: i64,
) -> Result<Vec<AssetDay>> {
    let Some(ledger) = Ledger::load(connection, user_id, Some(asset_id)).await? else {
        return Ok(Vec::new());
    };
    let days = ledger.whole();
    let growth = history::time_weighted(&days);

    Ok(ledger
        .dates
        .into_iter()
        .zip(days)
        .zip(growth)
        .map(|((on, day), growth)| AssetDay {
            on,
            value: day.value,
            flow: day.bought - day.received,
            growth,
        })
        .collect())
}

/// of each asset ever held, along with the days of their classes
pub async fn returns(
    connection: &mut PgConnection,
    user_id: i64,
) -> Result<(BTreeMap<i64, Returned>, Past)> {
    let Some(ledger) = Ledger::load(connection, user_id, None).await? else {
        return Ok(Default::default());
    };

    let classes: Vec<(i64, String)> =
        sqlx::query_as("select id, class::text from asset where id = any($1)")
            .bind(ledger.assets.keys().copied().collect::<Vec<_>>())
            .fetch_all(connection)
            .await?;
    let mut past = Past {
        cdi: CDI.growth(&ledger.dates, &ledger.indices),
        ..Past::default()
    };
    for (asset_id, class) in classes {
        let days = past
            .classes
            .entry(class)
            .or_insert_with(|| vec![ClassDay::default(); ledger.dates.len()]);
        for (sum, day) in days.iter_mut().zip(&ledger.assets[&asset_id]) {
            sum.value += day.value;
            sum.bought += day.bought;
            sum.received += day.received;
        }
    }

    let returns = ledger
        .assets
        .iter()
        .map(|(asset_id, days)| {
            let first = days.iter().position(|day| day.bought > 0.0).unwrap_or(0);
            let (dates, days) = (&ledger.dates[first..], &days[first..]);
            let by_time = history::time_weighted(days).last().map_or(0.0, |growth| growth - 1.0);
            (*asset_id, Returned { by_time, by_money: history::money_weighted(dates, days) })
        })
        .collect();
    past.dates = ledger.dates;

    Ok((returns, past))
}

/// what one real put in an index on the first day became by each of them
async fn benchmark(
    connection: &mut PgConnection,
    code: &str,
    dates: &[NaiveDate],
) -> sqlx::Result<Vec<Option<f64>>> {
    let closes: Vec<(NaiveDate, f64)> = sqlx::query_as(
        "select point_on, value::float8
        from index_point
        where code = $1
            and point_on >= coalesce(
                (select max(point_on) from index_point where code = $1 and point_on <= $2),
                $2
            )
        order by point_on",
    )
    .bind(code)
    .bind(dates[0])
    .fetch_all(connection)
    .await?;
    let first = closes.first().filter(|(on, _)| *on <= dates[0]).map(|(_, close)| *close);

    Ok(dates
        .iter()
        .map(|&date| {
            let (_, close) = closes[..closes.partition_point(|(on, _)| *on <= date)].last()?;
            Some(close / first?)
        })
        .collect())
}

impl Ledger {
    /// of everything or of a single asset, `None` before the first trade
    async fn load(
        connection: &mut PgConnection,
        user_id: i64,
        asset_id: Option<i64>,
    ) -> Result<Option<Self>> {
        let moved: Vec<Moved> = sqlx::query_as(
            "select asset_id, traded_on,
                coalesce(sum(quantity * price + fees) filter (where side = 'buy'), 0)::float8 as bought,
                coalesce(sum(quantity * price - fees) filter (where side = 'sell'), 0)::float8 as sold
            from trade
            where user_id = $1 and ($2::bigint is null or asset_id = $2)
            group by asset_id, traded_on
            order by traded_on",
        )
        .bind(user_id)
        .bind(asset_id)
        .fetch_all(&mut *connection)
        .await?;
        let Some(since) = moved.first().map(|moved| moved.traded_on) else {
            return Ok(None);
        };

        let events = trades::events(connection, user_id, asset_id).await?;
        let received = income::received(connection, user_id, &events).await?;
        let applied = corporate_events::applied(connection, user_id, &events).await?;
        let matured = maturities::received(connection, &events).await?;
        let asset_ids: Vec<_> = events.keys().copied().collect();
        let terms = fixed_income::terms(connection, &asset_ids).await?;
        let mut closes = closes(connection, &asset_ids, since).await?;
        let indices = fixed_income::indices(connection, since).await?;

        let paid: Vec<_> = received
            .iter()
            .map(|income| {
                let asset_id = income.asset_id();
                let next = income.counts_from();
                let closes = closes.get(&asset_id).map(Vec::as_slice).unwrap_or_default();
                let close = closes.get(closes.partition_point(|close| close.on < next));
                let trade = moved
                    .iter()
                    .find(|moved| moved.asset_id == asset_id && moved.traded_on >= next);
                let priced_on = close
                    .map(|close| close.on)
                    .into_iter()
                    .chain(trade.map(|trade| trade.traded_on))
                    .min();
                (asset_id, priced_on.unwrap_or(next), reais(income.net()))
            })
            .collect();

        // coins trade every day, but the portfolio is told by business days, which are the ones
        // with a cdi point: until it is out, any weekday with a close may be one
        let published = indices.cdi.last().map(|point| point.on);
        let mut dates: Vec<_> = closes
            .values()
            .flatten()
            .map(|close| close.on)
            .filter(|&day| published.is_none_or(|last| day > last))
            .filter(|day| day.weekday().number_from_monday() <= 5)
            .chain(indices.cdi.iter().map(|point| point.on))
            .chain(events.values().flatten().map(|event| event.on))
            .filter(|&date| date >= since)
            .collect();
        dates.sort_unstable();
        dates.dedup();

        let mut assets = BTreeMap::new();
        let mut costs = vec![0.0; dates.len()];
        for (asset_id, events) in events {
            let pricing = terms.get(&asset_id).map_or_else(
                || Pricing::Quoted(closes.remove(&asset_id).unwrap_or_default()),
                |&terms| Pricing::Accrued(terms),
            );
            let worth = history::worth(events, &pricing, &dates, &indices)
                .map_err(|source| Error::Inconsistent { asset_id, source })?;
            for (cost, worth) in costs.iter_mut().zip(&worth) {
                *cost += worth.cost;
            }
            let days = worth.into_iter().map(|worth| Day { value: worth.value, ..Day::default() });
            assets.insert(asset_id, days.collect());
        }

        let mut ledger = Self { dates, assets, costs, indices };
        for Moved { asset_id, traded_on, bought, sold } in moved {
            if let Some(day) = ledger.day(asset_id, traded_on) {
                day.bought += bought;
                day.received += sold;
            }
        }
        for event in applied {
            // counted when the fraction leaves, though the money takes some weeks to come
            if let Some(day) = ledger.day(event.asset_id(), event.ex_date()) {
                day.received += reais(event.auctioned());
            }
        }
        for matured in matured {
            if let Some(day) = ledger.day(matured.asset_id(), matured.on()) {
                day.received += reais(matured.amount());
            }
        }
        for (asset_id, on, net) in paid {
            // the ones whose price has not dropped yet are left out
            if let Some(day) = ledger.day(asset_id, on) {
                day.received += net;
            }
        }

        Ok(Some(ledger))
    }

    /// the asset on a date or on the first business day after it, if there was one yet
    fn day(&mut self, asset_id: i64, date: NaiveDate) -> Option<&mut Day> {
        let index = self.dates.partition_point(|&other| other < date);
        self.assets.get_mut(&asset_id)?.get_mut(index)
    }

    fn whole(&self) -> Vec<Day> {
        let mut whole = vec![Day::default(); self.dates.len()];
        for days in self.assets.values() {
            for (sum, day) in whole.iter_mut().zip(days) {
                sum.value += day.value;
                sum.bought += day.bought;
                sum.received += day.received;
            }
        }

        whole
    }
}

fn reais(amount: Decimal) -> f64 {
    f64::try_from(amount).expect("an amount in reais fits a float")
}

/// the closes of each asset from a date on, along with the last one before it
async fn closes(
    connection: &mut PgConnection,
    asset_ids: &[i64],
    since: NaiveDate,
) -> sqlx::Result<BTreeMap<i64, Vec<Point>>> {
    let quotes: Vec<(i64, NaiveDate, Decimal)> = sqlx::query_as(
        "select asset_id, quoted_on, close
        from unnest($1::bigint[]) as traded (id)
        join quote on asset_id = id
            and quoted_on >= coalesce(
                (select max(quoted_on) from quote where asset_id = id and quoted_on <= $2),
                $2
            )
        order by asset_id, quoted_on",
    )
    .bind(asset_ids)
    .bind(since)
    .fetch_all(connection)
    .await?;

    let mut closes: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for (asset_id, on, value) in quotes {
        closes.entry(asset_id).or_default().push(Point { on, value });
    }

    Ok(closes)
}
