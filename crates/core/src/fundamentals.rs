use chrono::{Datelike, Days, Months, NaiveDate};

/// what a company earned over a period and what it had at the end of it, in reais
/// the shares of others in what it controls are left out of `profit` and `equity`
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Statement {
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// banks have no gross profit, debt or working capital to speak of
    pub is_bank: bool,
    pub earned: Earned,
    pub balance: Balance,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Earned {
    pub revenue: f64,
    pub gross_profit: f64,
    pub ebit: f64,
    pub profit: f64,
    pub depreciation: f64,
    pub operating_cash: f64,
    /// spent on fixed and intangible assets, negative
    pub investment: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Balance {
    pub assets: f64,
    pub current_assets: f64,
    pub current_liabilities: f64,
    pub cash: f64,
    pub debt: f64,
    pub equity: f64,
}

/// what the market made of a company at the end of a period
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Market {
    /// every share at its price
    pub value: f64,
    /// how many of what is traded there would be, which for a unit is a bundle of shares
    pub units: f64,
    pub price: f64,
    /// what each of them paid over the period, if known
    pub paid: Option<f64>,
}

/// what investors go by, each `None` where it would mean nothing
/// margins, returns, growth, yield and payout are fractions
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Indicators {
    pub dividend_yield: Option<f64>,
    pub price_to_earnings: Option<f64>,
    /// the P/L over how many percent the profit grows a year, the PEG
    pub price_to_growth: Option<f64>,
    /// the same with the dividend yield added to the growth, the PEGY
    pub price_to_growth_and_yield: Option<f64>,
    pub price_to_book: Option<f64>,
    pub ev_to_ebitda: Option<f64>,
    pub ev_to_ebit: Option<f64>,
    pub price_to_ebitda: Option<f64>,
    pub price_to_ebit: Option<f64>,
    pub price_to_sales: Option<f64>,
    pub price_to_assets: Option<f64>,
    pub price_to_working_capital: Option<f64>,
    pub book_per_unit: Option<f64>,
    pub earnings_per_unit: Option<f64>,
    pub net_debt_to_equity: Option<f64>,
    pub net_debt_to_ebitda: Option<f64>,
    pub net_debt_to_ebit: Option<f64>,
    pub debt_to_equity: Option<f64>,
    pub equity_to_assets: Option<f64>,
    pub current_ratio: Option<f64>,
    pub gross_margin: Option<f64>,
    pub ebitda_margin: Option<f64>,
    pub ebit_margin: Option<f64>,
    pub net_margin: Option<f64>,
    pub asset_turnover: Option<f64>,
    pub payout: Option<f64>,
    pub return_on_equity: Option<f64>,
    pub return_on_invested_capital: Option<f64>,
    pub return_on_capital_employed: Option<f64>,
    pub return_on_assets: Option<f64>,
    pub revenue_growth: Option<f64>,
    pub profit_growth: Option<f64>,
}

/// over how many years growth is measured
pub const GROWTH_YEARS: i32 = 5;
/// what companies pay on their profit, IRPJ and CSLL
const COMPANY_TAX: f64 = 0.34;

/// the last twelve months, given what a company reported in order of when it ended
/// each statement goes from the start of a fiscal year, so a quarter needs the two before it
pub fn last_twelve_months(statements: &[Statement]) -> Option<Statement> {
    let last = statements.last()?;
    if last.is_yearly() {
        return Some(*last);
    }

    let year_before = statements
        .iter()
        .find(|year| year.is_yearly() && year.ends_on + Days::new(1) == last.starts_on)?;
    let same_quarter = statements.iter().find(|quarter| {
        quarter.starts_on == year_before.starts_on
            && last_day(quarter.ends_on) == last_day(last.ends_on - Months::new(12))
    })?;
    Some(Statement {
        starts_on: same_quarter.ends_on + Days::new(1),
        earned: year_before.earned.plus(&last.earned).minus(&same_quarter.earned),
        ..*last
    })
}

/// each quarter by itself, leaving out those whose quarter before is not known
pub fn quarters(statements: &[Statement]) -> Vec<Statement> {
    statements
        .iter()
        .enumerate()
        .filter_map(|(index, statement)| {
            let before = statements[..index]
                .iter()
                .rev()
                .find(|before| before.starts_on == statement.starts_on);
            let quarter = match before {
                Some(before) => Statement {
                    starts_on: before.ends_on + Days::new(1),
                    earned: statement.earned.minus(&before.earned),
                    ..*statement
                },
                None => *statement,
            };
            quarter.lasts(3).then_some(quarter)
        })
        .collect()
}

/// the last day of the month, as february ends on another day in leap years
fn last_day(date: NaiveDate) -> Option<NaiveDate> {
    date.with_day(1)?.checked_add_months(Months::new(1))?.pred_opt()
}

fn over(part: f64, whole: f64) -> Option<f64> {
    (whole > 0.0).then(|| part / whole)
}

impl Statement {
    pub fn is_yearly(&self) -> bool {
        self.lasts(12)
    }

    fn lasts(&self, months: u32) -> bool {
        last_day(self.ends_on) == last_day(self.starts_on + Months::new(months - 1))
    }

    /// `before` is what it was [`GROWTH_YEARS`] earlier
    pub fn indicators(&self, market: Option<Market>, before: Option<&Self>) -> Indicators {
        let Self { earned, balance, is_bank, .. } = *self;
        let ebitda = earned.ebit + earned.depreciation;
        let net_debt = balance.debt - balance.cash;
        let working_capital = balance.current_assets - balance.current_liabilities;
        let growth = |of: fn(&Earned) -> f64| {
            let (then, now) = (of(&before?.earned), of(&earned));
            (then > 0.0 && now > 0.0)
                .then(|| (now / then).powf(f64::from(GROWTH_YEARS).recip()) - 1.0)
        };

        let mut indicators = Indicators {
            equity_to_assets: over(balance.equity, balance.assets),
            net_margin: over(earned.profit, earned.revenue),
            asset_turnover: over(earned.revenue, balance.assets),
            return_on_equity: over(earned.profit, balance.equity),
            return_on_assets: over(earned.profit, balance.assets),
            revenue_growth: growth(|earned| earned.revenue),
            profit_growth: growth(|earned| earned.profit),
            ..Indicators::default()
        };
        if let Some(Market { value, units, price, paid }) = market {
            let per_unit = over(earned.profit, units);
            indicators = Indicators {
                dividend_yield: paid.and_then(|paid| over(paid, price)),
                // a loss makes it negative, which says nothing but is what everyone shows
                price_to_earnings: (earned.profit != 0.0).then(|| value / earned.profit),
                price_to_book: over(value, balance.equity),
                price_to_sales: over(value, earned.revenue),
                price_to_assets: over(value, balance.assets),
                book_per_unit: over(balance.equity, units),
                earnings_per_unit: per_unit,
                payout: paid.zip(per_unit).and_then(|(paid, earned)| over(paid, earned)),
                ..indicators
            };
        }
        if is_bank {
            return indicators;
        }

        if let Some(Market { value, .. }) = market {
            indicators = Indicators {
                ev_to_ebitda: over(value + net_debt, ebitda),
                ev_to_ebit: over(value + net_debt, earned.ebit),
                price_to_ebitda: over(value, ebitda),
                price_to_ebit: over(value, earned.ebit),
                price_to_working_capital: over(value, working_capital),
                ..indicators
            };
        }
        Indicators {
            net_debt_to_equity: over(net_debt, balance.equity),
            net_debt_to_ebitda: over(net_debt, ebitda),
            net_debt_to_ebit: over(net_debt, earned.ebit),
            debt_to_equity: over(balance.debt, balance.equity),
            current_ratio: over(balance.current_assets, balance.current_liabilities),
            gross_margin: over(earned.gross_profit, earned.revenue),
            ebitda_margin: over(ebitda, earned.revenue),
            ebit_margin: over(earned.ebit, earned.revenue),
            return_on_invested_capital: over(
                earned.ebit * (1.0 - COMPANY_TAX),
                balance.equity + net_debt,
            ),
            return_on_capital_employed: over(
                earned.ebit,
                balance.assets - balance.current_liabilities,
            ),
            ..indicators
        }
    }
}

impl Indicators {
    /// fills in the ones that depend on `profit_growth`, once it is settled
    #[must_use]
    pub fn priced_by_growth(self) -> Self {
        let priced_by = |rate: f64| {
            let multiple = self.price_to_earnings.filter(|multiple| *multiple > 0.0)?;
            over(multiple, rate * 100.0)
        };
        let growth = self.profit_growth;
        Self {
            price_to_growth: growth.and_then(priced_by),
            price_to_growth_and_yield: growth
                .zip(self.dividend_yield)
                .and_then(|(growth, paid)| priced_by(growth + paid)),
            ..self
        }
    }
}

impl Earned {
    fn plus(&self, other: &Self) -> Self {
        self.with(other, |mine, theirs| mine + theirs)
    }

    fn minus(&self, other: &Self) -> Self {
        self.with(other, |mine, theirs| mine - theirs)
    }

    fn with(&self, other: &Self, join: fn(f64, f64) -> f64) -> Self {
        Self {
            revenue: join(self.revenue, other.revenue),
            gross_profit: join(self.gross_profit, other.gross_profit),
            ebit: join(self.ebit, other.ebit),
            profit: join(self.profit, other.profit),
            depreciation: join(self.depreciation, other.depreciation),
            operating_cash: join(self.operating_cash, other.operating_cash),
            investment: join(self.investment, other.investment),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statement(starts_on: &str, ends_on: &str, profit: f64) -> Statement {
        Statement {
            starts_on: starts_on.parse().unwrap(),
            ends_on: ends_on.parse().unwrap(),
            is_bank: false,
            earned: Earned {
                revenue: profit * 10.0,
                gross_profit: profit * 4.0,
                ebit: profit * 2.0,
                profit,
                depreciation: profit / 2.0,
                operating_cash: profit,
                investment: -profit,
            },
            balance: Balance {
                assets: 1000.0,
                current_assets: 300.0,
                current_liabilities: 200.0,
                cash: 50.0,
                debt: 150.0,
                equity: 500.0,
            },
        }
    }

    #[test]
    fn puts_the_last_twelve_months_together() {
        let year = statement("2025-01-01", "2025-12-31", 100.0);
        let half = statement("2025-01-01", "2025-06-30", 40.0);
        let last = statement("2026-01-01", "2026-06-30", 55.0);

        let whole = last_twelve_months(&[half, year, last]).unwrap();
        assert_eq!(whole.earned.profit, 115.0);
        assert_eq!(whole.starts_on, "2025-07-01".parse().unwrap());
        assert_eq!(last_twelve_months(&[half, year]), Some(year));
        assert_eq!(last_twelve_months(&[year, last]), None);
    }

    #[test]
    fn finds_the_same_quarter_of_a_leap_year() {
        let year = statement("2023-12-01", "2024-11-30", 100.0);
        let quarter = statement("2023-12-01", "2024-02-29", 20.0);
        let last = statement("2024-12-01", "2025-02-28", 30.0);
        assert_eq!(last_twelve_months(&[quarter, year, last]).unwrap().earned.profit, 110.0);
    }

    #[test]
    fn takes_each_quarter_apart() {
        let statements = [
            statement("2025-01-01", "2025-03-31", 10.0),
            statement("2025-01-01", "2025-06-30", 25.0),
            statement("2025-01-01", "2025-12-31", 70.0),
            statement("2026-01-01", "2026-03-31", 12.0),
        ];
        let profits: Vec<_> =
            quarters(&statements).iter().map(|quarter| quarter.earned.profit).collect();
        // the third quarter is not known, so neither is the fourth
        assert_eq!(profits, [10.0, 15.0, 12.0]);
    }

    /// of WEG in the twelve months up to september 2026, in millions, against status invest
    #[test]
    fn agrees_with_what_is_published() {
        let weg = Statement {
            earned: Earned {
                revenue: 40719.467,
                gross_profit: 13420.368,
                ebit: 7884.487,
                profit: 6268.804,
                depreciation: 1068.117,
                operating_cash: 6085.319,
                investment: -3078.186,
            },
            balance: Balance {
                assets: 45635.446,
                current_assets: 28416.086,
                current_liabilities: 18461.1,
                cash: 6339.447,
                debt: 3754.445,
                equity: 19956.834,
            },
            ..statement("2025-10-01", "2026-09-30", 0.0)
        };
        let market = Market {
            value: 197_651.704,
            units: 4197.318,
            price: 47.09,
            paid: Some(0.399),
        };

        let indicators = weg.indicators(Some(market), None);
        let near = |found: Option<f64>, expected: f64| {
            let found = found.unwrap();
            assert!((found - expected).abs() < 0.006, "{found} is not {expected}");
        };
        near(indicators.price_to_earnings, 31.53);
        near(indicators.price_to_book, 9.90);
        near(indicators.ev_to_ebit, 24.74);
        near(indicators.price_to_ebit, 25.07);
        near(indicators.price_to_sales, 4.85);
        near(indicators.price_to_working_capital, 19.85);
        near(indicators.book_per_unit, 4.75);
        near(indicators.earnings_per_unit, 1.49);
        near(indicators.net_debt_to_equity, -0.13);
        near(indicators.current_ratio, 1.54);
        near(indicators.gross_margin, 0.3296);
        near(indicators.net_margin, 0.1540);
        near(indicators.return_on_equity, 0.3141);
        near(indicators.return_on_capital_employed, 0.2901);
        near(indicators.dividend_yield, 0.0085);
        assert_eq!(indicators.revenue_growth, None);
    }

    #[test]
    fn says_nothing_of_the_debt_of_a_bank_or_of_growth_from_a_loss() {
        let bank = Statement { is_bank: true, ..statement("2025-01-01", "2025-12-31", 32.0) };
        let before = statement("2020-01-01", "2020-12-31", 1.0);
        let indicators = bank.indicators(None, Some(&before));
        assert_eq!((indicators.net_debt_to_ebitda, indicators.ebit_margin), (None, None));
        assert_eq!(indicators.return_on_equity, Some(0.064));
        assert!((indicators.profit_growth.unwrap() - 1.0).abs() < 1e-9);

        let loss = statement("2020-01-01", "2020-12-31", -1.0);
        assert_eq!(bank.indicators(None, Some(&loss)).profit_growth, None);
    }

    #[test]
    fn prices_the_growth_of_the_profit() {
        let of = |multiple, growth, paid| {
            let indicators = Indicators {
                price_to_earnings: multiple,
                profit_growth: growth,
                dividend_yield: paid,
                ..Indicators::default()
            }
            .priced_by_growth();
            (indicators.price_to_growth, indicators.price_to_growth_and_yield)
        };
        assert_eq!(of(Some(20.0), Some(0.125), Some(0.125)), (Some(1.6), Some(0.8)));
        assert_eq!(of(Some(20.0), Some(0.125), None), (Some(1.6), None));
        // a shrinking profit has no price, unless the yield makes up for it
        assert_eq!(of(Some(10.0), Some(-0.125), Some(0.25)), (None, Some(0.8)));
        assert_eq!(of(Some(-5.0), Some(0.125), Some(0.25)), (None, None));
    }
}
