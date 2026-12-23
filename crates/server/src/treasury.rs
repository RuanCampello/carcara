use crate::history::{self, DownloadError};
use carcara_importers::treasury::{self, Indexer, Price};
use chrono::NaiveDate;
use sqlx::PgPool;
use std::{
    fs::File,
    io::{self, BufReader},
    path::Path,
    time::Duration,
};
use tokio::{fs, task};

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

/// stores the prices of the Tesouro Direto titles since the latest stored one, keeping the history in `file`
pub async fn update(pool: &PgPool, file: &Path) -> Result<(), Error> {
    let latest: Option<NaiveDate> = sqlx::query_scalar(
        "select max(quoted_on) from quote
        join asset on asset.id = asset_id
        where user_id is null and ticker is null",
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
    let mut titles: Vec<&str> = Vec::with_capacity(prices.len());
    let mut classes = Vec::with_capacity(prices.len());
    let mut days = Vec::with_capacity(prices.len());
    let mut values = Vec::with_capacity(prices.len());
    for price in prices {
        titles.push(&price.title);
        classes.push(class_label(price.indexer));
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
    .bind(&titles)
    .bind(&classes)
    .execute(&mut *transaction)
    .await?;
    let added = sqlx::query(
        "insert into quote (asset_id, quoted_on, close)
        select asset.id, day, value
        from unnest($1::text[], $2::date[], $3::numeric[]) as price (title, day, value)
        join asset on name = title and user_id is null and ticker is null
        on conflict do nothing",
    )
    .bind(&titles)
    .bind(&days)
    .bind(&values)
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    transaction.commit().await?;

    Ok(added)
}

const fn class_label<'c>(indexer: Indexer) -> &'c str {
    match indexer {
        Indexer::Selic => "fixed_post",
        Indexer::Fixed => "fixed_pre",
        Indexer::Inflation => "fixed_inflation",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn creates_each_title_once(pool: PgPool) {
        let price = |on: &str| Price {
            title: "Tesouro Selic 2031".to_owned(),
            indexer: Indexer::Selic,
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
}
