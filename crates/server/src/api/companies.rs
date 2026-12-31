use super::{Api, Error, Result, fixed_income, income, revenues};
use crate::{
    bonuses,
    history::{LIQUIDITY, today},
};
use axum::{
    Json,
    extract::{Path, Query},
};
use carcara_core::{
    accrual::{Indices, Terms, Yield, inflation},
    fundamentals::{self, Balance, Earned, GROWTH_YEARS, Indicators, Market, Statement},
};
use chrono::{Datelike, Months, NaiveDate, TimeDelta};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    ops::Range,
};

/// everything about a stock and the company behind it, whether the user holds it or not
#[derive(Serialize)]
pub struct Page {
    id: i64,
    ticker: String,
    name: String,
    about: Option<About>,
    is_bank: bool,
    /// whether what it paid is known, as each company is only asked about after a while
    payouts_known: bool,
    payouts: Vec<Paid>,
    /// how much of it is traded on an average day, in reais
    liquidity: Option<f64>,
    splits: Vec<Split>,
    days: Vec<Day>,
    /// as of now, then each year, the latest first
    periods: Vec<Period>,
    /// the twelve months up to each of the last quarters, the latest first
    trailing: Vec<Period>,
    /// each by itself, the earliest first
    quarters: Vec<Quarter>,
    /// where the revenue came from, the latest period first, only of some companies
    revenues: Vec<revenues::Breakdown>,
    /// itself and others of the same subsector, the largest first
    peers: Vec<Peer>,
}

#[derive(Serialize, sqlx::FromRow)]
struct About {
    #[serde(skip)]
    code: String,
    name: String,
    sector: Option<String>,
    subsector: Option<String>,
    segment: Option<String>,
    founded_on: Option<NaiveDate>,
    employees: Option<i32>,
    /// people, then companies, then funds and the like
    investors: Option<i32>,
    corporate_investors: Option<i32>,
    institutional_investors: Option<i32>,
    free_float: Option<f64>,
    #[sqlx(skip)]
    shares: Option<f64>,
    #[sqlx(skip)]
    reported_on: Option<NaiveDate>,
    #[sqlx(skip)]
    shareholders: Vec<Shareholder>,
    #[sqlx(skip)]
    documents: Vec<Document>,
}

#[derive(Serialize, sqlx::FromRow)]
struct Shareholder {
    name: String,
    percent: f64,
}

#[derive(Serialize, sqlx::FromRow)]
struct Document {
    delivered_on: NaiveDate,
    subject: String,
    url: String,
}

/// what was given other than income to who held a unit on a day, restated
pub struct Given {
    record_date: NaiveDate,
    /// whether it is the right to buy new shares, and not money or shares
    is_right: bool,
    worth: f64,
}

/// restated, like every price, as if later splits and bonuses had already happened
#[derive(Clone, Serialize)]
pub struct Paid {
    pub record_date: NaiveDate,
    pub pay_date: Option<NaiveDate>,
    pub is_jcp: bool,
    pub per_unit: f64,
}

/// one day, or the last of a week and the first of a month when it is more than a year ago
#[derive(Serialize)]
pub struct Day {
    on: NaiveDate,
    price: f64,
    /// what one real became since the first day, with all it paid and gave put back in, after taxes
    growth: f64,
    /// what a unit had paid and given until then, after taxes
    paid: f64,
    /// how many times more the growth is with the rights to buy new shares sold and put back in
    rights_growth: f64,
    /// what the rights of a unit had been worth until then
    rights: f64,
    /// what one real became at the CDI
    cdi: f64,
    /// in points, which are not known before 1997
    ibovespa: Option<f64>,
    /// what costs one real on the first day costs now
    ipca: f64,
}

#[derive(Serialize)]
struct Period {
    /// `None` for twelve months that are not a year of the company
    year: Option<i32>,
    ends_on: NaiveDate,
    #[serde(flatten)]
    amounts: Amounts,
    paid: Option<f64>,
    indicators: Shown,
}

#[derive(Serialize)]
struct Quarter {
    ends_on: NaiveDate,
    #[serde(flatten)]
    amounts: Amounts,
}

#[derive(Serialize)]
struct Amounts {
    revenue: f64,
    ebitda: f64,
    profit: f64,
    cash: f64,
    debt: f64,
    equity: f64,
}

#[derive(Serialize)]
pub struct Peer {
    ticker: String,
    name: String,
    value: f64,
    indicators: Shown,
}

