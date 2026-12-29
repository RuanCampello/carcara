//! floats, unlike the rest: these numbers draw charts and are never stored or paid

use crate::{
    accrual::{self, Indices, Lot, Point, Terms, Yield},
    position::{Change, Event, Oversold, Position},
};
use chrono::{Datelike, NaiveDate};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use std::collections::VecDeque;

/// how the units of an asset are priced on a past day
#[derive(Debug, Clone, PartialEq)]
pub enum Pricing {
    /// the closes, sorted by date
    Quoted(Vec<Point>),
    Accrued(Terms),
}

/// what was held at the end of a day
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Worth {
    pub value: f64,
    pub cost: f64,
}

/// the portfolio at the end of a day and the money that moved during it
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Day {
    pub value: f64,
    /// put in by the user
    pub bought: f64,
    /// taken out by sales or paid out by the assets
    pub received: f64,
}

/// how much of a year a growth is told over, in business days
const BUSINESS_DAYS: f64 = 252.0;
/// with fewer than this, how much something swings says nothing
const FEWEST_DAYS: usize = 20;
/// past this there is no rate to find
const MOST_GROWTH: f64 = 1e6;

/// what is held of one asset at the end of each of the days, which are sorted and have to
/// include every date of the events
/// before its first close, an asset is worth what was last paid for it
pub fn worth(
    mut events: Vec<Event>,
    pricing: &Pricing,
    days: &[NaiveDate],
    indices: &Indices,
) -> Result<Vec<Worth>, Oversold> {
    events.sort_by_key(|event| (event.on, event.change.precedence()));

    match pricing {
        Pricing::Quoted(closes) => quoted(&events, closes, days),
        Pricing::Accrued(terms) => accrued(&events, terms, days, indices),
    }
}

/// what one real became by each day without counting deposits and withdrawals as gains
/// money comes in before the day's gains and goes out after them
pub fn time_weighted(days: &[Day]) -> Vec<f64> {
    let mut growth = 1.0;
    let mut before = 0.0;

    days.iter()
        .map(|day| {
            let invested = before + day.bought;
            if invested > 0.0 {
                growth *= (day.value + day.received) / invested;
            }
            before = day.value;
            growth
        })
        .collect()
}

/// what the money put in grew by from the first day to the last, going by when it was put in
/// `None` when no rate explains what it became
pub fn money_weighted(dates: &[NaiveDate], days: &[Day]) -> Option<f64> {
    let (first, last) = (*dates.first()?, *dates.last()?);
    let whole = (last - first).num_days() as f64;
    let value = days.last()?.value;
    if whole == 0.0 {
        return None;
    }

    let flows: Vec<_> = dates
        .iter()
        .zip(days)
        .map(|(&on, day)| (day.bought - day.received, (last - on).num_days() as f64 / whole))
        .filter(|(flow, _)| *flow != 0.0)
        .collect();
    let excess = |growth: f64| {
        flows.iter().map(|(flow, part)| flow * growth.powf(*part)).sum::<f64>() - value
    };

    let (mut low, mut high) = (0.0, 1.0);
    while excess(high) < 0.0 {
        high *= 2.0;
        if high > MOST_GROWTH {
            return None;
        }
    }
    if excess(low) > 0.0 {
        return None;
    }
    while high - low > 1e-6 {
        let middle = f64::midpoint(low, high);
        if excess(middle) > 0.0 {
            high = middle;
        } else {
            low = middle;
        }
    }

    Some(low - 1.0)
}

/// how much something swings in a year, or `None` when there are too few days to tell
pub fn volatility(growth: &[f64]) -> Option<f64> {
    (growth.len() > FEWEST_DAYS).then(|| deviation(&changes(growth)) * BUSINESS_DAYS.sqrt())
}

/// what was earned above the CDI for each point of swing
pub fn sharpe(growth: &[f64], cdi: &[f64]) -> Option<f64> {
    if growth.len() <= FEWEST_DAYS {
        return None;
    }
    let excess: Vec<_> = changes(growth)
        .iter()
        .zip(changes(cdi))
        .map(|(change, free)| change - free)
        .collect();
    let swing = deviation(&excess);
    (swing != 0.0).then(|| mean(&excess) / swing * BUSINESS_DAYS.sqrt())
}

