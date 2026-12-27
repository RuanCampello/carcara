use chrono::{Datelike, NaiveDate, Weekday};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use serde::Deserialize;
use serde_json::Value;
use std::fmt;

/// an event that changes how many shares of one class there are: every `denominator` units become `numerator`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    /// what follows the company's four letters in the ticker, such as 3 in BBAS3
    pub ticker_number: u8,
    pub kind: Kind,
    pub ex_date: NaiveDate,
    pub numerator: i32,
    pub denominator: i32,
}

/// what holders are given other than money or more of the same: shares of another company or class,
/// or the right to buy new ones
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Allotment {
    /// what follows the four letters in the ticker of what is held
    pub ticker_number: u8,
    pub given: String,
    /// the last day one must hold to be given it
    pub record_date: NaiveDate,
    /// how many are given for each unit held
    pub units: Decimal,
    /// what each costs, `None` when they are free
    pub price: Option<Decimal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Company {
    stock_dividends: Option<Vec<Event>>,
    subscriptions: Option<Vec<Subscription>>,
}

/// the right to buy new shares as B3 words it
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Subscription {
    percentage: Box<str>,
    price_unit: Box<str>,
    isin_code: Box<str>,
    asset_issued: Box<str>,
    last_date_prior: Box<str>,
}

/// a corporate event as B3 words it
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    label: Box<str>,
    factor: Box<str>,
    isin_code: Box<str>,
    /// what holders are given, which for a bonus may be another class of shares
    asset_issued: Box<str>,
    last_date_prior: Box<str>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Split,
    ReverseSplit,
    /// new shares given for free, in the same class
    Bonus,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed {0}")]
    Malformed(Event),
    #[error("cannot store the ratio of {0}")]
    Ratio(Event),
}

pub type Result<T> = std::result::Result<T, Error>;

/// stands for every BDR, whose isin does not tell between numbers such as 34 and 39
pub const BDR: u8 = 34;

/// reads the splits, reverse splits and bonuses of a `GetListedSupplementCompany` or `GetListedSupplementFunds` answer
/// other events and those of securities that are not traded, such as receipts, are skipped
pub fn splits(answer: &str) -> Result<Vec<Result<Split>>> {
    let Some(issuer) = issuer(answer)? else {
        return Ok(Vec::new());
    };
    let Company { stock_dividends, .. } = serde_json::from_value(issuer)?;

    Ok(stock_dividends
        .into_iter()
        .flatten()
        .filter_map(|event| {
            let kind = match &*event.label {
                "DESDOBRAMENTO" => Kind::Split,
                "GRUPAMENTO" => Kind::ReverseSplit,
                "BONIFICACAO" if event.asset_issued == event.isin_code => Kind::Bonus,
                _ => return None,
            };
            let ticker_number = ticker_number(&event.isin_code)?;

            Some(Split::parse(ticker_number, kind, event))
        })
        .collect())
}

/// reads the spin-offs, the bonuses in another class and the subscriptions of a `GetListedSupplementCompany` answer
/// what is malformed or not traded, such as rights to debentures, is skipped
pub fn allotments(answer: &str) -> Result<Vec<Allotment>> {
    let Some(issuer) = issuer(answer)? else {
        return Ok(Vec::new());
    };
    let Company { stock_dividends, subscriptions } = serde_json::from_value(issuer)?;
    let gifts = stock_dividends.into_iter().flatten().filter_map(Event::gift);
    let rights = subscriptions.into_iter().flatten().filter_map(Subscription::right);

    Ok(gifts.chain(rights).collect())
}

/// the number CVM knows the company of a `GetListedSupplementCompany` answer by
pub fn cvm_code(answer: &str) -> Result<Option<i32>> {
    Ok(unwrapped(answer)?[0]["codeCVM"].as_str().and_then(|code| code.parse().ok()))
}

/// the name `GetListedCashDividends` wants for the company of a `GetListedSupplementCompany` answer
pub fn trading_name(answer: &str) -> Result<Option<String>> {
    let answer = unwrapped(answer)?;
    let name = answer[0]["tradingName"]
        .as_str()
        .map(|name| name.trim().replace(['/', '.'], ""));

    Ok(name.filter(|name| !name.is_empty()))
}

/// b3 sometimes wraps its json in a json string
pub(crate) fn unwrapped(answer: &str) -> serde_json::Result<Value> {
    match serde_json::from_str(answer)? {
        Value::String(wrapped) => serde_json::from_str(&wrapped),
        value => Ok(value),
    }
}