/// the indicators as the page takes them
#[derive(Serialize)]
#[serde(remote = "Indicators")]
struct ShownIndicators {
    dividend_yield: Option<f64>,
    price_to_earnings: Option<f64>,
    price_to_growth: Option<f64>,
    price_to_growth_and_yield: Option<f64>,
    price_to_book: Option<f64>,
    ev_to_ebitda: Option<f64>,
    ev_to_ebit: Option<f64>,
    price_to_ebitda: Option<f64>,
    price_to_ebit: Option<f64>,
    price_to_sales: Option<f64>,
    price_to_assets: Option<f64>,
    price_to_working_capital: Option<f64>,
    book_per_unit: Option<f64>,
    earnings_per_unit: Option<f64>,
    net_debt_to_equity: Option<f64>,
    net_debt_to_ebitda: Option<f64>,
    net_debt_to_ebit: Option<f64>,
    debt_to_equity: Option<f64>,
    equity_to_assets: Option<f64>,
    current_ratio: Option<f64>,
    gross_margin: Option<f64>,
    ebitda_margin: Option<f64>,
    ebit_margin: Option<f64>,
    net_margin: Option<f64>,
    asset_turnover: Option<f64>,
    payout: Option<f64>,
    return_on_equity: Option<f64>,
    return_on_invested_capital: Option<f64>,
    return_on_capital_employed: Option<f64>,
    return_on_assets: Option<f64>,
    revenue_growth: Option<f64>,
    profit_growth: Option<f64>,
}

