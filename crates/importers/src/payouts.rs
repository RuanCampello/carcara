use crate::supplement::{BDR, issuer, ticker_number, unwrapped};
use chrono::NaiveDate;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Deserialize;
use std::{collections::BTreeMap, fmt};

/// money paid for each unit of one class of a company's shares, or of a FII
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payout {
    /// what follows the four letters in the ticker, such as 3 in BBAS3
    pub ticker_number: u8,
    pub kind: Kind,
    /// the last day one must hold to be paid
    pub record_date: NaiveDate,
    /// empty until a day is set
    pub pay_date: Option<NaiveDate>,
    pub per_unit: Decimal,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issuer {
    cash_dividends: Option<Vec<Dividend>>,
}

/// a page of a `GetListedCashDividends` answer
#[derive(Deserialize)]
struct Page {
    page: Pages,
    results: Vec<OldDividend>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pages {
    total_pages: u32,
}

/// a row of a `GetListedCashDividends` answer, which does not tell the day of payment
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OldDividend {
    type_stock: Box<str>,
    corporate_action: Box<str>,
    value_cash: Box<str>,
    /// how many shares the value is for
    ratio: Box<str>,
    last_date_prior_ex: Box<str>,
}

/// everything paid for one unit to who held it on a day, whatever the installments
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Total {
    pub ticker_number: u8,
    pub kind: Kind,
    pub record_date: NaiveDate,
    pub per_unit: Decimal,
}

/// a row of a supplement answer
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Dividend {
    label: Box<str>,
    rate: Box<str>,
    isin_code: Box<str>,
    last_date_prior: Box<str>,
    payment_date: Box<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Dividend,
    Jcp,
    FiiIncome,
    /// money given back by cutting the capital, which is not income
    CapitalReturn,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed {0}")]
    Malformed(Dividend),
    /// such as the interest a company adds to a late payment
    #[error("{0} is neither a dividend, JCP, FII income nor a capital return")]
    OtherKind(Dividend),
    #[error("malformed {0:?}")]
    MalformedOld(OldDividend),
}

pub type Result<T> = std::result::Result<T, Error>;

/// what the database keeps
const DECIMALS: u32 = 8;
/// b3's way of saying that the day of payment is not set
const NO_DATE: &str = "31/12/9999";

/// reads the payouts of the last year or so in a `GetListedSupplementCompany` or `GetListedSupplementFunds` answer
/// those of securities that are not traded, such as receipts, are skipped
pub fn payouts(answer: &str) -> Result<Vec<Result<Payout>>> {
    let Some(issuer) = issuer(answer)? else {
        return Ok(Vec::new());
    };
    let Issuer { cash_dividends } = serde_json::from_value(issuer)?;

    Ok(cash_dividends
        .into_iter()
        .flatten()
        .filter_map(|dividend| {
            let isin = &dividend.isin_code;
            let fund = isin.get(6..9) == Some("CTF");
            // bdrs are paid abroad, and what is left after fees and foreign tax is not told
            let ticker_number = ticker_number(isin).filter(|&number| number != BDR)?;

            Some(Payout::from_dividend(ticker_number, fund, dividend))
        })
        .collect())
}

/// reads one page of the dividends, JCP and capital returns a company ever paid, and how many pages there are
/// installments come as equal rows, which is why they must be added up
pub fn old_payouts(answer: &str) -> Result<(Vec<Total>, u32)> {
    let Page { page, results } = serde_json::from_value(unwrapped(answer)?)?;
    let totals = results.into_iter().filter_map(OldDividend::total).collect::<Result<_>>()?;

    Ok((totals, page.total_pages))
}

pub fn added_up(totals: impl IntoIterator<Item = Total>) -> Vec<Total> {
    let mut sums = BTreeMap::new();
    for Total { ticker_number, kind, record_date, per_unit } in totals {
        *sums.entry((ticker_number, kind, record_date)).or_default() += per_unit;
    }

    sums.into_iter()
        .map(|((ticker_number, kind, record_date), per_unit)| Total {
            ticker_number,
            kind,
            record_date,
            per_unit,
        })
        .collect()
}

/// numbers look like `1.000,50000000000`
fn number(text: &str) -> Option<Decimal> {
    Decimal::from_str_exact(&text.trim().replace('.', "").replace(',', ".")).ok()
}

fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%d/%m/%Y").ok()
}

fn rounded(value: Decimal) -> Decimal {
    value
        .round_dp_with_strategy(DECIMALS, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}

impl Payout {
    fn from_dividend(ticker_number: u8, fund: bool, dividend: Dividend) -> Result<Self> {
        let kind = match (fund, dividend.label.trim()) {
            (false, "DIVIDENDO") => Kind::Dividend,
            (false, "JRS CAP PROPRIO") => Kind::Jcp,
            (false, "REST CAP DIN") => Kind::CapitalReturn,
            (true, "RENDIMENTO") => Kind::FiiIncome,
            _ => return Err(Error::OtherKind(dividend)),
        };
        let pay_date = match &*dividend.payment_date {
            "" | NO_DATE => Some(None),
            day => date(day).map(Some),
        };
        let parsed = number(&dividend.rate).zip(date(&dividend.last_date_prior)).zip(pay_date);
        let Some(((rate, record_date), pay_date)) = parsed else {
            return Err(Error::Malformed(dividend));
        };

        Ok(Self {
            ticker_number,
            kind,
            record_date,
            pay_date,
            per_unit: rounded(rate),
        })
    }
}

impl OldDividend {
    /// `None` for what is not a dividend, JCP or capital return, or is of a security that is not traded
    fn total(self) -> Option<Result<Total>> {
        let ticker_number = match self.type_stock.trim() {
            "ON" => 3,
            "PN" => 4,
            "PNA" => 5,
            "PNB" => 6,
            "PNC" => 7,
            "PND" => 8,
            "UNT" => 11,
            _ => return None,
        };
        let kind = match self.corporate_action.trim() {
            "DIVIDENDO" => Kind::Dividend,
            "JRS CAP PROPRIO" => Kind::Jcp,
            "REST CAP DIN" => Kind::CapitalReturn,
            _ => return None,
        };
        let per_unit = number(&self.value_cash)
            .zip(number(&self.ratio))
            .and_then(|(value, units)| value.checked_div(units));
        let Some((per_unit, record_date)) = per_unit.zip(date(&self.last_date_prior_ex)) else {
            return Some(Err(Error::MalformedOld(self)));
        };

        Some(Ok(Total {
            ticker_number,
            kind,
            record_date,
            per_unit: rounded(per_unit),
        }))
    }
}

impl fmt::Display for Dividend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { label, rate, isin_code, last_date_prior, .. } = self;

        write!(formatter, "{label} of {rate} for {isin_code} held on {last_date_prior}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dividend(label: &str, isin: &str, rate: &str, record: &str, paid: &str) -> String {
        format!(
            r#"{{"isinCode":"{isin}","label":"{label}","rate":"{rate}","lastDatePrior":"{record}","paymentDate":"{paid}"}}"#
        )
    }

    fn payout(
        ticker_number: u8,
        kind: Kind,
        record_date: &str,
        pay_date: Option<&str>,
        per_unit: &str,
    ) -> Payout {
        Payout {
            ticker_number,
            kind,
            record_date: record_date.parse().unwrap(),
            pay_date: pay_date.map(|day| day.parse().unwrap()),
            per_unit: per_unit.parse().unwrap(),
        }
    }

    #[test]
    fn reads_the_payouts_of_each_class() {
        let rows = [
            dividend("DIVIDENDO", "BRPETRACNOR9", "1,21035949000", "07/12/2026", "23/12/2026"),
            dividend("JRS CAP PROPRIO", "BRPETRACNPR6", "0,23172427000", "21/12/2026", ""),
            dividend("JRS CAP PROPRIO", "BRBBASACNOR3", "0,10245643978", "01/09/2026", NO_DATE),
            dividend("RENDIMENTO", "BRBBASA04OR8", "0,00281361809", "01/09/2026", "11/09/2026"),
        ];
        let answer = format!(r#"[{{"cashDividends":[{}]}}]"#, rows.join(","));
        let wrapped = serde_json::to_string(&answer).unwrap();

        let payouts: Vec<_> = payouts(&wrapped).unwrap().into_iter().map(Result::unwrap).collect();
        assert_eq!(
            payouts,
            [
                payout(3, Kind::Dividend, "2026-12-07", Some("2026-12-23"), "1.21035949"),
                payout(4, Kind::Jcp, "2026-12-21", None, "0.23172427"),
                payout(3, Kind::Jcp, "2026-09-01", None, "0.10245644"),
            ]
        );
    }

    #[test]
    fn tells_income_from_interest_and_capital() {
        let rows = [
            dividend("RENDIMENTO", "BRHGLGCTF004", "1,17000000000", "30/11/2026", "14/12/2026"),
            dividend("AMORTIZACAO RF", "BRHGLGCTF004", "2,00000000000", "30/11/2026", ""),
            dividend("RENDIMENTO", "BRBBASACNOR3", "0,00281361809", "01/09/2026", "11/09/2026"),
            dividend("REST CAP DIN", "BRVIVTACNOR0", "1,25171862845", "22/05/2026", "14/07/2026"),
        ];
        let answer = format!(r#"{{"cashDividends":[{}]}}"#, rows.join(","));

        let mut payouts = payouts(&answer).unwrap().into_iter();

        assert_eq!(
            payouts.next().unwrap().unwrap(),
            payout(11, Kind::FiiIncome, "2026-11-30", Some("2026-12-14"), "1.17")
        );
        let vivo = payout(3, Kind::CapitalReturn, "2026-05-22", Some("2026-07-14"), "1.25171863");
        assert_eq!(payouts.next_back().unwrap().unwrap(), vivo);
        let skipped: Vec<_> = payouts.map(|payout| payout.unwrap_err().to_string()).collect();
        assert_eq!(skipped.len(), 2);
        assert_eq!(
            skipped[1],
            "RENDIMENTO of 0,00281361809 for BRBBASACNOR3 held on 01/09/2026 \
            is neither a dividend, JCP, FII income nor a capital return"
        );
    }

    #[test]
    fn adds_up_the_installments_of_old_payouts() {
        let row = |stock: &str, action: &str, value: &str, ratio: &str, day: &str| {
            format!(
                r#"{{"typeStock":"{stock}","corporateAction":"{action}","valueCash":"{value}","ratio":"{ratio}","lastDatePriorEx":"{day}"}}"#
            )
        };
        let rows = [
            row("PN", "JRS CAP PROPRIO", "0,10569805", "1", "29/09/2025"),
            row("PN", "JRS CAP PROPRIO", "0,10569805", "1", "29/09/2025"),
            row("ON", "DIVIDENDO", "0,2551", "1000", "29/04/1996"),
            row("PN", "RENDIMENTO", "0,04", "1", "29/03/2004"),
        ];
        let answer = format!(r#"{{"page":{{"totalPages":3}},"results":[{}]}}"#, rows.join(","));

        let (totals, pages) = old_payouts(&answer).unwrap();
        let total = |ticker_number, kind, day: &str, per_unit: &str| Total {
            ticker_number,
            kind,
            record_date: day.parse().unwrap(),
            per_unit: per_unit.parse().unwrap(),
        };
        assert_eq!(pages, 3);
        assert_eq!(
            added_up(totals),
            [
                total(3, Kind::Dividend, "1996-04-29", "0.0002551"),
                total(4, Kind::Jcp, "2025-09-29", "0.2113961"),
            ]
        );
    }
}
