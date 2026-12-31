use super::{
    Api, Error, Result,
    movements::{self, Unanswered},
    trades::{self, Trade},
};
use crate::updates;
use axum::{Json, body::Bytes, extract::Query};
use carcara_core::position::Position;
use carcara_importers::{
    movement,
    negotiation::{self, Statement},
    spreadsheet::{self, Side},
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Options {
    filename: String,
    /// only tells what would happen
    #[serde(default)]
    preview: bool,
    /// what the user answered about the titles of the file, as json
    #[serde(default)]
    titles: Option<String>,
}

/// what became of each trade of the file
#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub added: usize,
    /// what was paid for lent shares, of what is new
    pub lending: usize,
    /// already stored, by an earlier import or by hand
    pub known: usize,
    pub derivatives: usize,
    /// of stocks and the like in a file about fixed income, as another one has their trades
    pub listed: usize,
    /// the first day of the file
    pub since: Option<NaiveDate>,
    /// of what was bought before the file starts, with nothing left to sell
    pub earlier_sales: usize,
    /// what those sales were of
    pub earlier: BTreeSet<String>,
    /// not among the assets with prices, such as subscription rights
    pub unknown_tickers: BTreeSet<String>,
    /// sold more than was bought, so that something from before the file is missing
    pub uncovered_tickers: BTreeSet<String>,
    /// with trades typed by hand in the same days that are not in the file
    pub typed: BTreeSet<String>,
    pub unrecognised: BTreeSet<String>,
    pub titles: Vec<Unanswered>,
}

/// a file being stored for a user
pub struct Import<'a> {
    pub connection: &'a mut PgConnection,
    pub user_id: i64,
    id: i64,
    /// the trades added so far of each asset, along with its name
    added: BTreeMap<i64, (String, Vec<i64>)>,
    seen: BTreeMap<String, u32>,
}

/// stores what is new in B3's Extrato de Negociação or, for fixed income, Extrato de Movimentação,
/// leaving out every asset that does not add up
/// importing a file again adds nothing
pub async fn create(
    api: Api,
    Query(Options { filename, preview, titles }): Query<Options>,
    file: Bytes,
) -> Result<Json<Report>> {
    let mut transaction = api.lock().await?;
    let mut import = Import::start(&mut transaction, api.user_id, &filename).await?;
    let mut report = match negotiation::statement(&file) {
        Ok(statement) => store(&mut import, statement).await?,
        Err(spreadsheet::Error::MissingColumn(_)) => {
            let statement = movement::statement(&file)?;
            let answers = titles.map(|titles| serde_json::from_str(&titles)).transpose();
            let answers = answers.map_err(Error::UnreadableAnswers)?.unwrap_or_default();
            movements::store(&mut import, statement, answers).await?
        },
        Err(error) => return Err(error.into()),
    };
    import.finish(&mut report).await?;

    // a preview goes all the way and takes it back, so that it never differs from the import
    if preview || report.added + report.lending == 0 {
        transaction.rollback().await?;
    } else {
        transaction.commit().await?;
        updates::WAKE.notify_one();
    }

    Ok(Json(report))
}

async fn store(
    import: &mut Import<'_>,
    Statement { mut negotiations, derivatives }: Statement,
) -> Result<Report> {
    // oldest first and purchases before sales, so that each sale finds what was held
    negotiations.sort_by_key(|negotiation| (negotiation.on, negotiation.side == Side::Sell));
    let mut report = Report {
        derivatives,
        since: negotiations.first().map(|negotiation| negotiation.on),
        ..Report::default()
    };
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
    .fetch_all(&mut *import.connection)
    .await?;

    for negotiation in &negotiations {
        let traded = assets
            .iter()
            .find(|(ticker, until, _)| *ticker == negotiation.ticker && negotiation.on <= *until);
        let Some(&(_, _, asset_id)) = traded else {
            report.unknown_tickers.insert(negotiation.ticker.clone());
            continue;
        };
        let trade = Trade::negotiated(asset_id, negotiation);
        let fingerprint = import.fingerprint(&trade.describe());

        // an equal trade typed by hand is taken to be this one, and marked so that it counts once
        if import.has(&fingerprint).await?
            || trade.mark_typed(import.connection, import.user_id, &fingerprint).await?
        {
            report.known += 1;
        } else if negotiation.side == Side::Sell
            && import.holds_nothing(asset_id, negotiation.on).await?
        {
            report.leave_out_sale(&negotiation.ticker);
        } else {
            import.add(&trade, &negotiation.ticker, &fingerprint).await?;
        }
    }

    Ok(report)
}

