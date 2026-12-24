use crate::{
    history::{self, DownloadError},
    indices::IPCA_NUMBER,
};
use carcara_core::treasury::{Kind, Part, Title, reference_month};
use carcara_importers::treasury::{self, Price};
use chrono::{Datelike, NaiveDate, Weekday};
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufReader},
    path::Path,
    time::Duration,
};
use tokio::{fs, task};

/// a title with prices, the first of them on `since`
#[derive(sqlx::FromRow)]
struct Stored {
    asset_id: i64,
    kind: String,
    matures_on: NaiveDate,
    since: NaiveDate,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download the prices: {0}")]
    Download(#[source] DownloadError),
    #[error("could not read the prices: {0}")]
    Prices(#[from] treasury::Error),
}

const SOURCE: &str = "https://www.tesourotransparente.gov.br/ckan/dataset/df56aa42-484a-4a59-8184-7676580c81e3/resource/796d2059-14e9-44e3-80c9-2d9e30b405c1/download/precotaxatesourodireto.csv";
/// the whole history comes in one file, which gets a new day every morning
const REFRESH: Duration = Duration::from_secs(12 * 60 * 60);

/// brings the titles of the Tesouro Direto and what they paid up to date
pub async fn update(pool: &PgPool, file: &Path) -> Result<(), Error> {
    update_prices(pool, file).await?;
    let paid = pay(pool, history::today()).await?;
    if paid > 0 {
        println!("tesouro: {paid} payments added");
    }

    Ok(())
}

/// stores the prices of the Tesouro Direto titles since the latest stored one, keeping the history in `file`
async fn update_prices(pool: &PgPool, file: &Path) -> Result<(), Error> {
    let latest: Option<NaiveDate> = sqlx::query_scalar(
        "select max(quoted_on) from quote
        join treasury_title using (asset_id)",
    )
    .fetch_one(pool)
    .await?;
    let is_recent = match fs::metadata(file).await {
        Ok(metadata) => metadata.modified()?.elapsed().is_ok_and(|age| age < REFRESH),
        Err(_) => false,
    };
    if is_recent && latest.is_some() {
        return Ok(());
    }

    if !is_recent {
        if let Some(directory) = file.parent() {
            fs::create_dir_all(directory).await?;
        }
        let partial = file.with_extension("part");
        history::fetch_with_retries(&history::client(), SOURCE, &partial)
            .await
            .map_err(Error::Download)?;
        fs::rename(&partial, file).await?;
    }
    let path = file.to_owned();
    let prices = task::spawn_blocking(move || {
        treasury::prices(BufReader::new(File::open(path)?), latest)
            .collect::<Result<Vec<_>, treasury::Error>>()
    })
    .await
    .expect("parsing should not panic")?;
    let added = store(pool, &prices).await?;
    println!("tesouro: {added} prices added");

    Ok(())
}

async fn store(pool: &PgPool, prices: &[Price]) -> sqlx::Result<u64> {
    let mut names: Vec<&str> = Vec::with_capacity(prices.len());
    let mut kinds = Vec::with_capacity(prices.len());
    let mut maturities = Vec::with_capacity(prices.len());
    let mut classes = Vec::with_capacity(prices.len());
    let mut days = Vec::with_capacity(prices.len());
    let mut values = Vec::with_capacity(prices.len());
    for price in prices {
        names.push(&price.name);
        kinds.push(price.title.kind.code());
        maturities.push(price.title.matures_on);
        classes.push(class_label(price.title.kind));
        days.push(price.on);
        values.push(price.value);
    }
    let mut transaction = pool.begin().await?;

    sqlx::query(
        "insert into asset (class, name)
        select distinct class::asset_class, title
        from unnest($1::text[], $2::text[]) as price (title, class)
        on conflict (name) where user_id is null and ticker is null do nothing",
    )
    .bind(&names)
    .bind(&classes)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "insert into treasury_title (asset_id, kind, matures_on)
        select distinct asset.id, kind, matures_on
        from unnest($1::text[], $2::text[], $3::date[]) as price (title, kind, matures_on)
        join asset on name = title and user_id is null and ticker is null
        on conflict do nothing",
    )
    .bind(&names)
    .bind(&kinds)
    .bind(&maturities)
    .execute(&mut *transaction)
    .await?;
    let added = sqlx::query(
        "insert into quote (asset_id, quoted_on, close)
        select asset.id, day, value
        from unnest($1::text[], $2::date[], $3::numeric[]) as price (title, day, value)
        join asset on name = title and user_id is null and ticker is null
        on conflict do nothing",
    )
    .bind(&names)
    .bind(&days)
    .bind(&values)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    transaction.commit().await?;

    Ok(added)
}

/// adds what the titles paid up to today and, as their last price, what they were paid back for
async fn pay(pool: &PgPool, today: NaiveDate) -> sqlx::Result<u64> {
    let titles: Vec<Stored> = sqlx::query_as(
        "select asset_id, kind, matures_on, since
        from treasury_title
        join lateral (
            select min(quoted_on) as since from quote where quote.asset_id = treasury_title.asset_id
        ) first on since is not null",
    )
    .fetch_all(pool)
    .await?;
    let numbers: Vec<(NaiveDate, Decimal)> =
        sqlx::query_as("select point_on, value from index_point where code = $1")
            .bind(IPCA_NUMBER)
            .fetch_all(pool)
            .await?;
    let numbers: BTreeMap<_, _> = numbers.into_iter().collect();
    let number_for = |day| numbers.get(&reference_month(day)).copied();

    let mut payments = Vec::new();
    let mut redemptions = Vec::new();
    for Stored { asset_id, kind, matures_on, since } in titles {
        let kind = Kind::from_code(&kind).expect("only known kinds are stored");
        let title = Title { kind, matures_on };
        for payment in title.payments(since, today) {
            if let Some(amount) = title.amount(payment.part, number_for(payment.on)) {
                payments.push((asset_id, payment, amount));
            }
        }
        if let Some(value) = title.redemption(number_for(matures_on)) {
            redemptions.push((asset_id, matures_on, value));
        }
    }

    let mut transaction = pool.begin().await?;
    // the price of the day before still has the payment in it
    let added = sqlx::query(
        "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
        select asset_id, kind::payout_kind, due_on - 1, pay_date, per_unit
        from unnest($1::bigint[], $2::text[], $3::date[], $4::date[], $5::numeric[])
            as paid (asset_id, kind, due_on, pay_date, per_unit)
        on conflict do nothing",
    )
    .bind(payments.iter().map(|(asset_id, ..)| *asset_id).collect::<Vec<_>>())
    .bind(
        payments
            .iter()
            .map(|(_, payment, _)| part_label(payment.part))
            .collect::<Vec<_>>(),
    )
    .bind(payments.iter().map(|(_, payment, _)| payment.on).collect::<Vec<_>>())
    .bind(
        payments
            .iter()
            .map(|(_, payment, _)| business_day(payment.on))
            .collect::<Vec<_>>(),
    )
    .bind(payments.iter().map(|(.., amount)| *amount).collect::<Vec<_>>())
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    // only once there are later prices, as the latest one tells which are still to come
    sqlx::query(
        "insert into quote (asset_id, quoted_on, close)
        select asset_id, matured_on, value
        from unnest($1::bigint[], $2::date[], $3::numeric[]) as paid (asset_id, matured_on, value)
        where matured_on < (select max(quoted_on) from quote join treasury_title using (asset_id))
        on conflict (asset_id, quoted_on) do update set close = excluded.close
        where quote.close <> excluded.close",
    )
    .bind(redemptions.iter().map(|(asset_id, ..)| *asset_id).collect::<Vec<_>>())
    .bind(redemptions.iter().map(|(_, on, _)| *on).collect::<Vec<_>>())
    .bind(redemptions.iter().map(|(.., value)| *value).collect::<Vec<_>>())
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    Ok(added)
}

/// the first one from a day on, going by weekends and new year, the only holiday titles pay on
fn business_day(day: NaiveDate) -> NaiveDate {
    day.iter_days()
        .find(|day| !matches!(day.weekday(), Weekday::Sat | Weekday::Sun) && day.ordinal() != 1)
        .expect("there is always another one")
}

const fn part_label<'p>(part: Part) -> &'p str {
    match part {
        Part::Interest => "interest",
        Part::Installment { .. } => "installment",
    }
}

const fn class_label<'c>(kind: Kind) -> &'c str {
    match kind {
        Kind::Selic => "fixed_post",
        Kind::Fixed | Kind::FixedInterest => "fixed_pre",
        Kind::Inflation | Kind::InflationInterest | Kind::Education | Kind::Retirement => {
            "fixed_inflation"
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn creates_each_title_once(pool: PgPool) {
        let price = |on: &str| Price {
            name: "Tesouro Selic 2031".to_owned(),
            title: Title { kind: Kind::Selic, matures_on: "2031-03-01".parse().unwrap() },
            on: on.parse().unwrap(),
            value: 20_463.into(),
        };

        let first = [price("2026-12-21"), price("2026-12-22")];
        assert_eq!(store(&pool, &first).await.unwrap(), 2);
        assert_eq!(store(&pool, &[price("2026-12-23")]).await.unwrap(), 1);

        let titles: Vec<(String, String)> = sqlx::query_as("select name, class::text from asset")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(titles, [("Tesouro Selic 2031".to_owned(), "fixed_post".to_owned())]);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn pays_what_the_titles_owe_once(pool: PgPool) {
        let price = |(name, kind, matures_on): (&str, Kind, &str), on: &str| Price {
            name: name.to_owned(),
            title: Title { kind, matures_on: matures_on.parse().unwrap() },
            on: on.parse().unwrap(),
            value: 900.into(),
        };
        let interest =
            ("Tesouro IPCA+ com Juros Semestrais 2026", Kind::InflationInterest, "2026-08-15");
        let selic = ("Tesouro Selic 2031", Kind::Selic, "2031-03-01");
        let prices = [
            price(interest, "2026-03-02"),
            price(interest, "2026-08-14"),
            price(selic, "2026-08-18"),
        ];
        store(&pool, &prices).await.unwrap();
        sqlx::query("insert into index_point values ($1, '2026-07-01', 3229.24)")
            .bind(IPCA_NUMBER)
            .execute(&pool)
            .await
            .unwrap();

        let today = "2026-08-18".parse().unwrap();
        assert_eq!(pay(&pool, today).await.unwrap(), 1);
        assert_eq!(pay(&pool, today).await.unwrap(), 0);

        let paid: Vec<(String, String, String, String)> = sqlx::query_as(
            "select kind::text, record_date::text, pay_date::text, trim_scale(per_unit)::text from payout",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let expected = ["interest", "2026-08-14", "2026-08-17", "59.12602"].map(str::to_owned);
        assert_eq!(paid, [expected.into()]);
        let last: String = sqlx::query_scalar(
            "select trim_scale(close)::text from quote where quoted_on = '2026-08-15'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(last, "2000");
    }
}
