use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::num::NonZeroU32;

/// how much of one asset is held and what it cost, fees included
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    quantity: Decimal,
    cost: Decimal,
}

/// something that changed a position on a given day
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub on: NaiveDate,
    pub change: Change,
}

/// a sale of more units than were held on its date
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("sold {} units on {on} while holding {}", sold.normalize(), held.normalize())]
pub struct Oversold {
    pub on: NaiveDate,
    pub held: Decimal,
    pub sold: Decimal,
}

/// what an event does to the quantity and the cost
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// every `denominator` units become `numerator`, so a reverse split has the smaller number on top
    /// only listed assets have these, and B3 auctions the fraction of a unit that is left over
    Split {
        numerator: NonZeroU32,
        denominator: NonZeroU32,
        /// what each new unit adds to the cost, above zero only for a bonus of declared value
        unit_cost: Decimal,
    },
    Buy {
        quantity: Decimal,
        price: Decimal,
        fees: Decimal,
    },
    Sell {
        quantity: Decimal,
    },
    /// one of the `left` equal parts still to be paid back, which takes its part of the cost along
    Installment {
        left: NonZeroU32,
    },
    /// everything held is paid back
    Mature,
}

/// a price of a day as it would be after the splits that came later
pub fn restated(price: Decimal, on: NaiveDate, events: &[Event]) -> Decimal {
    events
        .iter()
        .filter(|event| event.on > on)
        .fold(price, |price, event| price * event.change.price_ratio())
}

impl Position {
    /// works out the position left by the events of a single asset, given in
    /// any order
    /// trades have no time of day, so within a date splits come first, reverse ones before the
    /// others as companies do to be rid of fractions, then buys, then sells,
    /// and whatever is left matures
    pub fn from_events(mut events: Vec<Event>) -> Result<Self, Oversold> {
        events.sort_by_key(|event| (event.on, event.change.precedence()));

        let mut position = Self::default();
        for event in events {
            position.apply(event)?;
        }
        Ok(position)
    }

    pub const fn quantity(&self) -> Decimal {
        self.quantity
    }

    pub const fn cost(&self) -> Decimal {
        self.cost
    }

    /// `None` when nothing is held
    pub fn average_price(&self) -> Option<Decimal> {
        self.cost.checked_div(self.quantity)
    }

    pub(crate) fn apply(&mut self, Event { on, change }: Event) -> Result<(), Oversold> {
        match change {
            Change::Split { numerator, denominator, unit_cost } => {
                let exact = self.quantity * Decimal::from(numerator.get())
                    / Decimal::from(denominator.get());
                self.cost += (exact - self.quantity).max(Decimal::ZERO) * unit_cost;
                self.keep(exact.floor(), exact);
            },
            Change::Buy { quantity, price, fees } => {
                assert!(quantity > Decimal::ZERO, "bought {quantity} units on {on}");
                self.quantity += quantity;
                self.cost += quantity * price + fees;
            },
            Change::Sell { quantity: sold } => {
                assert!(sold > Decimal::ZERO, "sold {sold} units on {on}");
                let held = self.quantity;
                if sold > held {
                    return Err(Oversold { on, held, sold });
                }
                self.keep(held - sold, held);
            },
            Change::Installment { left } => self.cost -= self.cost / Decimal::from(left.get()),
            Change::Mature => *self = Self::default(),
        }
        Ok(())
    }

    /// the units that leave take their part of the cost along
    fn keep(&mut self, kept: Decimal, held: Decimal) {
        self.cost = (self.cost * kept).checked_div(held).unwrap_or_default();
        self.quantity = kept;
    }
}

impl Change {
    /// what is left of the price of a unit
    pub(crate) fn price_ratio(&self) -> Decimal {
        match self {
            Self::Split { numerator, denominator, .. } => {
                Decimal::from(denominator.get()) / Decimal::from(numerator.get())
            },
            _ => Decimal::ONE,
        }
    }

    pub const fn is_reverse_split(&self) -> bool {
        matches!(self, Self::Split { numerator, denominator, .. } if numerator.get() < denominator.get())
    }

