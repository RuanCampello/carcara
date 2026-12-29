use crate::{
    b3,
    history::{self, DownloadError},
};
use carcara_core::treasury::reference_month;
use carcara_importers::{
    b3_index,
    sgs::{self, Point},
    sidra,
};
use chrono::{Datelike, Months, NaiveDate};
use reqwest::{Client, StatusCode};
use serde::de::IgnoredAny;
use serde_json::json;
use sqlx::PgPool;

/// an index kept in `index_point`, taken from a Banco Central SGS series
struct Series {
    code: &'static str,
    number: u32,
    first: NaiveDate,
}

/// an index of B3 kept in `index_point` by its closes
struct Closes {
    code: &'static str,
    name: &'static str,
    first: NaiveDate,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download the {code} points: {source}")]
    Download { code: &'static str, source: DownloadError },
    #[error("could not read the {code} points: {source}")]
    Answer { code: &'static str, source: sgs::Error },
    #[error("could not read the ipca numbers: {0}")]
    Numbers(#[from] sidra::Error),
    #[error("could not read the {code} closes: {source}")]
    Closes { code: &'static str, source: b3_index::Error },
}

const SOURCE: &str = "https://api.bcb.gov.br/dados/serie";
// what sgs says, along with a 404, of a window without points
const NO_POINTS: &str = "Value(s) not found";
// the longest window sgs answers for a daily series
const WINDOW: Months = Months::new(10 * 12);
pub const IPCA_NUMBER: &str = "ipca_number";
const IPCA_NUMBERS: &str = "https://apisidra.ibge.gov.br/values/t/1737/n1/all/v/2266";
/// what the titles of the tesouro count from
const FIRST_IPCA_NUMBER: NaiveDate = NaiveDate::from_ymd_opt(2000, 6, 1).expect("valid date");
const SERIES: [Series; 2] = [
    Series {
        code: "cdi",
        number: 12,
        first: NaiveDate::from_ymd_opt(1994, 7, 4).expect("valid date"),
    },
    Series {
        code: "ipca",
        number: 433,
        first: NaiveDate::from_ymd_opt(1994, 7, 1).expect("valid date"),
    },
];

const CLOSES: [Closes; 3] = [
    Closes {
        code: "ibovespa",
        name: "IBOVESPA",
        // b3 divided it by 10 on this day and did not adjust what came before
        first: NaiveDate::from_ymd_opt(1997, 3, 3).expect("valid date"),
    },
    Closes {
        code: "idiv",
        name: "IDIV",
        first: NaiveDate::from_ymd_opt(2005, 12, 29).expect("valid date"),
    },
    Closes {
        code: "ifix",
        name: "IFIX",
        first: NaiveDate::from_ymd_opt(2010, 12, 30).expect("valid date"),
    },
];

/// stores the CDI and IPCA points published since the latest stored ones
pub async fn update_rates(pool: &PgPool) -> Result<(), Error> {
    let client = history::client();
    let today = history::today();

    for Series { code, number, first } in SERIES {
        let latest = latest(pool, code).await?;
        let mut from = latest.and_then(|latest| latest.succ_opt()).unwrap_or(first);
        let mut added = 0;

        // oldest first, so that a failure leaves no gap behind the latest point
        while from <= today {
            let next = from + WINDOW;
            let until = next.pred_opt().expect("a day before").min(today);
            let url = format!(
                "{SOURCE}/bcdata.sgs.{number}/dados?formato=json&dataInicial={}&dataFinal={}",
                from.format("%d/%m/%Y"),
                until.format("%d/%m/%Y"),
            );
            let answer = history::with_retries(|| fetch(&client, &url))
                .await
                .map_err(|source| Error::Download { code, source })?;
            if let Some(answer) = answer {
                let points =
                    sgs::points(&answer).map_err(|source| Error::Answer { code, source })?;
                added += insert(pool, code, &points).await?;
            }
            from = next;
        }
        println!("{code}: {added} points added");
    }

    Ok(())
}

/// stores the index numbers of the IPCA published since the latest stored one, as the exact
/// ones say what the titles of the tesouro pay
pub async fn update_ipca_numbers(pool: &PgPool) -> Result<(), Error> {
    let next = latest(pool, IPCA_NUMBER)
        .await?
        .and_then(|latest| latest.checked_add_months(Months::new(1)))
        .unwrap_or(FIRST_IPCA_NUMBER);
    let last = reference_month(history::today());
    if next > last {
        return Ok(());
    }

    let url = format!("{IPCA_NUMBERS}/p/{}-{}", next.format("%Y%m"), last.format("%Y%m"));
    let client = history::client();
    let answer = history::with_retries(|| fetch(&client, &url))
        .await
        .map_err(|source| Error::Download { code: IPCA_NUMBER, source })?
        .unwrap_or_else(|| "[]".to_owned());
    let added = insert(pool, IPCA_NUMBER, &sidra::points(&answer)?).await?;
    println!("{IPCA_NUMBER}: {added} points added");

    Ok(())
}

/// stores the closes of B3's indices since the latest stored ones
pub async fn update_closes(pool: &PgPool) -> Result<(), Error> {
    let client = history::client();
    let today = history::today();

    for Closes { code, name, first } in CLOSES {
        let from = latest(pool, code).await?.and_then(|latest| latest.succ_opt()).unwrap_or(first);
        let mut added = 0;

        for year in from.year()..=today.year() {
            let query = json!({ "index": name, "language": "pt-br", "year": year.to_string() });
            let answer = b3::ask(&client, "indexStatisticsProxy/IndexCall/GetPortfolioDay", &query)
                .await
                .map_err(|source| Error::Download { code, source })?;
            let mut closes =
                b3_index::closes(&answer, year).map_err(|source| Error::Closes { code, source })?;
            closes.retain(|close| close.on >= from);
            added += insert(pool, code, &closes).await?;
        }
        println!("{code}: {added} closes added");
    }

    Ok(())
}

async fn latest(pool: &PgPool, code: &str) -> sqlx::Result<Option<NaiveDate>> {
    sqlx::query_scalar("select max(point_on) from index_point where code = $1")
        .bind(code)
        .fetch_one(pool)
        .await
}

/// `None` when the window has no points
/// an answer that is not JSON is an error, as Banco Central sends a page instead when it is down
async fn fetch(client: &Client, url: &str) -> Result<Option<String>, DownloadError> {
    let response = client.get(url).send().await?;
    if response.status() != StatusCode::NOT_FOUND {
        let answer = response.error_for_status()?.text().await?;
        serde_json::from_str::<IgnoredAny>(&answer)?;
        return Ok(Some(answer));
    }

    let not_found = response.error_for_status_ref().map(|_| ()).expect_err("a 404 is an error");
    match response.text().await?.contains(NO_POINTS) {
        true => Ok(None),
        false => Err(not_found.into()),
    }
}

async fn insert(pool: &PgPool, code: &str, points: &[Point]) -> sqlx::Result<u64> {
    let (days, values): (Vec<_>, Vec<_>) =
        points.iter().map(|point| (point.on, point.value)).unzip();

    let inserted = sqlx::query(
        "insert into index_point (code, point_on, value)
        select $1, * from unnest($2::date[], $3::numeric[])
        on conflict do nothing",
    )
    .bind(code)
    .bind(days)
    .bind(values)
    .execute(pool)
    .await?;

    Ok(inserted.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, routing::get};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn asks_again_when_the_answer_is_not_json() {
        let asked = Arc::new(AtomicUsize::new(0));
        let counter = asked.clone();
        let answer = get(async move || match counter.fetch_add(1, Ordering::Relaxed) {
            0 => "<html>unavailable</html>",
            _ => "[]",
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async { axum::serve(listener, Router::new().route("/", answer)).await });

        let client = Client::new();
        let answered = history::with_retries(|| fetch(&client, &url)).await.unwrap();
        assert_eq!(answered.as_deref(), Some("[]"));
        assert_eq!(asked.load(Ordering::Relaxed), 2);
    }
}
