use carcara_core::treasury::{Kind, Title};
use chrono::{Datelike, NaiveDate};
use rust_decimal::Decimal;
use std::io::{self, BufRead};

/// what the Tesouro paid for one unit of a title on a day, which is what it is worth to who holds it
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Price {
    /// as the Tesouro sells it, such as Tesouro Selic 2031
    pub name: String,
    pub title: Title,
    pub on: NaiveDate,
    pub value: Decimal,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("the file does not start with the expected columns")]
    Header,
    #[error("malformed record on line {line}")]
    Malformed { line: usize },
}

const HEADER: &str = "Tipo Titulo;Data Vencimento;Data Base;Taxa Compra Manha;Taxa Venda Manha;PU Compra Manha;PU Venda Manha";
/// earlier on, titles of one kind matured more than once a year and share a name
const FIRST_MATURITY: i32 = 2014;

/// reads the prices after a day in the Tesouro Transparente history (`precotaxatesourodireto.csv`)
/// titles that follow the IGP-M, not sold since 2006, are skipped
pub fn prices(
    file: impl BufRead,
    after: Option<NaiveDate>,
) -> impl Iterator<Item = Result<Price, Error>> {
    file.lines().enumerate().filter_map(move |(index, line)| match line {
        Ok(line) if index == 0 => (!line.starts_with(HEADER)).then_some(Err(Error::Header)),
        Ok(line) => Price::parse(&line, after)
            .ok_or(Error::Malformed { line: index + 1 })
            .transpose(),
        Err(error) => Some(Err(error.into())),
    })
}

fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%d/%m/%Y").ok()
}

impl Price {
    /// `Some(None)` for a record that is skipped
    fn parse(line: &str, after: Option<NaiveDate>) -> Option<Option<Self>> {
        let mut fields = line.trim_end().split(';');
        let (kind, matures_on, on) = (fields.next()?, date(fields.next()?)?, date(fields.next()?)?);
        let value = fields.nth(3)?;

        let (label, kind) = match kind {
            "Tesouro Selic" => (kind, Kind::Selic),
            "Tesouro Prefixado" => (kind, Kind::Fixed),
            "Tesouro Prefixado com Juros Semestrais" => (kind, Kind::FixedInterest),
            "Tesouro IPCA+" => (kind, Kind::Inflation),
            "Tesouro IPCA+ com Juros Semestrais" => (kind, Kind::InflationInterest),
            "Tesouro Educa+" => (kind, Kind::Education),
            "Tesouro Renda+ Aposentadoria Extra" => (kind, Kind::Retirement),
            _ => return Some(None),
        };
        // the ones paid back in parts go by the year of the first
        let part_years = kind.installments().map_or(0, |count| count.get().cast_signed() / 12 - 1);
        let is_known = after.is_some_and(|after| on <= after);
        if is_known || matures_on.year() < FIRST_MATURITY {
            return Some(None);
        }
        let value = Decimal::from_str_exact(&value.replace('.', "").replace(',', ".")).ok()?;

        Some((value > Decimal::ZERO).then(|| Self {
            name: format!("{label} {}", matures_on.year() - part_years),
            title: Title { kind, matures_on },
            on,
            value,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(records: &str, after: Option<&str>) -> Result<Vec<Price>, Error> {
        let file = format!("{HEADER};PU Base Manha\n{records}");
        prices(file.as_bytes(), after.map(|day| day.parse().unwrap())).collect()
    }

    fn price(name: &str, (kind, matures_on): (Kind, &str), on: &str, value: &str) -> Price {
        Price {
            name: name.to_owned(),
            title: Title { kind, matures_on: matures_on.parse().unwrap() },
            on: on.parse().unwrap(),
            value: value.parse().unwrap(),
        }
    }

    #[test]
    fn names_titles_as_they_are_sold() {
        let records = "Tesouro Selic;01/03/2031;22/12/2026;0,11;0,12;20482,63;20463,58;20463,58\r\n\
            Tesouro Educa+;15/12/2030;22/12/2026;7,1;7,2;3373,94;3364,95;3364,95\n\
            Tesouro Renda+ Aposentadoria Extra;15/12/2049;22/12/2026;6,1;6,2;2101,09;2075,03;2075,03\n";

        assert_eq!(
            read(records, None).unwrap(),
            [
                price("Tesouro Selic 2031", (Kind::Selic, "2031-03-01"), "2026-12-22", "20463.58"),
                price(
                    "Tesouro Educa+ 2026",
                    (Kind::Education, "2030-12-15"),
                    "2026-12-22",
                    "3364.95"
                ),
                price(
                    "Tesouro Renda+ Aposentadoria Extra 2030",
                    (Kind::Retirement, "2049-12-15"),
                    "2026-12-22",
                    "2075.03"
                ),
            ]
        );
    }

    #[test]
    fn skips_what_it_cannot_value_and_what_is_known() {
        let records = "Tesouro IGPM+ com Juros Semestrais;01/01/2031;22/12/2026;7;7;4100,00;4000,00;4000,00\n\
            Tesouro Prefixado;01/07/2010;22/12/2009;9;9;950,00;949,00;949,00\n\
            Tesouro Prefixado;01/01/2029;21/12/2026;13;13;774,00;772,00;772,00\n\
            Tesouro Prefixado;01/01/2029;22/12/2026;13;13;775,18;0,00;773,15\n\
            Tesouro Prefixado;01/01/2029;23/12/2026;13;13;776,00;774,50;774,50\n";

        assert_eq!(
            read(records, Some("2026-12-21")).unwrap(),
            [price(
                "Tesouro Prefixado 2029",
                (Kind::Fixed, "2029-01-01"),
                "2026-12-23",
                "774.5"
            )]
        );
    }

    #[test]
    fn reports_a_file_it_does_not_know() {
        assert!(matches!(prices(&b"<html>"[..], None).next(), Some(Err(Error::Header))));
        assert!(matches!(
            read("Tesouro Selic;01/03/2031", None),
            Err(Error::Malformed { line: 2 })
        ));
    }
}
