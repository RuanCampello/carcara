use chrono::NaiveDate;
use rust_decimal::Decimal;

/// money put into fixed income on one day and what it is worth now
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Application {
    pub on: NaiveDate,
    pub cost: Decimal,
    pub value: Decimal,
}

/// percent of the gain taken by the IOF after each day from the first, and nothing from the 30th on
const IOF: [i64; 29] = [
    96, 93, 90, 86, 83, 80, 76, 73, 70, 66, 63, 60, 56, 53, 50, 46, 43, 40, 36, 33, 30, 26, 23, 20,
    16, 13, 10, 6, 3,
];

impl Application {
    /// the IOF and the income tax that would be withheld if it was redeemed on a day
    pub fn taxes(&self, on: NaiveDate) -> Decimal {
        let days = (on - self.on).num_days();
        let gain = (self.value - self.cost).max(Decimal::ZERO);
        // a redemption on the very same day pays as much as on the next
        let day = usize::try_from(days.max(1) - 1).expect("it is not negative");
        let iof = gain * Decimal::new(IOF.get(day).copied().unwrap_or(0), 2);

        iof + (gain - iof) * income_tax(days)
    }
}

const fn income_tax(days: i64) -> Decimal {
    let per_mille = match days {
        ..=180 => 225,
        181..=360 => 200,
        361..=720 => 175,
        _ => 150,
    };

    Decimal::from_parts(per_mille, 0, 0, false, 3)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Days;

    fn taxes_after(days: u64, value: i64) -> String {
        let on = NaiveDate::from_ymd_opt(2026, 1, 5).unwrap();
        let application =
            Application { on, cost: Decimal::from(1000), value: Decimal::from(value) };

        application.taxes(on + Days::new(days)).normalize().to_string()
    }

    #[test]
    fn takes_less_the_longer_the_money_stays() {
        for (days, taxes) in [
            (0, "96.9"),
            (1, "96.9"),
            (15, "61.25"),
            (29, "24.825"),
            (30, "22.5"),
            (180, "22.5"),
            (181, "20"),
            (360, "20"),
            (361, "17.5"),
            (720, "17.5"),
            (721, "15"),
        ] {
            assert_eq!(taxes_after(days, 1100), taxes, "after {days} days");
        }
    }

    #[test]
    fn takes_nothing_from_a_loss() {
        assert_eq!(taxes_after(10, 900), "0");
    }
}
