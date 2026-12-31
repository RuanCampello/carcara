use crate::history::{self, DownloadError};
use base64::{Engine, prelude::BASE64_STANDARD};
use carcara_importers::fund_reports::{self, Vacancy};
use reqwest::Client;
use sqlx::PgPool;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
use tokio::{fs, task, time};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not run pdftotext, which comes with poppler: {0}")]
    MissingReader(io::Error),
    #[error("could not check {0} funds or reports")]
    Unchecked(usize),
}

/// why one fund or report was left for later
#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("unreadable list: {0}")]
    List(#[from] serde_json::Error),
    #[error("unreadable file: {0}")]
    File(#[from] base64::DecodeError),
}

const SITE: &str = "https://fnet.bmfbovespa.com.br/fnet/publico";
/// the reports, with the ones of the managers among them
const REPORTS: &str = "tipoFundo=1&idCategoriaDocumento=7&idTipoDocumento=0&idEspecieDocumento=0";
/// a year and what came out of order
const PAGE_SIZE: usize = 40;
/// how far back the vacancy goes
const HISTORY_DAYS: i32 = 400;
/// after so many reports without a vacancy that can be read, the older ones of a fund are left alone
const TRIES: i64 = 2;
const PAUSE: Duration = Duration::from_millis(250);
/// what is left waits for the next update
const TIME: Duration = Duration::from_secs(8 * 60);
const PATIENCE: usize = 3;

/// stores the vacancy that the managers of the funds with buildings tell each month,
/// using `directory` for the files while they are read
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let started = Instant::now();
    Command::new("pdftotext").arg("-v").output().map_err(Error::MissingReader)?;

    let client = history::client();
    let mut unchecked = 0;
    let mut in_a_row = 0;

    let funds: Vec<(String, String)> = sqlx::query_as(
        "select fund.code, fund.cnpj
        from fund
        join lateral (
            select bool_or(asset.id in (select asset_id from trade)) as is_traded,
                sum(volume) as volume
            from asset
            join quote on quote.asset_id = asset.id and quoted_on > current_date - 30
            where user_id is null and class = 'fii' and left(ticker, 4) = fund.code
        ) traded on volume > 0
        where (assets ->> 'buildings')::float8 > 0
            and coalesce(reports_listed_at < now() - interval '5 days', true)
        order by is_traded desc, volume desc",
    )
    .fetch_all(pool)
    .await?;
    for (code, cnpj) in funds {
        // the rest of the time is for reading them
        if started.elapsed() > TIME / 2 || in_a_row == PATIENCE {
            break;
        }
        match list(pool, &client, &code, &cnpj).await {
            Ok(()) => in_a_row = 0,
            Err(error) => {
                eprintln!("{code}: {error}, skipped");
                unchecked += 1;
                in_a_row += 1;
            },
        }
    }

    // the last month of every fund comes before the older ones of any
    let queue: Vec<(i64, String)> = sqlx::query_as(
        "select report.id, code
        from (
            select id, code, read_at, month, row_number() over (partition by code order by month desc),
                count(read_at) over fund >= $1 and
                    count(coalesce(physical_vacancy, financial_vacancy)) over fund = 0 as is_hopeless
            from fund_report
            window fund as (partition by code)
        ) report
        where read_at is null and month > current_date - $2
            and (row_number = 1 or not is_hopeless)
        order by row_number, code not in (
            select left(ticker, 4) from trade join asset on asset.id = asset_id where class = 'fii'
        ), code",
    )
    .bind(TRIES)
    .bind(HISTORY_DAYS)
    .fetch_all(pool)
    .await?;
    let mut read = 0;
    in_a_row = 0;
    let mut tries: HashMap<String, i64> = HashMap::new();
    for (id, code) in queue {
        if started.elapsed() > TIME || in_a_row == PATIENCE {
            break;
        }
        // its layout is one that can not be read
        if tries.get(&code).is_some_and(|tries| *tries >= TRIES) {
            continue;
        }
        match check(pool, &client, directory, id).await {
            Ok(vacancy) => {
                read += 1;
                in_a_row = 0;
                match vacancy {
                    Vacancy { physical: None, financial: None } => {
                        *tries.entry(code).or_default() += 1;
                    },
                    _ => drop(tries.insert(code, i64::MIN)),
                }
            },
            Err(error) => {
                eprintln!("report {id}: {error}, skipped");
                unchecked += 1;
                in_a_row += 1;
            },
        }
    }
    println!("fund reports: {read} read");

    if unchecked > 0 {
        Err(Error::Unchecked(unchecked))
    } else {
        Ok(())
    }
}

