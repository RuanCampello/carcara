use crate::history::{self, DownloadError};
use carcara_importers::cvm;
use chrono::{DateTime, Datelike, Utc};
use reqwest::Client;
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, BufReader},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{fs, task};
use zip::{ZipArchive, result::ZipError};

/// one of the files CVM publishes for each year
#[derive(Debug, Clone, Copy)]
pub struct Yearly {
    /// where it is under CVM's data, such as `CIA_ABERTA/DOC/FCA`
    pub form: &'static str,
    /// the name before the year
    pub prefix: &'static str,
    pub year: i32,
    /// how old the file of a year that still changes may be
    pub refresh: Duration,
}

/// the CNPJ of who owns each code, the four letters their tickers share
/// a code may have been of more than one over time
pub type Owners = BTreeMap<String, BTreeSet<String>>;

/// a ticker or just its code, and the CNPJ behind it
type Owned = (String, String);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("could not download {url}: {source}")]
    Download { url: String, source: DownloadError },
    #[error("could not read {}: {source}", file.display())]
    Read { file: PathBuf, source: ReadError },
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Zip(#[from] ZipError),
    #[error(transparent)]
    Cvm(#[from] cvm::Error),
}

const SOURCE: &str = "https://dados.cvm.gov.br/dados";
const DAILY: Duration = Duration::from_secs(20 * 60 * 60);
/// the forms of the companies did not ask for tickers before
const FIRST_COMPANIES: i32 = 2018;
const FIRST_FUNDS: i32 = 2016;

/// from the registration forms of the companies
pub async fn company_owners(client: &Client, directory: &Path) -> Result<Owners, Error> {
    let files = |year| Yearly {
        form: "CIA_ABERTA/DOC/FCA",
        prefix: "fca_cia_aberta",
        year,
        refresh: DAILY,
    };

    owners(client, directory, FIRST_COMPANIES, files, |file, year| {
        let mut archive = ZipArchive::new(File::open(file)?)?;
        let table = archive.by_name(&format!("fca_cia_aberta_valor_mobiliario_{year}.csv"))?;
        Ok(cvm::tickers(BufReader::new(table))?)
    })
    .await
}

/// from the monthly reports of the funds
pub async fn fund_owners(client: &Client, directory: &Path) -> Result<Owners, Error> {
    let files = |year| Yearly {
        form: "FII/DOC/INF_MENSAL",
        prefix: "inf_mensal_fii",
        year,
        refresh: DAILY,
    };

    owners(client, directory, FIRST_FUNDS, files, |file, year| {
        let mut archive = ZipArchive::new(File::open(file)?)?;
        let table = archive.by_name(&format!("inf_mensal_fii_geral_{year}.csv"))?;
        Ok(cvm::fund_codes(BufReader::new(table))?)
    })
    .await
}

async fn owners(
    client: &Client,
    directory: &Path,
    first: i32,
    files: impl Fn(i32) -> Yearly,
    read: fn(&Path, i32) -> Result<Vec<Owned>, ReadError>,
) -> Result<Owners, Error> {
    let mut owners = Owners::new();
    for year in first..=history::today().year() {
        let Some(file) = files(year).download(client, directory).await? else {
            continue;
        };
        for (ticker, owner) in blocking(file, move |file| read(file, year)).await? {
            if let Some(code) = ticker.get(..4) {
                owners.entry(code.to_owned()).or_default().insert(owner);
            }
        }
    }

    Ok(owners)
}

/// reads a file away from the threads that serve requests
pub async fn blocking<T: Send + 'static>(
    file: PathBuf,
    read: impl FnOnce(&Path) -> Result<T, ReadError> + Send + 'static,
) -> Result<T, Error> {
    task::spawn_blocking(move || read(&file).map_err(|source| Error::Read { file, source }))
        .await
        .expect("reading should not panic")
}

/// when a file on the disk was downloaded
pub async fn modified_at(file: &Path) -> Result<DateTime<Utc>, Error> {
    Ok(fs::metadata(file).await?.modified()?.into())
}

/// whether what is in a file is already in the database
pub async fn is_stored(
    pool: &PgPool,
    name: &str,
    modified_at: DateTime<Utc>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        // the database keeps less of the time than the disk
        "select exists (
            select from report_file
            where name = $1 and modified_at >= $2 - interval '1 second'
        )",
    )
    .bind(name)
    .bind(modified_at)
    .fetch_one(pool)
    .await
}

pub async fn mark(
    connection: &mut sqlx::PgConnection,
    name: &str,
    modified_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into report_file (name, modified_at) values ($1, $2)
        on conflict (name) do update set modified_at = excluded.modified_at",
    )
    .bind(name)
    .bind(modified_at)
    .execute(connection)
    .await?;
    Ok(())
}

impl Yearly {
    /// keeps the file in `directory`, and is `None` when the year has not been published yet
    pub async fn download(
        self,
        client: &Client,
        directory: &Path,
    ) -> Result<Option<PathBuf>, Error> {
        let Self { form, prefix, year, refresh } = self;
        let name = format!("{prefix}_{year}.zip");
        let file = directory.join(&name);
        if let Ok(metadata) = fs::metadata(&file).await {
            let is_final = year < history::today().year() - 1;
            if is_final || metadata.modified()?.elapsed().is_ok_and(|age| age < refresh) {
                return Ok(Some(file));
            }
        }

        fs::create_dir_all(directory).await?;
        let url = format!("{SOURCE}/{form}/DADOS/{name}");
        let partial = file.with_extension("part");
        match history::fetch_with_retries(client, &url, &partial).await {
            Ok(()) => {
                fs::rename(&partial, &file).await?;
                Ok(Some(file))
            },
            Err(source) if source.is_not_found() => Ok(None),
            Err(source) => Err(Error::Download { url, source }),
        }
    }
}