/// how much of the growth of the whole, in the same unit as `growth - 1`, came from one part of it
/// what the parts contributed adds up to exactly what the whole grew
pub fn contributed(part: &[Day], whole: &[Day], growth: &[f64]) -> f64 {
    let mut grown = 1.0;
    let mut before = Day::default();
    let mut whole_before = 0.0;
    let mut contributed = 0.0;

    for ((day, whole), growth) in part.iter().zip(whole).zip(growth) {
        let invested = whole_before + whole.bought;
        if invested > 0.0 {
            let gain = day.value + day.received - before.value - day.bought;
            contributed += grown * gain / invested;
        }
        before = *day;
        whole_before = whole.value;
        grown = *growth;
    }

    contributed
}

fn quoted(events: &[Event], closes: &[Point], days: &[NaiveDate]) -> Result<Vec<Worth>, Oversold> {
    let mut position = Position::default();
    let mut events = events.iter().peekable();
    let mut closes = closes.iter().peekable();
    // both as of the last split, which may come on a day without a close
    let mut close = None;
    let mut paid = 0.0;

    days.iter()
        .map(|&day| {
            while let Some(&event) = events.next_if(|event| event.on <= day) {
                let ratio = float(event.change.price_ratio());
                paid *= ratio;
                close = close.map(|close: f64| close * ratio);
                if let Change::Buy { price, .. } = event.change {
                    paid = float(price);
                }
                position.apply(event)?;
            }
            while let Some(point) = closes.next_if(|point| point.on <= day) {
                close = Some(float(point.value));
            }

            Ok(Worth {
                value: float(position.quantity()) * close.unwrap_or(paid),
                cost: float(position.cost()),
            })
        })
        .collect()
}

fn accrued(
    events: &[Event],
    terms: &Terms,
    days: &[NaiveDate],
    indices: &Indices,
) -> Result<Vec<Worth>, Oversold> {
    let growth = terms.growth(days, indices);
    // money earns from the very day it is applied
    let growth_before = |date| {
        let day = days.binary_search(&date).expect("every application is on one of the days");
        growth[day] / terms.earned(date, indices)
    };
    let mut position = Position::default();
    let mut lots = VecDeque::<Lot>::new();
    let mut events = events.iter().peekable();

    days.iter()
        .zip(&growth)
        .map(|(&day, growth)| {
            while let Some(&event) = events.next_if(|event| event.on <= day) {
                position.apply(event)?;
                accrual::apply(&mut lots, event);
            }
            let value = lots
                .iter()
                .map(|lot| float(lot.principal) * growth / growth_before(lot.applied_on))
                .sum();

            Ok(Worth { value, cost: float(position.cost()) })
        })
        .collect()
}

impl Terms {
    /// what one real applied on the first day became by the end of each of them, before taxes
    pub fn growth(&self, days: &[NaiveDate], indices: &Indices) -> Vec<f64> {
        let mut growth = 1.0;

        days.iter()
            .scan(days.first().copied(), |next, &day| {
                while let Some(date) = next.filter(|&date| date <= day) {
                    growth *= self.earned(date, indices);
                    *next = date.succ_opt();
                }
                Some(growth)
            })
            .collect()
    }

    /// how much is earned from a date to the next, nothing where the indices are missing
    fn earned(&self, date: NaiveDate, indices: &Indices) -> f64 {
        let known = indices.cdi.last().is_some_and(|last| date <= last.on);
        if known && date < self.matures_on {
            self.daily(date, indices)
        } else {
            1.0
        }
    }

