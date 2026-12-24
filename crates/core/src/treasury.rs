use crate::position::{Change, Event};
use chrono::{Datelike, Months, NaiveDate};
use rust_decimal::Decimal;
use std::num::NonZeroU32;

/// a title of the tesouro direto
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Title {
    pub kind: Kind,
    /// the day of the last payment
    pub matures_on: NaiveDate,
}

/// something a title pays before it matures, or along with it
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payment {
    pub on: NaiveDate,
    pub part: Part,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Selic,
    Fixed,
    FixedInterest,
    Inflation,
    InflationInterest,
    /// pays itself back monthly over 5 years
    Education,
    /// pays itself back monthly over 20 years
    Retirement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Interest,
    /// one of the `left` equal parts still to be paid back
    Installment {
        left: NonZeroU32,
    },
}

const PAR: Decimal = Decimal::ONE_THOUSAND;
/// 6% and 10% a year
const INFLATION_INTEREST: Decimal = Decimal::from_parts(2_956_301, 0, 0, false, 8);
const FIXED_INTEREST: Decimal = Decimal::from_parts(4_880_885, 0, 0, false, 8);
/// the IPCA number of June 2000, when a title was worth `PAR`
const BASE: Decimal = Decimal::from_parts(161_462, 0, 0, false, 2);

/// what the tax on income takes from a gain, by the days the money stayed
pub fn income_tax(days: i64) -> Decimal {
    let thousandths = match days {
        ..=180 => 225,
        181..=360 => 200,
        361..=720 => 175,
        _ => 150,
    };

    Decimal::new(thousandths, 3)
}

impl Title {
    /// everything it pays after a day and up to another, latest first, besides itself at the end
    pub fn payments(self, after: NaiveDate, until: NaiveDate) -> impl Iterator<Item = Payment> {
        let (every, count) = match self.kind.installments() {
            Some(count) => (1, count.get()),
            None if self.kind.pays_interest() => (6, u32::MAX),
            None => (1, 0),
        };

        (1..=count)
            .map_while(move |left| {
                let on = self.matures_on.checked_sub_months(Months::new((left - 1) * every))?;
                let part = match self.kind.installments() {
                    Some(_) => Part::Installment { left: NonZeroU32::new(left)? },
                    None => Part::Interest,
                };
                Some(Payment { on, part })
            })
            .take_while(move |payment| payment.on > after)
            .filter(move |payment| payment.on <= until)
    }

    /// what the payments do to a position up to a day, which interest does not change
    pub fn events(self, until: NaiveDate) -> impl Iterator<Item = Event> {
        let payments = self.kind.installments().map(|_| self.payments(NaiveDate::MIN, until));

        payments.into_iter().flatten().filter_map(|Payment { on, part }| match part {
            Part::Installment { left } => Some(Event { on, change: Change::Installment { left } }),
            Part::Interest => None,
        })
    }

    /// what a payment brings for each unit, given the IPCA number of the month before it
    /// `None` when it depends on that and there is none
    pub fn amount(self, part: Part, ipca: Option<Decimal>) -> Option<Decimal> {
        let nominal = self.kind.nominal(ipca)?;

        Some(
            match part {
                Part::Interest if self.kind == Kind::FixedInterest => nominal * FIXED_INTEREST,
                Part::Interest => nominal * INFLATION_INTEREST,
                Part::Installment { .. } => {
                    nominal / Decimal::from(self.kind.installments()?.get())
                },
            }
            .trunc_with_scale(6),
        )
    }

    /// what a unit is paid back for at the end, `None` when its last price is the best guess
    pub fn redemption(self, ipca: Option<Decimal>) -> Option<Decimal> {
        match self.kind.installments() {
            None => self.kind.nominal(ipca),
            Some(_) => None,
        }
    }
}

impl Kind {
    pub const ALL: [Self; 7] = [
        Self::Selic,
        Self::Fixed,
        Self::FixedInterest,
        Self::Inflation,
        Self::InflationInterest,
        Self::Education,
        Self::Retirement,
    ];

