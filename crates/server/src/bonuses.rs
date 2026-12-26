use crate::cvm::{self, ReadError, Yearly};
use carcara_importers::cvm::{Bonus, Capital};
use chrono::{Datelike, NaiveDate};
use reqwest::Client;
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::BufReader,
    path::Path,
    time::Duration,
};
use zip::ZipArchive;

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
    form: Form,
    year: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Form {
    Yearly,
    Quarterly,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Reports(#[from] cvm::Error),
}

/// CVM did not publish the share counts of the companies before
const FIRST_YEAR: i32 = 2020;
/// companies still file and correct the reports of the last two years
const REFRESH: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// how many shares each unit bundles, as companies count and declare by share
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
        where kind = 'bonus' and unit_cost is null
            and asset.id in (select asset_id from trade)
            and ex_date >= make_date($1, 1, 1)
        order by ticker, ex_date",
    )
    .bind(FIRST_YEAR)
    .fetch_all(pool)
    .await?;
    let needed: BTreeSet<_> =
        bonuses.iter().flat_map(|bonus| Reports::around(bonus.ex_date)).collect();
    let wanted: Vec<_> = bonuses.iter().map(|bonus| bonus.cvm_code).collect();

    let mut capitals: BTreeMap<i32, Vec<Capital>> = BTreeMap::new();
    for reports in needed {
        let Some(file) = reports.file().download(client, directory).await? else {
            continue;
        };
        let codes = wanted.clone();
        for (code, quarters) in cvm::blocking(file, move |file| reports.read(file, &codes)).await? {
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

/// how many shares are in what trades as `ticker`, `None` for a unit that is not known
pub fn shares_in(ticker: &str) -> Option<u32> {
    match ticker.ends_with("11") {
        true => UNITS.iter().find(|(unit, _)| *unit == ticker).map(|(_, shares)| *shares),
        false => Some(1),
    }
}

impl Undeclared {
    fn unit_cost(&self, quarters: &[Capital]) -> Option<Decimal> {
        let shares = shares_in(&self.ticker)?;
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
    fn around(day: NaiveDate) -> impl Iterator<Item = Self> {
        let year = day.year();
        [
            Self { form: Form::Yearly, year: year - 1 },
            Self { form: Form::Quarterly, year },
            Self { form: Form::Yearly, year },
        ]
        .into_iter()
        .filter(|reports| reports.year >= FIRST_YEAR)
    }

    fn file(self) -> Yearly {
        let (form, prefix) = match self.form {
            Form::Quarterly => ("CIA_ABERTA/DOC/ITR", "itr_cia_aberta"),
            Form::Yearly => ("CIA_ABERTA/DOC/DFP", "dfp_cia_aberta"),
        };

        Yearly { form, prefix, year: self.year, refresh: REFRESH }
    }

    fn read(self, file: &Path, wanted: &[i32]) -> Result<BTreeMap<i32, Vec<Capital>>, ReadError> {
        let Yearly { prefix, .. } = self.file();
        let open = |table: &str| -> Result<_, ReadError> {
            let archive = ZipArchive::new(File::open(file)?)?;
            Ok((archive, format!("{prefix}_{table}_{}.csv", self.year)))
        };
        let (mut balances, balances_name) = open("BPP_ind")?;
        let (mut counts, counts_name) = open("composicao_capital")?;

        Ok(carcara_importers::cvm::capitals(
            BufReader::new(balances.by_name(&balances_name)?),
            BufReader::new(counts.by_name(&counts_name)?),
            wanted,
        )?)
    }
}
