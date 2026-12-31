//! the monthly reports that the managers of the funds write, as kept by B3 in Fundos.NET

use chrono::{Datelike, NaiveDate};
use serde::Deserialize;

/// one of the reports of a fund that are in force
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub id: i64,
    /// the first day of the month it is about
    pub month: NaiveDate,
}

/// the vacant part of a fund, in percent
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vacancy {
    /// of the area
    pub physical: Option<f64>,
    /// of what the buildings could earn
    pub financial: Option<f64>,
}

#[derive(Deserialize)]
struct Answer {
    data: Vec<Document>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    id: i64,
    status: String,
    tipo_documento: String,
    data_referencia: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Physical,
    Financial,
}

const IN_FORCE: &str = "AC";
const BY_THE_MANAGER: &str = "Relatório Gerencial";
/// what marks a note at the foot of the page
const MARKS: [char; 7] = ['*', '¹', '²', '³', '⁴', '⁵', '⁶'];

/// the reports in a page of the documents of a fund, the latest first
pub fn reports(answer: &str) -> serde_json::Result<Vec<Report>> {
    let Answer { data } = serde_json::from_str(answer)?;
    let mut reports: Vec<_> = data
        .into_iter()
        .filter(|document| document.status == IN_FORCE && document.tipo_documento == BY_THE_MANAGER)
        .filter_map(|document| {
            Some(Report { id: document.id, month: month(&document.data_referencia)? })
        })
        .collect();
    reports.sort_by_key(|report| std::cmp::Reverse((report.month, report.id)));
    Ok(reports)
}

/// `30/11/2026 00:00` or `11/2026`
fn month(text: &str) -> Option<NaiveDate> {
    let date = text.split_whitespace().next()?;
    let mut parts = date.rsplit('/').map(|part| part.parse::<u32>().ok());
    let (year, month) = (parts.next()??, parts.next()??);
    NaiveDate::from_ymd_opt(year as i32, month, 1).filter(|on| on.year() > 2000)
}

/// reads the vacancy from the text of a report, only where a number stands right after its name
/// the reports have no common layout, and a chart or a building may have numbers of its own,
/// so anything else is left unknown instead of guessed
pub fn vacancy(text: &str) -> Vacancy {
    let words: Vec<_> = text.split_whitespace().collect();
    let mut vacancy = Vacancy::default();
    let mut together = None;

    let mut index = 0;
    while index < words.len() {
        let Some((label, marked, after)) = label(&words, index) else {
            index += 1;
            continue;
        };
        index = after;
        if let Some((percent, _)) = percent(&words, after) {
            let known = match label {
                Label::Physical => &mut vacancy.physical,
                Label::Financial => &mut vacancy.financial,
            };
            // the summary comes before the details
            known.get_or_insert(percent);
        } else if let Some((next, next_marked, after)) = self::label(&words, after) {
            // both names and then both numbers, which without notes are the axis of a chart
            index = after;
            if (label, next) == (Label::Physical, Label::Financial)
                && marked
                && next_marked
                && let Some((physical, after)) = percent(&words, after)
                && let Some((financial, _)) = percent(&words, after)
            {
                together.get_or_insert((physical, financial));
            }
        }
    }

    match (vacancy, together) {
        (Vacancy { physical: None, financial: None }, Some((physical, financial))) => {
            Vacancy { physical: Some(physical), financial: Some(financial) }
        },
        _ => vacancy,
    }
}

/// which vacancy is named at `index`, whether it has a note, and where its name ends
fn label(words: &[&str], index: usize) -> Option<(Label, bool, usize)> {
    let is_vacancy = matches!(words.get(index)?.to_lowercase().as_str(), "vacância" | "vacancia");
    let kind = words.get(index + 1).filter(|_| is_vacancy)?;
    // notes are at times written as plain digits
    let name =
        kind.trim_end_matches(|letter: char| MARKS.contains(&letter) || letter.is_ascii_digit());
    let label = match name.to_lowercase().as_str() {
        "física" | "fisica" => Label::Physical,
        "financeira" => Label::Financial,
        _ => return None,
    };
    let is_mark = |word: &&str| word.chars().all(|letter| MARKS.contains(&letter));
    let has_mark = words.get(index + 2).is_some_and(is_mark);

    Some((label, name.len() < kind.len() || has_mark, index + 2 + usize::from(has_mark)))
}

/// `1,1%` or `7,5 %`, and where it ends
fn percent(words: &[&str], index: usize) -> Option<(f64, usize)> {
    let word = words.get(index)?;
    let (number, after) = match word.split_once('%') {
        Some((number, rest))
            if rest.chars().all(|letter| {
                !letter.is_alphanumeric() || MARKS.contains(&letter) || letter.is_ascii_digit()
            }) =>
        {
            (number, index + 1)
        },
        Some(_) => return None,
        None if words.get(index + 1)?.starts_with('%') => (*word, index + 2),
        None => return None,
    };
    let percent: f64 = number.replace(',', ".").parse().ok()?;
    (0.0..=100.0).contains(&percent).then_some((percent, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> (Option<f64>, Option<f64>) {
        let Vacancy { physical, financial } = vacancy(text);
        (physical, financial)
    }

    #[test]
    fn reads_the_summaries_of_the_managers() {
        assert_eq!(
            read(
                "COTISTAS 105.434 VACÂNCIA FINANCEIRA 7,5 % valorização VACÂNCIA FÍSICA 9,5 % ADTV"
            ),
            (Some(9.5), Some(7.5))
        );
        assert_eq!(
            read(
                "VACÂNCIA FÍSICA2 1,73% (ante 1,93% no mês anterior) VACÂNCIA FINANCEIRA3 4,52%4 (ante 4,83%"
            ),
            (Some(1.73), Some(4.52))
        );
        assert_eq!(
            read("Vacância Física* Vacância Financeira* 19,6% 28,7% Preço"),
            (Some(19.6), Some(28.7))
        );
        assert_eq!(
            read("Vacância física¹ 2,6% Vacância financeira¹ 2,3% Fonte"),
            (Some(2.6), Some(2.3))
        );
    }

    #[test]
    fn prefers_the_summary_to_the_charts() {
        let text = "Vacância Física * 2,9% Vacância Financeira * 3,2% Histórico de Vacância Vacância Física² Vacância Financeira 60% 7%";
        assert_eq!(read(text), (Some(2.9), Some(3.2)));
    }

    #[test]
    fn leaves_what_is_not_clear_unknown() {
        assert_eq!(read("Vacância Física Vacância Financeira 27,0% 29,3% 28,4%"), (None, None));
        assert_eq!(read("100% locada · vacância financeira de 0% da receita"), (None, None));
        assert_eq!(read("Vacância Física Lajes Corporativas 48 52.873,90 m² 0,0%"), (None, None));
    }

    #[test]
    fn lists_the_reports_in_force() {
        let answer = r#"{"data":[
            {"id":1,"status":"AC","tipoDocumento":"Relatório Gerencial","dataReferencia":"31/10/2026"},
            {"id":2,"status":"IC","tipoDocumento":"Relatório Gerencial","dataReferencia":"30/11/2026"},
            {"id":3,"status":"AC","tipoDocumento":"Relatório Gerencial","dataReferencia":"11/2026"}
        ]}"#;
        let reports = reports(answer).unwrap();
        assert_eq!(reports.iter().map(|report| report.id).collect::<Vec<_>>(), [3, 1]);
        assert_eq!(reports[0].month, "2026-11-01".parse().unwrap());
    }
}
