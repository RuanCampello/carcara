use crate::{
    b3,
    cvm::{self, ReadError, Yearly},
    history::{self, DownloadError},
};
use carcara_importers::cvm::{
    companies::{self as forms, Capital, Distribution, Document, Shareholder},
    statements::{Scope, Statement, Statements, Table},
};
use chrono::{DateTime, Datelike, NaiveDate, Utc};
use reqwest::Client;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
    time::Duration,
};
use tokio::fs;
use zip::{ZipArchive, result::ZipError};

/// one kind of report every company files with CVM
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    /// DFP, the statements of a whole year
    Yearly,
    /// ITR, those of a year up to each quarter
    Quarterly,
    /// FRE, among other things who owns the company and who works there
    Reference,
    /// FCA, when it was founded
    Registration,
    /// IPE, the list of what it told its shareholders
    Notices,
}

/// what was read from a file, ready to be stored
enum Contents {
    Statements(Vec<Statement>),
    People {
        shareholders: BTreeMap<String, Vec<Shareholder>>,
        distributions: BTreeMap<String, Option<Distribution>>,
        employees: BTreeMap<String, i32>,
        capitals: BTreeMap<String, Option<Capital>>,
    },
    Foundations(BTreeMap<String, Option<NaiveDate>>),
    Notices(Vec<Document>),
}

/// the file of a form with its tables inside
struct OpenReport {
    prefix: &'static str,
    year: i32,
    archive: ZipArchive<BufReader<File>>,
}

