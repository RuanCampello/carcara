use carcara_importers::cotahist::{Quote, quotes};
use std::io::ErrorKind;

const HEADER: &str = "00COTAHIST.2026BOVESPA 20261218";
const PETR4: &str = "012026121802PETR4       010PETROBRAS   PN      N2   R$  000000000399900000000040800000000003991000000000405900000000040690000000004069000000000407037743000000000088519800000000359364857400000000000000009999123100000010000000000000BRPETRACNPR6231";
const PETR4_FRACTIONAL: &str = "012026121896PETR4F      020PETROBRAS   PN      N2   R$  000000000400700000000040800000000003992000000000404500000000040750000000004073000000000407515095000000000000127526000000000515952326000000000000009999123100000010000000000000BRPETRACNPR6231";
const FNOR11_PER_THOUSAND: &str = "012026121814FNOR11      010FINOR       CI *         R$  000000000007700000000000770000000000075000000000007600000000000750000000000070000000000007500034000000000000365000000000000000027967000000000000009999123100010000000000000000BRFNORCTF013002";
const TRAILER: &str = "99COTAHIST.2026BOVESPA 2026121800000000003";

fn quote(ticker: &str, close: &str) -> Quote {
    Quote {
        ticker: ticker.to_owned(),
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
    assert_eq!(parsed, [quote("PETR4", "40.69")]);
}

#[test]
fn converts_prices_quoted_per_thousand_to_a_single_unit() {
    let parsed = parse(&[FNOR11_PER_THOUSAND]).unwrap();

    assert_eq!(parsed, [quote("FNOR11", "0.00075")]);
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
