use carcara_importers::cotahist::{AssetClass, Quote, quotes};
use std::io::ErrorKind;

const HEADER: &str = "00COTAHIST.2026BOVESPA 20261218";
const PETR4: &str = "012026121802PETR4       010PETROBRAS   PN      N2   R$  000000000399900000000040800000000003991000000000405900000000040690000000004069000000000407037743000000000088519800000000359364857400000000000000009999123100000010000000000000BRPETRACNPR6231";
const PETR4_FRACTIONAL: &str = "012026121896PETR4F      020PETROBRAS   PN      N2   R$  000000000400700000000040800000000003992000000000404500000000040750000000004073000000000407515095000000000000127526000000000515952326000000000000009999123100000010000000000000BRPETRACNPR6231";
const FNOR11_PER_THOUSAND: &str = "012026121814FNOR11      010FINOR       CI *         R$  000000000007700000000000770000000000075000000000007600000000000750000000000070000000000007500034000000000000365000000000000000027967000000000000009999123100010000000000000000BRFNORCTF013002";
const BGIP4_WITHOUT_CLOSE: &str = "012021051802BGIP4       010BANESE      PN           R$  000000000000000000000000000000000000000000000000222400000000000000000000002224000000000228600001000000000000000100000000000000222400000000000000009999123100000010000000000000BRBGIPACNPR8200";
const TRAILER: &str = "99COTAHIST.2026BOVESPA 2026121800000000003";

fn quote(ticker: &str, name: &str, class: AssetClass, close: &str) -> Quote {
    Quote {
        ticker: ticker.to_owned(),
        name: name.to_owned(),
        class,
        quoted_on: "2026-12-18".parse().unwrap(),
        close: close.parse().unwrap(),
    }
}

fn parse(records: &[&str]) -> std::io::Result<Vec<Quote>> {
    quotes(records.join("\r\n").as_bytes()).collect()
}

#[test]
fn reads_only_cash_market_closes() {
    let parsed = parse(&[HEADER, PETR4, PETR4_FRACTIONAL, TRAILER]).unwrap();
    assert_eq!(
        parsed,
        [quote("PETR4", "PETROBRAS", AssetClass::Stock, "40.69")]
    );
}

#[test]
fn converts_prices_quoted_per_thousand_to_a_single_unit() {
    let parsed = parse(&[FNOR11_PER_THOUSAND]).unwrap();

    assert_eq!(
        parsed,
        [quote("FNOR11", "FINOR", AssetClass::Fund, "0.00075")]
    );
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
        [quote("PETR4", "PETROBRAS", AssetClass::Stock, "40.69")]
    );
}

#[test]
fn names_an_asset_after_its_ticker_when_the_name_is_blank() {
    let unnamed = PETR4.replace("PETROBRAS", "         ");

    assert_eq!(
        parse(&[&unnamed]).unwrap(),
        [quote("PETR4", "PETR4", AssetClass::Stock, "40.69")]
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
    assert_eq!(
        class_of("14", "FIAGRO SUNO", "BRSNAGCTF005"),
        AssetClass::Fii
    );
    assert_eq!(
        class_of("14", "ISHARES BOVA", "BRBOVACTF003"),
        AssetClass::Etf
    );
    assert_eq!(
        class_of("14", "KINEA INFRAF", "BRKDIFCTF003"),
        AssetClass::Fund
    );
    assert_eq!(
        class_of("14", "FIA FATOR V", "BRSINCCTF003"),
        AssetClass::Fund
    );
    assert_eq!(class_of("34", "APPLE", "BRAAPLBDR004"), AssetClass::Bdr);
    assert_eq!(
        class_of("02", "KLABIN S/A", "BRKLBNCDAM18"),
        AssetClass::Stock
    );
}

#[test]
fn reports_the_line_of_a_malformed_record() {
    let bad_date = PETR4.replace("20261218", "20261318");
    let zero_factor = PETR4.replace("99991231000000100", "99991231000000000");
    for bad in [&PETR4[..100], &PETR4[..20], &bad_date, &zero_factor] {
        let error = parse(&[HEADER, bad]).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        assert_eq!(error.to_string(), "malformed COTAHIST record on line 2");
    }
}