/// a page of the companies b3 lists
#[derive(Deserialize)]
struct Listed {
    page: Page,
    results: Vec<ListedCompany>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    total_pages: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListedCompany {
    issuing_company: String,
    trading_name: String,
    cnpj: String,
    #[serde(rename = "codeCVM")]
    cvm_code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Classified {
    industry_classification: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Reports(#[from] cvm::Error),
    #[error("could not list the companies: {0}")]
    List(#[from] DownloadError),
    #[error("could not read the companies: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("could not ask the sector of {0} companies")]
    Unclassified(usize),
}

const LIST: &str = "listedCompaniesProxy/CompanyCall/GetInitialCompanies";
const DETAIL: &str = "listedCompaniesProxy/CompanyCall/GetDetail";
const PAGE_SIZE: u32 = 120;
/// after so many failures in a row b3 is taken to be down
const PATIENCE: usize = 3;
/// how far back the yearly statements go
const YEARS: i32 = 10;
/// enough for a few years of quarters
const QUARTERLY_YEARS: i32 = 2;
const DAILY: Duration = Duration::from_secs(20 * 60 * 60);
const WEEKLY: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// how many of each company are kept, the newest
const NOTICES: i64 = 12;
const TABLES: [(Table, &str); 5] = [
    (Table::Results, "DRE"),
    (Table::Assets, "BPA"),
    (Table::Liabilities, "BPP"),
    (Table::CashFlow, "DFC_MI"),
    (Table::CashFlow, "DFC_MD"),
];

/// stores who is behind every stock that trades, their statements and what they tell shareholders,
/// keeping CVM's files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let client = history::client();
    list(pool, &client).await?;

    let this_year = history::today().year();
    let mut reports = Vec::new();
    // the fiscal year of some ends before december
    reports.extend((this_year - YEARS..=this_year).map(|year| (Form::Yearly, year)));
    reports.extend((this_year - QUARTERLY_YEARS..=this_year).map(|year| (Form::Quarterly, year)));
    // the ones of a new year only start to come in after some weeks
    for form in [Form::Reference, Form::Registration, Form::Notices] {
        reports.extend([this_year - 1, this_year].map(|year| (form, year)));
    }
    for (form, year) in reports {
        form.update(pool, &client, directory, year).await?;
    }

    classify(pool, &client).await
}

/// the companies of the stocks that trade, asked again only when there is a new one
async fn list(pool: &PgPool, client: &Client) -> Result<(), Error> {
    let missing: Vec<String> = sqlx::query_scalar(
        "select distinct left(ticker, 4)
        from asset
        where user_id is null and class = 'stock' and ticker is not null
            and exists (
                select from quote
                where asset_id = asset.id and quoted_on > current_date - 30
            )
            and not exists (select from company where code = left(ticker, 4))
            and not exists (
                select from report_file
                where name = 'companies' and modified_at > now() - interval '20 hours'
            )",
    )
    .fetch_all(pool)
    .await?;
    if missing.is_empty() {
        return Ok(());
    }

    let missing: HashSet<_> = missing.into_iter().collect();
    let mut found = Vec::new();
    let mut page = 1;
    loop {
        let query = json!({ "language": "pt-br", "pageNumber": page, "pageSize": PAGE_SIZE });
        let listed: Listed = serde_json::from_str(&b3::ask(client, LIST, &query).await?)?;
        found.extend(
            listed
                .results
                .into_iter()
                .filter(|company| missing.contains(&company.issuing_company)),
        );
        if page >= listed.page.total_pages {
            break;
        }
        page += 1;
    }

    let mut transaction = pool.begin().await?;
    for company in &found {
        let (Some(cnpj), Ok(cvm_code)) =
            (punctuated(&company.cnpj), company.cvm_code.parse::<i32>())
        else {
            continue;
        };
        // a company may take over the ticker of another
        sqlx::query("delete from company where code = $1 and cnpj <> $2")
            .bind(&company.issuing_company)
            .bind(&cnpj)
            .execute(&mut *transaction)
            .await?;
        sqlx::query(
            "insert into company (code, cnpj, cvm_code, name) values ($1, $2, $3, $4)
            on conflict (cnpj) do update
            set code = excluded.code, cvm_code = excluded.cvm_code, name = excluded.name",
        )
        .bind(&company.issuing_company)
        .bind(&cnpj)
        .bind(cvm_code)
        .bind(company.trading_name.trim())
        .execute(&mut *transaction)
        .await?;
    }
    // what was already read has to be read again for the new ones
    if !found.is_empty() {
        sqlx::query("delete from report_file").execute(&mut *transaction).await?;
    }
    mark(&mut transaction, "companies", Utc::now()).await?;
    transaction.commit().await?;
    println!("companies: {} added", found.len());

    Ok(())
}

/// as CVM writes it, such as 84.429.695/0001-11
fn punctuated(cnpj: &str) -> Option<String> {
    let cnpj = format!("{cnpj:0>14}");
    let part = |range| cnpj.get(range);
    (cnpj.len() == 14).then(|| {
        Some(format!(
            "{}.{}.{}/{}-{}",
            part(0..2)?,
            part(2..5)?,
            part(5..8)?,
            part(8..12)?,
            part(12..14)?
        ))
    })?
}

async fn mark(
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

/// asks b3 the sector of each company that has none yet
async fn classify(pool: &PgPool, client: &Client) -> Result<(), Error> {
    // the ones someone trades first
    let companies: Vec<(String, i32)> = sqlx::query_as(
        "select code, cvm_code from company
        where sector is null
        order by not exists (
            select from trade join asset on asset.id = trade.asset_id
            where asset.class = 'stock' and left(asset.ticker, 4) = company.code
        ), code",
    )
    .fetch_all(pool)
    .await?;
    let mut unclassified = 0;
    let mut in_a_row = 0;

    for (index, (code, cvm_code)) in companies.iter().enumerate() {
        let query = json!({ "codeCVM": cvm_code.to_string(), "language": "pt-br" });
        let answer = b3::ask(client, DETAIL, &query).await.map_err(Error::from);
        match answer.and_then(|answer| Ok(serde_json::from_str::<Classified>(&answer)?)) {
            Ok(Classified { industry_classification }) => {
                in_a_row = 0;
                let [sector, subsector, segment] =
                    classification(industry_classification.as_deref().unwrap_or_default());
                sqlx::query(
                    "update company set sector = $2, subsector = $3, segment = $4 where code = $1",
                )
                .bind(code)
                .bind(sector.unwrap_or_default())
                .bind(subsector)
                .bind(segment)
                .execute(pool)
                .await?;
            },
            Err(error) => {
                eprintln!("{code}: {error}, skipped");
                unclassified += 1;
                in_a_row += 1;
            },
        }
        if in_a_row == PATIENCE {
            unclassified += companies.len() - index - 1;
            break;
        }
    }

    match unclassified {
        0 => Ok(()),
        _ => Err(Error::Unclassified(unclassified)),
    }
}

/// b3 writes a full stop where there should be a comma, as in `Petróleo. Gás e Biocombustíveis`
fn classification(text: &str) -> [Option<String>; 3] {
    let mut levels = text
        .split(" / ")
        .map(|level| level.replace(" . ", ", ").replace(". ", ", ").trim().to_owned())
        .filter(|level| !level.is_empty());
    [levels.next(), levels.next(), levels.next()]
}

impl Form {
    fn file(self, year: i32) -> Yearly {
        let (form, prefix, refresh) = match self {
            Self::Yearly => ("CIA_ABERTA/DOC/DFP", "dfp_cia_aberta", WEEKLY),
            Self::Quarterly => ("CIA_ABERTA/DOC/ITR", "itr_cia_aberta", WEEKLY),
            Self::Reference => ("CIA_ABERTA/DOC/FRE", "fre_cia_aberta", WEEKLY),
            Self::Registration => ("CIA_ABERTA/DOC/FCA", "fca_cia_aberta", DAILY),
            Self::Notices => ("CIA_ABERTA/DOC/IPE", "ipe_cia_aberta", DAILY),
        };
        Yearly { form, prefix, year, refresh }
    }

    async fn update(
        self,
        pool: &PgPool,
        client: &Client,
        directory: &Path,
        year: i32,
    ) -> Result<(), Error> {
        let Some(file) = self.file(year).download(client, directory).await? else {
            return Ok(());
        };
        let modified_at = fs::metadata(&file).await.and_then(|file| file.modified());
        let modified_at = DateTime::<Utc>::from(modified_at.map_err(cvm::Error::from)?);
        let name = format!("{}_{year}", self.file(year).prefix);
        let is_stored: bool = sqlx::query_scalar(
            // the database keeps less of the time than the disk
            "select exists (
                select from report_file
                where name = $1 and modified_at >= $2 - interval '1 second'
            )",
        )
        .bind(&name)
        .bind(modified_at)
        .fetch_one(pool)
        .await?;
        if is_stored {
            return Ok(());
        }

        let contents = cvm::blocking(file, move |file| self.read(file, year)).await?;
        let mut transaction = pool.begin().await?;
        contents.store(&mut transaction).await?;
        mark(&mut transaction, &name, modified_at).await?;
        transaction.commit().await?;
        println!("{name}: stored");
        Ok(())
    }

    fn read(self, file: &Path, year: i32) -> Result<Contents, ReadError> {
        let mut report = OpenReport {
            prefix: self.file(year).prefix,
            year,
            archive: ZipArchive::new(BufReader::new(File::open(file)?))?,
        };

        match self {
            Self::Yearly | Self::Quarterly => report.statements(),
            Self::Reference => {
                let shareholders = forms::shareholders(report.table("_posicao_acionaria")?)?;
                let distributions = forms::distributions(report.table("_distribuicao_capital")?)?;
                let employees = forms::employees(report.table("_empregado_posicao_local")?)?;
                let archive = File::open(file)?;
                let mut other = OpenReport {
                    prefix: report.prefix,
                    year,
                    archive: ZipArchive::new(BufReader::new(archive))?,
                };
                let capitals = forms::capitals(other.table("")?, report.table("_capital_social")?)?;
                Ok(Contents::People { shareholders, distributions, employees, capitals })
            },
            Self::Registration => {
                Ok(Contents::Foundations(forms::foundations(report.table("_geral")?)?))
            },
            Self::Notices => Ok(Contents::Notices(forms::documents(report.table("")?)?)),
        }
    }
}

impl OpenReport {
    /// the main table has no name of its own
    fn table(&mut self, name: &str) -> Result<impl BufRead + use<'_>, ReadError> {
        let Self { prefix, year, archive } = self;
        Ok(BufReader::new(archive.by_name(&format!("{prefix}{name}_{year}.csv"))?))
    }

    fn statements(&mut self) -> Result<Contents, ReadError> {
        let mut statements = Statements::default();
        for (scope, suffix) in [(Scope::Consolidated, "con"), (Scope::Individual, "ind")] {
            for (table, name) in TABLES {
                let file = self.table(&format!("_{name}_{suffix}"))?;
                statements.read(table, scope, file)?;
            }
        }
        match self.table("_composicao_capital") {
            Ok(shares) => statements.read_shares(shares)?,
            // it was not published before 2020
            Err(ReadError::Zip(ZipError::FileNotFound)) => {},
            Err(error) => return Err(error),
        }

        Ok(Contents::Statements(statements.finish()))
    }
}

impl Contents {
    async fn store(self, connection: &mut sqlx::PgConnection) -> sqlx::Result<()> {
        match self {
            Self::Statements(statements) => {
                let rows: Vec<_> = statements.iter().map(row).collect();
                store(connection, include_str!("store_statements.sql"), rows).await
            },
            Self::People { shareholders, distributions, employees, capitals } => {
                let holders = shareholders.iter().flat_map(|(cnpj, holders)| {
                    holders.iter().map(
                        move |Shareholder { name, percent }| json!({ "cnpj": cnpj, "name": name, "percent": percent }),
                    )
                });
                store(connection, include_str!("store_shareholders.sql"), holders.collect())
                    .await?;

                let people = distributions.iter().map(|(cnpj, distribution)| {
                    let employees = employees.get(cnpj).filter(|count| **count > 0);
                    // a company that left the table empty told nothing about any of them
                    let counted = distribution.filter(|shares| shares.investors > 0);
                    json!({
                        "cnpj": cnpj,
                        "employees": employees,
                        "investors": counted.map(|shares| shares.investors),
                        "corporate_investors": counted.map(|shares| shares.corporate_investors),
                        "institutional_investors": counted.map(|shares| shares.institutional_investors),
                        "free_float": distribution.map(|shares| shares.free_float),
                    })
                });
                store(
                    connection,
                    "update company
                    set employees = new.employees, investors = new.investors,
                        corporate_investors = new.corporate_investors,
                        institutional_investors = new.institutional_investors,
                        free_float = new.free_float
                    from jsonb_populate_recordset(null::company, $1::jsonb) new
                    where left(company.cnpj, 10) = left(new.cnpj, 10)",
                    people.collect(),
                )
                .await?;

                let capitals = capitals.iter().filter_map(|(cnpj, capital)| {
                    let capital = capital.as_ref()?;
                    Some(json!({
                        "cnpj": cnpj,
                        "common_shares": capital.common,
                        "preferred_shares": capital.preferred,
                        "capital_approved_on": capital.approved_on,
                        "capital_told_on": capital.told_on,
                    }))
                });
                store(
                    connection,
                    "update company
                    set common_shares = new.common_shares, preferred_shares = new.preferred_shares,
                        capital_approved_on = new.capital_approved_on,
                        capital_told_on = new.capital_told_on
                    from jsonb_populate_recordset(null::company, $1::jsonb) new
                    where left(company.cnpj, 10) = left(new.cnpj, 10)
                        and new.capital_told_on
                            >= coalesce(company.capital_told_on, new.capital_told_on)",
                    capitals.collect(),
                )
                .await
            },
            Self::Foundations(foundations) => {
                let rows = foundations
                    .iter()
                    .map(|(cnpj, founded_on)| json!({ "cnpj": cnpj, "founded_on": founded_on }));
                store(
                    connection,
                    "update company set founded_on = new.founded_on
                    from jsonb_populate_recordset(null::company, $1::jsonb) new
                    where left(company.cnpj, 10) = left(new.cnpj, 10) and new.founded_on is not null",
                    rows.collect(),
                )
                .await
            },
            Self::Notices(documents) => {
                let rows = documents.iter().map(|document| {
                    json!({
                        "cnpj": document.cnpj,
                        "url": document.url,
                        "delivered_on": document.delivered_on,
                        "subject": document.subject,
                    })
                });
                store(connection, include_str!("store_documents.sql"), rows.collect()).await?;
                sqlx::query(
                    "delete from company_document
                    using (
                        select code, url,
                            row_number() over (partition by code order by delivered_on desc, url desc)
                        from company_document
                    ) ranked
                    where company_document.code = ranked.code and company_document.url = ranked.url
                        and row_number > $1",
                )
                .bind(NOTICES)
                .execute(connection)
                .await?;
                Ok(())
            },
        }
    }
}

/// `query` takes the rows as json, from every company of brazil, and keeps those of the listed ones
async fn store(
    connection: &mut sqlx::PgConnection,
    query: &'static str,
    rows: Vec<Value>,
) -> sqlx::Result<()> {
    sqlx::query(query)
        .bind(Value::from(rows).to_string())
        .execute(connection)
        .await?;
    Ok(())
}

fn row(statement: &Statement) -> Value {
    let shares = |of: fn(&carcara_importers::cvm::statements::Shares) -> Decimal| {
        statement.shares.as_ref().map(of)
    };
    json!({
        "cnpj": statement.cnpj,
        "starts_on": statement.starts_on,
        "ends_on": statement.ends_on,
        "is_bank": statement.is_bank,
        "revenue": statement.revenue,
        "gross_profit": statement.gross_profit,
        "ebit": statement.ebit,
        "profit": statement.profit,
        "depreciation": statement.depreciation,
        "operating_cash": statement.operating_cash,
        "investment": statement.investment,
        "assets": statement.assets,
        "current_assets": statement.current_assets,
        "current_liabilities": statement.current_liabilities,
        "cash": statement.cash,
        "debt": statement.debt,
        "equity": statement.equity,
        "common_shares": shares(|shares| shares.common),
        "preferred_shares": shares(|shares| shares.preferred),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_the_cnpj_as_cvm_does() {
        assert_eq!(punctuated("84429695000111").as_deref(), Some("84.429.695/0001-11"));
        // b3 drops the zeros in front
        assert_eq!(punctuated("191").as_deref(), Some("00.000.000/0001-91"));
        assert_eq!(punctuated("844296950001112"), None);
    }

    #[test]
    fn splits_the_levels_of_a_sector() {
        let levels = classification(
            "Bens Industriais / Máquinas e Equipamentos / Motores . Compressores e Outros",
        );
        assert_eq!(
            levels.map(Option::unwrap),
            ["Bens Industriais", "Máquinas e Equipamentos", "Motores, Compressores e Outros"]
        );
        let [oil, ..] = classification("Petróleo. Gás e Biocombustíveis / Exploração");
        assert_eq!(oil.as_deref(), Some("Petróleo, Gás e Biocombustíveis"));
        assert_eq!(classification(""), [None, None, None]);
    }
}
