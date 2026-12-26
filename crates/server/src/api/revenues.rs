use serde::Serialize;

/// where the revenue of a company came from over a period
#[derive(Serialize)]
pub struct Breakdown {
    /// as Brazilians write it: `2025`, `9M26` or `3T26`
    period: &'static str,
    /// empty when the company does not tell
    by_business: Vec<Source>,
    by_region: Vec<Source>,
}

#[derive(Serialize)]
struct Source {
    name: &'static str,
    /// in reais, negative for what its businesses sold to each other
    amount: f64,
}

/// copied from the reports of the companies, as no table of cvm has it
/// each line is the code, the period, `business` or `region`, the name and the amount in thousands
const REVENUES: &str = include_str!("revenues.csv");

/// the latest period first, as in the file
pub fn of(code: &str) -> Vec<Breakdown> {
    let mut breakdowns: Vec<Breakdown> = Vec::new();
    for [_, period, by, name, thousands] in rows().filter(|[of, ..]| *of == code) {
        if breakdowns.last().is_none_or(|last| last.period != period) {
            breakdowns.push(Breakdown { period, by_business: Vec::new(), by_region: Vec::new() });
        }
        let last = breakdowns.last_mut().expect("one was just added");
        let sources = match by {
            "business" => &mut last.by_business,
            "region" => &mut last.by_region,
            _ => panic!("{code} has its revenue by {by}"),
        };
        let thousands: f64 = thousands.parse().expect("amounts are whole numbers");
        sources.push(Source { name, amount: thousands * 1000.0 });
    }
    breakdowns
}

fn rows() -> impl Iterator<Item = [&'static str; 5]> {
    REVENUES.lines().map(|line| {
        let fields: Vec<_> = line.split(';').collect();
        fields.try_into().unwrap_or_else(|_| panic!("{line} does not have five fields"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn both_breakdowns_add_up_to_the_same_revenue() {
        let codes: BTreeSet<_> = rows().map(|[code, ..]| code).collect();
        for code in codes {
            let breakdowns = of(code);
            let periods: BTreeSet<_> = breakdowns.iter().map(|one| one.period).collect();
            assert_eq!(periods.len(), breakdowns.len(), "{code} has a period in two places");

            for Breakdown { period, by_business, by_region } in breakdowns {
                let total = |sources: &[Source]| sources.iter().map(|one| one.amount).sum::<f64>();
                let (business, region) = (total(&by_business), total(&by_region));
                if !by_business.is_empty() && !by_region.is_empty() {
                    assert!((business / region - 1.0).abs() < 0.001, "{code} {period}");
                }
            }
        }
    }
}