    /// how it is stored
    pub const fn code<'c>(self) -> &'c str {
        match self {
            Self::Selic => "selic",
            Self::Fixed => "fixed",
            Self::FixedInterest => "fixed_interest",
            Self::Inflation => "inflation",
            Self::InflationInterest => "inflation_interest",
            Self::Education => "education",
            Self::Retirement => "retirement",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.code() == code)
    }

    /// how many monthly parts it is paid back in, unless all at once
    pub const fn installments(self) -> Option<NonZeroU32> {
        match self {
            Self::Education => NonZeroU32::new(5 * 12),
            Self::Retirement => NonZeroU32::new(20 * 12),
            _ => None,
        }
    }

    const fn pays_interest(self) -> bool {
        matches!(self, Self::FixedInterest | Self::InflationInterest)
    }

    fn nominal(self, ipca: Option<Decimal>) -> Option<Decimal> {
        match self {
            Self::Selic => None,
            Self::Fixed | Self::FixedInterest => Some(PAR),
            _ => Some((PAR * ipca? / BASE).trunc_with_scale(6)),
        }
    }
}

impl Payment {
    /// the month whose IPCA number it follows
    pub fn reference_month(&self) -> NaiveDate {
        reference_month(self.on)
    }
}

/// the month before a day, by its 1st
pub fn reference_month(day: NaiveDate) -> NaiveDate {
    day.with_day(1)
        .and_then(|first| first.checked_sub_months(Months::new(1)))
        .expect("titles are far from the first month there is")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        text.parse().unwrap()
    }

    fn title(kind: Kind, matures_on: &str) -> Title {
        Title { kind, matures_on: day(matures_on) }
    }

    fn number(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    #[test]
    fn pays_interest_twice_a_year_until_it_matures() {
        let bond = title(Kind::InflationInterest, "2026-08-15");
        let days: Vec<_> = bond
            .payments(day("2025-02-15"), day("2026-12-31"))
            .map(|payment| payment.on)
            .collect();
        assert_eq!(days, [day("2026-08-15"), day("2026-02-15"), day("2025-08-15")]);

        // on 15/05/2026 the price fell from 4359.47 to 4203.66 as its rate also went from 7.69 to 7.76
        let paid = bond.amount(Part::Interest, Some(number("7596.09")));
        assert_eq!(paid, Some(number("139.081198")));
        assert_eq!(bond.amount(Part::Interest, None), None);

        let fixed = title(Kind::FixedInterest, "2029-01-01");
        assert_eq!(fixed.amount(Part::Interest, None), Some(number("48.80885")));
        assert_eq!(fixed.redemption(None), Some(PAR));
    }

    #[test]
    fn pays_itself_back_in_equal_parts() {
        let education = title(Kind::Education, "2030-12-15");
        let payments: Vec<_> = education.payments(NaiveDate::MIN, day("2026-02-20")).collect();
        let left = |payment: &Payment| match payment.part {
            Part::Installment { left } => left.get(),
            Part::Interest => 0,
        };
        assert_eq!(
            payments.iter().map(|payment| (payment.on, left(payment))).collect::<Vec<_>>(),
            [(day("2026-02-15"), 59), (day("2026-01-15"), 60)]
        );
        assert_eq!(education.redemption(Some(BASE)), None);
        assert_eq!(education.amount(payments[0].part, Some(BASE)), Some(number("16.666666")));
    }

    #[test]
    fn everything_else_only_pays_at_the_end() {
        let selic = title(Kind::Selic, "2025-03-01");
        assert_eq!(selic.payments(NaiveDate::MIN, NaiveDate::MAX).count(), 0);
        assert_eq!(selic.redemption(Some(BASE)), None);
        assert_eq!(title(Kind::Inflation, "2024-08-15").redemption(Some(BASE)), Some(PAR));
    }

    #[test]
    fn taxes_less_what_stayed_longer() {
        assert_eq!(
            [180, 181, 720, 721].map(income_tax),
            ["0.225", "0.2", "0.175", "0.15"].map(number)
        );
    }
}
