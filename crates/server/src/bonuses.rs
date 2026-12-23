use crate::history::{self, DownloadError};
use carcara_importers::cvm::{self, Bonus, Capital};
use chrono::{Datelike, NaiveDate};
use reqwest::Client;
use rust_decimal::Decimal;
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

/// a bonus whose declared value is still unknown
#[derive(sqlx::FromRow)]
struct Undeclared {
    id: i64,
    ticker: String,
    cvm_code: i32,
    ex_date: NaiveDate,
    numerator: i32,
    denominator: i32,
    close: Decimal,
}

/// the quarterly (ITR) or the yearly (DFP) reports of every company in a year
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Reports {
    form: &'static str,
    year: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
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

const SOURCE: &str = "https://dados.cvm.gov.br/dados/CIA_ABERTA/DOC";
const FIRST_YEAR: i32 = 2011;
/// companies still file and correct the reports of the last two years
const REFRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// how many shares each unit bundles, as its bonus is declared by share
const UNITS: [(&str, u32); 9] = [
    ("ALUP11", 3),
    ("BPAC11", 3),
    ("BRBI11", 3),
    ("ENGI11", 5),
    ("IGTI11", 3),
    ("KLBN11", 5),
    ("SANB11", 2),
    ("SAPR11", 5),
    ("TAEE11", 3),
];

/// works out what the companies declared each bonus share to be worth, from their reports to CVM
pub async fn update(pool: &PgPool, client: &Client, directory: &Path) -> Result<(), Error> {
    let bonuses: Vec<Undeclared> = sqlx::query_as(
        "select corporate_event.id, ticker, cvm_code, ex_date, numerator, denominator, close
        from corporate_event
        join asset on asset.id = asset_id
        join issuer on code = left(ticker, 4) and cvm_code is not null
        join lateral (
            select close from quote
            where asset_id = asset.id and quoted_on < ex_date
            order by quoted_on desc
            limit 1
        ) before on true
        where kind = 'bonus' and unit_cost is null and ex_date >= make_date($1, 1, 1)
        order by ticker, ex_date",
    )
    .bind(FIRST_YEAR)
    .fetch_all(pool)
    .await?;
    let needed: BTreeSet<_> =
        bonuses.iter().flat_map(|bonus| Reports::around(bonus.ex_date)).collect();
    let wanted: Vec<_> = bonuses.iter().map(|bonus| bonus.cvm_code).collect();

    fs::create_dir_all(directory).await?;
    let mut capitals: BTreeMap<i32, Vec<Capital>> = BTreeMap::new();
    for reports in needed {
        let Some(file) = reports.download(client, directory).await? else {
            continue;
        };
        let codes = wanted.clone();
        let (file, read) = task::spawn_blocking(move || {
            let read = reports.read(&file, &codes);
            (file, read)
        })
        .await
        .expect("reading should not panic");
        for (code, quarters) in read.map_err(|source| Error::Read { file, source })? {
            capitals.entry(code).or_default().extend(quarters);
        }
    }
    for quarters in capitals.values_mut() {
        quarters.sort_by_key(|quarter| quarter.on);
    }

    for bonus in bonuses {
        let quarters = capitals.get(&bonus.cvm_code);
        let Some(unit_cost) = quarters.and_then(|quarters| bonus.unit_cost(quarters)) else {
            println!("{}: the value of the bonus of {} is unknown", bonus.ticker, bonus.ex_date);
            continue;
        };
        sqlx::query("update corporate_event set unit_cost = $1 where id = $2")
            .bind(unit_cost)
            .bind(bonus.id)
            .execute(pool)
            .await?;
        println!("{}: the bonus of {} was declared at {unit_cost}", bonus.ticker, bonus.ex_date);
    }

    Ok(())
}

impl Undeclared {
    fn unit_cost(&self, quarters: &[Capital]) -> Option<Decimal> {
        let shares = if self.ticker.ends_with("11") {
            UNITS.iter().find(|(unit, _)| *unit == self.ticker)?.1
        } else {
            1
        };
        let bonus = Bonus {
            ex_date: self.ex_date,
            numerator: self.numerator,
            denominator: self.denominator,
            close: self.close / Decimal::from(shares),
        };

        Some(bonus.unit_cost(quarters)? * Decimal::from(shares))
    }
}

impl Reports {
    fn around(day: NaiveDate) -> [Self; 3] {
        let year = day.year();
        [
            Self { form: "DFP", year: year - 1 },
            Self { form: "ITR", year },
            Self { form: "DFP", year },
        ]
    }

    /// `None` when the year has not been published yet
    async fn download(self, client: &Client, directory: &Path) -> Result<Option<PathBuf>, Error> {
        let Self { form, year } = self;
        let name = format!("{}_cia_aberta_{year}.zip", form.to_lowercase());
        let file = directory.join(&name);
        if let Ok(metadata) = fs::metadata(&file).await {
            let is_final = year < history::today().year() - 1;
            if is_final || metadata.modified()?.elapsed().is_ok_and(|age| age < REFRESH) {
                return Ok(Some(file));
            }
        }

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

    fn read(self, file: &Path, wanted: &[i32]) -> Result<BTreeMap<i32, Vec<Capital>>, ReadError> {
        let prefix = format!("{}_cia_aberta", self.form.to_lowercase());
        let open = |table: &str| -> Result<_, ReadError> {
            let archive = ZipArchive::new(File::open(file)?)?;
            Ok((archive, format!("{prefix}_{table}_{}.csv", self.year)))
        };
        let (mut balances, balances_name) = open("BPP_ind")?;
        let (mut counts, counts_name) = open("composicao_capital")?;

        Ok(cvm::capitals(
            BufReader::new(balances.by_name(&balances_name)?),
            BufReader::new(counts.by_name(&counts_name)?),
            wanted,
        )?)
    }
}