#[derive(Serialize)]
#[serde(transparent)]
pub struct Shown(#[serde(with = "ShownIndicators")] Indicators);

#[derive(Deserialize)]
pub struct Compared {
    /// separated by commas
    tickers: String,
}

/// a company with all it takes to tell what the market makes of it
#[derive(Default)]
struct Company {
    name: String,
    reports: Vec<Report>,
    listings: Vec<Listing>,
    capital: Option<Capital>,
}

struct Report {
    statement: Statement,
    shares: Option<Shares>,
}

#[derive(Clone, Copy)]
struct Shares {
    common: f64,
    preferred: f64,
}

/// the shares as the company told apart from its reports
#[derive(Clone, Copy)]
struct Capital {
    shares: Shares,
    /// when it last changed other than by splits
    approved_on: NaiveDate,
    told_on: NaiveDate,
}

/// one of the tickers of a company
struct Listing {
    asset_id: i64,
    ticker: String,
    splits: Vec<Split>,
    /// what the asset was worth on each of the days asked for, not restated
    closes: BTreeMap<NaiveDate, f64>,
    /// `None` until b3 was asked
    paid: Option<Vec<Paid>>,
}

/// a unit became `ratio` units on this day
#[derive(Clone, Copy, Serialize)]
pub struct Split {
    pub ex_date: NaiveDate,
    pub ratio: f64,
}

#[derive(sqlx::FromRow)]
struct StatementRow {
    code: String,
    starts_on: NaiveDate,
    ends_on: NaiveDate,
    is_bank: bool,
    revenue: f64,
    gross_profit: f64,
    ebit: f64,
    profit: f64,
    depreciation: f64,
    operating_cash: f64,
    investment: f64,
    assets: f64,
    current_assets: f64,
    current_liabilities: f64,
    cash: f64,
    debt: f64,
    equity: f64,
    common_shares: Option<f64>,
    preferred_shares: Option<f64>,
}

/// how many quarters are looked back on
const TRAILING: usize = 8;
const MOST_COMPARED: usize = 12;
/// how old a price may be and still stand for a day
const STALE: TimeDelta = TimeDelta::days(30);
/// what the market value over the equity of a company never goes beyond
const PLAUSIBLE: Range<f64> = 0.02..200.0;
/// by how much two counts of the same shares may differ, as not all the changes are told at once
const SAME: Range<f64> = 1.0 / 1.5..1.5;
/// the same for counts that have to be of the same day
const ALIKE: Range<f64> = 1.0 / 1.15..1.15;
/// below this part of the shares of now, those of a report may be in thousands
const FEW: f64 = 0.03;
/// what a common share is worth of a preferred one, for the companies where it earns less
const COMMON_WORTH: [(&str, f64); 2] = [("IGTI", 1.0 / 3.0), ("TFCO", 0.1)];

pub async fn show(api: Api, Path(ticker): Path<String>) -> Result<Json<Page>> {
    let mut connection = api.db.acquire().await?;
    let ticker = ticker.to_uppercase();
    let asset: Option<(i64, String)> = sqlx::query_as(
        "select id, name from asset where user_id is null and class = 'stock' and ticker = $1",
    )
    .bind(&ticker)
    .fetch_optional(&mut *connection)
    .await?;
    let (id, name) = asset.ok_or_else(|| Error::UnknownStock(ticker.clone()))?;
    let code = ticker[..4].to_owned();

    let about: Option<About> = sqlx::query_as(
        "select code, name, sector, subsector, segment, founded_on, employees, investors,
            corporate_investors, institutional_investors,
            free_float::float8
        from company where code = $1",
    )
    .bind(&code)
    .fetch_optional(&mut *connection)
    .await?;
    let peers: Vec<String> = sqlx::query_scalar(
        "select code from company
        where subsector = (select subsector from company where code = $1) or code = $1",
    )
    .bind(&code)
    .fetch_all(&mut *connection)
    .await?;
    let codes = if peers.is_empty() {
        vec![code.clone()]
    } else {
        peers
    };
    let mut companies = load(&mut connection, &codes, Some(&code)).await?;
    let today = today();

    let mut peers: Vec<_> =
        companies.values().filter_map(|company| company.peer(None, today)).collect();
    peers.sort_by(|one, other| other.value.total_cmp(&one.value));

    let company = companies.remove(&code).unwrap_or_default();
    let listing = company.listings.iter().find(|listing| listing.asset_id == id);
    let payouts = listing.and_then(|listing| listing.paid.clone());
    let splits = listing.map(|listing| &listing.splits[..]).unwrap_or_default();
    // the same company as this ticker, as another of its tickers may stand for it
    if let Some(of_this) = company.peer(Some(&ticker), today) {
        match peers.iter_mut().find(|peer| peer.ticker[..4] == code) {
            Some(peer) => *peer = of_this,
            None => peers.push(of_this),
        }
    }

    let given = given(&mut connection, id, splits).await?;
    let liquidity = sqlx::query_scalar(
        "select avg(volume)::float8 from quote where asset_id = $1 and quoted_on > $2",
    )
    .bind(id)
    .bind(today - LIQUIDITY)
    .fetch_one(&mut *connection)
    .await?;

    Ok(Json(Page {
        id,
        name: about.as_ref().map_or(name, |about| about.name.clone()),
        about: match about {
            Some(about) => Some(about.complete(&mut connection, &company).await?),
            None => None,
        },
        is_bank: company.reports.last().is_some_and(|report| report.statement.is_bank),
        payouts_known: payouts.is_some(),
        days: days(&mut connection, id, splits, payouts.as_deref().unwrap_or_default(), &given)
            .await?,
        payouts: payouts.unwrap_or_default(),
        splits: splits.to_vec(),
        liquidity,
        periods: company.periods(&ticker, today),
        trailing: company.trailing(&ticker),
        quarters: company.quarters(),
        revenues: revenues::of(&code),
        peers,
        ticker,
    }))
}

pub async fn compare(
    api: Api,
    Query(Compared { tickers }): Query<Compared>,
) -> Result<Json<Vec<Peer>>> {
    let mut connection = api.db.acquire().await?;
    let tickers: Vec<_> = tickers
        .split(',')
        .map(str::to_uppercase)
        .filter(|ticker| ticker.is_ascii() && ticker.len() > 4)
        .take(MOST_COMPARED)
        .collect();
    let codes: BTreeSet<_> = tickers.iter().map(|ticker| ticker[..4].to_owned()).collect();
    let companies = load(&mut connection, &codes.into_iter().collect::<Vec<_>>(), None).await?;

    let peers = tickers
        .iter()
        .filter_map(|ticker| companies.get(&ticker[..4])?.peer(Some(ticker), today()));
    Ok(Json(peers.collect()))
}

/// of now, by ticker, without the stocks whose companies have no reports
pub async fn indicators(
    connection: &mut PgConnection,
    tickers: &[&str],
) -> sqlx::Result<BTreeMap<String, Shown>> {
    let codes: BTreeSet<_> = tickers.iter().map(|ticker| ticker[..4].to_owned()).collect();
    let companies = load(connection, &codes.into_iter().collect::<Vec<_>>(), None).await?;

    Ok(tickers
        .iter()
        .filter_map(|ticker| companies.get(&ticker[..4])?.peer(Some(ticker), today()))
        .map(|peer| (peer.ticker, peer.indicators))
        .collect())
}

/// prices are only loaded for today, or for the end of every year too of the company in `whole`
async fn load(
    connection: &mut PgConnection,
    codes: &[String],
    whole: Option<&str>,
) -> sqlx::Result<BTreeMap<String, Company>> {
    let mut companies: BTreeMap<String, Company> = BTreeMap::new();
    let rows: Vec<StatementRow> = sqlx::query_as(
        "select code, starts_on, ends_on, is_bank, revenue::float8, gross_profit::float8,
            ebit::float8, profit::float8, depreciation::float8, operating_cash::float8,
            investment::float8, assets::float8, current_assets::float8,
            current_liabilities::float8, cash::float8, debt::float8, equity::float8,
            common_shares::float8, preferred_shares::float8
        from statement
        where code = any($1)
        order by ends_on",
    )
    .bind(codes)
    .fetch_all(&mut *connection)
    .await?;
    for row in rows {
        companies.entry(row.code.clone()).or_default().reports.push(row.into());
    }

    let capitals: Vec<(String, f64, f64, NaiveDate, NaiveDate)> = sqlx::query_as(
        "select code, common_shares::float8, preferred_shares::float8, capital_approved_on,
            capital_told_on
        from company where code = any($1) and capital_told_on is not null",
    )
    .bind(codes)
    .fetch_all(&mut *connection)
    .await?;
    for (code, common, preferred, approved_on, told_on) in capitals {
        let shares = Shares { common, preferred };
        companies.entry(code).or_default().capital = Some(Capital { shares, approved_on, told_on });
    }

    let assets: Vec<(i64, String, String, bool)> = sqlx::query_as(
        // the mark of the issuer is of those loaded before each asset had its own
        "select id, ticker, coalesce(company.name, asset.name),
            has_payout_history or exists (
                select from issuer where issuer.code = left(ticker, 4) and has_old_payouts
            )
        from asset
        left join company on company.code = left(ticker, 4)
        where user_id is null and class = 'stock' and left(ticker, 4) = any($1)",
    )
    .bind(codes)
    .fetch_all(&mut *connection)
    .await?;
    let ids: Vec<_> = assets.iter().map(|(id, ..)| *id).collect();

    let mut splits: BTreeMap<i64, Vec<Split>> = BTreeMap::new();
    let rows: Vec<(i64, NaiveDate, f64)> = sqlx::query_as(
        "select asset_id, ex_date, numerator::float8 / denominator
        from corporate_event where asset_id = any($1)",
    )
    .bind(&ids)
    .fetch_all(&mut *connection)
    .await?;
    for (asset_id, ex_date, ratio) in rows {
        splits.entry(asset_id).or_default().push(Split { ex_date, ratio });
    }

    let mut paid: BTreeMap<i64, Vec<Paid>> = BTreeMap::new();
    let rows: Vec<(i64, NaiveDate, Option<NaiveDate>, bool, f64)> = sqlx::query_as(
        "select asset_id, record_date, pay_date, kind = 'jcp', per_unit::float8
        from payout
        where asset_id = any($1) and kind in ('dividend', 'jcp')
        order by record_date",
    )
    .bind(&ids)
    .fetch_all(&mut *connection)
    .await?;
    for (asset_id, record_date, pay_date, is_jcp, per_unit) in rows {
        let of_asset = splits.get(&asset_id).map(Vec::as_slice).unwrap_or_default();
        let per_unit = per_unit / ratio_after(of_asset, record_date);
        paid.entry(asset_id)
            .or_default()
            .push(Paid { record_date, pay_date, is_jcp, per_unit });
    }

    let mut wanted: Vec<(i64, NaiveDate)> = ids.iter().map(|id| (*id, today())).collect();
    if let Some(company) = whole.and_then(|code| companies.get(code)) {
        let of_whole = assets.iter().filter(|(_, ticker, ..)| Some(&ticker[..4]) == whole);
        for (id, ..) in of_whole {
            wanted.extend(company.reports.iter().map(|report| (*id, report.statement.ends_on)));
        }
    }
    let (wanted_ids, wanted_days): (Vec<_>, Vec<_>) = wanted.into_iter().unzip();
    let mut closes: BTreeMap<i64, BTreeMap<NaiveDate, f64>> = BTreeMap::new();
    let rows: Vec<(i64, NaiveDate, NaiveDate, f64)> = sqlx::query_as(
        "select wanted.id, wanted.day, quoted_on, close::float8
        from unnest($1::bigint[], $2::date[]) wanted (id, day)
        cross join lateral (
            select quoted_on, close from quote
            where asset_id = wanted.id and quoted_on <= wanted.day and quoted_on > wanted.day - $3
            order by quoted_on desc
            limit 1
        ) last",
    )
    .bind(&wanted_ids)
    .bind(&wanted_days)
    .bind(i32::try_from(STALE.num_days()).expect("a month is short"))
    .fetch_all(connection)
    .await?;
    for (asset_id, on, quoted_on, close) in rows {
        // a split may come after the last close
        let splits = splits.get(&asset_id).map(Vec::as_slice).unwrap_or_default();
        let since = ratio_after(splits, quoted_on) / ratio_after(splits, on);
        closes.entry(asset_id).or_default().insert(on, close / since);
    }

    for (asset_id, ticker, name, payouts_known) in assets {
        let company = companies.entry(ticker[..4].to_owned()).or_default();
        company.name = name;
        company.listings.push(Listing {
            asset_id,
            ticker,
            splits: splits.remove(&asset_id).unwrap_or_default(),
            closes: closes.remove(&asset_id).unwrap_or_default(),
            paid: payouts_known.then(|| paid.remove(&asset_id).unwrap_or_default()),
        });
    }
    Ok(companies)
}

/// how many units one of them became after a day
pub fn ratio_after(splits: &[Split], on: NaiveDate) -> f64 {
    splits
        .iter()
        .filter(|split| split.ex_date > on)
        .map(|split| split.ratio)
        .product()
}

impl Company {
    fn statements(&self) -> Vec<Statement> {
        self.reports.iter().map(|report| report.statement).collect()
    }

    /// by `ticker`, or by the one of the company that most people would name
    fn peer(&self, ticker: Option<&str>, today: NaiveDate) -> Option<Peer> {
        let traded = |listing: &&Listing| listing.closes.contains_key(&today);
        let listing = match ticker {
            Some(ticker) => self.listing(ticker),
            None => self.listings.iter().filter(traded).min_by_key(|listing| listing.rank()),
        }?;
        let whole = fundamentals::last_twelve_months(&self.statements())?;
        let market = self.market(listing, &whole, today)?;

        Some(Peer {
            ticker: listing.ticker.clone(),
            name: self.name.clone(),
            value: market.value,
            indicators: Shown(self.with_yearly_growth(whole.indicators(Some(market), None))),
        })
    }

    fn listing(&self, ticker: &str) -> Option<&Listing> {
        self.listings.iter().find(|listing| listing.ticker == ticker)
    }

    fn periods(&self, ticker: &str, today: NaiveDate) -> Vec<Period> {
        let Some(listing) = self.listing(ticker) else {
            return Vec::new();
        };
        let statements = self.statements();
        let now =
            fundamentals::last_twelve_months(&statements).map(|whole| Period {
                year: None,
                indicators: Shown(self.with_yearly_growth(
                    whole.indicators(self.market(listing, &whole, today), None),
                )),
                ..self.period(listing, &whole, today)
            });
        let years = statements.iter().rev().filter(|statement| statement.is_yearly());
        now.into_iter()
            .chain(years.map(|year| self.period(listing, year, year.ends_on)))
            .collect()
    }

    fn trailing(&self, ticker: &str) -> Vec<Period> {
        let Some(listing) = self.listing(ticker) else {
            return Vec::new();
        };
        let statements = self.statements();
        (1..=statements.len())
            .rev()
            .filter_map(|count| fundamentals::last_twelve_months(&statements[..count]))
            .take(TRAILING)
            .map(|whole| self.period(listing, &whole, whole.ends_on))
            .collect()
    }

    /// twelve months as the market saw them `on` a day
    fn period(&self, listing: &Listing, whole: &Statement, on: NaiveDate) -> Period {
        let market = self.market(listing, whole, on);
        Period {
            year: self.is_reported(whole).then(|| whole.ends_on.year()),
            ends_on: whole.ends_on,
            amounts: whole.into(),
            paid: market.and_then(|market| market.paid),
            indicators: Shown(whole.indicators(market, self.before(whole)).priced_by_growth()),
        }
    }

    fn quarters(&self) -> Vec<Quarter> {
        fundamentals::quarters(&self.statements())
            .iter()
            .map(|quarter| Quarter { ends_on: quarter.ends_on, amounts: quarter.into() })
            .collect()
    }

    /// growth is told by whole years, also when the rest is of the last twelve months
    fn with_yearly_growth(&self, indicators: Indicators) -> Indicators {
        let yearly = self.reports.iter().rev().map(|report| &report.statement);
        let grown = yearly
            .into_iter()
            .find(|statement| statement.is_yearly())
            .map(|year| year.indicators(None, self.before(year)))
            .unwrap_or_default();
        Indicators {
            revenue_growth: grown.revenue_growth,
            profit_growth: grown.profit_growth,
            ..indicators
        }
        .priced_by_growth()
    }

    fn before(&self, year: &Statement) -> Option<&Statement> {
        if !self.is_reported(year) {
            return None;
        }
        self.reports.iter().map(|report| &report.statement).find(|statement| {
            statement.is_yearly() && statement.ends_on.year() == year.ends_on.year() - GROWTH_YEARS
        })
    }

    /// whether the company reported these months as its year, and not as parts of two
    fn is_reported(&self, whole: &Statement) -> bool {
        self.reports.iter().any(|report| report.statement == *whole)
    }

    /// how many shares there were on a day, from the closest report that tells,
    /// and what they may have to be multiplied by
    fn shares(&self, on: NaiveDate) -> Option<(Shares, &'static [f64])> {
        let known = |report: &Report| Some((report.statement.ends_on, report.shares?));
        let mut earlier = self.reports.iter().filter(|report| report.statement.ends_on <= on);
        let reported = earlier
            .rfind(|report| report.shares.is_some())
            .and_then(known)
            .or_else(|| self.reports.iter().find_map(known))
            .map(|(counted_on, shares)| (counted_on, self.restated(shares, counted_on, on)));
        let Some(capital) = self.capital else {
            return reported.map(|(_, shares)| (shares, &[1.0, 1000.0][..]));
        };

        let Some((counted_on, shares)) = reported else {
            let told = self.restated(capital.shares, capital.told_on, on);
            return (capital.approved_on <= on).then_some((told, &[1.0]));
        };
        let agrees = |told: &Shares, range: Range<f64>| {
            let part = shares.total() / told.total();
            range.contains(&part) || range.contains(&(part * 1000.0))
        };
        // some tell again the capital of before a split
        let told = self.restated(capital.shares, capital.told_on, on);
        let from_approval = self.restated(capital.shares, capital.approved_on, on);
        let told = match agrees(&told, SAME) || !agrees(&from_approval, ALIKE) {
            true => told,
            false => from_approval,
        };
        let part = shares.total() / told.total();

        if capital.approved_on > on {
            let scales: &[f64] = if part < FEW {
                &[1.0, 1000.0]
            } else {
                &[1.0]
            };
            return Some((shares, scales));
        }
        if capital.approved_on > counted_on {
            return Some((told, &[1.0]));
        }
        Some(match () {
            () if SAME.contains(&part) => (shares, &[1.0]),
            () if SAME.contains(&(part * 1000.0)) => (shares, &[1000.0]),
            () => (told, &[1.0]),
        })
    }

    /// `shares` counted on a day as they were on another one
    fn restated(&self, shares: Shares, from: NaiveDate, to: NaiveDate) -> Shares {
        let restated = |count: f64, is_common: bool| {
            let splits = self
                .listings
                .iter()
                .find(|listing| listing.is_common() == is_common && !listing.is_unit())
                .or(self.listings.first())
                .map(|listing| &listing.splits[..])
                .unwrap_or_default();
            count * ratio_after(splits, from) / ratio_after(splits, to)
        };

        Shares {
            common: restated(shares.common, true),
            preferred: restated(shares.preferred, false),
        }
    }

    /// what a common share is worth of a preferred one
    fn common_worth(&self) -> f64 {
        COMMON_WORTH
            .iter()
            .find(|(code, _)| self.listings.iter().any(|listing| listing.ticker.starts_with(code)))
            .map_or(1.0, |(_, worth)| *worth)
    }

    /// how many shares there were on a day and what all of them were worth
    fn valued(&self, statement: &Statement, on: NaiveDate) -> Option<(Shares, f64)> {
        let (shares, scales) = self.shares(on)?;
        let common_worth = self.common_worth();
        let close = |is_common: bool| {
            self.listings
                .iter()
                .filter(|listing| !listing.is_unit() && listing.is_common() == is_common)
                .min_by_key(|listing| listing.rank())
                .and_then(|listing| listing.closes.get(&on))
                .copied()
        };
        // some classes hardly ever trade
        let in_a_unit = || {
            let unit = self.listings.iter().find(|listing| listing.is_unit())?;
            Some(unit.closes.get(&on)? / unit.worth(common_worth)? * common_worth)
        };
        let common =
            close(true).or_else(|| Some(close(false)? * common_worth)).or_else(in_a_unit)?;
        let preferred = close(false).unwrap_or(common / common_worth);

        let equity = statement.balance.equity.abs();
        let value = shares.common * common + shares.preferred * preferred;
        // a report in thousands does not say so
        let scale = match scales {
            [scale] => *scale,
            scales => scales
                .iter()
                .copied()
                .find(|scale| PLAUSIBLE.contains(&(value * scale / equity)))
                .unwrap_or(1.0),
        };
        let shares = Shares {
            common: shares.common * scale,
            preferred: shares.preferred * scale,
        };
        Some((shares, value * scale))
    }

    /// what the company was worth on a day, and what each unit of `listing` was
    fn market(&self, listing: &Listing, statement: &Statement, on: NaiveDate) -> Option<Market> {
        let (shares, value) = self.valued(statement, on)?;
        let common_worth = self.common_worth();
        let since_then = ratio_after(&listing.splits, on);
        let (from, to) = match statement.ends_on < on {
            true => (on - Months::new(12), on),
            false => (statement.starts_on - TimeDelta::days(1), on),
        };

        Some(Market {
            value,
            units: (shares.common * common_worth + shares.preferred) * since_then
                / listing.worth(common_worth)?,
            price: listing.closes.get(&on)? / since_then,
            paid: listing.paid.as_ref().map(|paid| {
                paid.iter()
                    .filter(|paid| from < paid.record_date && paid.record_date <= to)
                    .map(|paid| paid.per_unit)
                    .sum()
            }),
        })
    }
}

impl Shares {
    fn total(self) -> f64 {
        self.common + self.preferred
    }
}

impl Listing {
    fn number(&self) -> &str {
        &self.ticker[4..]
    }

    fn is_common(&self) -> bool {
        self.number() == "3"
    }

    fn is_unit(&self) -> bool {
        self.number() == "11"
    }

    /// which ticker stands for a company with several
    fn rank(&self) -> usize {
        let order = ["11", "4", "5", "3"];
        order.iter().position(|number| *number == self.number()).unwrap_or(order.len())
    }

    /// how many preferred shares what is traded is worth, given what a common one is
    fn worth(&self, common_worth: f64) -> Option<f64> {
        let shares = f64::from(bonuses::shares_in(&self.ticker)?);
        // the only unit whose shares are worth different amounts has a single common one
        let has_common = self.is_common() || self.is_unit();
        Some(if has_common {
            shares - 1.0 + common_worth
        } else {
            shares
        })
    }
}

impl About {
    async fn complete(
        mut self,
        connection: &mut PgConnection,
        company: &Company,
    ) -> sqlx::Result<Self> {
        self.shareholders = sqlx::query_as(
            "select name, percent::float8 from shareholder
            where code = $1 order by percent desc, name",
        )
        .bind(&self.code)
        .fetch_all(&mut *connection)
        .await?;
        self.documents = sqlx::query_as(
            "select delivered_on, subject, url from company_document
            where code = $1 order by delivered_on desc, url desc",
        )
        .bind(&self.code)
        .fetch_all(connection)
        .await?;
        if let Some(report) = company.reports.last() {
            let on = today();
            self.reported_on = Some(report.statement.ends_on);
            self.shares = company.valued(&report.statement, on).map(|(shares, _)| shares.total());
        }
        Ok(self)
    }
}

/// the earliest first
pub async fn given(
    connection: &mut PgConnection,
    asset_id: i64,
    splits: &[Split],
) -> sqlx::Result<Vec<Given>> {
    let rows: Vec<(NaiveDate, bool, f64)> = sqlx::query_as(
        "select ex_date - 1 as record_date, kind = 'right', worth::float8
        from allotment where asset_id = $1
        union all
        select record_date, false, per_unit::float8
        from payout where asset_id = $1 and kind = 'capital_return'
        order by record_date",
    )
    .bind(asset_id)
    .fetch_all(connection)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(record_date, is_right, worth)| Given {
            record_date,
            is_right,
            worth: worth / ratio_after(splits, record_date),
        })
        .collect())
}

