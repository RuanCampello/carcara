use crate::sgs::Point;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    results: Option<Vec<Row>>,
}

/// a day of every month, as in `{"day": 2, "rateValue1": "160.538,69", "rateValue2": null}`
#[derive(Deserialize)]
struct Row {
    day: u32,
    #[serde(flatten)]
    months: HashMap<String, Option<String>>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed close of {value} on {day}/{month}")]
    Malformed { day: u32, month: u32, value: String },
}

/// reads the closes of an index in a year from a `GetPortfolioDay` answer, sorted by date
pub fn closes(answer: &str, year: i32) -> Result<Vec<Point>, Error> {
    let Answer { results } = serde_json::from_str(answer)?;
    let mut closes = Vec::new();

    for Row { day, mut months } in results.unwrap_or_default() {
        for month in 1..=12 {
            let Some(value) = months.remove(&format!("rateValue{month}")).flatten() else {
                continue;
            };
            let on = NaiveDate::from_ymd_opt(year, month, day);
            let close = Decimal::from_str_exact(&value.replace('.', "").replace(',', "."));
            match (on, close) {
                (Some(on), Ok(value)) => closes.push(Point { on, value }),
                _ => return Err(Error::Malformed { day, month, value }),
            }
        }
    }
    closes.sort_unstable_by_key(|point| point.on);

    Ok(closes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(on: &str, value: &str) -> Point {
        Point { on: on.parse().unwrap(), value: value.parse().unwrap() }
    }

    #[test]
    fn reads_a_year_laid_out_by_day() {
        let answer = r#"{"min": {"day": 0, "rateValue1": "1,00"}, "results": [
            {"day": 2, "rateValue1": "160.538,69", "rateValue2": "181.708,23"},
            {"day": 5, "rateValue1": "161.869,76", "rateValue2": null}]}"#;

        assert_eq!(
            closes(answer, 2026).unwrap(),
            [
                point("2026-01-02", "160538.69"),
                point("2026-01-05", "161869.76"),
                point("2026-02-02", "181708.23"),
            ]
        );
    }

    #[test]
    fn has_nothing_for_a_year_before_the_index() {
        assert_eq!(closes(r#"{"results": []}"#, 2004).unwrap(), []);
        assert_eq!(closes(r#"{"results": null}"#, 2004).unwrap(), []);
    }

    #[test]
    fn refuses_a_day_that_does_not_exist() {
        let answer = r#"{"results": [{"day": 30, "rateValue2": "1,00"}]}"#;
        assert!(matches!(closes(answer, 2026), Err(Error::Malformed { day: 30, month: 2, .. })));
    }
}
