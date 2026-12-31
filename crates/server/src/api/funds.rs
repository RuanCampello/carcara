use super::{
    Api, Error, Result,
    companies::{self, Day, Paid, Split, ratio_after},
};
use crate::history::{LIQUIDITY, today};
use axum::{Json, extract::Path};
use carcara_importers::cvm::{
    certificates::Certificate,
    funds::{Assets, Building, Deal, Leases, Paper, PaperKind, Results},
};
use chrono::{Months, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// everything about a real estate fund, whether the user holds it or not
#[derive(Serialize)]
pub struct Page {
    id: i64,
    ticker: String,
    name: String,
    about: Option<About>,
    /// `None` until b3 is asked, and then the day since when all it paid is known
    payouts_since: Option<NaiveDate>,
    /// the earliest first
    payouts: Vec<Paid>,
    /// how much of it is traded on an average day, in reais
    liquidity: Option<f64>,
    splits: Vec<Split>,
    days: Vec<Day>,
    /// the earliest first
    months: Vec<Month>,
    /// the earliest first
    quarters: Vec<Quarter>,
    /// as the manager tells them, the earliest first
    vacancies: Vec<Vacancy>,
    /// the papers it holds, the largest first
    papers: Vec<Held>,
    /// itself and others of the same kind, the largest first
    peers: Vec<Peer>,
}

#[derive(Serialize)]
struct About {
    kind: Kind,
    segment: Option<String>,
    management: Option<String>,
    term: Option<String>,
    administrator: Option<String>,
    started_on: Option<NaiveDate>,
    reported_on: NaiveDate,
    assets: Assets,
}

/// by where most of the money is
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Brick,
    Paper,
    Funds,
    Other,
}

/// restated, like every price, as if later splits had already happened
#[derive(Serialize, sqlx::FromRow)]
struct Month {
    starts_on: NaiveDate,
    equity: f64,
    units: f64,
    book_per_unit: f64,
    holders: Option<i32>,
}

#[derive(Serialize)]
struct Quarter {
    ends_on: NaiveDate,
    results: Option<Results>,
    leases: Option<Leases>,
    /// without the vacancy when it is not what the manager tells
    buildings: Vec<Building>,
    deals: Vec<Deal>,
}

/// in percent
#[derive(Clone, Copy, Serialize, sqlx::FromRow)]
struct Vacancy {
    month: NaiveDate,
    physical: Option<f64>,
    financial: Option<f64>,
}

#[derive(Serialize)]
struct Held {
    kind: PaperKind,
    issuer: String,
    name: String,
    cetip: Option<String>,
    issue: String,
    series: String,
    matures_on: Option<NaiveDate>,
    value: f64,
    /// what its issuer tells CVM, when it was found there
    certificate: Option<Certificate>,
}

#[derive(Serialize)]
struct Peer {
    ticker: String,
    segment: Option<String>,
    equity: f64,
    price_to_book: f64,
    dividend_yield: Option<f64>,
    vacancy: Option<f64>,
    liquidity: f64,
    holders: Option<i32>,
}

#[derive(sqlx::FromRow)]
struct FundRow {
    segment: Option<String>,
    management: Option<String>,
    term: Option<String>,
    administrator: Option<String>,
    started_on: Option<NaiveDate>,
    reported_on: NaiveDate,
    assets: String,
}

#[derive(sqlx::FromRow)]
struct QuarterRow {
    ends_on: NaiveDate,
    results: Option<String>,
    leases: Option<String>,
    buildings: String,
    deals: String,
    papers: Option<String>,
}

#[derive(sqlx::FromRow)]
struct PeerRow {
    ticker: String,
    segment: Option<String>,
    assets: String,
    equity: f64,
    book_per_unit: f64,
    close: f64,
    paid: Option<f64>,
    vacancy: Option<f64>,
    liquidity: f64,
    holders: Option<i32>,
}

/// what the fund told CVM about its buildings only counts when it is this close to what the
/// manager tells, in points, as many fill it in upside down or not at all
const SAME_VACANCY: f64 = 1.0;
const VACANCY_MONTHS: Months = Months::new(13);