pub async fn days(
    connection: &mut PgConnection,
    asset_id: i64,
    splits: &[Split],
    paid: &[Paid],
    given: &[Given],
) -> sqlx::Result<Vec<Day>> {
    let closes: Vec<(NaiveDate, f64)> = sqlx::query_as(
        "select quoted_on, close::float8 from quote where asset_id = $1 order by quoted_on",
    )
    .bind(asset_id)
    .fetch_all(&mut *connection)
    .await?;
    let Some((first, _)) = closes.first().copied() else {
        return Ok(Vec::new());
    };

    let cdi = Indices {
        cdi: fixed_income::points(connection, "cdi", first).await?,
        ipca: Vec::new(),
    };
    let closes_of_ibovespa = fixed_income::points(connection, "ibovespa", first).await?;
    let ipca = fixed_income::points(connection, "ipca", first.with_day(1).unwrap()).await?;
    let dates: Vec<_> = closes.iter().map(|(on, _)| *on).collect();
    let cdi = Terms {
        yields: Yield::Cdi { percent: Decimal::ONE_HUNDRED, spread: Decimal::ZERO },
        matures_on: NaiveDate::MAX,
    }
    .growth(&dates, &cdi);
    let float = |value: Decimal| value.to_f64().expect("a decimal fits");

    let mut ibovespa = closes_of_ibovespa.iter().peekable();
    let mut ibovespa_now = None;
    let mut paid = paid.iter().filter(|paid| paid.record_date >= first).peekable();
    let mut given = given.iter().filter(|given| given.record_date >= first).peekable();
    let (mut prices, mut growth, mut received) = (1.0, 1.0, 0.0);
    let (mut rights_growth, mut rights) = (1.0, 0.0);
    let mut last = None;
    let mut priced_on = first;
    let mut days = Vec::with_capacity(closes.len());

    for ((on, close), cdi) in closes.into_iter().zip(cdi) {
        let price = close / ratio_after(splits, on);
        // it leaves the price on the first close after the record date
        let mut left = 0.0;
        while let Some(paid) = paid.next_if(|paid| paid.record_date < on) {
            left += paid.net();
        }
        let mut sold = 0.0;
        while let Some(given) = given.next_if(|given| given.record_date < on) {
            if given.is_right {
                sold += given.worth;
            } else {
                left += given.worth;
            }
        }
        received += left;
        rights += sold;
        if let Some(last) = last.replace(price) {
            growth *= (price + left) / last;
            rights_growth *= (price + left + sold) / (price + left);
        }
        while let Some(point) = ibovespa.next_if(|point| point.on <= on) {
            ibovespa_now = Some(float(point.value));
        }
        prices *= inflation(&ipca, mem::replace(&mut priced_on, on), on).map_or(1.0, float);
        days.push(Day {
            on,
            price: rounded(price),
            growth: rounded(growth),
            paid: rounded(received),
            rights_growth: rounded(rights_growth),
            rights: rounded(rights),
            cdi: rounded(cdi),
            ibovespa: ibovespa_now.map(rounded),
            ipca: rounded(prices),
        });
    }

    Ok(thinned(days, today() - Months::new(12)))
}

