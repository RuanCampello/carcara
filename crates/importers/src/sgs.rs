use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;

/// one point of a Banco Central time series
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub on: NaiveDate,
    pub value: Decimal,
}

/// a point as SGS words it, such as `15/12/2026` and `0.050788`
#[derive(Debug, Deserialize)]
struct Answered {
    data: Box<str>,
    valor: Box<str>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("malformed point of {value} on {on}")]
    Malformed { on: Box<str>, value: Box<str> },
}

/// reads the points of a `bcdata.sgs` answer in JSON
pub fn points(answer: &str) -> Result<Vec<Point>, Error> {
    let answered: Vec<Answered> = serde_json::from_str(answer)?;

    answered.into_iter().map(Point::try_from).collect()
}

impl TryFrom<Answered> for Point {
    type Error = Error;

    fn try_from(Answered { data, valor }: Answered) -> Result<Self, Error> {
        match (NaiveDate::parse_from_str(&data, "%d/%m/%Y"), Decimal::from_str_exact(&valor)) {
            (Ok(on), Ok(value)) => Ok(Self { on, value }),
            _ => Err(Error::Malformed { on: data, value: valor }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(on: &str, value: &str) -> Point {
        Point { on: on.parse().unwrap(), value: value.parse().unwrap() }
    }

    #[test]
    fn reads_dates_written_day_first_and_exact_values() {
        let answer = r#"[{"data":"01/12/2026","valor":"0.050788"},
            {"data":"15/12/2026","valor":"-0.02"}]"#;

        assert_eq!(
            points(answer).unwrap(),
            [point("2026-12-01", "0.050788"), point("2026-12-15", "-0.02")]
        );
    }

    #[test]
    fn refuses_what_is_not_a_list_of_points() {
        let error = r#"{"erro":{"statusCode":404}}"#;

        assert!(matches!(points(error), Err(Error::Json(_))));
        assert!(matches!(points("<html></html>"), Err(Error::Json(_))));
    }

    #[test]
    fn refuses_malformed_points() {
        for answer in [
            r#"[{"data":"2026-12-01","valor":"0.05"}]"#,
            r#"[{"data":"31/02/2026","valor":"0.05"}]"#,
            r#"[{"data":"01/12/2026","valor":""}]"#,
        ] {
            assert!(matches!(points(answer), Err(Error::Malformed { .. })), "{answer}");
        }
    }
}
