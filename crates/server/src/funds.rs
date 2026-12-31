use crate::{
    companies::store,
    cvm::{self, ReadError, Yearly},
    history,
};
use carcara_importers::cvm::{
    certificates::Certificates,
    funds::{self as reports, Assets, Fund, Month, Quarter, Quarters},
};
use chrono::{DateTime, Datelike, Days, NaiveDate, Utc};
use reqwest::Client;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    time::Duration,
};
use zip::ZipArchive;

/// a file of CVM with its tables inside
struct OpenFile {
    prefix: &'static str,
    year: i32,
    archive: ZipArchive<BufReader<File>>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Reports(#[from] cvm::Error),
}

const MONTHLY: &str = "inf_mensal_fii";
const QUARTERLY: &str = "inf_trimestral_fii";
const CERTIFICATES: &str = "inf_mensal_cri";
const FIRST_YEAR: i32 = 2016;
/// enough for a few years of buildings
const QUARTERLY_YEARS: i32 = 2;
/// a certificate that is not told about for longer than this has ended
const ENDED: Days = Days::new(540);
const DAILY: Duration = Duration::from_secs(20 * 60 * 60);
const WEEKLY: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// stores what the funds that trade report to CVM and the certificates they hold,
/// keeping the files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let client = history::client();
    let this_year = history::today().year();

    for year in FIRST_YEAR..=this_year {
        let file = Yearly {
            form: "FII/DOC/INF_MENSAL",
            prefix: MONTHLY,
            year,
            refresh: DAILY,
        };
        let Some((file, modified_at)) = unread(pool, &client, directory, file).await? else {
            continue;
        };
        let (funds, months, assets) =
            cvm::blocking(file, move |file| read_months(file, year)).await?;
        let mut transaction = pool.begin().await?;
        store_months(&mut transaction, &funds, &months, &assets).await?;
        cvm::mark(&mut transaction, &format!("{MONTHLY}_{year}"), modified_at).await?;
        transaction.commit().await?;
        println!("{MONTHLY}_{year}: stored");
    }

    for year in this_year - QUARTERLY_YEARS..=this_year {
        let file = Yearly {
            form: "FII/DOC/INF_TRIMESTRAL",
            prefix: QUARTERLY,
            year,
            refresh: DAILY,
        };
        let Some((file, modified_at)) = unread(pool, &client, directory, file).await? else {
            continue;
        };
        let quarters = cvm::blocking(file, move |file| read_quarters(file, year)).await?;
        let mut transaction = pool.begin().await?;
        store_quarters(&mut transaction, &quarters).await?;
        cvm::mark(&mut transaction, &format!("{QUARTERLY}_{year}"), modified_at).await?;
        transaction.commit().await?;
        println!("{QUARTERLY}_{year}: stored");
    }

    update_certificates(pool, &client, directory, this_year).await
}

/// the file of a year, unless the database already has what is in it
async fn unread(
    pool: &PgPool,
    client: &Client,
    directory: &Path,
    file: Yearly,
) -> Result<Option<(PathBuf, DateTime<Utc>)>, Error> {
    let name = format!("{}_{}", file.prefix, file.year);
    let Some(file) = file.download(client, directory).await? else {
        return Ok(None);
    };
    let modified_at = cvm::modified_at(&file).await?;
    let is_stored = cvm::is_stored(pool, &name, modified_at).await?;
    Ok((!is_stored).then_some((file, modified_at)))
}