    fn daily(&self, date: NaiveDate, Indices { cdi, ipca }: &Indices) -> f64 {
        let business_day = cdi.binary_search_by_key(&date, |point| point.on);
        let yearly = |rate| (1.0 + float(rate) / 100.0).powf(1.0 / 252.0);

        let calendar = match self.yields {
            Yield::Ipca { .. } => {
                let published = &ipca[..ipca.partition_point(|point| point.on <= date)];
                let month = published.last().map_or(0.0, |point| float(point.value));
                (1.0 + month / 100.0).powf(1.0 / f64::from(date.num_days_in_month()))
            },
            Yield::Cdi { .. } | Yield::Fixed { .. } => 1.0,
        };
        let business = business_day.map_or(1.0, |day| match self.yields {
            Yield::Cdi { percent, spread } => {
                (1.0 + float(cdi[day].value) * float(percent) / 10_000.0) * yearly(spread)
            },
            Yield::Ipca { spread } => yearly(spread),
            Yield::Fixed { rate } => yearly(rate),
        });

        calendar * business
    }
}

fn changes(growth: &[f64]) -> Vec<f64> {
    growth.windows(2).map(|pair| pair[1] / pair[0] - 1.0).collect()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn deviation(values: &[f64]) -> f64 {
    let mean = mean(values);
    let squares: f64 = values.iter().map(|value| (value - mean).powi(2)).sum();
    (squares / (values.len() - 1) as f64).sqrt()
}

fn float(value: Decimal) -> f64 {
    value.to_f64().expect("every decimal has a nearest float")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::num::NonZeroU32;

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

    fn buy(on: &str, quantity: &str, price: &str) -> Event {
        let change = Change::Buy {
            quantity: decimal(quantity),
            price: decimal(price),
            fees: Decimal::ZERO,
        };
        Event { on: date(on), change }
    }

    fn sell(on: &str, quantity: &str) -> Event {
        Event {
            on: date(on),
            change: Change::Sell { quantity: decimal(quantity) },
        }
    }

    #[test]
    fn values_what_was_held_on_each_day() {
        let days = ["2026-01-05", "2026-01-06", "2026-01-07", "2026-01-08"].map(date);
        let split = Change::Split {
            numerator: NonZeroU32::new(2).unwrap(),
            denominator: NonZeroU32::MIN,
            unit_cost: Decimal::ZERO,
        };
        let events = vec![
            sell("2026-01-08", "20"),
            Event { on: date("2026-01-07"), change: split },
            buy("2026-01-05", "10", "8"),
        ];
        let closes = Pricing::Quoted(points(&[("2026-01-06", "9"), ("2026-01-07", "5")]));

        let worth = worth(events, &closes, &days, &Indices::default()).unwrap();

        let pairs: Vec<_> = worth.iter().map(|worth| (worth.value, worth.cost)).collect();
        assert_eq!(pairs, [(80.0, 80.0), (90.0, 80.0), (100.0, 80.0), (0.0, 0.0)]);
    }

    #[test]
    fn a_split_on_a_day_without_a_close_leaves_the_value_alone() {
        let days = ["2026-01-05", "2026-01-06", "2026-01-07"].map(date);
        let split = Change::Split {
            numerator: NonZeroU32::MIN,
            denominator: NonZeroU32::new(10).unwrap(),
            unit_cost: Decimal::ZERO,
        };
        let events =
            vec![buy("2026-01-05", "100", "8"), Event { on: date("2026-01-06"), change: split }];
        let values = |closes: &[(&str, &str)]| -> Vec<_> {
            let closes = Pricing::Quoted(points(closes));
            let worth = worth(events.clone(), &closes, &days, &Indices::default()).unwrap();
            worth.iter().map(|worth| worth.value.round()).collect()
        };

        assert_eq!(values(&[("2026-01-05", "9"), ("2026-01-07", "95")]), [900.0, 900.0, 950.0]);
        assert_eq!(values(&[]), [800.0, 800.0, 800.0]);
    }

    #[test]
    fn counts_when_the_money_was_put_in() {
        let dates = ["2026-01-05", "2026-01-15", "2026-01-25"].map(date);
        let day = |value, bought| Day { value, bought, received: 0.0 };

        // 100 for the whole time and 100 for half of it: 100x + 100x^(1/2) = 231
        let returned =
            money_weighted(&dates, &[day(100.0, 100.0), day(210.0, 100.0), day(231.0, 0.0)]);
        let growth = 1.0 + returned.unwrap();
        assert!((100.0 * growth + 100.0 * growth.sqrt() - 231.0).abs() < 1e-3);

        assert_eq!(money_weighted(&dates[..1], &[day(100.0, 100.0)]), None);
    }

    #[test]
    fn tells_swings_only_with_enough_days() {
        let cdi: Vec<_> = (0..30).map(|day| 1.0005_f64.powi(day)).collect();
        let swinging: Vec<_> = (0..30)
            .map(|day| {
                if day % 2 == 0 {
                    1.0
                } else {
                    1.1
                }
            })
            .collect();

        assert_eq!(volatility(&swinging[..20]), None);
        assert_eq!(sharpe(&cdi, &cdi), None);
        assert!(volatility(&swinging).unwrap() > 1.0);
        assert!(sharpe(&swinging, &cdi).is_some());
    }

    #[test]
    fn accrues_to_the_same_value_as_the_position() {
        let indices = Indices {
            cdi: points(&[("2026-12-14", "0.05"), ("2026-12-15", "0.04"), ("2026-12-16", "0.03")]),
            ipca: points(&[("2026-10-01", "1"), ("2026-11-01", "0.5")]),
        };
        let days = ["2026-11-16", "2026-12-14", "2026-12-15", "2026-12-16"].map(date);
        let events = [
            buy("2026-11-16", "1000", "1"),
            buy("2026-12-15", "500", "1"),
            sell("2026-12-16", "1200"),
        ];

        for yields in [
            Yield::Cdi { percent: decimal("104"), spread: decimal("1") },
            Yield::Ipca { spread: decimal("6") },
            Yield::Fixed { rate: decimal("12.4") },
        ] {
            let terms = Terms { yields, matures_on: date("2028-01-01") };
            let accrued =
                worth(events.to_vec(), &Pricing::Accrued(terms), &days, &indices).unwrap();
            let position = terms.value(&accrual::lots(&mut events.to_vec()), &indices).unwrap();

            let last = accrued.last().unwrap().value;
            assert!((last - float(position)).abs() < 1e-3, "{yields:?}: {last} {position}");
        }
    }

    #[test]
    fn deposits_and_withdrawals_are_not_gains() {
        let days = [
            Day { value: 110.0, bought: 100.0, received: 0.0 },
            Day { value: 210.0, bought: 100.0, received: 0.0 },
            Day { value: 100.0, bought: 0.0, received: 131.0 },
            Day { value: 0.0, bought: 0.0, received: 100.0 },
            Day { value: 0.0, bought: 0.0, received: 0.0 },
            Day { value: 55.0, bought: 50.0, received: 0.0 },
        ];

        let growth = time_weighted(&days);
        let gains: Vec<_> =
            growth.iter().map(|growth| ((growth - 1.0) * 1e6).round() / 1e4).collect();

        assert_eq!(gains, [10.0, 10.0, 21.0, 21.0, 21.0, 33.1]);
    }

    #[test]
    fn splits_the_growth_among_the_parts() {
        let day = |value, bought, received| Day { value, bought, received };
        let first = [day(110.0, 100.0, 0.0), day(120.0, 0.0, 5.0), day(0.0, 0.0, 130.0)];
        let second = [day(0.0, 0.0, 0.0), day(180.0, 200.0, 0.0), day(210.0, 0.0, 0.0)];
        let whole = [day(110.0, 100.0, 0.0), day(300.0, 200.0, 5.0), day(210.0, 0.0, 130.0)];
        let growth = time_weighted(&whole);

        let parts = [&first, &second].map(|part| contributed(part, &whole, &growth));

        assert!((parts[0] + parts[1] - (growth[2] - 1.0)).abs() < 1e-12, "{parts:?} {growth:?}");
        assert!((parts[0] - (0.1 + 1.1 * 15.0 / 310.0 + growth[1] * 10.0 / 300.0)).abs() < 1e-12);
    }
}
