//! what the securitisation companies tell CVM each month about their real estate certificates (CRI)

use super::{
    Result, each_record,
    funds::{digits, number, numbered},
    latin, text,
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, io::BufRead};

/// a series of an issue, as of the last month it was told about
#[derive(Debug, Clone, PartialEq, Default, Deserialize, Serialize)]
pub struct Certificate {
    pub cetip: Option<String>,
    /// only the digits, without the zeros it starts with
    pub issuer_cnpj: String,
    pub issuer: String,
    pub issue: String,
    pub series: String,
    /// `Sênior`, `Mezanino` or `Subordinada`
    pub class: Option<String>,
    pub rate: Option<Rate>,
    pub matures_on: Option<NaiveDate>,
    pub backing: Backing,
    pub rating: Option<String>,
    /// in years
    pub duration: Option<f64>,
    /// the part of what is owed that was due and not paid
    pub overdue: Option<f64>,
    pub reported_on: NaiveDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct Rate {
    pub index: Index,
    /// in percent a year over the index, when it is not a part of the index
    pub spread: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Index {
    Cdi,
    Ipca,
    Igpm,
    Tr,
    Fixed,
}

/// what the certificates are paid with
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Backing {
    Sale,
    Lease,
    Debenture,
    CommercialNote,
    BankCredit,
    HomeEquity,
    Financing,
    #[default]
    Other,
}

/// the tables of the reports, read one year after the other
#[derive(Default)]
pub struct Certificates {
    /// by the code of the certificate, and then the month and the version
    issues: HashMap<String, (Filing, Issue)>,
    credits: HashMap<String, (Filing, Credit)>,
    series: HashMap<(String, String, String), (Filing, Series)>,
}

type Filing = (NaiveDate, u32);

struct Issue {
    issuer_cnpj: String,
    issuer: String,
    number: String,
    backing: Backing,
}

struct Credit {
    duration: Option<f64>,
    overdue: Option<f64>,
}

struct Series {
    class: Option<String>,
    rate: Option<Rate>,
    matures_on: Option<NaiveDate>,
    rating: Option<String>,
}

/// no paper of these pays more than this over its index
const HIGHEST_SPREAD: f64 = 40.0;
const LONGEST_DURATION: f64 = 30.0;

impl Certificates {
    /// who issued each and what is behind them (`geral`)
    pub fn read_issues(&mut self, file: impl BufRead) -> Result<()> {
        let columns = [
            "Codigo_Identificacao_Certificado",
            "Data_Referencia",
            "Versao",
            "CNPJ_Emissora",
            "Companhia_Emissora",
            "Numero_Emissao",
            "Detalhamento_Lastro",
        ];
        each_record(file, columns, |[id, on, version, cnpj, issuer, issue, backing]| {
            let filing = (text(on)?.parse().ok()?, text(version)?.parse().ok()?);
            keep(&mut self.issues, latin(id), filing, || Issue {
                issuer_cnpj: digits(&latin(cnpj)),
                issuer: latin(issuer).trim().to_owned(),
                number: numbered(issue),
                backing: Backing::from(&latin(backing)[..]),
            });
            Some(())
        })
    }

    /// what is owed and was not paid (`creditos`)
    pub fn read_credits(&mut self, file: impl BufRead) -> Result<()> {
        let columns = [
            "Codigo_Identificacao_Certificado",
            "Data_Referencia",
            "Versao",
            "A_Vencer",
            "Nao_Pagos",
            "Duration_Carteira",
        ];
        each_record(file, columns, |[id, on, version, due, unpaid, duration]| {
            let filing = (text(on)?.parse().ok()?, text(version)?.parse().ok()?);
            keep(&mut self.credits, latin(id), filing, || {
                let (due, unpaid) = (number(due), number(unpaid));
                Credit {
                    duration: years(&latin(duration)),
                    overdue: (due + unpaid > 0.0).then(|| unpaid / (due + unpaid)),
                }
            });
            Some(())
        })
    }

    /// what each series pays (`classe`)
    pub fn read_series(&mut self, file: impl BufRead) -> Result<()> {
        let columns = [
            "Codigo_Identificacao_Certificado",
            "Data_Referencia",
            "Versao",
            "Classe",
            "Numero_Serie",
            "Codigo_CETIP",
            "Data_Vencimento",
            "Taxa_Juros",
            "Classificacao_Risco_Atual",
        ];
        each_record(
            file,
            columns,
            |[id, on, version, class, series, cetip, matures_on, rate, rating]| {
                let filing = (text(on)?.parse().ok()?, text(version)?.parse().ok()?);
                let key = (latin(id), numbered(series), latin(cetip).trim().to_ascii_uppercase());
                keep(&mut self.series, key, filing, || Series {
                    class: Some(latin(class).trim().to_owned()).filter(|class| !class.is_empty()),
                    rate: Rate::parse(&latin(rate)),
                    matures_on: text(matures_on).and_then(|on| on.parse().ok()),
                    rating: Some(latin(rating).trim().to_owned())
                        .filter(|rating| rating.starts_with(['A', 'B', 'C', 'D', 'b'])),
                });
                Some(())
            },
        )
    }

    /// the ones told about since `since`
    pub fn finish(self, since: NaiveDate) -> Vec<Certificate> {
        let Self { issues, credits, series } = self;
        series
            .into_iter()
            .filter(|(_, ((on, _), _))| *on >= since)
            .filter_map(|((id, number, cetip), ((reported_on, _), series))| {
                let (_, issue) = issues.get(&id)?;
                let credit = credits.get(&id).map(|(_, credit)| credit);
                Some(Certificate {
                    cetip: Some(cetip).filter(|cetip| !cetip.is_empty()),
                    issuer_cnpj: issue.issuer_cnpj.clone(),
                    issuer: issue.issuer.clone(),
                    issue: issue.number.clone(),
                    series: number,
                    class: series.class,
                    rate: series.rate,
                    matures_on: series.matures_on,
                    backing: issue.backing,
                    rating: series.rating,
                    duration: credit.and_then(|credit| credit.duration),
                    overdue: credit.and_then(|credit| credit.overdue),
                    reported_on,
                })
            })
            .collect()
    }
}

fn keep<K: std::hash::Hash + Eq, T>(
    kept: &mut HashMap<K, (Filing, T)>,
    key: K,
    filing: Filing,
    read: impl FnOnce() -> T,
) {
    if kept.get(&key).is_none_or(|(last, _)| *last <= filing) {
        kept.insert(key, (filing, read()));
    }
}

/// the numbers of a text, each with what comes before it and after it, up to the next number
fn numbers(text: &str) -> Vec<(&str, f64, &str)> {
    let is_part = |letter: char| letter.is_ascii_digit() || matches!(letter, ',' | '.');
    let mut found: Vec<(&str, f64, &str)> = Vec::new();
    let mut before = 0;
    let mut rest = 0;
    while let Some(start) = text[rest..].find(|letter: char| letter.is_ascii_digit()) {
        let start = rest + start;
        let end = text[start..]
            .find(|letter| !is_part(letter))
            .map_or(text.len(), |end| start + end);
        let next = text[end..]
            .find(|letter: char| letter.is_ascii_digit())
            .map_or(text.len(), |next| end + next);
        let written = text[start..end].trim_end_matches([',', '.']);
        found.push((&text[before..start], number(written.as_bytes()), &text[end..next]));
        (before, rest) = (end, end);
    }
    found
}

/// `2 anos e 5 meses`, `1 ano(s) 3.37 mes(es)` or just `4.16`
fn years(text: &str) -> Option<f64> {
    let text = text.to_lowercase();
    let years = match text.trim().parse() {
        Ok(years) => years,
        Err(_) => numbers(&text)
            .into_iter()
            .map(|(_, amount, unit)| match unit.trim_start() {
                unit if unit.starts_with("ano") => amount,
                unit if unit.starts_with("m") => amount / 12.0,
                unit if unit.starts_with("dia") => amount / 365.0,
                _ => 0.0,
            })
            .sum(),
    };
    (years > 0.0 && years < LONGEST_DURATION).then_some(years)
}

impl Rate {
    /// `IPCA + 7,5% a.a.`, `100% CDI + 2%` or `9% a.a. + IGP-M`
    fn parse(text: &str) -> Option<Self> {
        let text = text.to_uppercase();
        let has = |name| {
            text.split(|letter: char| !letter.is_alphabetic())
                .any(|word: &str| word == name)
        };
        let index = if has("IPCA") {
            Index::Ipca
        } else if has("CDI") || has("DI") {
            Index::Cdi
        } else if has("IGPM") || has("IGP") {
            Index::Igpm
        } else if has("TR") {
            Index::Tr
        } else {
            Index::Fixed
        };

        let mut part_of_index = None;
        let spread = numbers(&text).into_iter().find_map(|(_, amount, after)| {
            // how much of the index is paid, and not what is paid over it
            let name = after.trim_start_matches([' ', '%', '(', ')']);
            let is_part = amount >= HIGHEST_SPREAD
                || ["DO ", "DA ", "CDI", "DI", "IPCA"].iter().any(|of| name.starts_with(of));
            if is_part {
                part_of_index = Some(amount);
            }
            (!is_part).then_some(amount)
        });
        let spread = match (spread, part_of_index) {
            (None, None | Some(100.0)) if index != Index::Fixed => Some(0.0),
            (spread, _) => spread,
        };

        (index != Index::Fixed || spread.is_some_and(|spread| spread > 0.0))
            .then_some(Self { index, spread })
    }
}

impl From<&str> for Backing {
    fn from(text: &str) -> Self {
        let text = text.to_lowercase();
        let has = |parts: &[&str]| parts.iter().any(|part| text.contains(part));
        if has(&["debênture", "debenture"]) {
            Self::Debenture
        } else if has(&["nota comercial", "notas comerciais", "nota promissória"]) {
            Self::CommercialNote
        } else if has(&["ccb", "crédito bancári"]) {
            Self::BankCredit
        } else if has(&["home equity"]) {
            Self::HomeEquity
        } else if has(&["loca", "aluguel", "aluguéis", "built to suit", "arrendamento"]) {
            Self::Lease
        } else if has(&["compra e venda", "ccv", "lote"]) {
            Self::Sale
        } else if has(&["financiamento"]) {
            Self::Financing
        } else {
            Self::Other
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_rates_as_they_are_written() {
        let rate = |text| Rate::parse(text).map(|rate| (rate.index, rate.spread));
        assert_eq!(rate("CDI + 4,0000% a.a."), Some((Index::Cdi, Some(4.0))));
        assert_eq!(rate("100% CDI + 1,5% a.a."), Some((Index::Cdi, Some(1.5))));
        assert_eq!(rate("100 % IPCA + 9,00 %"), Some((Index::Ipca, Some(9.0))));
        assert_eq!(rate("9,8% a.a. + IPCA"), Some((Index::Ipca, Some(9.8))));
        assert_eq!(rate("IPCA + 7.750 % a.a."), Some((Index::Ipca, Some(7.75))));
        assert_eq!(rate("8,00% a.a. + IGP-M"), Some((Index::Igpm, Some(8.0))));
        assert_eq!(rate("100% (cem por cento) da Taxa DI"), Some((Index::Cdi, Some(0.0))));
        assert_eq!(rate("110% do CDI"), Some((Index::Cdi, None)));
        assert_eq!(rate("DI"), Some((Index::Cdi, Some(0.0))));
        assert_eq!(rate("12% a.a."), Some((Index::Fixed, Some(12.0))));
        assert_eq!(rate("0.000 % a.a. (Pré)"), None);
    }

    #[test]
    fn reads_durations_as_they_are_written() {
        let rounded = |text| years(text).map(|years| (years * 100.0).round() / 100.0);
        assert_eq!(rounded("2 anos e 5 meses"), Some(2.42));
        assert_eq!(rounded("1 ano(s) e 0 mês(es) 17 dia(s)"), Some(1.05));
        assert_eq!(rounded("4.16"), Some(4.16));
        assert_eq!(rounded("Não há."), None);
        assert_eq!(rounded("0"), None);
    }

    #[test]
    fn puts_the_tables_of_the_last_month_together() {
        let mut certificates = Certificates::default();
        let id = "Codigo_Identificacao_Certificado;Data_Referencia;Versao";
        certificates
            .read_issues(
                format!("{id};CNPJ_Emissora;Companhia_Emissora;Numero_Emissao;Detalhamento_Lastro\nA;2026-11-01;1;02.773.542/0001-22;OPEA;584;Debenture\n")
                    .as_bytes(),
            )
            .unwrap();
        certificates
            .read_credits(
                format!("{id};A_Vencer;Nao_Pagos;Duration_Carteira\nA;2026-11-01;1;90;10;5\n")
                    .as_bytes(),
            )
            .unwrap();
        let series = format!(
            "{id};Classe;Numero_Serie;Codigo_CETIP;Data_Vencimento;Taxa_Juros;Classificacao_Risco_Atual\n\
            A;2026-10-01;1;Mezanino;1;26B4409996;2036-02-15;CDI + 9%;\n\
            A;2026-11-01;1;Mezanino;1;26B4409996;2036-02-15;CDI + 2,25%;\n\
            B;2020-11-01;1;Mezanino;1;20B4409996;2036-02-15;CDI + 2,25%;\n"
        );
        certificates.read_series(series.as_bytes()).unwrap();

        let found = certificates.finish("2025-01-01".parse().unwrap());
        let [certificate] = &found[..] else {
            panic!("only one is still told about");
        };
        assert_eq!(certificate.issuer_cnpj, "2773542000122");
        assert_eq!(certificate.rate.unwrap().spread, Some(2.25));
        assert_eq!((certificate.overdue, certificate.duration), (Some(0.1), Some(5.0)));
        assert_eq!(certificate.backing, Backing::Debenture);
    }
}
