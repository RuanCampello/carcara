use super::{Api, Error, Result, corporate_events, fixed_income, income, trades};
use axum::{Json, extract::State};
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
}

/// what the user moved in a day by trading
#[derive(sqlx::FromRow)]
struct Moved {
    traded_on: NaiveDate,
    bought: f64,
    sold: f64,
}

/// a snapshot for each business day since the first trade
/// payouts count from the day after the record date, when the price drops by as much
pub async fn list(State(api): State<Api>) -> Result<Json<Vec<Snapshot>>> {
    let mut connection = api.db.acquire().await?;
    let moved: Vec<Moved> = sqlx::query_as(
        "select traded_on,
            coalesce(sum(quantity * price + fees) filter (where side = 'buy'), 0)::float8 as bought,
            coalesce(sum(quantity * price - fees) filter (where side = 'sell'), 0)::float8 as sold
        from trade
        where user_id = $1
        group by traded_on
        order by traded_on",
    )
    .bind(api.user_id)
    .fetch_all(&mut *connection)
    .await?;
    let Some(since) = moved.first().map(|moved| moved.traded_on) else {
        return Ok(Json(Vec::new()));
    };

    let events = trades::events(&mut connection, api.user_id, None).await?;
    let received = income::received(&mut connection, api.user_id, &events).await?;
    let applied = corporate_events::applied(&mut connection, api.user_id, &events).await?;
    let asset_ids: Vec<_> = events.keys().copied().collect();
    let terms = fixed_income::terms(&mut connection, &asset_ids).await?;
    let mut closes = closes(&mut connection, &asset_ids, since).await?;
    let month = since.with_day(1).expect("every month has a 1st");
    let indices = Indices {
        cdi: fixed_income::points(&mut connection, "cdi", since).await?,
        ipca: fixed_income::points(&mut connection, "ipca", month).await?,
    };

    let mut dates: Vec<_> = closes
        .values()
        .flatten()
        .chain(&indices.cdi)
        .map(|point| point.on)
        .chain(moved.iter().map(|moved| moved.traded_on))
        .filter(|&date| date >= since)
        .collect();
    dates.sort_unstable();
    dates.dedup();

    let mut days = vec![Day::default(); dates.len()];
    let mut costs = vec![0.0; dates.len()];
    for (asset_id, events) in events {
        let pricing = terms.get(&asset_id).map_or_else(
            || Pricing::Quoted(closes.remove(&asset_id).unwrap_or_default()),
            |&terms| Pricing::Accrued(terms),
        );
        let worth = history::worth(events, &pricing, &dates, &indices)
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        for ((day, cost), worth) in days.iter_mut().zip(&mut costs).zip(worth) {
            day.value += worth.value;
            *cost += worth.cost;
        }
    }
    for Moved { traded_on, bought, sold } in moved {
        let day = &mut days[dates.partition_point(|&date| date < traded_on)];
        day.bought += bought;
        day.received += sold;
    }
    for event in applied {
        // counted when the fraction leaves, though the money takes some weeks to come
        if let Some(day) = days.get_mut(dates.partition_point(|&date| date < event.ex_date())) {
            day.received +=
                f64::try_from(event.auctioned()).expect("an amount in reais fits a float");
        }
    }
    for income in received {
        // the ones whose price has not dropped yet are left out
        if let Some(day) = days.get_mut(dates.partition_point(|&date| date <= income.record_date()))
        {
            day.received += f64::try_from(income.net()).expect("an amount in reais fits a float");
        }
    }

    let growth = history::time_weighted(&days);
    let cdi = Terms {
        yields: Yield::Cdi { percent: Decimal::ONE_HUNDRED, spread: Decimal::ZERO },
        matures_on: NaiveDate::MAX,
    }
    .growth(&dates, &indices);

    let snapshots = dates.into_iter().zip(days).zip(costs).zip(growth).zip(cdi).map(
        |((((on, day), cost), growth), cdi)| Snapshot {
            on,
            value: day.value,
            cost,
            flow: day.bought - day.received,
            growth,
            cdi,
        },
    );

    Ok(Json(snapshots.collect()))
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
