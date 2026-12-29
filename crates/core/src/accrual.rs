use crate::position::{Change, Event};
use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::{Decimal, MathematicalOps};
use std::collections::VecDeque;

/// what is left of one application, each unit of it being one real of principal
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lot {
    pub applied_on: NaiveDate,
    pub principal: Decimal,
}

/// how a fixed income asset earns until it matures
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terms {
    pub yields: Yield,
    pub matures_on: NaiveDate,
}

/// one value of an index series
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub on: NaiveDate,
    pub value: Decimal,
}

/// the stored index series, each sorted by date
#[derive(Debug, Default)]
pub struct Indices {
    /// percent per business day, one point for each of them
    pub cdi: Vec<Point>,
    /// percent per month, dated the 1st of it
    pub ipca: Vec<Point>,
}

/// every rate is in percent, the ones added to an index or fixed being yearly over 252 business days
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Yield {
    Cdi { percent: Decimal, spread: Decimal },
    Ipca { spread: Decimal },
    Fixed { rate: Decimal },
}

const CENT: Decimal = Decimal::from_parts(1, 0, 0, false, 2);
const BUSINESS_DAYS_IN_A_YEAR: Decimal = Decimal::from_parts(252, 0, 0, false, 0);

/// the applications left by the events of a single fixed income asset, oldest first, as
/// redemptions take the oldest money first
/// sorts the events and does not check whether every redemption is covered
pub fn lots(events: &mut [Event]) -> VecDeque<Lot> {
    events.sort_by_key(|event| (event.on, event.change.precedence()));

    let mut lots = VecDeque::new();
    for &mut event in events {
        apply(&mut lots, event);
    }

    lots
}

pub(crate) fn apply(lots: &mut VecDeque<Lot>, Event { on, change }: Event) {
    match change {
        Change::Buy { quantity, .. } => {
            lots.push_back(Lot { applied_on: on, principal: quantity });
        },
        Change::Sell { quantity: mut redeemed } => {
            while let Some(oldest) = lots.front_mut() {
                if oldest.principal > redeemed {
                    oldest.principal -= redeemed;
                    break;
                }
                redeemed -= oldest.principal;
                lots.pop_front();
            }
        },
        Change::Mature => lots.clear(),
        Change::Installment { .. } => {},
        Change::Split { .. } => unreachable!("fixed income is never split"),
    }
}

impl Terms {
    /// what the lots, given oldest first, are worth the day after the last CDI point, before taxes
    /// `None` without the indices to tell, or when the amount is too large for a `Decimal`
    pub fn value(&self, lots: &VecDeque<Lot>, indices: &Indices) -> Option<Decimal> {
        self.value_on(NaiveDate::MAX, lots, indices)
    }

    /// what they were worth at the start of a day, or the last one that can be told before it
    fn value_on(&self, day: NaiveDate, lots: &VecDeque<Lot>, indices: &Indices) -> Option<Decimal> {
        let end = indices.cdi.last()?.on.succ_opt()?.min(self.matures_on).min(day);
        let mut days = indices.cdi.iter().rev().skip_while(|day| day.on >= end).peekable();
        let mut compounded = Decimal::ONE;
        let mut business_days = 0u32;

        // PERFORMANCE: newest lot first, so that each day is compounded only once
        lots.iter().rev().try_fold(Decimal::ZERO, |total, lot| {
            while let Some(day) = days.next_if(|day| day.on >= lot.applied_on) {
                business_days += 1;
                if let Yield::Cdi { percent, .. } = self.yields {
                    let daily = day.value * percent / Decimal::from(10_000);
                    compounded = compounded.checked_mul(Decimal::ONE + daily)?;
                }
            }
            let factor = match self.yields {
                Yield::Cdi { spread, .. } => {
                    compounded.checked_mul(yearly(spread, business_days)?)?
                },
                Yield::Ipca { spread } => inflation(&indices.ipca, lot.applied_on, end)?
                    .checked_mul(yearly(spread, business_days)?)?,
                Yield::Fixed { rate } => yearly(rate, business_days)?,
            };

            total.checked_add(lot.principal.checked_mul(factor)?)
        })
    }

    /// what the lots are worth to whoever redeems all of them on a day, one without the indices to tell
    /// being worth what was put into it
    pub fn redeemable(&self, day: NaiveDate, lots: &VecDeque<Lot>, indices: &Indices) -> Decimal {
        lots.iter().map(|&lot| self.worth(day, lot, indices)).sum()
    }

