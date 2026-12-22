use std::{
    io::{self, BufRead, ErrorKind},
    ops::Range,
    str::FromStr,
};

use chrono::NaiveDate;
use rust_decimal::Decimal;

/// a closing price as traded, not adjusted for splits or payouts
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub ticker: String,
    pub quoted_on: NaiveDate,
    pub close: Decimal,
}

const DAILY_QUOTE: &[u8] = b"01";
const CASH_MARKET: &[u8] = b"010";

const DATE: Range<usize> = 2..10;
const TICKER: Range<usize> = 12..24;
const MARKET: Range<usize> = 24..27;
const CLOSE: Range<usize> = 108..121;
const PRICE_FACTOR: Range<usize> = 210..217;

/// reads the cash market quotes of an unzipped COTAHIST file, skipping
/// fractional lots, options and forwards
pub fn quotes(reader: impl BufRead) -> impl Iterator<Item = io::Result<Quote>> {
    reader
        .split(b'\n')
        .enumerate()
        .filter_map(|(index, record)| match record {
            Ok(record) if !is_cash_quote(&record) => None,
            Ok(record) => Some(Quote::parse(&record).ok_or_else(|| {
                io::Error::new(
                    ErrorKind::InvalidData,
                    format!("malformed COTAHIST record on line {}", index + 1),
                )
            })),
            Err(error) => Some(Err(error)),
        })
}

impl Quote {
    fn parse(record: &[u8]) -> Option<Self> {
        let cents = number(record, CLOSE)?;
        // some assets are quoted per 100 or 1,000 units
        let factor = number::<u32>(record, PRICE_FACTOR)?;

        Some(Self {
            ticker: text(record, TICKER)?.to_owned(),
            quoted_on: NaiveDate::parse_from_str(text(record, DATE)?, "%Y%m%d").ok()?,
            close: Decimal::new(cents, 2).checked_div(factor.into())?,
        })
    }
}

fn is_cash_quote(record: &[u8]) -> bool {
    record.starts_with(DAILY_QUOTE)
        && record
            .get(MARKET)
            .is_none_or(|market| market == CASH_MARKET)
}

fn text(record: &[u8], field: Range<usize>) -> Option<&str> {
    str::from_utf8(record.get(field)?)
        .ok()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn number<T: FromStr>(record: &[u8], field: Range<usize>) -> Option<T> {
    text(record, field)?.parse().ok()
}