/// companies come in a list, a fund may come on its own
pub(crate) fn issuer(answer: &str) -> serde_json::Result<Option<Value>> {
    Ok(match unwrapped(answer)? {
        Value::Array(issuers) => issuers.into_iter().next(),
        issuer => Some(issuer),
    })
}

/// the ticker of a share or unit, by its isin
fn ticker(isin: &str) -> Option<String> {
    let number = ticker_number(isin).filter(|number| *number != BDR)?;
    Some(format!("{}{number}", isin.get(2..6)?))
}

/// numbers look like `4.900,00000000000`
fn number(text: &str) -> Option<Decimal> {
    Decimal::from_str_exact(&text.replace('.', "").replace(',', ".")).ok()
}

fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%d/%m/%Y").ok()
}

pub(crate) fn ticker_number(isin: &str) -> Option<u8> {
    match isin.get(6..11)? {
        "ACNOR" => Some(3),
        "ACNPR" => Some(4),
        "ACNPA" => Some(5),
        "ACNPB" => Some(6),
        "ACNPC" => Some(7),
        "ACNPD" => Some(8),
        unit if ["CDAM", "UNT", "CTF"].iter().any(|kind| unit.starts_with(kind)) => Some(11),
        bdr if bdr.starts_with("BDR") => Some(BDR),
        _ => None,
    }
}

/// a holiday may be returned, which is harmless as nothing trades on it
fn next_weekday(day: NaiveDate) -> Option<NaiveDate> {
    day.iter_days()
        .skip(1)
        .find(|day| !matches!(day.weekday(), Weekday::Sat | Weekday::Sun))
}

/// b3 rounds the factor of a 15 to 1 reverse split to `0,06666666667`
fn whole_reciprocal(factor: Decimal) -> Option<i32> {
    if factor <= Decimal::ZERO || factor >= Decimal::ONE {
        return None;
    }
    let old = Decimal::ONE.checked_div(factor)?.round();

    ((factor - Decimal::ONE / old).abs() < Decimal::new(1, 10))
        .then(|| i32::try_from(old).ok())
        .flatten()
}

fn exact_ratio(value: Decimal) -> Option<(i128, i128)> {
    let value = value.normalize();
    let denominator = 10_i128.checked_pow(value.scale())?;
    let divisor = greatest_common_divisor(value.mantissa(), denominator);

    Some((value.mantissa() / divisor, denominator / divisor))
}

/// b3 sends 30% as `30,00000002726` and a third as `33,33333333333`, so this looks for the first
/// continued fraction that rounds to the same percentage with 6 decimals
fn simplest_ratio(percentage: Decimal) -> Option<(i128, i128)> {
    const WHOLE: i128 = 100_000_000;

    let millionths = percentage.checked_mul(Decimal::from(1_000_000))?.round().to_i128()?;
    let (mut dividend, mut divisor) = (millionths, WHOLE);
    let (mut last, mut ratio) = ((0, 1), (1, 0));

    while (millionths * ratio.1 - WHOLE * ratio.0).abs() * 2 > ratio.1 {
        let quotient = dividend / divisor;
        (last, ratio) = (ratio, (quotient * ratio.0 + last.0, quotient * ratio.1 + last.1));
        (dividend, divisor) = (divisor, dividend % divisor);
    }
    Some(ratio)
}

