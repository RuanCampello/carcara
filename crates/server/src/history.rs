use std::{
    fs::File,
    io::{BufReader, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::Context;
use carcara_importers::cotahist::{self, AssetClass};
use chrono::{Datelike, Utc};
use futures_util::{StreamExt, TryStreamExt, stream};
use reqwest::Client;
use sqlx::PgPool;
use tokio::{fs, io::AsyncWriteExt, task, time};
use zip::ZipArchive;

const SOURCE: &str = "https://bvmf.bmfbovespa.com.br/InstDados/SerHist";
const FIRST_YEAR_IN_REAIS: i32 = 1994;
const PARALLEL_DOWNLOADS: usize = 3;
const ATTEMPTS: u32 = 5;

/// Loads every COTAHIST year into the database, downloading only the files
/// missing from `directory`. Running it again adds nothing twice.
pub async fn load(pool: &PgPool, directory: &Path) -> anyhow::Result<()> {
    fs::create_dir_all(directory).await?;
    // B3 often stalls halfway through a file.
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .read_timeout(Duration::from_secs(10))
        .build()?;

    let files: Vec<PathBuf> = stream::iter(FIRST_YEAR_IN_REAIS..=Utc::now().year())
        .map(|year| download(&client, directory, year))
        .buffered(PARALLEL_DOWNLOADS)
        .try_collect()
        .await?;

    // Oldest first, so that assets end up with their latest name and class.
    for file in files {
        let added = import(pool, file.clone())
            .await
            .with_context(|| format!("importing {}", file.display()))?;
        println!("{}: {added} quotes added", file.display());
    }

    Ok(())
}

async fn download(client: &Client, directory: &Path, year: i32) -> anyhow::Result<PathBuf> {
    let name = format!("COTAHIST_A{year}.ZIP");
    let file = directory.join(&name);
    if fs::try_exists(&file).await? {
        return Ok(file);
    }

    let url = format!("{SOURCE}/{name}");
    let partial = file.with_extension("part");
    let mut attempt = 1;
    while let Err(error) = fetch(client, &url, &partial).await {
        if attempt == ATTEMPTS {
            return Err(error.context(format!("downloading {url}")));
        }
        time::sleep(Duration::from_secs(2 * u64::from(attempt))).await;
        attempt += 1;
    }
    fs::rename(&partial, &file).await?;

    Ok(file)
}

async fn fetch(client: &Client, url: &str, destination: &Path) -> anyhow::Result<()> {
    let mut response = client.get(url).send().await?.error_for_status()?;
    let mut file = fs::File::create(destination).await?;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
    }
    file.flush().await?;

    Ok(())
}

async fn import(pool: &PgPool, file: PathBuf) -> anyhow::Result<u64> {
    let rows = task::spawn_blocking(move || to_csv(&file)).await??;
    let mut transaction = pool.begin().await?;

    sqlx::query(
        "create temp table staging (
            ticker text, name text, class asset_class, quoted_on date, close numeric
        ) on commit drop",
    )
    .execute(&mut *transaction)
    .await?;

    let mut copy = transaction
        .copy_in_raw("copy staging from stdin (format csv)")
        .await?;
    copy.send(rows).await?;
    copy.finish().await?;

    sqlx::query(
        "insert into asset (class, ticker, name)
        select distinct on (ticker) class, ticker, name
        from staging
        order by ticker, quoted_on desc
        on conflict (ticker) do update
        set class = excluded.class, name = excluded.name
        where asset.user_id is null",
    )
    .execute(&mut *transaction)
    .await?;

    let added = sqlx::query(
        "insert into quote (asset_id, quoted_on, close)
        select asset.id, staging.quoted_on, staging.close
        from staging
        join asset using (ticker)
        where asset.user_id is null
        on conflict do nothing",
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();

    transaction.commit().await?;

    Ok(added)
}

fn to_csv(file: &Path) -> anyhow::Result<Vec<u8>> {
    let mut archive = ZipArchive::new(File::open(file)?)?;
    let records = BufReader::new(archive.by_index(0)?);
    let mut rows = Vec::new();

    for quote in cotahist::quotes(records) {
        let quote = quote?;
        writeln!(
            rows,
            "{},\"{}\",{},{},{}",
            quote.ticker,
            quote.name.replace('"', "\"\""),
            class_label(quote.class),
            quote.quoted_on,
            quote.close
        )?;
    }

    Ok(rows)
}

const fn class_label(class: AssetClass) -> &'static str {
    match class {
        AssetClass::Stock => "stock",
        AssetClass::Etf => "etf",
        AssetClass::Fii => "fii",
        AssetClass::Fund => "fund",
        AssetClass::Bdr => "bdr",
    }
}