    pub(crate) const fn precedence(&self) -> u8 {
        match self {
            Self::Split { .. } if self.is_reverse_split() => 0,
            Self::Split { .. } | Self::Installment { .. } => 1,
            Self::Buy { .. } => 2,
            Self::Sell { .. } => 3,
            Self::Mature => 4,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(value: &str) -> Decimal {
        value.parse().unwrap()
    }

    fn event(on: &str, change: Change) -> Event {
        Event { on: on.parse().unwrap(), change }
    }

    fn buy(on: &str, quantity: &str, price: &str, fees: &str) -> Event {
        let buy = Change::Buy {
            quantity: decimal(quantity),
            price: decimal(price),
            fees: decimal(fees),
        };
        event(on, buy)
    }

    fn sell(on: &str, quantity: &str) -> Event {
        event(on, Change::Sell { quantity: decimal(quantity) })
    }

    #[test]
    fn groups_before_splitting_on_the_same_day() {
        let events = vec![
            split("2021-06-28", 100, 1),
            split("2021-06-28", 1, 100),
            buy("2021-01-04", "2888", "10", "0"),
        ];
        let position = Position::from_events(events).unwrap();

        assert_eq!(position.quantity(), decimal("2800"));
        assert_eq!(position.cost().round_dp(6), decimal("28000"));
    }

    fn split(on: &str, numerator: u32, denominator: u32) -> Event {
        event(
            on,
            Change::Split {
                numerator: NonZeroU32::new(numerator).unwrap(),
                denominator: NonZeroU32::new(denominator).unwrap(),
                unit_cost: Decimal::ZERO,
            },
        )
    }

    #[track_caller]
    fn assert_position(events: &[Event], quantity: &str, cost: &str, average_price: &str) {
        let position = Position::from_events(events.to_vec()).unwrap();

        assert_eq!(position.quantity(), decimal(quantity));
        assert_eq!(position.cost(), decimal(cost));
        assert_eq!(position.average_price(), Some(decimal(average_price)));
    }

    #[test]
    fn buys_average_their_prices_and_fees() {
        assert_position(
            &[buy("2026-01-05", "100", "10", "5"), buy("2026-02-05", "300", "20", "15")],
            "400",
            "7020",
            "17.55",
        );
    }

    #[test]
    fn what_matures_is_paid_back() {
        let parts = [2, 1].map(|left| NonZeroU32::new(left).unwrap());
        let mut events = vec![
            event("2026-03-15", Change::Installment { left: parts[1] }),
            event("2026-03-15", Change::Mature),
            event("2026-02-15", Change::Installment { left: parts[0] }),
            buy("2026-01-05", "2", "50", "0"),
        ];
        assert_eq!(Position::from_events(events.clone()), Ok(Position::default()));

        events.drain(..2);
        assert_position(&events, "2", "50", "25");
    }

    #[test]
    fn sells_keep_the_average_price() {
        assert_position(
            &[buy("2026-01-05", "100", "10", "5"), sell("2026-02-05", "40")],
            "60",
            "603",
            "10.05",
        );
    }

    #[test]
    fn splits_keep_the_cost() {
        let bought = buy("2026-01-05", "100", "10", "0");

        assert_position(&[bought, split("2026-02-05", 4, 1)], "400", "1000", "2.5");
        assert_position(&[bought, split("2026-02-05", 1, 10)], "10", "1000", "100");
    }

    #[test]
    fn splits_leave_only_whole_units() {
        let bought = buy("2026-01-05", "5", "10", "0");

        assert_position(&[bought, split("2026-02-05", 1, 2)], "2", "40", "20");
        assert_position(
            &[bought, split("2026-02-05", 1, 2), buy("2026-03-05", "2", "30", "0")],
            "4",
            "100",
            "25",
        );

        let vanished = Position::from_events(vec![bought, split("2026-02-05", 1, 10)]).unwrap();
        assert_eq!(vanished, Position::default());
    }

    #[test]
    fn selling_everything_starts_the_average_price_afresh() {
        let round_trip = [buy("2026-01-05", "100", "10", "5"), sell("2026-02-05", "100")];
        let closed = Position::from_events(round_trip.to_vec()).unwrap();

        assert_eq!(closed, Position::default());
        assert_eq!(closed.average_price(), None);

        let [bought, sold] = round_trip;
        assert_position(&[bought, sold, buy("2026-03-05", "10", "30", "0")], "10", "300", "30");
    }

    #[test]
    fn events_are_applied_in_date_order() {
        assert_position(
            &[
                sell("2026-03-05", "150"),
                split("2026-02-05", 2, 1),
                buy("2026-01-05", "100", "10", "0"),
            ],
            "50",
            "250",
            "5",
        );
    }

    #[test]
    fn within_a_day_splits_come_first_and_sells_last() {
        assert_position(
            &[
                buy("2026-01-05", "100", "10", "0"),
                sell("2026-02-05", "250"),
                buy("2026-02-05", "100", "5", "0"),
                split("2026-02-05", 2, 1),
            ],
            "50",
            "250",
            "5",
        );
    }

    #[test]
    fn selling_more_than_is_held_is_an_error() {
        let error = Position::from_events(vec![
            buy("2026-01-05", "100", "10", "0"),
            sell("2026-02-05", "101"),
        ])
        .unwrap_err();

        assert_eq!(
            error,
            Oversold {
                on: "2026-02-05".parse().unwrap(),
                held: decimal("100"),
                sold: decimal("101"),
            }
        );
        assert_eq!(error.to_string(), "sold 101 units on 2026-02-05 while holding 100");
    }

    #[test]
    fn a_bonus_adds_its_declared_value_to_the_cost() {
        let bonus = Event {
            on: "2025-12-19".parse().unwrap(),
            change: Change::Split {
                numerator: NonZeroU32::new(5).unwrap(),
                denominator: NonZeroU32::new(4).unwrap(),
                unit_cost: 8.into(),
            },
        };
        let buy = Event {
            on: "2025-01-02".parse().unwrap(),
            change: Change::Buy { quantity: 10.into(), price: 12.into(), fees: Decimal::ZERO },
        };

        // 12.5 units that cost 140, and the half that is auctioned takes 5.6 along
        let position = Position::from_events(vec![bonus, buy]).unwrap();
        assert_eq!(position.quantity(), 12.into());
        assert_eq!(position.cost(), Decimal::new(1344, 1));
    }
}
