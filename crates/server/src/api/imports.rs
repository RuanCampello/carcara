use super::{
    Api, Result,
    trades::{self, Trade},
};
use crate::updates;
use axum::{Json, body::Bytes, extract::Query};
use carcara_core::position::Position;
use carcara_importers::negotiation::{self, Side, Statement};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Options {
    filename: String,
    /// only tells what would happen
    #[serde(default)]
    preview: bool,
}

/// what became of each trade of the file
#[derive(Debug, Default, Serialize)]
pub struct Report {
    added: usize,
    /// already stored, by an earlier import or by hand
    known: usize,
    derivatives: usize,
    /// of what was bought before the file starts, with nothing left to sell
    earlier_sales: usize,
    /// not among the assets with prices, such as subscription rights
    unknown_tickers: BTreeSet<String>,
    /// sold more than was bought, so that something from before the file is missing
    uncovered_tickers: BTreeSet<String>,
}

/// stores the trades of B3's Extrato de Negociação, leaving out every asset that does not add up
/// importing a file again adds nothing
pub async fn create(
    api: Api,
    Query(Options { filename, preview }): Query<Options>,
    file: Bytes,
) -> Result<Json<Report>> {
    let statement = negotiation::statement(&file)?;

    let mut transaction = api.lock().await?;
    let import_id: i64 = sqlx::query_scalar(
        "insert into import (user_id, source, filename) values ($1, 'b3', $2) returning id",
    )
    .bind(api.user_id)
    .bind(filename)
    .fetch_one(&mut *transaction)
    .await?;
    let report = store(&mut transaction, api.user_id, import_id, statement).await?;

    // a preview goes all the way and takes it back, so that it never differs from the import
    if preview || report.added == 0 {
        transaction.rollback().await?;
    } else {
        transaction.commit().await?;
        updates::WAKE.notify_one();
    }

    Ok(Json(report))
}

async fn store(
    connection: &mut PgConnection,
    user_id: i64,
    import_id: i64,
    Statement { mut negotiations, derivatives }: Statement,
) -> Result<Report> {
    let mut report = Report { derivatives, ..Report::default() };
    // oldest first and purchases before sales, so that each sale finds what was held
    negotiations.sort_by_key(|negotiation| (negotiation.on, negotiation.side == Side::Sell));
    let tickers: Vec<_> =
        negotiations.iter().map(|negotiation| negotiation.ticker.as_str()).collect();
    // a ticker may have been of one asset up to some day, and of another since
    let assets: Vec<(String, NaiveDate, i64)> = sqlx::query_as(
        "select ticker, date '9999-12-31' as until, id from asset
        where user_id is null and ticker = any($1)
        union all
        select ticker, until, asset_id from former_ticker where ticker = any($1)
        order by until",
    )
    .bind(tickers)
    .fetch_all(&mut *connection)
    .await?;
    let mut added: BTreeMap<i64, (&str, Vec<i64>)> = BTreeMap::new();
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();

    for negotiation in &negotiations {
        let traded = assets
            .iter()
            .find(|(ticker, until, _)| *ticker == negotiation.ticker && negotiation.on <= *until);
        let Some(&(_, _, asset_id)) = traded else {
            report.unknown_tickers.insert(negotiation.ticker.clone());
            continue;
        };
        let trade = Trade::negotiated(asset_id, negotiation);
        // equal trades of one day are told apart by their order
        let description = trade.describe();
        let times = seen.entry(description.clone()).or_default();
        *times += 1;
        let fingerprint = format!("b3 {description} {times}");

        if is_known(connection, user_id, &trade, &fingerprint).await? {
            report.known += 1;
            continue;
        }
        if negotiation.side == Side::Sell
            && holds_nothing(connection, user_id, asset_id, negotiation.on).await?
        {
            report.earlier_sales += 1;
            continue;
        }
        let id = trade.insert(connection, user_id).await?;
        sqlx::query("update trade set import_id = $1, fingerprint = $2 where id = $3")
            .bind(import_id)
            .bind(&fingerprint)
            .bind(id)
            .execute(&mut *connection)
            .await?;
        added.entry(asset_id).or_insert((&negotiation.ticker, Vec::new())).1.push(id);
    }

    for (asset_id, (ticker, trades)) in added {
        let events = trades::events(connection, user_id, Some(asset_id)).await?;
        if events.into_values().all(|events| Position::from_events(events).is_ok()) {
            report.added += trades.len();
            continue;
        }
        sqlx::query("delete from trade where id = any($1)")
            .bind(trades)
            .execute(&mut *connection)
            .await?;
        report.uncovered_tickers.insert(ticker.to_owned());
    }

    Ok(report)
}

async fn holds_nothing(
    connection: &mut PgConnection,
    user_id: i64,
    asset_id: i64,
    on: NaiveDate,
) -> sqlx::Result<bool> {
    let events = trades::events(connection, user_id, Some(asset_id)).await?;
    let until = events.into_values().flatten().filter(|event| event.on <= on).collect();

    Ok(Position::from_events(until).is_ok_and(|position| position.quantity().is_zero()))
}

/// an equal trade typed by hand is taken to be this one, and marked so that it only counts once
async fn is_known(
    connection: &mut PgConnection,
    user_id: i64,
    trade: &Trade,
    fingerprint: &str,
) -> sqlx::Result<bool> {
    let is_imported: bool = sqlx::query_scalar(
        "select exists (select from trade where user_id = $1 and fingerprint = $2)",
    )
    .bind(user_id)
    .bind(fingerprint)
    .fetch_one(&mut *connection)
    .await?;

    Ok(is_imported || trade.mark_typed(connection, user_id, fingerprint).await?)
}