/// keeps the last report of each month
async fn list(pool: &PgPool, client: &Client, code: &str, cnpj: &str) -> Result<(), CheckError> {
    let cnpj: String = cnpj.chars().filter(char::is_ascii_digit).collect();
    let url = format!(
        "{SITE}/pesquisarGerenciadorDocumentosDados?d=0&s=0&l={PAGE_SIZE}\
        &o%5B0%5D%5BdataEntrega%5D=desc&cnpjFundo={cnpj}&{REPORTS}"
    );
    let mut reports = fund_reports::reports(&String::from_utf8_lossy(&fetch(client, &url).await?))?;
    reports.dedup_by_key(|report| report.month);

    let (ids, months): (Vec<_>, Vec<_>) =
        reports.iter().map(|report| (report.id, report.month)).unzip();
    let mut transaction = pool.begin().await?;
    sqlx::query(
        "delete from fund_report using unnest($2::bigint[], $3::date[]) as new (id, month)
        where code = $1 and fund_report.month = new.month and fund_report.id <> new.id",
    )
    .bind(code)
    .bind(&ids)
    .bind(&months)
    .execute(&mut *transaction)
    .await?;
    sqlx::query(
        "insert into fund_report (id, code, month)
        select id, $1, month from unnest($2::bigint[], $3::date[]) as new (id, month)
        on conflict (id) do nothing",
    )
    .bind(code)
    .bind(&ids)
    .bind(&months)
    .execute(&mut *transaction)
    .await?;
    sqlx::query("update fund set reports_listed_at = now() where code = $1")
        .bind(code)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

async fn check(
    pool: &PgPool,
    client: &Client,
    directory: &Path,
    id: i64,
) -> Result<Vacancy, CheckError> {
    let answer = fetch(client, &format!("{SITE}/downloadDocumento?id={id}")).await?;
    // the site sends the same document either way
    let document = match answer.starts_with(b"%PDF") {
        true => answer,
        false => BASE64_STANDARD.decode(unquoted(&answer))?,
    };
    let file = directory.join(format!("report_{id}.pdf"));
    fs::create_dir_all(directory).await?;
    fs::write(&file, document).await?;
    let text = text(file.clone()).await;
    fs::remove_file(&file).await?;

    let vacancy = fund_reports::vacancy(&text?);
    sqlx::query(
        "update fund_report
        set read_at = now(), physical_vacancy = $2::float8, financial_vacancy = $3::float8
        where id = $1",
    )
    .bind(id)
    .bind(vacancy.physical)
    .bind(vacancy.financial)
    .execute(pool)
    .await?;
    Ok(vacancy)
}

fn unquoted(answer: &[u8]) -> &[u8] {
    let answer = answer.trim_ascii();
    answer
        .strip_prefix(b"\"")
        .and_then(|answer| answer.strip_suffix(b"\""))
        .unwrap_or(answer)
}

/// empty when the pages are pictures
async fn text(file: PathBuf) -> io::Result<String> {
    let output =
        task::spawn_blocking(move || Command::new("pdftotext").arg(file).arg("-").output())
            .await
            .expect("reading should not panic")?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

async fn fetch(client: &Client, url: &str) -> Result<Vec<u8>, DownloadError> {
    history::with_retries(|| async {
        time::sleep(PAUSE).await;
        Ok(client.get(url).send().await?.error_for_status()?.bytes().await?.into())
    })
    .await
}