pub async fn show(api: Api, Path(ticker): Path<String>) -> Result<Json<Page>> {
    let mut connection = api.db.acquire().await?;
    let ticker = ticker.to_uppercase();
    let asset: Option<(i64, String)> = sqlx::query_as(
        "select id, name from asset where user_id is null and class = 'fii' and ticker = $1",
    )
    .bind(&ticker)
    .fetch_optional(&mut *connection)
    .await?;
    let (id, name) = asset.ok_or_else(|| Error::UnknownFund(ticker.clone()))?;
    let code = &ticker[..4];
    let today = today();

    let splits: Vec<Split> = sqlx::query_as::<_, (NaiveDate, f64)>(
        "select ex_date, numerator::float8 / denominator from corporate_event where asset_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *connection)
    .await?
    .into_iter()
    .map(|(ex_date, ratio)| Split { ex_date, ratio })
    .collect();
    let (payouts, payouts_since) = payouts(&mut connection, id, code, &splits).await?;
    let given = companies::given(&mut connection, id, &splits).await?;
    let days = companies::days(&mut connection, id, &splits, &payouts, &given).await?;
    let liquidity = sqlx::query_scalar(
        "select avg(volume)::float8 from quote where asset_id = $1 and quoted_on > $2",
    )
    .bind(id)
    .bind(today - LIQUIDITY)
    .fetch_one(&mut *connection)
    .await?;

    let about: Option<FundRow> = sqlx::query_as(
        "select segment, management, term, administrator, started_on, reported_on, assets::text
        from fund where code = $1 and assets is not null",
    )
    .bind(code)
    .fetch_optional(&mut *connection)
    .await?;
    let about = about.map(About::from);
    let mut months: Vec<Month> = sqlx::query_as(
        "select starts_on, equity::float8, units::float8, book_per_unit::float8, holders
        from fund_month where code = $1 order by starts_on",
    )
    .bind(code)
    .fetch_all(&mut *connection)
    .await?;
    for month in &mut months {
        let became = ratio_after(&splits, month.starts_on + Months::new(1));
        month.units *= became;
        month.book_per_unit /= became;
    }
    let vacancies: Vec<Vacancy> = sqlx::query_as(
        "select month, physical_vacancy::float8 as physical, financial_vacancy::float8 as financial
        from fund_report
        where code = $1 and month >= $2 and coalesce(physical_vacancy, financial_vacancy) is not null
        order by month",
    )
    .bind(code)
    .bind(today - VACANCY_MONTHS)
    .fetch_all(&mut *connection)
    .await?;
    let mut rows: Vec<QuarterRow> = sqlx::query_as(
        "select ends_on, results::text, leases::text, buildings::text, deals::text, papers::text
        from fund_quarter where code = $1 order by ends_on",
    )
    .bind(code)
    .fetch_all(&mut *connection)
    .await?;
    let papers = match rows.last_mut().and_then(|row| row.papers.take()) {
        Some(papers) => held(&mut connection, stored(&papers)).await?,
        None => Vec::new(),
    };
    let peers = match &about {
        Some(about) => peers(&mut connection, about.kind).await?,
        None => Vec::new(),
    };

    Ok(Json(Page {
        id,
        name,
        about,
        payouts_since,
        payouts,
        liquidity,
        splits,
        days,
        months,
        quarters: rows.into_iter().map(|row| Quarter::new(row, &vacancies)).collect(),
        vacancies,
        papers,
        peers,
        ticker,
    }))
}

/// b3 only tells the last twelve months, until the older notices are read
async fn payouts(
    connection: &mut PgConnection,
    asset_id: i64,
    code: &str,
    splits: &[Split],
) -> sqlx::Result<(Vec<Paid>, Option<NaiveDate>)> {
    let rows: Vec<(NaiveDate, Option<NaiveDate>, f64)> = sqlx::query_as(
        "select record_date, pay_date, per_unit::float8
        from payout where asset_id = $1 and kind = 'fii_income'
        order by record_date",
    )
    .bind(asset_id)
    .fetch_all(&mut *connection)
    .await?;
    let payouts: Vec<_> = rows
        .into_iter()
        .map(|(record_date, pay_date, per_unit)| Paid {
            record_date,
            pay_date,
            is_jcp: false,
            per_unit: per_unit / ratio_after(splits, record_date),
        })
        .collect();

    let checked: Option<bool> =
        sqlx::query_scalar("select has_old_payouts from issuer where code = $1")
            .bind(code)
            .fetch_optional(connection)
            .await?;
    let first = payouts.first().map(|paid| paid.record_date);
    let since = checked.map(|knows_all| match (knows_all, first) {
        (false, Some(first)) => first,
        (false, None) => today() - Months::new(12),
        (true, _) => NaiveDate::from_ymd_opt(1990, 1, 1).expect("a valid day"),
    });
    Ok((payouts, since))
}

/// adds up what is held of each paper and finds what is told about it
async fn held(connection: &mut PgConnection, papers: Vec<Paper>) -> sqlx::Result<Vec<Held>> {
    let mut held: BTreeMap<_, Paper> = BTreeMap::new();
    for (index, paper) in papers.into_iter().enumerate() {
        let key = match (&paper.cetip, paper.issue.is_empty()) {
            (Some(cetip), _) => (cetip.clone(), String::new(), String::new()),
            (None, false) => (paper.issuer_cnpj.clone(), paper.issue.clone(), paper.series.clone()),
            // nothing tells whether it is the same as another
            (None, true) => (index.to_string(), String::new(), String::new()),
        };
        held.entry((paper.kind as u8, key))
            .and_modify(|kept| kept.value += paper.value)
            .or_insert(paper);
    }

    let certificates = || held.values().filter(|paper| paper.kind == PaperKind::Certificate);
    let codes: Vec<_> = certificates().filter_map(|paper| paper.cetip.as_deref()).collect();
    let column = |of: fn(&Paper) -> &str| certificates().map(of).collect::<Vec<_>>();
    let found: Vec<String> = sqlx::query_scalar(
        "select details::text from certificate
        where cetip = any($1)
            or (issuer_cnpj, issue, series) in (
                select * from unnest($2::text[], $3::text[], $4::text[])
            )",
    )
    .bind(codes)
    .bind(column(|paper| &paper.issuer_cnpj))
    .bind(column(|paper| &paper.issue))
    .bind(column(|paper| &paper.series))
    .fetch_all(connection)
    .await?;
    let found: Vec<Certificate> = found.iter().map(|details| stored(details)).collect();

    let mut held: Vec<_> = held.into_values().map(|paper| Held::new(paper, &found)).collect();
    held.sort_by(|one, other| other.value.total_cmp(&one.value));
    Ok(held)
}

async fn peers(connection: &mut PgConnection, kind: Kind) -> sqlx::Result<Vec<Peer>> {
    let today = today();
    let rows: Vec<PeerRow> = sqlx::query_as(
        "select ticker, segment, assets::text, equity::float8, last.close::float8,
            (book_per_unit / split.ratio)::float8 as book_per_unit,
            case when issuer.code is not null then paid.per_unit::float8 end as paid,
            vacancy::float8, volume::float8 as liquidity, holders
        from fund
        join asset on left(ticker, 4) = fund.code and user_id is null and class = 'fii'
            -- the others are receipts and rights
            and ticker like '%11'
        join lateral (
            select * from fund_month where code = fund.code order by starts_on desc limit 1
        ) month on true
        join lateral (
            select close, quoted_on from quote
            where asset_id = asset.id and quoted_on > $1 - 30
            order by quoted_on desc limit 1
        ) last on true
        join lateral (
            select avg(volume) as volume from quote where asset_id = asset.id and quoted_on > $2
        ) traded on true
        cross join lateral (
            select coalesce(exp(sum(ln(numerator::numeric / denominator))), 1) as ratio
            from corporate_event
            where asset_id = asset.id and ex_date > starts_on + interval '1 month'
        ) split
        left join issuer on issuer.code = fund.code
        left join lateral (
            select sum(per_unit) as per_unit from payout
            where asset_id = asset.id and kind = 'fii_income' and record_date > $3
        ) paid on true
        left join lateral (
            select coalesce(financial_vacancy, physical_vacancy) as vacancy from fund_report
            where code = fund.code and month > $4
                and coalesce(financial_vacancy, physical_vacancy) is not null
            order by month desc limit 1
        ) told on true
        where assets is not null and starts_on > $4 and volume > 0
        order by equity desc",
    )
    .bind(today)
    .bind(today - LIQUIDITY)
    .bind(today - Months::new(12))
    .bind(today - Months::new(5))
    .fetch_all(connection)
    .await?;

    Ok(rows
        .into_iter()
        .filter(|row| Kind::of(&stored(&row.assets)) == kind)
        .map(|row| Peer {
            price_to_book: row.close / row.book_per_unit,
            dividend_yield: row.paid.map(|paid| paid / row.close),
            ticker: row.ticker,
            segment: row.segment,
            equity: row.equity,
            vacancy: row.vacancy,
            liquidity: row.liquidity,
            holders: row.holders,
        })
        .collect())
}

/// only what the importers wrote is stored
fn stored<'a, T: Deserialize<'a>>(json: &'a str) -> T {
    serde_json::from_str(json).expect("what was stored should be readable")
}

impl Kind {
    fn of(assets: &Assets) -> Self {
        let Assets { buildings, certificates, funds, letters, others, .. } = *assets;
        [
            (Self::Brick, buildings),
            (Self::Paper, certificates + letters),
            (Self::Funds, funds),
            (Self::Other, others),
        ]
        .into_iter()
        .filter(|(_, amount)| *amount > 0.0)
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
        .map_or(Self::Other, |(kind, _)| kind)
    }
}

impl Quarter {
    fn new(row: QuarterRow, vacancies: &[Vacancy]) -> Self {
        let mut buildings: Vec<Building> = stored(&row.buildings);
        let told = vacancies
            .iter()
            .filter(|vacancy| vacancy.month <= row.ends_on)
            .rfind(|vacancy| vacancy.month + Months::new(2) > row.ends_on);
        if !told.is_some_and(|told| told.is_close_to(&buildings)) {
            buildings.iter_mut().for_each(|building| building.vacancy = None);
        }

        Self {
            ends_on: row.ends_on,
            results: row.results.as_deref().map(stored),
            leases: row.leases.as_deref().map(stored),
            deals: stored(&row.deals),
            buildings,
        }
    }
}

impl Vacancy {
    fn is_close_to(&self, buildings: &[Building]) -> bool {
        let area: f64 = buildings.iter().map(|building| building.area).sum();
        let vacant: f64 = buildings
            .iter()
            .map(|building| building.area * building.vacancy.unwrap_or_default())
            .sum();
        self.physical.or(self.financial).is_some_and(|percent| {
            area > 0.0 && (vacant / area * 100.0 - percent).abs() <= SAME_VACANCY
        })
    }
}

impl Held {
    fn new(paper: Paper, certificates: &[Certificate]) -> Self {
        let is_same = |certificate: &&Certificate| match &paper.cetip {
            Some(cetip) => certificate.cetip.as_ref() == Some(cetip),
            None => {
                !paper.issue.is_empty()
                    && certificate.issuer_cnpj == paper.issuer_cnpj
                    && certificate.issue == paper.issue
                    && certificate.series == paper.series
            },
        };
        let certificate = certificates
            .iter()
            .filter(|_| paper.kind == PaperKind::Certificate)
            .filter(is_same)
            .max_by_key(|certificate| certificate.reported_on)
            .cloned();

        Self {
            matures_on: certificate
                .as_ref()
                .and_then(|certificate| certificate.matures_on)
                .or(paper.matures_on),
            certificate,
            kind: paper.kind,
            issuer: paper.issuer,
            name: paper.name,
            cetip: paper.cetip,
            issue: paper.issue,
            series: paper.series,
            value: paper.value,
        }
    }
}

impl From<FundRow> for About {
    fn from(row: FundRow) -> Self {
        let assets = stored(&row.assets);
        Self {
            kind: Kind::of(&assets),
            assets,
            segment: row.segment,
            management: row.management,
            term: row.term,
            administrator: row.administrator,
            started_on: row.started_on,
            reported_on: row.reported_on,
        }
    }
}
