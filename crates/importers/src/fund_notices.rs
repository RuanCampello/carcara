//! the notices in which funds announce what they pay, as kept by B3 in Fundos.NET

use chrono::NaiveDate;
use quick_xml::{Reader, events::Event};
use rust_decimal::Decimal;
use serde::Deserialize;

/// what one unit of a fund earned, whatever it gives back of the capital left out
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub ticker: String,
    pub record_date: NaiveDate,
    pub pay_date: NaiveDate,
    pub per_unit: Decimal,
}

/// one page of the notices of a fund
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    /// the ones in force, leaving out what was cancelled or replaced
    pub ids: Vec<i64>,
    /// how many there are in all pages, in force or not
    pub total: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Xml(#[from] quick_xml::Error),
    #[error("a notice for {ticker} without its dates or value")]
    Incomplete { ticker: String },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    data: Vec<Document>,
    records_total: usize,
}

#[derive(Deserialize)]
struct Document {
    id: i64,
    status: Box<str>,
}

#[derive(Default)]
struct Income {
    record_date: Option<NaiveDate>,
    pay_date: Option<NaiveDate>,
    per_unit: Option<Decimal>,
}

const IN_FORCE: &str = "AC";

pub fn page(answer: &str) -> Result<Page, Error> {
    let Answer { data, records_total } = serde_json::from_str(answer)?;
    let in_force = data.iter().filter(|document| &*document.status == IN_FORCE);

    Ok(Page {
        ids: in_force.map(|document| document.id).collect(),
        total: records_total,
    })
}

/// reads a notice, whose fields have had two sets of names
/// one notice may be about several tickers, such as the receipts of a new offer
pub fn notices(document: &str) -> Result<Vec<Notice>, Error> {
    let mut reader = Reader::from_str(document);
    let mut notices = Vec::new();
    let mut ticker = String::new();
    let mut income: Option<Income> = None;
    let mut text = String::new();

    loop {
        match reader.read_event()? {
            Event::Start(tag) => {
                text.clear();
                if tag.name().as_ref() == "Rendimento" {
                    income = Some(Income::default());
                }
            },
            Event::Text(content) => text.push_str(&content),
            Event::End(tag) => {
                let value = text.trim();
                match (tag.name().as_ref(), &mut income) {
                    ("CodNegociacao" | "CodNegociacaoCota", _) => value.clone_into(&mut ticker),
                    ("DataBase", Some(income)) => income.record_date = value.parse().ok(),
                    ("DataPagamento", Some(income)) => income.pay_date = value.parse().ok(),
                    ("ValorProvento" | "ValorProventoCota", Some(income)) => {
                        income.per_unit = Decimal::from_str_exact(value).ok();
                    },
                    ("Rendimento", _) => notices.extend(
                        income
                            .take()
                            .and_then(|income| income.announced(&ticker).transpose())
                            .transpose()?,
                    ),
                    _ => {},
                }
                text.clear();
            },
            Event::Eof => return Ok(notices),
            _ => {},
        }
    }
}

impl Income {
    /// `None` when nothing was filled in or the fund pays nothing
    fn announced(self, ticker: &str) -> Result<Option<Notice>, Error> {
        let ticker = ticker.to_owned();
        match self {
            Self { record_date: None, pay_date: None, per_unit: None } => Ok(None),
            Self { per_unit: Some(per_unit), .. } if per_unit.is_zero() => Ok(None),
            Self {
                record_date: Some(record_date),
                pay_date: Some(pay_date),
                per_unit: Some(per_unit),
            } => Ok(Some(Notice { ticker, record_date, pay_date, per_unit })),
            _ => Err(Error::Incomplete { ticker }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(ticker: &str, record_date: &str, pay_date: &str, per_unit: &str) -> Notice {
        Notice {
            ticker: ticker.to_owned(),
            record_date: record_date.parse().unwrap(),
            pay_date: pay_date.parse().unwrap(),
            per_unit: per_unit.parse().unwrap(),
        }
    }

    #[test]
    fn leaves_out_what_is_no_longer_in_force() {
        let answer = r#"{"draw":0,"recordsTotal":130,"data":[
            {"id":3,"status":"AC","versao":2},{"id":2,"status":"IN"},{"id":1,"status":"AC"}]}"#;

        assert_eq!(page(answer).unwrap(), Page { ids: vec![3, 1], total: 130 });
    }

    #[test]
    fn reads_every_ticker_of_a_notice() {
        let document = "<?xml version=\"1.0\"?><D><InformeRendimentos>
            <Provento><CodNegociacao>HGLG11</CodNegociacao><Rendimento><AtoSocietarioAprovacao/>
                <DataBase>2026-11-30</DataBase><ValorProvento>1.17</ValorProvento>
                <DataPagamento>2026-12-14</DataPagamento></Rendimento></Provento>
            <Provento><CodNegociacao>HGLG13 </CodNegociacao><Rendimento>
                <DataBase>2026-11-30</DataBase><ValorProvento>0.4</ValorProvento>
                <DataPagamento>2026-12-14</DataPagamento></Rendimento></Provento>
            </InformeRendimentos></D>";

        assert_eq!(
            notices(document).unwrap(),
            [
                notice("HGLG11", "2026-11-30", "2026-12-14", "1.17"),
                notice("HGLG13", "2026-11-30", "2026-12-14", "0.4"),
            ]
        );
    }

    #[test]
    fn reads_the_older_names_and_no_capital() {
        let document = "<D><DadosGerais><CodNegociacaoCota>HGCR11</CodNegociacaoCota></DadosGerais>
            <InformeRendimentos><Rendimento><DataBase>2021-12-30</DataBase>
            <DataPagamento>2022-01-14</DataPagamento><ValorProventoCota>1.25</ValorProventoCota>
            </Rendimento><Amortizacao tipo=\"Parcial\"><DataBase>2021-12-30</DataBase>
            <ValorProventoCota>7</ValorProventoCota></Amortizacao></InformeRendimentos></D>";

        assert_eq!(
            notices(document).unwrap(),
            [notice("HGCR11", "2021-12-30", "2022-01-14", "1.25")]
        );
        assert!(notices("<D><Rendimento/><Rendimento></Rendimento></D>").unwrap().is_empty());
        assert!(matches!(
            notices("<Rendimento><ValorProvento>1</ValorProvento></Rendimento>"),
            Err(Error::Incomplete { .. })
        ));
    }
}