/// the files are read together, as an old certificate is only in the one of the year it ended
async fn update_certificates(
    pool: &PgPool,
    client: &Client,
    directory: &Path,
    this_year: i32,
) -> Result<(), Error> {
    let mut files = Vec::new();
    let mut changed_at = DateTime::<Utc>::MIN_UTC;
    for year in [this_year - 1, this_year] {
        let file = Yearly {
            form: "SECURIT/DOC/INF_MENSAL_CRI",
            prefix: CERTIFICATES,
            year,
            refresh: WEEKLY,
        };
        if let Some(file) = file.download(client, directory).await? {
            changed_at = changed_at.max(cvm::modified_at(&file).await?);
            files.push((file, year));
        }
    }
    let Some((last, _)) = files.last().cloned() else {
        return Ok(());
    };
    if cvm::is_stored(pool, CERTIFICATES, changed_at).await? {
        return Ok(());
    }

    let since = history::today() - ENDED;
    let certificates = cvm::blocking(last, move |_| read_certificates(&files, since)).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("delete from certificate").execute(&mut *transaction).await?;
    store(
        &mut transaction,
        "insert into certificate (cetip, issuer_cnpj, issue, series, details)
        select detail ->> 'cetip', detail ->> 'issuer_cnpj', detail ->> 'issue',
            detail ->> 'series', detail
        from jsonb_array_elements($1::jsonb) detail",
        certificates,
    )
    .await?;
    cvm::mark(&mut transaction, CERTIFICATES, changed_at).await?;
    transaction.commit().await?;
    println!("{CERTIFICATES}: stored");
    Ok(())
}

type Months = (Vec<Fund>, Vec<Month>, BTreeMap<String, Assets>);

fn read_months(file: &Path, year: i32) -> Result<Months, ReadError> {
    let mut file = OpenFile::open(file, MONTHLY, year)?;
    let funds = reports::funds(file.table("geral")?)?;
    let months = reports::months(file.table("complemento")?)?;
    // only where the money is now is shown, and the older files have other columns
    let assets = match year >= history::today().year() - 1 {
        true => reports::assets(file.table("ativo_passivo")?)?,
        false => BTreeMap::new(),
    };
    Ok((funds, months, assets))
}

fn read_quarters(file: &Path, year: i32) -> Result<Vec<Quarter>, ReadError> {
    let mut file = OpenFile::open(file, QUARTERLY, year)?;
    let mut quarters = Quarters::default();
    quarters.read_buildings(file.table("imovel")?)?;
    quarters.read_tenants(file.table("imovel_renda_acabado_inquilino")?)?;
    quarters.read_leases(file.table("complemento")?)?;
    quarters.read_papers(file.table("ativo")?)?;
    quarters.read_deals(false, file.table("aquisicao_imovel")?)?;
    quarters.read_deals(true, file.table("alienacao_imovel")?)?;
    quarters.read_results(file.table("resultado_contabil_financeiro")?)?;
    Ok(quarters.finish())
}

fn read_certificates(files: &[(PathBuf, i32)], since: NaiveDate) -> Result<Vec<Value>, ReadError> {
    let mut certificates = Certificates::default();
    for (file, year) in files {
        let mut file = OpenFile::open(file, CERTIFICATES, *year)?;
        certificates.read_issues(file.table("geral")?)?;
        certificates.read_credits(file.table("creditos")?)?;
        certificates.read_series(file.table("classe")?)?;
    }
    Ok(certificates
        .finish(since)
        .iter()
        .map(|certificate| json!(certificate))
        .collect())
}

/// from the oldest year to the newest, so that what is told last about a fund is what stays
/// a fund that changes its ticker still tells CVM the old one
async fn current_codes(
    connection: &mut sqlx::PgConnection,
) -> sqlx::Result<HashMap<String, String>> {
    let codes: Vec<(String, String)> = sqlx::query_as(
        "select distinct on (left(former.ticker, 4)) left(former.ticker, 4), left(asset.ticker, 4)
        from former_ticker former
        join asset on asset.id = asset_id and class = 'fii'
        where not exists (
            select from asset taken
            where user_id is null and class = 'fii' and left(taken.ticker, 4) = left(former.ticker, 4)
        )
        order by left(former.ticker, 4), until desc",
    )
    .fetch_all(connection)
    .await?;
    Ok(codes.into_iter().collect())
}

