use crate::{
    b3, bonuses,
    history::{self, DownloadError},
};
use carcara_importers::{
    payouts::{self, Kind, Payout, Total},
    supplement::{self, Allotment, BDR, Split},
};
use chrono::{Months, NaiveDate};
use futures_util::{StreamExt, stream};
use reqwest::Client;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// a company or a fund that is due to be checked again
#[derive(sqlx::FromRow)]
struct Issuer {
    code: String,
    is_company: bool,
    wants_old_payouts: bool,
}

/// an asset of an issuer, traded or not
struct Issued {
    id: i64,
    number: u8,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Bonuses(#[from] bonuses::Error),
    #[error("could not check {0} issuers")]
    Unchecked(usize),
    #[error("could not check {0} issuers, as b3 is down for maintenance")]
    Maintenance(usize),
}

/// why one issuer was not checked
#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error(transparent)]
    Splits(#[from] supplement::Error),
    #[error(transparent)]
    Payouts(#[from] payouts::Error),
}

const COMPANY: &str = "listedCompaniesProxy/CompanyCall/GetListedSupplementCompany";
const FUND: &str = "fundsProxy/fundsCall/GetListedSupplementFunds";
const OLD_PAYOUTS: &str = "listedCompaniesProxy/CompanyCall/GetListedCashDividends";
const PAGE_SIZE: u32 = 120;
/// after so many failures in a row b3 is taken to be down
const PATIENCE: usize = 3;
/// b3 only tells the last event of each kind, so these are the ones before, each on a day that its
/// prices mark as ex, with the ratio that the company told CVM or that Yahoo has, and before 2007
/// at times only the round one that the prices of the day show
/// each line is the ticker at the time of writing, the kind, the day and the ratio
const MISSED_EVENTS: &str = include_str!("missed_events.csv");
/// for how long old payouts are asked for, as b3 takes from a blink to half a minute with each company
/// the rest waits for the next update
const OLD_PAYOUTS_TIME: Duration = Duration::from_secs(20 * 60);
/// how many issuers b3 is asked about at the same time
const AT_ONCE: usize = 4;
/// what b3 does not tell of the days when holders were given other shares, or the right to buy new ones
/// each line is the ticker at the time of writing, the kind, the ex day and the worth for each unit held
const MISSED_ALLOTMENTS: &str = include_str!("missed_allotments.csv");

/// stores the splits, bonuses and payouts of every issuer of something that has been traded, at most once a day,
/// then those of every other company and fund each week
/// then what the companies declared the bonuses to be worth, keeping CVM's files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let mut due: Vec<Issuer> = sqlx::query_as(
        "select code, is_company, wants_old_payouts
        from (
            select left(ticker, 4) as code, bool_or(class = 'stock') as is_company,
                bool_or(class = 'stock' and not has_payout_history) as wants_old_payouts,
                bool_or(id in (select asset_id from trade)) as is_traded
            from asset
            where user_id is null and ticker is not null and class <> 'crypto'
            group by left(ticker, 4)
        ) issued
        left join issuer using (code)
        where is_traded
            and (wants_old_payouts or coalesce(checked_at < now() - interval '20 hours', true))
        order by code",
    )
    .fetch_all(pool)
    .await?;
    let untraded: Vec<Issuer> = sqlx::query_as(
        "select code, true as is_company, wants_old_payouts
        from (
            select company.code, bool_or(not has_payout_history) as wants_old_payouts,
                bool_or(asset.id in (select asset_id from trade)) as is_traded
            from company
            join asset on left(ticker, 4) = company.code and user_id is null and class = 'stock'
            group by company.code
        ) listed
        left join issuer using (code)
        where not is_traded
            and (wants_old_payouts or coalesce(checked_at < now() - interval '7 days', true))
        union all
        select code, false, false
        from (
            select fund.code, bool_or(asset.id in (select asset_id from trade)) as is_traded
            from fund
            join asset on left(ticker, 4) = fund.code and user_id is null and class = 'fii'
            where exists (
                select from quote where asset_id = asset.id and quoted_on > current_date - 30
            )
            group by fund.code
        ) listed
        left join issuer using (code)
        where not is_traded and coalesce(checked_at < now() - interval '7 days', true)
        order by code",
    )
    .fetch_all(pool)
    .await?;
    due.extend(untraded);