const fn greatest_common_divisor(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

impl Split {
    fn parse(ticker_number: u8, kind: Kind, event: Event) -> Result<Self> {
        let parsed = number(&event.factor).zip(date(&event.last_date_prior).and_then(next_weekday));
        let Some((factor, ex_date)) = parsed else {
            return Err(Error::Malformed(event));
        };
        let Some((numerator, denominator)) = kind.ratio(factor) else {
            return Err(Error::Ratio(event));
        };

        Ok(Self { ticker_number, kind, ex_date, numerator, denominator })
    }
}

impl Event {
    /// `None` for what gives more of the same, or swaps all the shares for others
    fn gift(self) -> Option<Allotment> {
        let gives = ["CIS RED CAP", "CIS RED CAP QTD", "REST CAP ACOES", "BONIFICACAO"];
        if !gives.contains(&&*self.label) || self.asset_issued == self.isin_code {
            return None;
        }

        Some(Allotment {
            ticker_number: ticker_number(&self.isin_code)?,
            given: ticker(&self.asset_issued)?,
            record_date: date(&self.last_date_prior)?,
            units: number(&self.factor)? / Decimal::ONE_HUNDRED,
            price: None,
        })
    }
}

impl Subscription {
    fn right(self) -> Option<Allotment> {
        Some(Allotment {
            ticker_number: ticker_number(&self.isin_code)?,
            given: ticker(&self.asset_issued)?,
            record_date: date(&self.last_date_prior)?,
            units: number(&self.percentage)? / Decimal::ONE_HUNDRED,
            price: Some(number(&self.price_unit)?),
        })
    }
}

impl Kind {
    /// the factor of a split or bonus is the percentage of shares added, a reverse split's is the multiplier
    fn ratio(self, factor: Decimal) -> Option<(i32, i32)> {
        let (numerator, denominator) = match self {
            Self::Split | Self::Bonus => simplest_ratio(factor.checked_add(Decimal::ONE_HUNDRED)?)?,
            Self::ReverseSplit => match whole_reciprocal(factor) {
                Some(old) => return Some((1, old)),
                None => exact_ratio(factor)?,
            },
        };
        if numerator <= 0 {
            return None;
        }

        Some((i32::try_from(numerator).ok()?, i32::try_from(denominator).ok()?))
    }
}

impl fmt::Display for Event {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { label, factor, isin_code, last_date_prior, .. } = self;

        write!(formatter, "{label} of {isin_code} after {last_date_prior} with factor {factor}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(events: &[(&str, &str, &str, &str)]) -> String {
        let events: Vec<String> = events
            .iter()
            .map(|(label, factor, isin, day)| {
                format!(
                    r#"{{"factor":"{factor}","isinCode":"{isin}","assetIssued":"{isin}","label":"{label}","lastDatePrior":"{day}"}}"#
                )
            })
            .collect();

        format!(r#"[{{"code":"BBAS","stockDividends":[{}]}}]"#, events.join(","))
    }

    fn split(ticker_number: u8, kind: Kind, ex_date: &str, ratio: (i32, i32)) -> Split {
        let (numerator, denominator) = ratio;

        Split {
            ticker_number,
            kind,
            ex_date: ex_date.parse().unwrap(),
            numerator,
            denominator,
        }
    }

    fn read(answer: &str) -> Vec<Split> {
        splits(answer).unwrap().into_iter().map(Result::unwrap).collect()
    }

    fn reverse_split(factor: &str) -> Result<Split> {
        let answer = answer(&[("GRUPAMENTO", factor, "BRHAPVACNOR4", "05/06/2025")]);
        splits(&answer).unwrap().remove(0)
    }

    #[test]
    fn reads_splits_and_reverse_splits_of_traded_securities() {
        let answer = answer(&[
            ("DESDOBRAMENTO", "100,00000000000", "BRBBASA04OR8", "15/04/2024"),
            ("DESDOBRAMENTO", "100,00000000000", "BRBBASACNOR3", "15/04/2024"),
            ("GRUPAMENTO", "0,10000000000", "BRMGLUACNOR2", "24/05/2024"),
            ("GRUPAMENTO", "0,00100000000", "BRBBASN01OR7", "23/01/2004"),
            ("BONIFICACAO", "30,00000002726", "BRCMIGACNPR3", "29/04/2024"),
            ("DESDOBRAMENTO", "4.900,00000000000", "BRBBDCACNPR8", "08/06/2009"),
            ("DESDOBRAMENTO", "400,00000000000", "BRKLBNCDAM18", "24/03/2014"),
            ("DESDOBRAMENTO", "300,00000000000", "BRBPACUNT006", "30/06/2021"),
        ]);

        assert_eq!(
            read(&answer),
            [
                split(3, Kind::Split, "2024-04-16", (2, 1)),
                split(3, Kind::ReverseSplit, "2024-05-27", (1, 10)),
                split(4, Kind::Bonus, "2024-04-30", (13, 10)),
                split(4, Kind::Split, "2009-06-09", (50, 1)),
                split(11, Kind::Split, "2014-03-25", (5, 1)),
                split(11, Kind::Split, "2021-07-01", (4, 1)),
            ]
        );
    }

    #[test]
    fn reads_an_answer_wrapped_in_a_string() {
        let answer = answer(&[("DESDOBRAMENTO", "50,00000000000", "BRITSAACNPR7", "15/04/2024")]);
        let wrapped = serde_json::to_string(&answer).unwrap();

        assert_eq!(read(&wrapped), [split(4, Kind::Split, "2024-04-16", (3, 2))]);
    }

    #[test]
    fn reads_the_cvm_code() {
        assert_eq!(cvm_code(r#"[{"codeCVM":"7617"}]"#).unwrap(), Some(7617));
        assert_eq!(cvm_code("[]").unwrap(), None);
        assert_eq!(
            trading_name(r#"[{"tradingName":"CIA/SA.      "}]"#).unwrap().as_deref(),
            Some("CIASA")
        );
    }

    #[test]
    fn reads_the_split_of_a_fund() {
        let answer = r#"{"code":"SPXI","stockDividends":[{"factor":"700,00000000000",
            "isinCode":"BRSPXICTF003","assetIssued":"BRSPXICTF003","label":"DESDOBRAMENTO",
            "lastDatePrior":"21/01/2026"}]}"#;

        assert_eq!(read(answer), [split(11, Kind::Split, "2026-01-22", (8, 1))]);
        assert_eq!(read(r#"{"code":"BOVA","stockDividends":null}"#), []);
    }

    #[test]
    fn skips_a_bonus_paid_in_another_class() {
        let bonus = answer(&[("BONIFICACAO", "10,00000000000", "BRITSAACNOR9", "15/04/2024")]);
        let other =
            bonus.replace(r#""assetIssued":"BRITSAACNOR9""#, r#""assetIssued":"BRITSAACNPR7""#);

        assert_eq!(read(&bonus), [split(3, Kind::Bonus, "2024-04-16", (11, 10))]);
        assert_eq!(read(&other), []);
    }

    #[test]
    fn recovers_the_ratios_b3_rounds() {
        for (factor, ratio) in [
            ("0,06666666667", (1, 15)),
            ("0,01818181819", (1, 55)),
            ("0,00395256920", (1, 253)),
            ("0,40000000000", (2, 5)),
        ] {
            let parsed = reverse_split(factor).unwrap();
            assert_eq!(parsed, split(3, Kind::ReverseSplit, "2025-06-06", ratio));
        }

        for (factor, ratio) in [
            ("33,33333333333", (4, 3)),
            ("66,66666700000", (5, 3)),
            ("14,28571428571", (8, 7)),
            ("4,50000000000", (209, 200)),
            ("30,00000002726", (13, 10)),
        ] {
            let bonus = answer(&[("BONIFICACAO", factor, "BRPETRACNPR6", "25/03/1994")]);
            assert_eq!(read(&bonus), [split(4, Kind::Bonus, "1994-03-28", ratio)]);
        }
    }

    #[test]
    fn names_the_event_it_cannot_read() {
        for factor in ["0,00000000000", "-1,00000000000", "0,66666666667"] {
            assert!(matches!(reverse_split(factor), Err(Error::Ratio(_))));
        }

        let error = reverse_split("ten").unwrap_err();
        assert_eq!(
            error.to_string(),
            "malformed GRUPAMENTO of BRHAPVACNOR4 after 05/06/2025 with factor ten"
        );
    }

    #[test]
    fn reads_other_shares_and_rights() {
        let event = |label: &str, factor: &str, held: &str, given: &str| {
            format!(
                r#"{{"factor":"{factor}","isinCode":"{held}","assetIssued":"{given}","label":"{label}","lastDatePrior":"16/12/2021"}}"#
            )
        };
        let events = [
            event("REST CAP ACOES", "33,23734530000", "BRBRAPACNPR2", "BRVALEACNOR0"),
            event("CIS RED CAP", "100,00000000000", "BRBRAPACNPR2", "BRBRAPACNPR2"),
            event("BONIFICACAO", "26,28378881074", "BRAXIAACNPB1", "BRAXIAACNPC9"),
            event("INCORPORACAO", "100,00000000000", "BRNATUACNOR6", "BRNTCOACNOR5"),
        ];
        let answer = format!(
            r#"[{{"stockDividends":[{}],"subscriptions":[{{"assetIssued":"BRITSAACNPR7",
            "percentage":"1,37666780000","priceUnit":"6,70000000000","isinCode":"BRITSAACNPR7",
            "label":"SUBSCRICAO","lastDatePrior":"17/02/2025"}}]}}]"#,
            events.join(",")
        );
        let allotment =
            |ticker_number, given: &str, day: &str, units: &str, price: Option<&str>| Allotment {
                ticker_number,
                given: given.to_owned(),
                record_date: day.parse().unwrap(),
                units: units.parse().unwrap(),
                price: price.map(|price| price.parse().unwrap()),
            };

        assert_eq!(
            allotments(&answer).unwrap(),
            [
                allotment(4, "VALE3", "2021-12-16", "0.332373453", None),
                allotment(6, "AXIA7", "2021-12-16", "0.2628378881074", None),
                allotment(4, "ITSA4", "2025-02-17", "0.013766678", Some("6.7")),
            ]
        );
        assert_eq!(allotments("[]").unwrap(), []);
    }
}
