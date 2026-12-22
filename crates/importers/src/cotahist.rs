use std::{
    io::{self, BufRead, ErrorKind},
    ops::Range,
    str::FromStr,
};

use chrono::NaiveDate;
use rust_decimal::Decimal;

/// A closing price in reais as traded, not adjusted for splits or payouts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub ticker: String,
    pub name: String,
    pub class: AssetClass,
    pub quoted_on: NaiveDate,
    pub close: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetClass {
    Stock,
    Etf,
    /// Real estate funds and Fiagros.
    Fii,
    /// Listed funds that are neither FIIs nor ETFs, such as FI-Infra and FIP.
    Fund,
    Bdr,
}

const DAILY_QUOTE: &[u8] = b"01";
const CASH_MARKET: &[u8] = b"010";
const REAL: &[u8] = b"R$  ";
const NO_CLOSE: &[u8] = b"0000000000000";
const ASSET_KINDS: [&[u8]; 5] = [b"ACN", b"CDA", b"UNT", b"CTF", b"BDR"];

const DATE: Range<usize> = 2..10;
const BOARD: Range<usize> = 10..12;
const TICKER: Range<usize> = 12..24;
const MARKET: Range<usize> = 24..27;
const NAME: Range<usize> = 27..39;
const CURRENCY: Range<usize> = 52..56;
const CLOSE: Range<usize> = 108..121;
const PRICE_FACTOR: Range<usize> = 210..217;
const ISIN: Range<usize> = 230..242;

const FUND_NAMES: [&str; 17] = [
    "FDC", "FDO", "FI", "FIA", "FIC", "FIDC", "FIM", "FINAM", "FINOR", "FIP", "FIQ", "FIRF",
    "FISET", "FUNDES", "FUNRES", "ISENTO", "SPARTA",
];

/// Reads the cash market quotes of an unzipped COTAHIST file. Fractional lots,
/// derivatives, rights, receipts, prices from before the real and records
/// without a closing price are skipped.
pub fn quotes(reader: impl BufRead) -> impl Iterator<Item = io::Result<Quote>> {
    reader
        .split(b'\n')
        .enumerate()
        .filter_map(|(index, record)| match record {
            Ok(record) if !is_asset_quote(&record) => None,
            Ok(record) => Some(Quote::parse(&record).ok_or_else(|| {
                io::Error::new(
                    ErrorKind::InvalidData,
                    format!("malformed COTAHIST record on line {}", index + 1),
                )
            })),
            Err(error) => Some(Err(error)),
        })
}

/// Truncated records pass, so that parsing them reports an error.
fn is_asset_quote(record: &[u8]) -> bool {
    let is = |field, expected: &[&[u8]]| {
        record
            .get(field)
            .is_none_or(|value| expected.contains(&value))
    };

    record.starts_with(DAILY_QUOTE)
        && is(MARKET, &[CASH_MARKET])
        && is(CURRENCY, &[REAL])
        && record.get(CLOSE).is_none_or(|close| close != NO_CLOSE)
        && record.get(ISIN).is_none_or(is_asset)
}

/// Until 1995 shares had codes such as `TBRSACPN` instead of an ISIN.
fn is_asset(isin: &[u8]) -> bool {
    ASSET_KINDS.contains(&&isin[6..9]) || matches!(&isin[4..8], b"ACON" | b"ACPN")
}

/// COTAHIST is encoded in Latin-1, where every byte is its own code point.
fn text(record: &[u8], field: Range<usize>) -> Option<String> {
    let text: String = record.get(field)?.iter().copied().map(char::from).collect();
    let text = text.trim();

    (!text.is_empty()).then(|| text.to_owned())
}

fn number<T: FromStr>(record: &[u8], field: Range<usize>) -> Option<T> {
    text(record, field)?.parse().ok()
}

impl Quote {
    fn parse(record: &[u8]) -> Option<Self> {
        let cents = number(record, CLOSE)?;
        // Some assets are quoted per 100 or 1,000 units.
        let factor = number::<u32>(record, PRICE_FACTOR)?;
        let ticker = text(record, TICKER)?;
        let name = text(record, NAME).unwrap_or_else(|| ticker.clone());

        Some(Self {
            ticker,
            class: AssetClass::of(record.get(ISIN)?, record.get(BOARD)?, &name),
            name,
            quoted_on: NaiveDate::parse_from_str(&text(record, DATE)?, "%Y%m%d").ok()?,
            close: Decimal::new(cents, 2).checked_div(factor.into())?,
        })
    }
}

impl AssetClass {
    /// B3 lists ETFs and most other funds on the same board, so only their
    /// names tell them apart.
    fn of(isin: &[u8], board: &[u8], name: &str) -> Self {
        let mut words = name.split_whitespace();
        let is_fund = words.clone().any(|word| FUND_NAMES.contains(&word))
            || (name.contains("INFR") && !name.starts_with("TREND"));

        match (&isin[6..9], board, words.next()) {
            (b"BDR", ..) => Self::Bdr,
            (b"CTF", b"12" | b"13", _) | (b"CTF", _, Some("FII" | "FIAGRO")) => Self::Fii,
            (b"CTF", ..) if is_fund => Self::Fund,
            (b"CTF", ..) => Self::Etf,
            _ => Self::Stock,
        }
    }
}