async fn store_months(
    connection: &mut sqlx::PgConnection,
    funds: &[Fund],
    months: &[Month],
    assets: &BTreeMap<String, Assets>,
) -> sqlx::Result<()> {
    let codes = current_codes(connection).await?;
    let funds = funds.iter().map(|fund| {
        let mut row = json!(fund);
        if let Some(code) = codes.get(&fund.code) {
            row["code"] = json!(code);
        }
        row["assets"] = json!(assets.get(&fund.cnpj));
        row
    });
    let funds = funds.collect::<Vec<_>>();
    store(
        connection,
        "update fund set code = new.code
        from jsonb_populate_recordset(null::fund, $1::jsonb) new
        where new.cnpj = fund.cnpj and new.code <> fund.code
            and new.reported_on >= fund.reported_on
            and new.code not in (select code from fund)
            and new.code in (select left(ticker, 4) from asset where class = 'fii')",
        funds.clone(),
    )
    .await?;
    store(
        connection,
        // a code may pass from one fund to another
        "delete from fund using jsonb_populate_recordset(null::fund, $1::jsonb) new
        where new.reported_on >= fund.reported_on
            and (new.code = fund.code) <> (new.cnpj = fund.cnpj)",
        funds.clone(),
    )
    .await?;
    store(
        connection,
        "insert into fund (code, cnpj, segment, management, term, administrator, started_on,
            reported_on, assets)
        select distinct on (code) code, cnpj, segment, management, term, administrator, started_on,
            reported_on, nullif(assets, 'null')
        from jsonb_populate_recordset(null::fund, $1::jsonb) new
        where exists (
            select from asset
            where user_id is null and class = 'fii' and left(ticker, 4) = new.code
        )
            -- an old file may be published again
            and new.cnpj not in (select cnpj from fund where fund.code <> new.code)
        order by code, reported_on desc, cnpj
        on conflict (code) do update
        set segment = coalesce(excluded.segment, fund.segment), management = excluded.management, term = excluded.term,
            administrator = excluded.administrator, started_on = excluded.started_on,
            reported_on = excluded.reported_on, assets = coalesce(excluded.assets, fund.assets)
        where excluded.reported_on >= fund.reported_on",
        funds,
    )
    .await?;
    store(
        connection,
        "insert into fund_month (code, starts_on, equity, units, book_per_unit, holders)
        select fund.code, starts_on, equity, units, book_per_unit, holders
        from jsonb_to_recordset($1::jsonb) as new (
            cnpj text, starts_on date, equity numeric, units numeric, book_per_unit numeric,
            holders integer
        )
        join fund using (cnpj)
        where book_per_unit > 0 and units > 0
        on conflict (code, starts_on) do update
        set equity = excluded.equity, units = excluded.units,
            book_per_unit = excluded.book_per_unit, holders = excluded.holders",
        months.iter().map(|month| json!(month)).collect(),
    )
    .await
}

async fn store_quarters(
    connection: &mut sqlx::PgConnection,
    quarters: &[Quarter],
) -> sqlx::Result<()> {
    store(
        connection,
        "insert into fund_quarter (code, ends_on, results, leases, buildings, papers, deals)
        select fund.code, ends_on, nullif(results, 'null'), nullif(leases, 'null'), buildings,
            papers, deals
        from jsonb_to_recordset($1::jsonb) as new (
            cnpj text, ends_on date, results jsonb, leases jsonb, buildings jsonb, papers jsonb,
            deals jsonb
        )
        join fund using (cnpj)
        on conflict (code, ends_on) do update
        set results = excluded.results, leases = excluded.leases, buildings = excluded.buildings,
            papers = excluded.papers, deals = excluded.deals",
        quarters.iter().map(|quarter| json!(quarter)).collect(),
    )
    .await?;
    sqlx::query(
        "update fund_quarter set papers = null
        where papers is not null and ends_on < (
            select max(ends_on) from fund_quarter last where last.code = fund_quarter.code
        )",
    )
    .execute(connection)
    .await?;
    Ok(())
}

impl OpenFile {
    fn open(file: &Path, prefix: &'static str, year: i32) -> Result<Self, ReadError> {
        let archive = ZipArchive::new(BufReader::new(File::open(file)?))?;
        Ok(Self { prefix, year, archive })
    }

