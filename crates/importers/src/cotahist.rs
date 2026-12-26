use std::{
    io::{self, BufRead},
    ops::Range,
    str::FromStr,
};

use chrono::NaiveDate;
use rust_decimal::Decimal;

/// a closing price in reais as traded, not adjusted for splits or payouts
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    pub ticker: String,
    pub name: String,
    pub class: AssetClass,
    pub quoted_on: NaiveDate,
    pub close: Decimal,
    /// how much was traded on the day, in reais
    pub volume: Decimal,
}

/// what kind of asset a ticker is, guessed from its ISIN, board and name
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetClass {
    Stock,
    Etf,
    /// Real estate funds
    Fii,
    /// Listed funds that are neither FIIs nor ETFs, such as FI-Infra and FIP
    Fund,
    Bdr,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("malformed COTAHIST record on line {line}")]
    Malformed { line: usize },
}

pub type Result<T> = std::result::Result<T, Error>;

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
const VOLUME: Range<usize> = 170..188;
const PRICE_FACTOR: Range<usize> = 210..217;
const ISIN: Range<usize> = 230..242;

const FUND_NAMES: [&str; 17] = [
    "FDC", "FDO", "FI", "FIA", "FIC", "FIDC", "FIM", "FINAM", "FINOR", "FIP", "FIQ", "FIRF",
    "FISET", "FUNDES", "FUNRES", "ISENTO", "SPARTA",
];

/// reads the cash market quotes of an unzipped COTAHIST file
/// Fractional lots, derivatives, rights, receipts, prices from before the real and records
/// without a closing price are skipped
pub fn quotes(reader: impl BufRead) -> impl Iterator<Item = Result<Quote>> {
    reader.split(b'\n').enumerate().filter_map(|(index, record)| match record {
        Ok(record) if !is_asset_quote(&record) => None,
        Ok(record) => Some(Quote::parse(&record).ok_or(Error::Malformed { line: index + 1 })),
        Err(error) => Some(Err(error.into())),
    })
}

/// truncated records pass, so that parsing them reports an error
fn is_asset_quote(record: &[u8]) -> bool {
    let is =
        |field, expected: &[&[u8]]| record.get(field).is_none_or(|value| expected.contains(&value));

    record.starts_with(DAILY_QUOTE)
        && is(MARKET, &[CASH_MARKET])
        && is(CURRENCY, &[REAL])
        && record.get(CLOSE).is_none_or(|close| close != NO_CLOSE)
        && record.get(ISIN).is_none_or(is_asset)
}

/// until 1995 shares had codes such as `TBRSACPN` instead of an isin
fn is_asset(isin: &[u8]) -> bool {
    ASSET_KINDS.contains(&&isin[6..9]) || matches!(&isin[4..8], b"ACON" | b"ACPN")
}

/// COTAHIST is encoded in Latin-1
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
            volume: Decimal::new(number(record, VOLUME)?, 2),
        })
    }
}

impl AssetClass {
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

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "00COTAHIST.2026BOVESPA 20261218";
    const PETR4: &str = "012026121802PETR4       010PETROBRAS   PN      N2   R$  000000000399900000000040800000000003991000000000405900000000040690000000004069000000000407037743000000000088519800000000359364857400000000000000009999123100000010000000000000BRPETRACNPR6231";
    const PETR4_FRACTIONAL: &str = "012026121896PETR4F      020PETROBRAS   PN      N2   R$  000000000400700000000040800000000003992000000000404500000000040750000000004073000000000407515095000000000000127526000000000515952326000000000000009999123100000010000000000000BRPETRACNPR6231";
    const FNOR11_PER_THOUSAND: &str = "012026121814FNOR11      010FINOR       CI *         R$  000000000007700000000000770000000000075000000000007600000000000750000000000070000000000007500034000000000000365000000000000000027967000000000000009999123100010000000000000000BRFNORCTF013002";
    const BGIP4_WITHOUT_CLOSE: &str = "012021051802BGIP4       010BANESE      PN           R$  000000000000000000000000000000000000000000000000222400000000000000000000002224000000000228600001000000000000000100000000000000222400000000000000009999123100000010000000000000BRBGIPACNPR8200";
    const TRAILER: &str = "99COTAHIST.2026BOVESPA 2026121800000000003";

