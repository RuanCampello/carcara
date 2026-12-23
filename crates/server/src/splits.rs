use crate::{
    b3, bonuses,
    history::{self, DownloadError},
};
use carcara_importers::supplement::{self, Kind};
use serde_json::json;
use sqlx::PgPool;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download the events of {company}: {source}")]
    Download { company: String, source: DownloadError },
    #[error("could not read the events of {company}: {source}")]
    Answer { company: String, source: supplement::Error },
    #[error(transparent)]
    Bonuses(#[from] bonuses::Error),
}

const METHOD: &str = "listedCompaniesProxy/CompanyCall/GetListedSupplementCompany";

/// stores the splits, reverse splits and bonuses of every share that has been traded,
/// then what the companies declared the bonuses to be worth, keeping CVM's files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let traded: Vec<(i64, String)> = sqlx::query_as(
        "select id, ticker from asset
        where user_id is null and class = 'stock' and id in (select asset_id from trade)
        order by ticker",
    )
    .fetch_all(pool)
    .await?;
    let client = history::client();
    let today = history::today();
    let mut cvm_codes = BTreeMap::new();

    for shares in traded.chunk_by(|(_, one), (_, other)| one[..4] == other[..4]) {
        let company = &shares[0].1[..4];
        let query = json!({ "issuingCompany": company, "language": "pt-br" });
        let answer = match b3::ask(&client, METHOD, &query).await {
            Ok(answer) => answer,
            Err(DownloadError::Empty) => {
                println!("{company}: B3 sent nothing, it does not list it or is failing, skipped");
                continue;
            },
            Err(source) => return Err(Error::Download { company: company.to_owned(), source }),
        };
        let unreadable = |source| Error::Answer { company: company.to_owned(), source };
        let splits = supplement::splits(&answer).map_err(unreadable)?;
        if let Some(code) = supplement::cvm_code(&answer).map_err(unreadable)? {
            cvm_codes.insert(company.to_owned(), code);
        }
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
                on conflict (asset_id, kind, ex_date) do update
                set numerator = excluded.numerator, denominator = excluded.denominator
                where (corporate_event.numerator, corporate_event.denominator)
                    is distinct from (excluded.numerator, excluded.denominator)",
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
        println!("{company}: {added} splits added or corrected");
    }

    Ok(bonuses::update(pool, &client, &cvm_codes, directory).await?)
}

const fn kind_label<'k>(kind: Kind) -> &'k str {
    match kind {
        Kind::Split => "split",
        Kind::ReverseSplit => "reverse_split",
        Kind::Bonus => "bonus",
    }
}
