use super::{
    Api, Error, Result,
    assets::Product,
    corporate_events::{self, Details},
    scores::Wording,
    targets::{self, Class, Target},
    trades::{self, Side, Trade},
};
use crate::updates;
use axum::{Json, body::Bytes, extract::Query};
use carcara_core::position::Position;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};

/// what `export` gave, in this or in another server
#[derive(Deserialize)]
struct Backup {
    trades: Vec<BackedTrade>,
    /// missing from the older ones
    #[serde(default)]
    lending: Vec<BackedLending>,
    fixed_income: Vec<Registered>,
    corporate_events: Vec<BackedEvent>,
    targets: BTreeMap<Class, Decimal>,
    criteria: Vec<BackedCriterion>,
}

/// how the backup tells which asset something is about
#[derive(Deserialize)]
struct Reference {
    ticker: Option<String>,
    name: String,
    /// the `id` of one of the `fixed_income`
    registered: Option<i64>,
}

#[derive(Deserialize)]
struct BackedTrade {
    #[serde(flatten)]
    asset: Reference,
    side: Side,
    traded_on: NaiveDate,
    quantity: Decimal,
    price: Decimal,
    fees: Decimal,
}

#[derive(Deserialize)]
struct BackedLending {
    #[serde(flatten)]
    asset: Reference,
    paid_on: NaiveDate,
    gross: Decimal,
}

#[derive(Deserialize)]
struct Registered {
    id: i64,
    name: String,
    class: Class,
    product: Product,
    issuer: String,
    indexer: Indexer,
    index_percent: Decimal,
    fixed_rate: Decimal,
    matures_on: NaiveDate,
    liquidity_days: Option<i32>,
}

#[derive(Deserialize)]
struct BackedEvent {
    ticker: String,
    kind: corporate_events::Kind,
    ex_date: NaiveDate,
    #[serde(flatten)]
    details: Details,
}

#[derive(Deserialize)]
struct BackedCriterion {
    class: Class,
    #[serde(flatten)]
    wording: Wording,
    archived: bool,
    answers: Vec<BackedAnswer>,
}

#[derive(Deserialize)]
struct BackedAnswer {
    #[serde(flatten)]
    asset: Reference,
    answered_on: NaiveDate,
    met: bool,
}

#[derive(Deserialize)]
pub struct Options {
    /// only tells what would happen
    #[serde(default)]
    preview: bool,
}

/// what the backup has, nothing of which is stored while an asset is unknown
#[derive(Debug, Default, Serialize)]
pub struct Report {
    trades: usize,
    criteria: usize,
    unknown_assets: BTreeSet<String>,
    /// completed splits and bonuses this server has not heard of yet, which are left out
    unknown_events: BTreeSet<String>,
}

#[derive(Clone, Copy, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "fixed_indexer", rename_all = "snake_case")]
enum Indexer {
    Cdi,
    Selic,
    Ipca,
    None,
}

/// replaces everything the user registered with what is in a backup
pub async fn create(
    api: Api,
    Query(Options { preview }): Query<Options>,
    file: Bytes,
) -> Result<Json<Report>> {
    let backup: Backup = serde_json::from_slice(&file).map_err(Error::UnreadableBackup)?;

    let mut transaction = api.lock().await?;
    clear(&mut transaction, api.user_id).await?;
    let report = store(&mut transaction, api.user_id, backup).await?;
    for (_, events) in trades::events(&mut transaction, api.user_id, None).await? {
        Position::from_events(events)?;
    }

    // a preview goes all the way and takes it back, so that it never differs from the restoration
    if preview || !report.unknown_assets.is_empty() {
        transaction.rollback().await?;
    } else {
        transaction.commit().await?;
        updates::WAKE.notify_one();
    }

    Ok(Json(report))
}

async fn clear(connection: &mut PgConnection, user_id: i64) -> sqlx::Result<()> {
    for statement in [
        "delete from trade where user_id = $1",
        "delete from income where user_id = $1",
        "delete from import where user_id = $1",
        "delete from corporate_event_detail where user_id = $1",
        "delete from criterion where user_id = $1",
        "delete from asset where user_id = $1",
    ] {
        sqlx::query(statement).bind(user_id).execute(&mut *connection).await?;
    }

    Ok(())
}