    fn table(&mut self, name: &str) -> Result<impl BufRead + use<'_>, ReadError> {
        let Self { prefix, year, archive } = self;
        Ok(BufReader::new(archive.by_name(&format!("{prefix}_{name}_{year}.csv"))?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fund(cnpj: &str, reported_on: &str) -> Fund {
        Fund {
            cnpj: cnpj.to_owned(),
            code: "BTLG".to_owned(),
            reported_on: reported_on.parse().unwrap(),
            ..Fund::default()
        }
    }

    fn month(cnpj: &str, starts_on: &str) -> Month {
        Month {
            cnpj: cnpj.to_owned(),
            starts_on: starts_on.parse().unwrap(),
            equity: 1000.0,
            units: 10.0,
            book_per_unit: 100.0,
            holders: None,
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn a_code_belongs_to_the_last_fund_that_had_it(pool: PgPool) {
        sqlx::query("insert into asset (class, ticker, name) values ('fii', 'BTLG11', 'BTLG')")
            .execute(&pool)
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        let assets = BTreeMap::new();
        for (cnpj, on) in [("1", "2020-01-01"), ("2", "2021-01-01"), ("2", "2021-02-01")] {
            store_months(&mut connection, &[fund(cnpj, on)], &[month(cnpj, on)], &assets)
                .await
                .unwrap();
        }

        let kept: (String, i64) =
            sqlx::query_as("select cnpj, (select count(*) from fund_month) from fund")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(kept, ("2".to_owned(), 2));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn follows_a_fund_that_changes_its_ticker(pool: PgPool) {
        sqlx::query("insert into asset (class, ticker, name) values ('fii', 'BTLG11', 'BTLG')")
            .execute(&pool)
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        let assets = BTreeMap::new();
        store_months(
            &mut connection,
            &[fund("1", "2020-01-01")],
            &[month("1", "2020-01-01")],
            &assets,
        )
        .await
        .unwrap();
        sqlx::raw_sql(
            "update asset set ticker = 'NOVO11';
            insert into former_ticker (ticker, until, asset_id)
            select 'BTLG11', '2020-01-15', id from asset",
        )
        .execute(&pool)
        .await
        .unwrap();
        store_months(
            &mut connection,
            &[fund("1", "2020-02-01")],
            &[month("1", "2020-02-01")],
            &assets,
        )
        .await
        .unwrap();

        let kept: (String, i64) =
            sqlx::query_as("select code, (select count(*) from fund_month) from fund")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(kept, ("NOVO".to_owned(), 2));

        // the old file comes again once another fund has the old ticker
        sqlx::query("insert into asset (class, ticker, name) values ('fii', 'BTLG11', 'BTLG')")
            .execute(&pool)
            .await
            .unwrap();
        store_months(
            &mut connection,
            &[fund("1", "2020-01-01")],
            &[month("1", "2020-01-01")],
            &assets,
        )
        .await
        .unwrap();
        let codes: Vec<String> =
            sqlx::query_scalar("select code from fund").fetch_all(&pool).await.unwrap();
        assert_eq!(codes, ["NOVO"]);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_only_the_last_papers(pool: PgPool) {
        sqlx::raw_sql(
            "insert into fund (code, cnpj, reported_on) values ('KNCR', '1', '2026-09-01')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let quarter = |ends_on: &str| Quarter {
            cnpj: "1".to_owned(),
            ends_on: ends_on.parse().unwrap(),
            ..Quarter::default()
        };
        let mut connection = pool.acquire().await.unwrap();
        store_quarters(&mut connection, &[quarter("2026-06-30"), quarter("2026-09-30")])
            .await
            .unwrap();

        let with_papers: Vec<NaiveDate> =
            sqlx::query_scalar("select ends_on from fund_quarter where papers is not null")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(with_papers, ["2026-09-30".parse().unwrap()]);
    }
}