/// only the last day of each week and year and the first of each month before `since`
fn thinned(mut days: Vec<Day>, since: NaiveDate) -> Vec<Day> {
    let dates: Vec<_> = days.iter().map(|day| day.on).collect();
    let mut index = 0_usize;
    days.retain(|&Day { on, .. }| {
        let before = index.checked_sub(1).map(|before| dates[before]);
        let next = dates.get(index + 1);
        index += 1;
        let starts_month = before.is_none_or(|before| before.with_day(1) != on.with_day(1));
        let ends_week = next.is_none_or(|next| next.iso_week() != on.iso_week());
        let ends_year = next.is_none_or(|next| next.year() != on.year());
        on >= since || starts_month || ends_week || ends_year
    });
    days
}

/// six digits are more than a chart can show
fn rounded(value: f64) -> f64 {
    if value == 0.0 {
        return value;
    }
    let scale = 10f64.powf(5.0 - value.abs().log10().floor());
    (value * scale).round() / scale
}

impl Paid {
    fn net(&self) -> f64 {
        let on = self.pay_date.unwrap_or(self.record_date);
        let tax = match self.is_jcp {
            true => income::jcp_tax(on).to_f64().expect("a rate fits"),
            false => 0.0,
        };
        self.per_unit * (1.0 - tax)
    }
}

