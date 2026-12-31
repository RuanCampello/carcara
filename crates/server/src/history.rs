use carcara_importers::cotahist::{self, AssetClass};
use chrono::{Datelike, NaiveDate, TimeDelta, Utc, Weekday};
use futures_util::{StreamExt, TryStreamExt, stream};
use reqwest::{Client, StatusCode};
use sqlx::PgPool;
use std::{
    fs::File,
    io::{self, BufReader, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{fs, io::AsyncWriteExt, task, time};
use zip::{ZipArchive, result::ZipError};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download {url}: {source}")]
    Download { url: String, source: DownloadError },
    #[error("could not import {}: {source}", file.display())]
    Import { file: PathBuf, source: ImportError },
}

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the answer was empty, as B3's are when it fails or does not list what was asked")]
    Empty,
    #[error("b3 is down for maintenance")]
    Maintenance,
    #[error("the answer was not json: {0}")]
    NotJson(#[from] serde_json::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Zip(#[from] ZipError),
    #[error(transparent)]
    Cotahist(#[from] cotahist::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

const SOURCE: &str = "https://bvmf.bmfbovespa.com.br/InstDados/SerHist";
const FIRST_YEAR_IN_REAIS: i32 = 1994;
/// a longer gap is filled with the files of whole years, as it takes fewer of them
const LONGEST_GAP: TimeDelta = TimeDelta::days(30);
/// the last days that tell how much of an asset is traded
pub const LIQUIDITY: TimeDelta = TimeDelta::days(60);
const PARALLEL_DOWNLOADS: usize = 3;
const ATTEMPTS: u32 = 5;

/// loads every COTAHIST year into the database, downloading only the files
/// missing from `directory`
pub async fn load(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    load_since(pool, directory, FIRST_YEAR_IN_REAIS).await
}

async fn load_since(pool: &PgPool, directory: &Path, first_year: i32) -> Result<(), Error> {
    fs::create_dir_all(directory).await?;
    let client = client();

    let files: Vec<PathBuf> = stream::iter(first_year..=Utc::now().year())
        .map(|year| download(&client, directory, year))
        .buffered(PARALLEL_DOWNLOADS)
        .try_collect()
        .await?;

    // oldest first, so that assets end up with their latest name and class
    for file in files {
        let added = import(pool, file.clone())
            .await
            .map_err(|source| Error::Import { file: file.clone(), source })?;
        println!("{}: {added} quotes added", file.display());
    }

    Ok(())
}

/// imports the daily COTAHIST files published since the latest stored quote,
/// without keeping them in `directory`, or first the yearly ones after a long gap
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let today = today();
    let latest = match latest_quote(pool).await? {
        Some(day) if today - day <= LONGEST_GAP => day,
        stopped => {
            let year = stopped.map_or(FIRST_YEAR_IN_REAIS, |day| day.year());
            load_since(pool, directory, year).await?;
            latest_quote(pool).await?.expect("loading whole years leaves quotes")
        },
    };
    let since = match first_without_volume(pool, today).await? {
        Some(day) => latest.min(day - TimeDelta::days(1)),
        None => latest,
    };
    fs::create_dir_all(directory).await?;
    let client = client();

    for day in weekdays_after(since, today) {
        let name = format!("COTAHIST_D{}.ZIP", day.format("%d%m%Y"));
        let url = format!("{SOURCE}/{name}");
        let file = directory.join(name);
        match fetch_with_retries(&client, &url, &file).await {
            Ok(()) => {
                let imported = import(pool, file.clone()).await;
                fs::remove_file(&file).await?;
                let added = imported.map_err(|source| Error::Import { file, source })?;
                println!("{day}: {added} quotes added");
            },
            Err(source) if source.is_not_found() => println!("{day}: not published, skipped"),
            Err(source) => return Err(Error::Download { url, source }),
        }
    }

    Ok(())
}

/// the latest day of B3, which unlike coins rests on weekends and holidays
async fn latest_quote(pool: &PgPool) -> sqlx::Result<Option<NaiveDate>> {
    sqlx::query_scalar(
        "select max(quoted_on)
        from quote
        join asset on asset.id = asset_id
        where user_id is null and ticker is not null and class <> 'crypto'",
    )
    .fetch_one(pool)
    .await
}

/// the volume of the funds was not kept at first, and only the last days of it matter
async fn first_without_volume(pool: &PgPool, today: NaiveDate) -> sqlx::Result<Option<NaiveDate>> {
    sqlx::query_scalar(
        "select min(quoted_on)
        from (
            select quoted_on
            from quote
            join asset on asset.id = asset_id
            where class = 'fii' and quoted_on > $1
            group by quoted_on
            having count(volume) = 0
        ) day",
    )
    .bind(today - LIQUIDITY)
    .fetch_one(pool)
    .await
}

impl DownloadError {
    pub fn is_not_found(&self) -> bool {
        matches!(self, Self::Http(error) if error.status() == Some(StatusCode::NOT_FOUND))
    }

    pub const fn is_maintenance(&self) -> bool {
        matches!(self, Self::Maintenance)
    }
}

pub fn today() -> NaiveDate {
    // são paulo has been at utc-3 all year round since 2019
    (Utc::now() - TimeDelta::hours(3)).date_naive()
}

pub fn client() -> Client {
    // b3 often stalls halfway through a file, but may also think for half a minute before it answers
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(60))
        .build()
        .expect("client should not fail")
}

fn weekdays_after(latest: NaiveDate, today: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    latest
        .iter_days()
        .skip(1)
        .take_while(move |day| *day <= today)
        .filter(|day| !matches!(day.weekday(), Weekday::Sat | Weekday::Sun))
}

async fn download(client: &Client, directory: &Path, year: i32) -> Result<PathBuf, Error> {
    let name = format!("COTAHIST_A{year}.ZIP");
    let file = directory.join(&name);
    if fs::try_exists(&file).await? {
        return Ok(file);
    }

    let url = format!("{SOURCE}/{name}");
    let partial = file.with_extension("part");
    fetch_with_retries(client, &url, &partial)
        .await
        .map_err(|source| Error::Download { url, source })?;
    fs::rename(&partial, &file).await?;

    Ok(file)
}

pub async fn with_retries<T>(
    download: impl AsyncFn() -> Result<T, DownloadError>,
) -> Result<T, DownloadError> {
    let mut attempt = 1;
    loop {
        match download().await {
            Err(source)
                if attempt < ATTEMPTS && !source.is_not_found() && !source.is_maintenance() =>
            {
                time::sleep(Duration::from_secs(2 * u64::from(attempt))).await;
                attempt += 1;
            },
            result => return result,
        }
    }
}

pub async fn fetch_with_retries(
    client: &Client,
    url: &str,
    destination: &Path,
) -> Result<(), DownloadError> {
    with_retries(|| fetch(client, url, destination)).await
}

async fn fetch(client: &Client, url: &str, destination: &Path) -> Result<(), DownloadError> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut file = fs::File::create(destination).await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
    }
    file.flush().await?;

    Ok(())
}