async fn store(connection: &mut PgConnection, user_id: i64, backup: Backup) -> Result<Report> {
    let Backup {
        trades,
        lending,
        fixed_income,
        corporate_events,
        targets,
        criteria,
    } = backup;
    let mut report = Report {
        trades: trades.len(),
        criteria: criteria.iter().filter(|criterion| !criterion.archived).count(),
        ..Report::default()
    };

    let targets: Vec<_> =
        targets.into_iter().map(|(class, percent)| Target { class, percent }).collect();
    targets::store(connection, user_id, &targets).await?;

    let mut registered = BTreeMap::new();
    for title in fixed_income {
        registered.insert(title.id, title.insert(connection, user_id).await?);
    }

    for trade in trades {
        let BackedTrade { asset, side, traded_on, quantity, price, fees } = trade;
        let Some(asset_id) = asset.find(connection, &registered, traded_on).await? else {
            report.unknown_assets.insert(asset.ticker.unwrap_or(asset.name));
            continue;
        };
        let trade = Trade { asset_id, side, traded_on, quantity, price, fees };
        trade.insert(connection, user_id).await?;
    }

    for BackedLending { asset, paid_on, gross } in lending {
        let Some(asset_id) = asset.find(connection, &registered, paid_on).await? else {
            report.unknown_assets.insert(asset.ticker.unwrap_or(asset.name));
            continue;
        };
        sqlx::query(
            "insert into income (user_id, asset_id, kind, paid_on, gross)
            values ($1, $2, 'lending', $3, $4)",
        )
        .bind(user_id)
        .bind(asset_id)
        .bind(paid_on)
        .bind(gross)
        .execute(&mut *connection)
        .await?;
    }

    for event in corporate_events {
        if !event.insert(connection, user_id).await? {
            report.unknown_events.insert(event.ticker);
        }
    }

    for (position, criterion) in (1..).zip(criteria) {
        let id = criterion.insert(connection, user_id, position).await?;
        for BackedAnswer { asset, answered_on, met } in criterion.answers {
            let Some(asset_id) = asset.find(connection, &registered, answered_on).await? else {
                report.unknown_assets.insert(asset.ticker.unwrap_or(asset.name));
                continue;
            };
            sqlx::query(
                "insert into answer (criterion_id, asset_id, answered_on, met)
                values ($1, $2, $3, $4)
                on conflict do nothing",
            )
            .bind(id)
            .bind(asset_id)
            .bind(answered_on)
            .bind(met)
            .execute(&mut *connection)
            .await?;
        }
    }

    Ok(report)
}

impl Reference {
    /// a ticker counts as what it was on that day, as it may have changed since the backup
    async fn find(
        &self,
        connection: &mut PgConnection,
        registered: &BTreeMap<i64, i64>,
        on: NaiveDate,
    ) -> sqlx::Result<Option<i64>> {
        if let Some(id) = self.registered {
            return Ok(registered.get(&id).copied());
        }

        sqlx::query_scalar(
            "select id from (
                select asset_id as id, until from former_ticker where ticker = $1 and until >= $3
                union all
                select id, 'infinity' from asset
                where user_id is null and (ticker = $1 or ($1 is null and ticker is null and name = $2))
            ) found
            order by until
            limit 1",
        )
        .bind(&self.ticker)
        .bind(&self.name)
        .bind(on)
        .fetch_optional(connection)
        .await
    }
}

impl Registered {
    async fn insert(&self, connection: &mut PgConnection, user_id: i64) -> sqlx::Result<i64> {
        let asset_id = sqlx::query_scalar(
            "insert into asset (user_id, class, name) values ($1, $2, $3) returning id",
        )
        .bind(user_id)
        .bind(self.class)
        .bind(&self.name)
        .fetch_one(&mut *connection)
        .await?;
        sqlx::query(
            "insert into fixed_income
                (asset_id, product, issuer, indexer, index_percent, fixed_rate, matures_on, liquidity_days)
            values ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(asset_id)
        .bind(self.product)
        .bind(&self.issuer)
        .bind(self.indexer)
        .bind(self.index_percent)
        .bind(self.fixed_rate)
        .bind(self.matures_on)
        .bind(self.liquidity_days)
        .execute(connection)
        .await?;

        Ok(asset_id)
    }
}

impl BackedEvent {
    /// `false` when there is no such event
    async fn insert(&self, connection: &mut PgConnection, user_id: i64) -> Result<bool> {
        self.details.validate()?;

        let stored = sqlx::query(
            "insert into corporate_event_detail (user_id, event_id, unit_cost, auctioned)
            select $1, id, $5, $6
            from corporate_event
            where kind = $3 and ex_date = $4 and asset_id in (
                select id from asset where user_id is null and ticker = $2
                union all
                select asset_id from former_ticker where ticker = $2
            )
            on conflict do nothing",
        )
        .bind(user_id)
        .bind(&self.ticker)
        .bind(self.kind)
        .bind(self.ex_date)
        .bind(self.details.unit_cost)
        .bind(self.details.auctioned)
        .execute(connection)
        .await?;

        Ok(stored.rows_affected() > 0)
    }
}

impl BackedCriterion {
    async fn insert(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        position: i32,
    ) -> Result<i64> {
        self.wording.validate()?;

        Ok(sqlx::query_scalar(
            "insert into criterion (user_id, class, label, weight, position, archived)
            values ($1, $2, $3, $4, $5, $6)
            returning id",
        )
        .bind(user_id)
        .bind(self.class)
        .bind(self.wording.label.trim())
        .bind(self.wording.weight)
        .bind(position)
        .bind(self.archived)
        .fetch_one(connection)
        .await?)
    }
}
