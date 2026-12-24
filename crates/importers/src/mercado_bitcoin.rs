use crate::sgs::Point;
use chrono::DateTime;
use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::BTreeMap;

/// one list for each part of the days, in the same order
#[derive(Deserialize)]
struct Candles {
    /// when each day starts, at midnight in UTC
    t: Vec<i64>,
    c: Vec<Decimal>,
}

#[derive(Deserialize)]
struct Ticker {
    pair: String,
    last: Decimal,
}

/// reads the daily closes of a coin, without the days it did not trade
pub fn closes(answer: &str) -> serde_json::Result<Vec<Point>> {
    let Candles { t, c } = serde_json::from_str(answer)?;

    Ok(t.into_iter()
        .zip(c)
        .filter(|(_, close)| !close.is_zero())
        .filter_map(|(start, value)| {
            let on = DateTime::from_timestamp(start, 0)?.date_naive();
            Some(Point { on, value })
        })
        .collect())
}

/// reads the last price of each coin in reais, without the ones that no longer trade
pub fn prices(answer: &str) -> serde_json::Result<BTreeMap<String, Decimal>> {
    let tickers: Vec<Ticker> = serde_json::from_str(answer)?;

    Ok(tickers
        .into_iter()
        .filter(|ticker| !ticker.last.is_zero())
        .filter_map(|Ticker { pair, last }| Some((pair.strip_suffix("-BRL")?.to_owned(), last)))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_closes_of_the_days_with_trades() {
        let answer = r#"{"t":[1797897600,1797984000,1798070400],"o":["1","1","1"],
            "h":["1","1","1"],"l":["1","1","1"],
            "c":["270943.00000000","0.00000000","0.00001828"],"v":["1","0","1"]}"#;

        assert_eq!(
            closes(answer).unwrap(),
            [("2026-12-22", "270943"), ("2026-12-24", "0.00001828")].map(|(on, value)| Point {
                on: on.parse().unwrap(),
                value: value.parse().unwrap()
            })
        );
        assert_eq!(closes(r#"{"t":[],"c":[]}"#).unwrap(), []);
        assert!(closes("<html></html>").is_err());
    }

    #[test]
    fn reads_the_prices_of_what_still_trades() {
        let answer = r#"[{"pair":"BTC-BRL","last":"284121.00000000","date":1798129596},
            {"pair":"DOT-BRL","last":"0.00000000","date":1797525000}]"#;

        assert_eq!(
            prices(answer).unwrap(),
            BTreeMap::from([("BTC".to_owned(), Decimal::from(284_121))])
        );
    }
}