    store_missed_events(pool).await?;
    store_missed_allotments(pool).await?;

    let client = history::client();
    let mut unchecked = due.len();
    let mut in_a_row = 0;
    let mut is_down = false;
    let started = Instant::now();

    let mut checks = stream::iter(due)
        .map(|mut issuer| {
            let client = &client;
            async move {
                issuer.wants_old_payouts &= started.elapsed() < OLD_PAYOUTS_TIME;
                (issuer.check(pool, client).await, issuer.code)
            }
        })
        .buffer_unordered(AT_ONCE);
    while let Some((checked, code)) = checks.next().await {
        match checked {
            Ok((splits, payouts)) => {
                println!("{code}: {splits} splits and {payouts} payouts added");
                in_a_row = 0;
                unchecked -= 1;
            },
            Err(error) => {
                eprintln!("{code}: {error}, skipped");
                in_a_row += 1;
                is_down = matches!(&error, CheckError::Download(source) if source.is_maintenance());
            },
        }
        if is_down || in_a_row == PATIENCE {
            break;
        }
    }
    drop(checks);
    bonuses::update(pool, &client, directory).await?;

    match unchecked {
        0 => Ok(()),
        _ if is_down => Err(Error::Maintenance(unchecked)),
        _ => Err(Error::Unchecked(unchecked)),
    }
}

impl Issuer {
    /// how many splits and payouts were new
    async fn check(&self, pool: &PgPool, client: &Client) -> Result<(u64, u64), CheckError> {
        let today = history::today();
        let assets = self.assets(pool).await?;
        let (method, query) = match self.is_company {
            true => (COMPANY, json!({ "issuingCompany": self.code, "language": "pt-br" })),
            // b3 wants a type of fund, but answers the same for any
            false => (FUND, json!({ "identifierFund": self.code, "typeFund": 7 })),
        };
        let answer = b3::ask(client, method, &query).await?;

        let splits = self.readable(supplement::splits(&answer)?);
        let payouts = self.readable(payouts::payouts(&answer)?);
        let splits = store_splits(pool, &assets, &splits, today).await?;
        let mut added = store_payouts(pool, &assets, &payouts, today).await?;

        store_allotments(pool, &assets, &supplement::allotments(&answer)?).await?;

        if self.wants_old_payouts
            && let Some(name) = supplement::trading_name(&answer)?
        {
            match old_payouts(client, &name).await {
                Ok(old) => {
                    added += store_old_payouts(pool, &assets, &old, today).await?;
                    sqlx::query(
                        "update asset set has_payout_history = true
                        where user_id is null and left(ticker, 4) = $1",
                    )
                    .bind(&self.code)
                    .execute(pool)
                    .await?;
                },
                Err(error) => eprintln!("{}: no old payouts yet: {error}", self.code),
            }
        }

        sqlx::query(
            "insert into issuer (code, checked_at, cvm_code) values ($1, now(), $2)
            on conflict (code) do update set checked_at = excluded.checked_at,
                cvm_code = excluded.cvm_code",
        )
        .bind(&self.code)
        .bind(supplement::cvm_code(&answer)?)
        .execute(pool)
        .await?;

        Ok((splits, added))
    }

    async fn assets(&self, pool: &PgPool) -> sqlx::Result<Vec<Issued>> {
        let assets: Vec<(i64, String, bool)> = sqlx::query_as(
            "select id, substr(ticker, 5), class = 'bdr' from asset
            where user_id is null and left(ticker, 4) = $1",
        )
        .bind(&self.code)
        .fetch_all(pool)
        .await?;

        Ok(assets
            .into_iter()
            .filter_map(|(id, number, is_bdr)| {
                let number = if is_bdr {
                    BDR
                } else {
                    number.parse().ok()?
                };
                Some(Issued { id, number })
            })
            .collect())
    }