impl Report {
    pub fn leave_out_sale(&mut self, name: &str) {
        self.earlier_sales += 1;
        self.earlier.insert(name.to_owned());
    }
}

impl<'a> Import<'a> {
    async fn start(
        connection: &'a mut PgConnection,
        user_id: i64,
        filename: &str,
    ) -> sqlx::Result<Self> {
        let id = sqlx::query_scalar(
            "insert into import (user_id, source, filename) values ($1, 'b3', $2) returning id",
        )
        .bind(user_id)
        .bind(filename)
        .fetch_one(&mut *connection)
        .await?;

        Ok(Self {
            connection,
            user_id,
            id,
            added: BTreeMap::new(),
            seen: BTreeMap::new(),
        })
    }

    /// equal trades of one day are told apart by their order
    pub fn fingerprint(&mut self, description: &str) -> String {
        let times = self.seen.entry(description.to_owned()).or_default();
        *times += 1;

        format!("b3 {description} {times}")
    }

    pub async fn has(&mut self, fingerprint: &str) -> sqlx::Result<bool> {
        sqlx::query_scalar(
            "select exists (select from trade where user_id = $1 and fingerprint = $2)",
        )
        .bind(self.user_id)
        .bind(fingerprint)
        .fetch_one(&mut *self.connection)
        .await
    }

    pub async fn holds_nothing(&mut self, asset_id: i64, on: NaiveDate) -> sqlx::Result<bool> {
        let events = trades::events(self.connection, self.user_id, Some(asset_id)).await?;
        let until = events.into_values().flatten().filter(|event| event.on <= on).collect();

        Ok(Position::from_events(until).is_ok_and(|position| position.quantity().is_zero()))
    }

    pub(super) async fn add(
        &mut self,
        trade: &Trade,
        name: &str,
        fingerprint: &str,
    ) -> Result<i64> {
        let id = trade.insert(self.connection, self.user_id).await?;
        sqlx::query("update trade set import_id = $1, fingerprint = $2 where id = $3")
            .bind(self.id)
            .bind(fingerprint)
            .bind(id)
            .execute(&mut *self.connection)
            .await?;
        let (_, trades) = self
            .added
            .entry(trade.asset_id)
            .or_insert_with(|| (name.to_owned(), Vec::new()));
        trades.push(id);

        Ok(id)
    }

    /// `false` when there are already as many equal ones on that day
    pub async fn add_lending(
        &mut self,
        asset_id: i64,
        on: NaiveDate,
        gross: Decimal,
        times: i64,
    ) -> sqlx::Result<bool> {
        let added = sqlx::query(
            "insert into income (user_id, asset_id, import_id, kind, paid_on, gross)
            select $1, $2, $3, 'lending', $4, $5
            where (
                select count(*) from income
                where (user_id, asset_id, kind, paid_on, gross) = ($1, $2, 'lending', $4, $5)
            ) < $6",
        )
        .bind(self.user_id)
        .bind(asset_id)
        .bind(self.id)
        .bind(on)
        .bind(gross)
        .bind(times)
        .execute(&mut *self.connection)
        .await?;

        Ok(added.rows_affected() > 0)
    }

    /// takes back what was added to the assets that do not add up
    async fn finish(self, report: &mut Report) -> Result<()> {
        for (asset_id, (name, trades)) in self.added {
            let events = trades::events(self.connection, self.user_id, Some(asset_id)).await?;
            if events.into_values().all(|events| Position::from_events(events).is_ok()) {
                report.added += trades.len();
                let typed: bool = sqlx::query_scalar(
                    "select exists (
                        select from trade
                        where user_id = $1 and asset_id = $2 and fingerprint is null
                            and traded_on >= $3
                    )",
                )
                .bind(self.user_id)
                .bind(asset_id)
                .bind(report.since)
                .fetch_one(&mut *self.connection)
                .await?;
                if typed {
                    report.typed.insert(name);
                }
                continue;
            }
            sqlx::query("delete from trade where id = any($1)")
                .bind(trades)
                .execute(&mut *self.connection)
                .await?;
            sqlx::query(
                "delete from asset
                where id = $1 and user_id = $2
                    and not exists (select from trade where asset_id = $1)",
            )
            .bind(asset_id)
            .bind(self.user_id)
            .execute(&mut *self.connection)
            .await?;
            report.uncovered_tickers.insert(name);
        }

        Ok(())
    }
}
