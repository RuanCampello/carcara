use crate::{
    b3,
    history::{self, DownloadError},
};
use carcara_importers::payouts::{self, Kind, Payout};
use chrono::NaiveDate;
use reqwest::Client;
use rust_decimal::Decimal;
use serde_json::json;
use sqlx::PgPool;

/// a stock or FII that has been traded
#[derive(sqlx::FromRow)]
struct Traded {
    id: i64,
    ticker: String,
    fund: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error(transparent)]
    Answer(#[from] payouts::Error),
    #[error("could not get the payouts of anything")]
    NothingFetched,
}

const COMPANY: &str = "listedCompaniesProxy/CompanyCall/GetListedSupplementCompany";
const FUND: &str = "fundsProxy/fundsCall/GetListedSupplementFunds";

/// stores the payouts of every stock and FII that has been traded
pub async fn update(pool: &PgPool) -> Result<(), Error> {
    let traded: Vec<Traded> = sqlx::query_as(
        "select id, ticker, class = 'fii' as fund from asset
        where user_id is null and class in ('stock', 'fii') and id in (select asset_id from trade)
        order by ticker",
    )
    .fetch_all(pool)
    .await?;
    let client = history::client();
    let today = history::today();
    let mut failed = 0;
    let mut companies = 0;

    for shares in traded.chunk_by(|one, other| one.ticker[..4] == other.ticker[..4]) {
        let company = &shares[0].ticker[..4];
        companies += 1;
        let stored = async {
            let found = find(&client, company, shares[0].fund).await?;
            Ok::<_, Error>(store(pool, shares, &found, today).await?)
        };
        match stored.await {
            Ok(added) => println!("{company}: {added} payouts added"),
            Err(error) => {
                eprintln!("{company}: {error}, skipped");
                failed += 1;
            },
        }
    }

    if companies > 0 && failed == companies {
        return Err(Error::NothingFetched);
    }

    Ok(())
}

async fn find(client: &Client, company: &str, fund: bool) -> Result<Vec<Payout>, Error> {
    let (method, query) = match fund {
        true => (FUND, json!({ "identifierFund": company, "typeFund": 7 })),
        false => (COMPANY, json!({ "issuingCompany": company, "language": "pt-br" })),
    };
    let payouts = payouts::payouts(&b3::ask(client, method, &query).await?)?;

    Ok(payouts
        .into_iter()
        .filter_map(|row| row.inspect_err(|error| eprintln!("{company}: {error}, skipped")).ok())
        .collect())
}

/// adds what is new, and drops what b3 no longer says about days that have not come
async fn store(
    pool: &PgPool,
    shares: &[Traded],
    found: &[Payout],
    today: NaiveDate,
) -> sqlx::Result<u64> {
    let mut transaction = pool.begin().await?;
    let mut added = 0;

    for share in shares {
        let of_share = |payout: &&Payout| share.ticker[4..] == payout.ticker_number.to_string();
        let mut payouts: Vec<&Payout> = found.iter().filter(of_share).collect();
        payouts.sort_by_key(|payout| (payout.kind, payout.record_date));

        for day in payouts
            .chunk_by(|one, other| (one.kind, one.record_date) == (other.kind, other.record_date))
        {
            sqlx::query(
                "delete from payout
                where asset_id = $1 and kind = $2::payout_kind and record_date = $3
                    and (pay_date is null or pay_date > $4)
                    and not exists (
                        select from unnest($5::numeric[], $6::date[]) as told (per_unit, pay_date)
                        where told.per_unit = payout.per_unit
                            and told.pay_date is not distinct from payout.pay_date
                    )",
            )
            .bind(share.id)
            .bind(kind_label(day[0].kind))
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
            .bind(share.id)
            .bind(kind_label(payout.kind))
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

const fn kind_label<'k>(kind: Kind) -> &'k str {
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
        let shares = [Traded { id, ticker: "PETR4".to_owned(), fund: false }];
        let today = "2026-06-01".parse().unwrap();
        let mut other_class = jcp("2026-04-22", Some("2026-05-20"), "9");
        other_class.ticker_number = 3;

        let mut found = [
            jcp("2026-04-22", Some("2026-05-20"), "0.3"),
            jcp("2026-04-22", Some("2026-06-22"), "0.3"),
            other_class,
        ];
        assert_eq!(store(&pool, &shares, &found, today).await.unwrap(), 2);
        assert_eq!(store(&pool, &shares, &found, today).await.unwrap(), 0);

        found[1].pay_date = Some("2026-07-22".parse().unwrap());
        assert_eq!(store(&pool, &shares, &found, today).await.unwrap(), 1);

        let day = |record: &str, paid: Option<&str>| (record.to_owned(), paid.map(str::to_owned));
        assert_eq!(
            stored(&pool).await,
            [day("2026-04-22", Some("2026-05-20")), day("2026-04-22", Some("2026-07-22")),]
        );
    }
}