    fn readable<T, E: std::fmt::Display>(&self, rows: Vec<Result<T, E>>) -> Vec<T> {
        rows.into_iter()
            .filter_map(|row| {
                row.inspect_err(|error| eprintln!("{}: {error}, skipped", self.code)).ok()
            })
            .collect()
    }
}

async fn old_payouts(client: &Client, trading_name: &str) -> Result<Vec<Total>, CheckError> {
    let mut totals = Vec::new();
    let mut page = 1;
    loop {
        let query: Value = json!({
            "language": "pt-br", "pageNumber": page, "pageSize": PAGE_SIZE, "tradingName": trading_name,
        });
        let (found, pages) = payouts::old_payouts(&b3::ask(client, OLD_PAYOUTS, &query).await?)?;
        totals.extend(found);
        if page >= pages {
            return Ok(payouts::added_up(totals));
        }
        page += 1;
    }
}

/// announced splits wait, as positions apply every stored one
async fn store_splits(
    pool: &PgPool,
    assets: &[Issued],
    splits: &[Split],
    today: NaiveDate,
) -> sqlx::Result<u64> {
    let mut added = 0;
    for split in splits.iter().filter(|split| split.ex_date <= today) {
        for asset in assets.iter().filter(|asset| asset.number == split.ticker_number) {
            added += sqlx::query(
                "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
                values ($1, $2::corporate_event_kind, $3, $4, $5)
                on conflict (asset_id, kind, ex_date) do update
                set numerator = excluded.numerator, denominator = excluded.denominator
                where (corporate_event.numerator, corporate_event.denominator)
                    is distinct from (excluded.numerator, excluded.denominator)",
            )
            .bind(asset.id)
            .bind(split_label(split.kind))
            .bind(split.ex_date)
            .bind(split.numerator)
            .bind(split.denominator)
            .execute(pool)
            .await?
            .rows_affected();
        }
    }

    Ok(added)
}

/// b3's day may be a holiday before the one of the prices, so what is stored around it is the same event
async fn store_missed_events(pool: &PgPool) -> sqlx::Result<u64> {
    let [tickers, kinds, days, numerators, denominators] = columns(MISSED_EVENTS);

    let added = sqlx::query(
        "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
        select asset.id, missed.kind::corporate_event_kind, day::date, numerator::int, denominator::int
        from unnest($1::text[], $2::text[], $3::text[], $4::text[], $5::text[])
            as missed (code, kind, day, numerator, denominator)
        join asset on user_id is null and (
            ticker = code
            or id = (
                select asset_id from former_ticker
                where former_ticker.ticker = code and until >= day::date
                order by until
                limit 1
            )
        )
        where not exists (
            select from corporate_event as stored
            where stored.asset_id = asset.id and stored.kind = missed.kind::corporate_event_kind
                and abs(stored.ex_date - day::date) <= 10
        )
        on conflict do nothing",
    )
    .bind(tickers)
    .bind(kinds)
    .bind(days)
    .bind(numerators)
    .bind(denominators)
    .execute(pool)
    .await?
    .rows_affected();

    Ok(added)
}

async fn store_missed_allotments(pool: &PgPool) -> sqlx::Result<()> {
    let [tickers, kinds, days, worths] = columns(MISSED_ALLOTMENTS);
    sqlx::query(
        "insert into allotment (asset_id, kind, ex_date, worth)
        select asset.id, missed.kind::allotment_kind, day::date, missed.worth::numeric
        from unnest($1::text[], $2::text[], $3::text[], $4::text[])
            as missed (code, kind, day, worth)
        join asset on user_id is null and (
            ticker = code
            or id = (
                select asset_id from former_ticker
                where former_ticker.ticker = code and until >= day::date
                order by until
                limit 1
            )
        )
        on conflict (asset_id, kind, ex_date) do update set worth = excluded.worth
        where allotment.worth <> excluded.worth",
    )
    .bind(tickers)
    .bind(kinds)
    .bind(days)
    .bind(worths)
    .execute(pool)
    .await?;

    Ok(())
}