    fn quote(ticker: &str, name: &str, class: AssetClass, close: &str, volume: &str) -> Quote {
        Quote {
            ticker: ticker.to_owned(),
            name: name.to_owned(),
            class,
            quoted_on: "2026-12-18".parse().unwrap(),
            close: close.parse().unwrap(),
            volume: volume.parse().unwrap(),
        }
    }

    fn parse(records: &[&str]) -> Result<Vec<Quote>> {
        quotes(records.join("\r\n").as_bytes()).collect()
    }

    #[test]
    fn reads_only_cash_market_closes() {
        let parsed = parse(&[HEADER, PETR4, PETR4_FRACTIONAL, TRAILER]).unwrap();
        assert_eq!(
            parsed,
            [quote("PETR4", "PETROBRAS", AssetClass::Stock, "40.69", "3593648574.00")]
        );
    }

    #[test]
    fn converts_prices_quoted_per_thousand_to_a_single_unit() {
        let parsed = parse(&[FNOR11_PER_THOUSAND]).unwrap();

        assert_eq!(parsed, [quote("FNOR11", "FINOR", AssetClass::Fund, "0.00075", "279.67")]);
    }

    #[test]
    fn skips_prices_before_the_real_and_subscription_rights() {
        let cruzeiros = PETR4.replace("R$  ", "CR$ ");
        let right = PETR4.replace("BRPETRACNPR6", "BRPETRD01PR6");

        assert_eq!(parse(&[&cruzeiros, &right]).unwrap(), []);
    }

    #[test]
    fn skips_records_without_a_closing_price() {
        assert_eq!(parse(&[BGIP4_WITHOUT_CLOSE]).unwrap(), []);
    }

    #[test]
    fn reads_shares_identified_by_the_codes_used_until_1995() {
        let share = PETR4.replace("BRPETRACNPR6", "PETRACPNA   ");
        let receipt = PETR4.replace("BRPETRACNPR6", "PETRR1PN    ");

        assert_eq!(
            parse(&[&share, &receipt]).unwrap(),
            [quote("PETR4", "PETROBRAS", AssetClass::Stock, "40.69", "3593648574.00")]
        );
    }

    #[test]
    fn names_an_asset_after_its_ticker_when_the_name_is_blank() {
        let unnamed = PETR4.replace("PETROBRAS", "         ");

        assert_eq!(
            parse(&[&unnamed]).unwrap(),
            [quote("PETR4", "PETR4", AssetClass::Stock, "40.69", "3593648574.00")]
        );
    }

    #[test]
    fn tells_asset_classes_apart() {
        let class_of = |board: &str, name: &str, isin: &str| {
            let record = PETR4
                .replacen("2026121802", &format!("20261218{board}"), 1)
                .replace("PETROBRAS   ", &format!("{name:<12}"))
                .replace("BRPETRACNPR6", isin);
            parse(&[&record]).unwrap()[0].class
        };

        assert_eq!(class_of("12", "KINEA", "BRKNRICTF007"), AssetClass::Fii);
        assert_eq!(class_of("14", "FIAGRO SUNO", "BRSNAGCTF005"), AssetClass::Fii);
        assert_eq!(class_of("14", "ISHARES BOVA", "BRBOVACTF003"), AssetClass::Etf);
        assert_eq!(class_of("14", "KINEA INFRAF", "BRKDIFCTF003"), AssetClass::Fund);
        assert_eq!(class_of("14", "FIA FATOR V", "BRSINCCTF003"), AssetClass::Fund);
        assert_eq!(class_of("34", "APPLE", "BRAAPLBDR004"), AssetClass::Bdr);
        assert_eq!(class_of("02", "KLABIN S/A", "BRKLBNCDAM18"), AssetClass::Stock);
    }

    #[test]
    fn reports_the_line_of_a_malformed_record() {
        let bad_date = PETR4.replace("20261218", "20261318");
        let zero_factor = PETR4.replace("99991231000000100", "99991231000000000");
        for bad in [&PETR4[..100], &PETR4[..20], &bad_date, &zero_factor] {
            let error = parse(&[HEADER, bad]).unwrap_err();
            assert!(matches!(error, Error::Malformed { line: 2 }));
            assert_eq!(error.to_string(), "malformed COTAHIST record on line 2");
        }
    }
}
