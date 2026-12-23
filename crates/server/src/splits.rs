use crate::history::{self, DownloadError};
use base64::{Engine, engine::general_purpose::STANDARD};
use carcara_importers::supplement::{self, Kind};
use reqwest::{Client, header::USER_AGENT};
use sqlx::PgPool;
use std::time::Duration;
use tokio::time;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download the events of {company}: {source}")]
    Download { company: String, source: DownloadError },
    #[error("could not read the events of {company}: {source}")]
    Answer { company: String, source: supplement::Error },
}

const SOURCE: &str = "https://sistemaswebb3-listados.b3.com.br/listedCompaniesProxy/CompanyCall/GetListedSupplementCompany";
// b3 turns away clients that do not look like a browser
const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101 Firefox/140.0";
const PAUSE: Duration = Duration::from_millis(500);

/// stores the splits and reverse splits of every share that has been traded
pub async fn update(pool: &PgPool) -> Result<(), Error> {
    let traded: Vec<(i64, String)> = sqlx::query_as(
        "select id, ticker from asset
        where user_id is null and class = 'stock' and id in (select asset_id from trade)
        order by ticker",
    )
    .fetch_all(pool)
    .await?;
    let client = history::client();
    let today = history::today();

    for shares in traded.chunk_by(|(_, one), (_, other)| one[..4] == other[..4]) {
        let company = &shares[0].1[..4];
        let query = format!(r#"{{"issuingCompany":"{company}","language":"pt-br"}}"#);
        let url = format!("{SOURCE}/{}", STANDARD.encode(query));
        let answer = history::with_retries(|| fetch(&client, &url))
            .await
            .map_err(|source| Error::Download { company: company.to_owned(), source })?;

        if answer.is_empty() {
            println!("{company}: not listed by B3, skipped");
        } else {
            let splits = supplement::splits(&answer)
                .map_err(|source| Error::Answer { company: company.to_owned(), source })?;
            let mut added = 0;
            // announced splits wait, as positions apply every stored one
            for split in splits {
                let split = match split {
                    Ok(split) if split.ex_date <= today => split,
                    Ok(_) => continue,
                    Err(error) => {
                        eprintln!("{company}: {error}, skipped");
                        continue;
                    },
                };
                let number = split.ticker_number.to_string();
                let Some((asset_id, _)) = shares.iter().find(|(_, ticker)| ticker[4..] == number)
                else {
                    continue;
                };
                added += sqlx::query(
                    "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
                    values ($1, $2::corporate_event_kind, $3, $4, $5)
                    on conflict do nothing",
                )
                .bind(asset_id)
                .bind(kind_label(split.kind))
                .bind(split.ex_date)
                .bind(split.numerator)
                .bind(split.denominator)
                .execute(pool)
                .await?
                .rows_affected();
            }
            println!("{company}: {added} splits added");
        }

        time::sleep(PAUSE).await;
    }

    Ok(())
}

async fn fetch(client: &Client, url: &str) -> Result<String, DownloadError> {
    let response = client.get(url).header(USER_AGENT, BROWSER).send().await?;

    Ok(response.error_for_status()?.text().await?)
}

const fn kind_label<'k>(kind: Kind) -> &'k str {
    match kind {
        Kind::Split => "split",
        Kind::ReverseSplit => "reverse_split",
    }
}