/// a gift is worth what it first traded at, and a right what the new share would be worth beyond its price
/// what does not fit the prices of the day is left out, as b3 has rights of other times in other units
async fn store_allotments(
    pool: &PgPool,
    assets: &[Issued],
    allotments: &[Allotment],
) -> sqlx::Result<()> {
    let (mut ids, mut given, mut days) = (Vec::new(), Vec::new(), Vec::new());
    let (mut units, mut prices) = (Vec::new(), Vec::new());
    for allotment in allotments {
        for asset in assets.iter().filter(|asset| asset.number == allotment.ticker_number) {
            ids.push(asset.id);
            given.push(&*allotment.given);
            days.push(allotment.record_date);
            units.push(allotment.units);
            prices.push(allotment.price);
        }
    }

    sqlx::query(include_str!("store_allotments.sql"))
        .bind(ids)
        .bind(given)
        .bind(days)
        .bind(units)
        .bind(prices)
        .execute(pool)
        .await?;

    Ok(())
}

fn columns<const N: usize>(table: &'static str) -> [Vec<&'static str>; N] {
    let mut columns = [const { Vec::new() }; N];
    for line in table.lines() {
        let fields: Vec<_> = line.split(',').collect();
        assert_eq!(fields.len(), N, "{line} does not have {N} fields");
        for (column, field) in columns.iter_mut().zip(fields) {
            column.push(field);
        }
    }
    columns
}

/// adds what is new, and drops what b3 no longer says about days that have not come
async fn store_payouts(
    pool: &PgPool,
    assets: &[Issued],
    found: &[Payout],
    today: NaiveDate,
) -> sqlx::Result<u64> {
    let mut transaction = pool.begin().await?;
    let mut added = 0;

    for asset in assets {
        let mut payouts: Vec<&Payout> =
            found.iter().filter(|payout| asset.number == payout.ticker_number).collect();
        payouts.sort_by_key(|payout| (payout.kind, payout.record_date));

        for day in payouts
            .chunk_by(|one, other| (one.kind, one.record_date) == (other.kind, other.record_date))
        {
            sqlx::query(
                "delete from payout
                where asset_id = $1 and kind = $2::payout_kind and record_date = $3
                    and (pay_date is null or pay_date > $4) and not settled
                    and not exists (
                        select from unnest($5::numeric[], $6::date[]) as told (per_unit, pay_date)
                        where told.per_unit = payout.per_unit
                            and told.pay_date is not distinct from payout.pay_date
                    )",
            )
            .bind(asset.id)
            .bind(payout_label(day[0].kind))
            .bind(day[0].record_date)
            .bind(today)
            .bind(day.iter().map(|payout| payout.per_unit).collect::<Vec<Decimal>>())
            .bind(day.iter().map(|payout| payout.pay_date).collect::<Vec<_>>())
            .execute(&mut *transaction)
            .await?;
        }

        for payout in payouts {
            added += sqlx::query(
                "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
                values ($1, $2::payout_kind, $3, $4, $5)
                on conflict do nothing",
            )
            .bind(asset.id)
            .bind(payout_label(payout.kind))
            .bind(payout.record_date)
            .bind(payout.pay_date)
            .bind(payout.per_unit)
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        }
    }
    transaction.commit().await?;

    Ok(added)
}

/// adds what is missing from payouts of more than a year ago, all of them already paid
async fn store_old_payouts(
    pool: &PgPool,
    assets: &[Issued],
    totals: &[Total],
    today: NaiveDate,
) -> sqlx::Result<u64> {
    let is_old = |total: &&Total| total.record_date < today - Months::new(12);
    let mut transaction = pool.begin().await?;
    let mut added = 0;

    for total in totals.iter().filter(is_old) {
        for asset in assets.iter().filter(|asset| asset.number == total.ticker_number) {
            added += sqlx::query(
                "insert into payout (asset_id, kind, record_date, per_unit, settled)
                select $1, $2::payout_kind, $3, $4 - known, true
                from (
                    select coalesce(sum(per_unit), 0) as known from payout
                    where asset_id = $1 and kind = $2::payout_kind and record_date = $3
                ) as stored
                where $4 - known > 0.000001",
            )
            .bind(asset.id)
            .bind(payout_label(total.kind))
            .bind(total.record_date)
            .bind(total.per_unit)
            .execute(&mut *transaction)
            .await?
            .rows_affected();
        }
    }
    transaction.commit().await?;

    Ok(added)
}