    /// how much had been put into an amount that leaves the lots, given and taken oldest first
    /// `None` when it is more than is redeemable
    pub fn principal(
        &self,
        day: NaiveDate,
        lots: &VecDeque<Lot>,
        indices: &Indices,
        mut amount: Decimal,
    ) -> Option<Decimal> {
        let mut principal = Decimal::ZERO;
        for &lot in lots {
            let worth = self.worth(day, lot, indices);
            if amount < worth {
                let part = (lot.principal * amount / worth).round_dp(2).max(CENT);
                return Some(principal + part.min(lot.principal));
            }
            principal += lot.principal;
            amount -= worth;
        }

        // the worth is shown rounded to cents
        (amount < CENT).then_some(principal)
    }

    fn worth(&self, day: NaiveDate, lot: Lot, indices: &Indices) -> Decimal {
        self.value_on(day, &VecDeque::from([lot]), indices).unwrap_or(lot.principal)
    }
}

fn yearly(rate: Decimal, business_days: u32) -> Option<Decimal> {
    let years = Decimal::from(business_days) / BUSINESS_DAYS_IN_A_YEAR;

    (Decimal::ONE + rate / Decimal::ONE_HUNDRED).checked_powd(years)
}

/// each month's change is spread over its calendar days, and a month without one of its own
/// repeats the last published
pub fn inflation(ipca: &[Point], mut from: NaiveDate, end: NaiveDate) -> Option<Decimal> {
    if ipca.is_empty() {
        return None;
    }

    let mut factor = Decimal::ONE;
    while from < end {
        let month = from.with_day(1)?;
        let next_month = month.checked_add_months(Months::new(1))?;
        let until = next_month.min(end);
        let published = ipca[..ipca.partition_point(|point| point.on <= month)].last()?;
        let share = Decimal::from((until - from).num_days())
            / Decimal::from((next_month - month).num_days());
        let change = Decimal::ONE + published.value / Decimal::ONE_HUNDRED;

        factor = factor.checked_mul(change.checked_powd(share)?)?;
        from = until;
    }

    Some(factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(value: &str) -> Decimal {
        value.parse().unwrap()
    }

    fn date(value: &str) -> NaiveDate {
        value.parse().unwrap()
    }

    fn points(points: &[(&str, &str)]) -> Vec<Point> {
        points
            .iter()
            .map(|&(on, value)| Point { on: date(on), value: decimal(value) })
            .collect()
    }

    fn lot(applied_on: &str, principal: &str) -> Lot {
        Lot { applied_on: date(applied_on), principal: decimal(principal) }
    }

    fn december() -> Indices {
        Indices {
            cdi: points(&[("2026-12-14", "0.05"), ("2026-12-15", "0.04"), ("2026-12-16", "0.03")]),
            ipca: points(&[("2026-10-01", "1"), ("2026-11-01", "0.5")]),
        }
    }

    fn worth(yields: Yield, matures_on: &str, lots: &[Lot], indices: &Indices) -> Option<Decimal> {
        let terms = Terms { yields, matures_on: date(matures_on) };

        terms
            .value(&lots.iter().copied().collect(), indices)
            .map(|value| value.round_dp(8))
    }

    fn cdi(percent: &str, spread: &str) -> Yield {
        Yield::Cdi { percent: decimal(percent), spread: decimal(spread) }
    }

    #[test]
    fn redemptions_take_the_oldest_money_first() {
        let buy = |on: &str, quantity: &str| Event {
            on: date(on),
            change: Change::Buy {
                quantity: decimal(quantity),
                price: Decimal::ONE,
                fees: Decimal::ZERO,
            },
        };
        let sell = |on: &str, quantity: &str| Event {
            on: date(on),
            change: Change::Sell { quantity: decimal(quantity) },
        };
        let mut events = [
            sell("2026-03-05", "150"),
            buy("2026-02-05", "200"),
            buy("2026-01-05", "100"),
            sell("2026-04-05", "10"),
        ];

        assert_eq!(lots(&mut events), [lot("2026-02-05", "140")]);
        assert!(lots(&mut [buy("2026-01-05", "100"), sell("2026-01-05", "100")]).is_empty());
    }

    #[test]
    fn a_share_of_the_cdi_compounds_from_the_day_of_each_application() {
        let lots = [lot("2026-12-12", "1000"), lot("2026-12-16", "2000")];

        assert_eq!(
            worth(cdi("104", "0"), "2030-01-01", &lots, &december()),
            Some(decimal("3001.87250842"))
        );
    }

    #[test]
    fn a_spread_is_compounded_over_business_days_on_top_of_the_cdi() {
        let lots = [lot("2026-12-14", "1000")];

        assert_eq!(
            worth(cdi("100", "2"), "2030-01-01", &lots, &december()),
            Some(decimal("1001.43652645"))
        );
    }

    #[test]
    fn a_fixed_rate_earns_on_the_days_with_a_cdi_point_until_maturity() {
        let fixed = Yield::Fixed { rate: decimal("12.4") };
        let lots = [lot("2026-12-12", "1000")];

        assert_eq!(worth(fixed, "2030-01-01", &lots, &december()), Some(decimal("1001.39256099")));
        assert_eq!(worth(fixed, "2026-12-16", &lots, &december()), Some(decimal("1000.92815866")));
        assert_eq!(worth(fixed, "2026-12-14", &lots, &december()), Some(decimal("1000")));
    }

    #[test]
    fn inflation_is_spread_over_calendar_days_and_repeats_the_last_published_month() {
        let ipca = Yield::Ipca { spread: decimal("6") };
        let worth = |applied_on| worth(ipca, "2030-01-01", &[lot(applied_on, "1000")], &december());

        assert_eq!(worth("2026-11-16"), Some(decimal("1005.77829351")));
        assert_eq!(worth("2026-10-15"), Some(decimal("1013.80650857")));
    }

    #[test]
    fn ten_years_of_business_days_keep_the_cents() {
        let monday: NaiveDate = date("2000-01-03");
        let cdi = monday
            .iter_days()
            .take(2520)
            .map(|on| Point { on, value: Decimal::ZERO })
            .collect();
        let indices = Indices { cdi, ipca: Vec::new() };
        let fixed = Yield::Fixed { rate: decimal("12.4") };

        assert_eq!(
            worth(fixed, "2030-01-01", &[lot("2000-01-03", "1000")], &indices),
            Some(decimal("3218.57113673"))
        );
    }

    #[test]
    fn an_amount_that_leaves_takes_its_part_of_the_earnings_along() {
        let terms = Terms { yields: cdi("104", "0"), matures_on: date("2030-01-01") };
        let lots = VecDeque::from([lot("2026-12-12", "1000"), lot("2026-12-16", "2000")]);
        let principal =
            |amount| terms.principal(date("2026-12-17"), &lots, &december(), decimal(amount));

        assert_eq!(
            terms.redeemable(date("2026-12-17"), &lots, &december()).round_dp(2),
            decimal("3001.87")
        );
        assert_eq!(
            terms.redeemable(date("2026-12-17"), &lots, &Indices::default()),
            decimal("3000")
        );

        // the oldest lot is worth 1001.25 and the whole 3001.87
        assert_eq!(principal("100"), Some(decimal("99.88")));
        assert_eq!(principal("0.01"), Some(decimal("0.01")));
        assert_eq!(principal("2001.25"), Some(decimal("1999.69")));
        assert_eq!(principal("3001.87"), Some(decimal("3000")));
        assert_eq!(principal("3001.88"), Some(decimal("3000")));
        assert_eq!(principal("3001.90"), None);
        assert_eq!(
            terms.principal(date("2026-12-17"), &lots, &Indices::default(), decimal("1500")),
            Some(decimal("1500"))
        );
    }

    #[test]
    fn a_redemption_after_a_weekend_takes_its_inflation_along() {
        let terms = Terms {
            yields: Yield::Ipca { spread: decimal("6") },
            matures_on: date("2030-01-01"),
        };
        let lots = VecDeque::from([lot("2026-12-14", "1000")]);
        let indices = Indices {
            cdi: points(&[("2026-12-17", "0"), ("2026-12-18", "0"), ("2026-12-21", "0")]),
            ..december()
        };
        let worth = |day| terms.redeemable(date(day), &lots, &indices);
        let inflation = |day| inflation(&indices.ipca, date("2026-12-14"), date(day)).unwrap();

        let earned = worth("2026-12-19") / inflation("2026-12-19");
        assert_eq!(worth("2026-12-21").round_dp(8), (earned * inflation("2026-12-21")).round_dp(8));
        assert!(worth("2026-12-21") > worth("2026-12-19"));
    }

    #[test]
    fn there_is_no_value_without_the_indices_it_depends_on() {
        let lots = [lot("2026-12-14", "1000")];
        let no_cdi = Indices { cdi: Vec::new(), ..december() };
        let no_ipca = Indices { ipca: Vec::new(), ..december() };
        let ipca = Yield::Ipca { spread: decimal("6") };

        assert_eq!(worth(cdi("100", "0"), "2030-01-01", &lots, &no_cdi), None);
        assert_eq!(worth(Yield::Fixed { rate: decimal("1") }, "2030-01-01", &lots, &no_cdi), None);
        assert_eq!(worth(ipca, "2030-01-01", &lots, &no_ipca), None);
    }
}
