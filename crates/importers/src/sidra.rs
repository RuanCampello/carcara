use crate::sgs::Point;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

/// a value as SIDRA words it, such as `7734.3300000000000` in `202611`
#[derive(Deserialize)]
struct Answered {
    #[serde(rename = "V")]
    value: Box<str>,
    #[serde(rename = "D3C")]
    month: Box<str>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed value of {value} in {month}")]
    Malformed { month: Box<str>, value: Box<str> },
}

/// reads a monthly series of IBGE, whose first row names the columns
pub fn points(answer: &str) -> Result<Vec<Point>, Error> {
    let answered: Vec<Answered> = serde_json::from_str(answer)?;

    answered
        .into_iter()
        .skip(1)
        .map(|Answered { value, month }| {
            let on = NaiveDate::parse_from_str(&format!("{month}01"), "%Y%m%d");
            match (on, Decimal::from_str_exact(&value)) {
                (Ok(on), Ok(value)) => Ok(Point { on, value: value.normalize() }),
                _ => Err(Error::Malformed { month, value }),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_months_after_the_header() {
        let header = r#"{"NC":"Nível","V":"Valor","D3C":"Mês (Código)"}"#;
        let answer = format!(r#"[{header},{{"NC":"1","V":"7734.3300000000000","D3C":"202611"}}]"#);
        let november = Point {
            on: "2026-11-01".parse().unwrap(),
            value: "7734.33".parse().unwrap(),
        };

        assert_eq!(points(&answer).unwrap(), [november]);
        assert!(points(&format!("[{header}]")).unwrap().is_empty());
        assert!(matches!(
            points(&format!(r#"[{header},{{"V":"...","D3C":"202612"}}]"#)),
            Err(Error::Malformed { .. })
        ));
    }
}