const fn split_label<'k>(kind: supplement::Kind) -> &'k str {
    match kind {
        supplement::Kind::Split => "split",
        supplement::Kind::ReverseSplit => "reverse_split",
        supplement::Kind::Bonus => "bonus",
    }
}

const fn payout_label<'k>(kind: Kind) -> &'k str {
    match kind {
        Kind::Dividend => "dividend",
        Kind::Jcp => "jcp",
        Kind::FiiIncome => "fii_income",
        Kind::CapitalReturn => "capital_return",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jcp(record_date: &str, pay_date: Option<&str>, per_unit: &str) -> Payout {
        Payout {
            ticker_number: 4,
            kind: Kind::Jcp,
            record_date: record_date.parse().unwrap(),
            pay_date: pay_date.map(|day| day.parse().unwrap()),
            per_unit: per_unit.parse().unwrap(),
        }
    }

    async fn stored(pool: &PgPool) -> Vec<(String, Option<String>)> {
        sqlx::query_as(
            "select record_date::text, pay_date::text from payout order by record_date, pay_date",
        )
        .fetch_all(pool)
        .await
        .unwrap()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_installments_and_follows_changes_of_date(pool: PgPool) {
        let id = sqlx::query_scalar(
            "insert into asset (class, ticker, name) values ('stock', 'PETR4', 'PETROBRAS')
            returning id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let assets = [Issued { id, number: 4 }];
        let today = "2026-06-01".parse().unwrap();
        let mut other_class = jcp("2026-04-22", Some("2026-05-20"), "9");
        other_class.ticker_number = 3;

        let mut found = [
            jcp("2026-04-22", Some("2026-05-20"), "0.3"),
            jcp("2026-04-22", Some("2026-06-22"), "0.3"),
            other_class,
        ];
        assert_eq!(store_payouts(&pool, &assets, &found, today).await.unwrap(), 2);
        assert_eq!(store_payouts(&pool, &assets, &found, today).await.unwrap(), 0);

        found[1].pay_date = Some("2026-07-22".parse().unwrap());
        assert_eq!(store_payouts(&pool, &assets, &found, today).await.unwrap(), 1);

        let day = |record: &str, paid: Option<&str>| (record.to_owned(), paid.map(str::to_owned));
        assert_eq!(
            stored(&pool).await,
            [day("2026-04-22", Some("2026-05-20")), day("2026-04-22", Some("2026-07-22")),]
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn stores_what_is_missing_of_old_payouts(pool: PgPool) {
        let id: i64 = sqlx::query_scalar(
            "insert into asset (class, ticker, name) values ('stock', 'PETR4', 'PETROBRAS')
            returning id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let assets = [Issued { id, number: 4 }];
        let today = "2026-06-01".parse().unwrap();
        let total = |record_date: &str, per_unit: &str| Total {
            ticker_number: 4,
            kind: Kind::Jcp,
            record_date: record_date.parse().unwrap(),
            per_unit: per_unit.parse().unwrap(),
        };

        // the second installment is still in what b3 gives with its day
        let told = [jcp("2025-04-22", Some("2025-12-20"), "0.3")];
        store_payouts(&pool, &assets, &told, today).await.unwrap();
        let old = [
            total("2025-04-22", "0.6"),
            total("2024-04-22", "0.5"),
            total("2026-04-22", "0.9"),
        ];
        assert_eq!(store_old_payouts(&pool, &assets, &old, today).await.unwrap(), 2);
        assert_eq!(store_old_payouts(&pool, &assets, &old, today).await.unwrap(), 0);
        store_payouts(&pool, &assets, &told, today).await.unwrap();

        let settled: Vec<(String, String)> = sqlx::query_as(
            "select record_date::text, trim_scale(per_unit)::text from payout
            where settled order by record_date",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let row = |day: &str, value: &str| (day.to_owned(), value.to_owned());
        assert_eq!(settled, [row("2024-04-22", "0.5"), row("2025-04-22", "0.3")]);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn adds_the_events_b3_no_longer_tells_once(pool: PgPool) {
        sqlx::raw_sql(
            "insert into asset (class, ticker, name) values
                ('stock', 'ITSA4', 'ITAUSA'), ('stock', 'NEWS3', 'RENAMED');
            insert into former_ticker (ticker, until, asset_id)
                select 'WEGE3', '2026-01-01', id from asset where ticker = 'NEWS3';
            insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
                select id, 'bonus', '2022-11-10', 11, 10 from asset where ticker = 'ITSA4'",
        )
        .execute(&pool)
        .await
        .unwrap();

        assert!(store_missed_events(&pool).await.unwrap() > 0);
        assert_eq!(store_missed_events(&pool).await.unwrap(), 0);

        let events: Vec<(String, i32, i32)> = sqlx::query_as(
            "select ex_date::text, numerator, denominator from corporate_event
            join asset on asset.id = asset_id
            where ticker = 'ITSA4' and ex_date > '2021-01-01' order by ex_date",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let event = |day: &str, numerator, denominator| (day.to_owned(), numerator, denominator);
        assert_eq!(
            events,
            [
                event("2021-12-21", 21, 20),
                event("2022-11-10", 11, 10),
                event("2023-11-28", 21, 20),
                event("2024-12-03", 21, 20),
            ]
        );
        let renamed: i64 = sqlx::query_scalar(
            "select count(*) from corporate_event join asset on asset.id = asset_id
            where ticker = 'NEWS3'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(renamed > 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn values_what_holders_are_given_by_the_prices(pool: PgPool) {
        sqlx::raw_sql(
            "insert into asset (class, ticker, name) values
                ('stock', 'BRAP4', 'BRADESPAR'), ('stock', 'VALE3', 'VALE');
            insert into quote (asset_id, quoted_on, close)
                select id, day::date, close from asset
                join (values
                    ('BRAP4', '2021-12-16', 61.0), ('BRAP4', '2021-12-17', 25.3),
                    ('VALE3', '2021-12-16', 80.0), ('VALE3', '2021-12-17', 79.0),
                    ('BRAP4', '2025-03-10', 10.0), ('BRAP4', '2025-03-12', 9.5)
                ) as told (code, day, close) on code = ticker",
        )
        .execute(&pool)
        .await
        .unwrap();
        let id: i64 = sqlx::query_scalar("select id from asset where ticker = 'BRAP4'")
            .fetch_one(&pool)
            .await
            .unwrap();
        let allotment = |given: &str, day: &str, units: &str, price: Option<&str>| Allotment {
            ticker_number: 4,
            given: given.to_owned(),
            record_date: day.parse().unwrap(),
            units: units.parse().unwrap(),
            price: price.map(|price| price.parse().unwrap()),
        };
        let told = [
            allotment("VALE3", "2021-12-16", "0.4", None),
            allotment("BRAP4", "2025-03-10", "0.25", Some("6")),
            // in the units of another time
            allotment("BRAP4", "2021-12-16", "50", Some("0.01")),
            allotment("NADA3", "2025-03-10", "1", None),
        ];
        for _ in 0..2 {
            store_allotments(&pool, &[Issued { id, number: 4 }], &told).await.unwrap();
        }

        let stored: Vec<(String, String, String)> = sqlx::query_as(
            "select kind::text, ex_date::text, trim_scale(worth)::text from allotment
            where asset_id = $1 and ex_date in ('2021-12-17', '2025-03-12') order by ex_date",
        )
        .bind(id)
        .fetch_all(&pool)
        .await
        .unwrap();
        let row = |kind: &str, day: &str, worth: &str| {
            (kind.to_owned(), day.to_owned(), worth.to_owned())
        };
        assert_eq!(
            stored,
            [row("shares", "2021-12-17", "31.6"), row("right", "2025-03-12", "0.8")]
        );
    }
}
