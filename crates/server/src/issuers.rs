use crate::{
    b3, bonuses,
    history::{self, DownloadError},
};
use carcara_importers::{
    payouts::{self, Kind, Payout, Total},
    supplement::{self, BDR, Split},
};
use chrono::{Months, NaiveDate};
use reqwest::Client;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::Path;

/// a company or a fund that is due to be checked again
#[derive(sqlx::FromRow)]
struct Issuer {
    code: String,
    is_company: bool,
    has_old_payouts: bool,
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
/// of how many companies that nobody has traded the old payouts are asked for at a time
/// b3 may take half a minute to answer with those of each
const UNTRADED: i64 = 25;

/// stores the splits, bonuses and payouts of every issuer of something that has been traded, at most once a day,
/// then those of every other company each week, with their old payouts a few at a time, the largest first
/// then what the companies declared the bonuses to be worth, keeping CVM's files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let mut due: Vec<Issuer> = sqlx::query_as(
        "select left(ticker, 4) as code, bool_or(class = 'stock') as is_company,
            coalesce(bool_or(has_old_payouts), false) as has_old_payouts,
            bool_or(class = 'stock') and not coalesce(bool_or(has_old_payouts), false)
                as wants_old_payouts
        from asset
        left join issuer on code = left(ticker, 4)
        where user_id is null and ticker is not null and class <> 'crypto'
            and id in (select asset_id from trade)
        group by left(ticker, 4)
        having coalesce(max(checked_at) < now() - interval '20 hours', true)
            or bool_or(class = 'stock' and not has_old_payouts)
        order by code",
    )
    .fetch_all(pool)
    .await?;
    let untraded: Vec<Issuer> = sqlx::query_as(
        "select code, true as is_company, has_old_payouts,
            not has_old_payouts and place <= $1 as wants_old_payouts
        from (
            select company.code, checked_at, coalesce(has_old_payouts, false) as has_old_payouts,
                row_number() over (
                    partition by coalesce(has_old_payouts, false)
                    order by (
                        select max(profit) from statement where statement.code = company.code
                    ) desc nulls last, company.code
                ) as place
            from company
            left join issuer on issuer.code = company.code
            where not exists (
                select from trade
                join asset on asset.id = asset_id
                where left(ticker, 4) = company.code and asset.user_id is null
            )
        ) untraded
        where checked_at is null or checked_at < now() - case
            when not has_old_payouts and place <= $1 then interval '20 hours'
            else interval '7 days'
        end
        order by code",
    )
    .bind(UNTRADED)
    .fetch_all(pool)
    .await?;
    due.extend(untraded);

    let client = history::client();
    let mut unchecked = 0;
    let mut in_a_row = 0;

    for (index, issuer) in due.iter().enumerate() {
        match issuer.check(pool, &client).await {
            Ok((splits, payouts)) => {
                println!("{}: {splits} splits and {payouts} payouts added", issuer.code);
                in_a_row = 0;
            },
            Err(error) => {
                eprintln!("{}: {error}, skipped", issuer.code);
                unchecked += 1;
                in_a_row += 1;
            },
        }
        if in_a_row == PATIENCE {
            unchecked += due.len() - index - 1;
            break;
        }
    }
    bonuses::update(pool, &client, directory).await?;

    if unchecked > 0 {
        Err(Error::Unchecked(unchecked))
    } else {
        Ok(())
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

        let mut has_old_payouts = self.has_old_payouts;
        if self.wants_old_payouts
            && let Some(name) = supplement::trading_name(&answer)?
        {
            match old_payouts(client, &name).await {
                Ok(old) => {
                    added += store_old_payouts(pool, &assets, &old, today).await?;
                    has_old_payouts = true;
                },
                Err(error) => eprintln!("{}: no old payouts yet: {error}", self.code),
            }
        }

        sqlx::query(
            "insert into issuer (code, checked_at, cvm_code, has_old_payouts)
            values ($1, now(), $2, $3)
            on conflict (code) do update set checked_at = excluded.checked_at,
                cvm_code = excluded.cvm_code, has_old_payouts = excluded.has_old_payouts",
        )
        .bind(&self.code)
        .bind(supplement::cvm_code(&answer)?)
        .bind(has_old_payouts)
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
}
