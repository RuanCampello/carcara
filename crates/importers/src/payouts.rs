use crate::supplement::{ticker_number, unwrapped};
use chrono::NaiveDate;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;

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
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed {0}")]
    Malformed(Dividend),
    /// such as a capital restitution, or the interest a company adds to a late payment
    #[error("{0} is neither a dividend, JCP nor FII income")]
    OtherKind(Dividend),
}

pub type Result<T> = std::result::Result<T, Error>;

/// what the database keeps
const DECIMALS: u32 = 8;
/// b3's way of saying that the day of payment is not set
const NO_DATE: &str = "31/12/9999";

/// reads the payouts of the last year or so in a `GetListedSupplementCompany` or `GetListedSupplementFunds` answer
/// those of securities that are not traded, such as receipts, are skipped
pub fn payouts(answer: &str) -> Result<Vec<Result<Payout>>> {
    // companies come in a list, a fund may come on its own
    let issuer = match unwrapped(answer)? {
        Value::Array(issuers) => issuers.into_iter().next(),
        issuer => Some(issuer),
    };
    let Some(issuer) = issuer else {
        return Ok(Vec::new());
    };
    let Issuer { cash_dividends } = serde_json::from_value(issuer)?;

    Ok(cash_dividends
        .into_iter()
        .flatten()
        .filter_map(|dividend| {
            let isin = &dividend.isin_code;
            let (ticker_number, fund) = match isin.get(6..9) {
                Some("CTF") => (11, true),
                _ => (ticker_number(isin)?, false),
            };

            Some(Payout::from_dividend(ticker_number, fund, dividend))
        })
        .collect())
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
    fn tells_fii_income_from_the_interest_and_capital_companies_pay() {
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
        let skipped: Vec<_> = payouts.map(|payout| payout.unwrap_err().to_string()).collect();
        assert_eq!(skipped.len(), 3);
        assert_eq!(
            skipped[2],
            "REST CAP DIN of 1,25171862845 for BRVIVTACNOR0 held on 22/05/2026 \
            is neither a dividend, JCP nor FII income"
        );
    }
}