impl From<&Statement> for Amounts {
    fn from(Statement { earned, balance, .. }: &Statement) -> Self {
        Self {
            revenue: earned.revenue,
            ebitda: earned.ebit + earned.depreciation,
            profit: earned.profit,
            cash: balance.cash,
            debt: balance.debt,
            equity: balance.equity,
        }
    }
}

impl From<StatementRow> for Report {
    fn from(row: StatementRow) -> Self {
        Self {
            statement: Statement {
                starts_on: row.starts_on,
                ends_on: row.ends_on,
                is_bank: row.is_bank,
                earned: Earned {
                    revenue: row.revenue,
                    gross_profit: row.gross_profit,
                    ebit: row.ebit,
                    profit: row.profit,
                    depreciation: row.depreciation,
                    operating_cash: row.operating_cash,
                    investment: row.investment,
                },
                balance: Balance {
                    assets: row.assets,
                    current_assets: row.current_assets,
                    current_liabilities: row.current_liabilities,
                    cash: row.cash,
                    debt: row.debt,
                    equity: row.equity,
                },
            },
            shares: row
                .common_shares
                .zip(row.preferred_shares)
                .map(|(common, preferred)| Shares { common, preferred }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(on: &str) -> NaiveDate {
        on.parse().unwrap()
    }

    #[test]
    fn keeps_the_days_when_months_start() {
        let days = ["2020-01-29", "2020-01-30", "2020-01-31", "2020-02-03", "2020-02-04"]
            .into_iter()
            .chain(["2020-02-07", "2020-02-10", "2020-02-11"])
            .map(|on| Day {
                on: day(on),
                price: 1.0,
                growth: 1.0,
                paid: 0.0,
                rights_growth: 1.0,
                rights: 0.0,
                cdi: 1.0,
                ibovespa: None,
                ipca: 1.0,
            })
            .collect();
        let kept: Vec<_> =
            thinned(days, day("2020-02-11")).iter().map(|day| day.on.to_string()).collect();
        assert_eq!(kept, ["2020-01-29", "2020-01-31", "2020-02-03", "2020-02-07", "2020-02-11"]);
    }

    /// a company that reported so many shares on each day, and told the capital apart
    fn company(reports: &[(&str, f64)], (told, approved_on): (f64, &str)) -> Company {
        let shares = |common| Shares { common, preferred: 0.0 };
        let statement = |ends_on| Statement {
            starts_on: day("2020-01-01"),
            ends_on,
            is_bank: false,
            earned: Earned {
                revenue: 0.0,
                gross_profit: 0.0,
                ebit: 0.0,
                profit: 0.0,
                depreciation: 0.0,
                operating_cash: 0.0,
                investment: 0.0,
            },
            balance: Balance {
                assets: 0.0,
                current_assets: 0.0,
                current_liabilities: 0.0,
                cash: 0.0,
                debt: 0.0,
                equity: 0.0,
            },
        };
        Company {
            name: String::new(),
            reports: reports
                .iter()
                .map(|(on, count)| Report {
                    statement: statement(day(on)),
                    shares: Some(shares(*count)),
                })
                .collect(),
            listings: vec![Listing {
                asset_id: 1,
                ticker: "ABCD3".to_owned(),
                splits: vec![Split { ex_date: day("2026-07-01"), ratio: 0.1 }],
                closes: BTreeMap::new(),
                paid: None,
            }],
            capital: Some(Capital {
                shares: shares(told),
                approved_on: day(approved_on),
                told_on: day("2026-11-01"),
            }),
        }
    }

    fn counted(company: &Company, on: &str) -> (f64, usize) {
        let (shares, scales) = company.shares(day(on)).unwrap();
        let scale = if let [scale] = scales {
            *scale
        } else {
            1.0
        };
        ((shares.common * scale).round(), scales.len())
    }

    #[test]
    fn corrects_the_shares_of_reports_by_the_capital() {
        // ten for one in july, which the capital of november already counts
        let thousands = company(&[("2026-03-31", 5000.0)], (500_000.0, "2024-01-01"));
        assert_eq!(counted(&thousands, "2026-12-01"), (500_000.0, 1));
        assert_eq!(counted(&thousands, "2026-04-30"), (5_000_000.0, 1));

        let told_as_before = company(&[("2026-09-30", 50_000.0)], (500_000.0, "2024-01-01"));
        assert_eq!(counted(&told_as_before, "2026-12-01"), (50_000.0, 1));

        let mistyped = company(&[("2026-09-30", 50_000_000.0)], (500_000.0, "2024-01-01"));
        assert_eq!(counted(&mistyped, "2026-12-01"), (500_000.0, 1));

        let issued_since = company(&[("2026-09-30", 500_000.0)], (900_000.0, "2026-10-30"));
        assert_eq!(counted(&issued_since, "2026-12-01"), (900_000.0, 1));
        assert_eq!(counted(&issued_since, "2026-09-30"), (500_000.0, 1));

        let without_the_bonus = company(&[("2026-09-30", 550_000.0)], (500_000.0, "2024-01-01"));
        assert_eq!(counted(&without_the_bonus, "2026-12-01"), (550_000.0, 1));
    }

    #[test]
    fn leaves_old_reports_that_may_be_in_thousands_to_the_market() {
        let company = company(&[("2021-12-31", 5000.0)], (900_000.0, "2026-10-30"));
        assert_eq!(counted(&company, "2021-12-31"), (5000.0, 2));
    }
}
