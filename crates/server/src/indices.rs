use crate::history::{self, DownloadError};
use carcara_importers::sgs::{self, Point};
use chrono::{Months, NaiveDate};
use reqwest::{Client, StatusCode};
use sqlx::PgPool;

/// an index kept in `index_point`, taken from a Banco Central SGS series
struct Series {
    code: &'static str,
    number: u32,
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
}

const SOURCE: &str = "https://api.bcb.gov.br/dados/serie";
// what sgs says, along with a 404, of a window without points
const NO_POINTS: &str = "Value(s) not found";
// the longest window sgs answers for a daily series
const WINDOW: Months = Months::new(10 * 12);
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

/// stores the CDI and IPCA points published since the latest stored ones
pub async fn update(pool: &PgPool) -> Result<(), Error> {
    let client = history::client();
    let today = history::today();

    for Series { code, number, first } in SERIES {
        let latest: Option<NaiveDate> =
            sqlx::query_scalar("select max(point_on) from index_point where code = $1")
                .bind(code)
                .fetch_one(pool)
                .await?;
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

/// `None` when the window has no points
async fn fetch(client: &Client, url: &str) -> Result<Option<String>, DownloadError> {
    let response = client.get(url).send().await?;
    if response.status() != StatusCode::NOT_FOUND {
        return Ok(Some(response.error_for_status()?.text().await?));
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