async fn import(pool: &PgPool, file: PathBuf) -> Result<u64, ImportError> {
    let rows = task::spawn_blocking(move || to_csv(&file))
        .await
        .expect("parsing should not panic")?;
    let mut transaction = pool.begin().await?;

    sqlx::query(
        "create temp table staging (
            ticker text, name text, class asset_class, quoted_on date, close numeric,
            volume numeric
        ) on commit drop",
    )
    .execute(&mut *transaction)
    .await?;

    let mut copy = transaction.copy_in_raw("copy staging from stdin (format csv)").await?;
    copy.send(rows).await?;
    copy.finish().await?;

    sqlx::query(
        "insert into asset (class, ticker, name)
        select distinct on (ticker) class, ticker, name
        from staging
        where not exists (
            select from former_ticker
            where former_ticker.ticker = staging.ticker and quoted_on <= until
        )
        order by ticker, quoted_on desc
        on conflict (ticker) do update
        set class = excluded.class, name = excluded.name
        where asset.user_id is null",
    )
    .execute(&mut *transaction)
    .await?;

    let added = sqlx::query(
        "insert into quote (asset_id, quoted_on, close, volume)
        select coalesce(former.asset_id, asset.id), staging.quoted_on, staging.close,
            case when staging.class in ('stock', 'fii') then staging.volume end
        from staging
        left join lateral (
            select asset_id from former_ticker
            where former_ticker.ticker = staging.ticker and staging.quoted_on <= until
            order by until
            limit 1
        ) former on true
        left join asset on asset.ticker = staging.ticker and asset.user_id is null
        where coalesce(former.asset_id, asset.id) is not null
        on conflict (asset_id, quoted_on) do update set volume = excluded.volume
        where quote.volume is null and excluded.volume is not null",
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();

    transaction.commit().await?;

    Ok(added)
}

fn to_csv(file: &Path) -> Result<Vec<u8>, ImportError> {
    let mut archive = ZipArchive::new(File::open(file)?)?;
    let records = BufReader::new(archive.by_index(0)?);
    let mut rows = Vec::new();

    for quote in cotahist::quotes(records) {
        let quote = quote?;
        writeln!(
            rows,
            "{},\"{}\",{},{},{},{}",
            quote.ticker,
            quote.name.replace('"', "\"\""),
            class_label(quote.class),
            quote.quoted_on,
            quote.close,
            quote.volume
        )?;
    }

    Ok(rows)
}

const fn class_label<'c>(class: AssetClass) -> &'c str {
    match class {
        AssetClass::Stock => "stock",
        AssetClass::Etf => "etf",
        AssetClass::Fii => "fii",
        AssetClass::Fund => "fund",
        AssetClass::Bdr => "bdr",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn days(latest: &str, today: &str) -> Vec<String> {
        weekdays_after(latest.parse().unwrap(), today.parse().unwrap())
            .map(|day| day.to_string())
            .collect()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn coins_do_not_hide_missing_days_of_b3(pool: PgPool) {
        sqlx::raw_sql(
            "insert into asset (class, ticker, name) values
                ('stock', 'ITSA4', 'ITAUSA'), ('crypto', 'BTC', 'Bitcoin');
            insert into quote (asset_id, quoted_on, close)
            select id, date '2026-12-18' + 2 * (class = 'crypto')::int, 1 from asset",
        )
        .execute(&pool)
        .await
        .unwrap();

        let friday = NaiveDate::from_ymd_opt(2026, 12, 18);
        assert_eq!(latest_quote(&pool).await.unwrap(), friday);
    }

    #[test]
    fn fetches_the_weekdays_after_the_latest_quote_up_to_today() {
        assert_eq!(days("2026-12-17", "2026-12-22"), ["2026-12-18", "2026-12-21", "2026-12-22"]);
    }

    #[test]
    fn fetches_nothing_when_there_is_no_weekday_left() {
        assert!(days("2026-12-22", "2026-12-22").is_empty());
        assert!(days("2026-12-18", "2026-12-20").is_empty());
        assert!(days("2026-12-23", "2026-12-22").is_empty());
    }
}
