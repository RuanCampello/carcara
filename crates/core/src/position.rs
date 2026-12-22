use chrono::NaiveDate;
use rust_decimal::Decimal;
use std::{
    error::Error,
    fmt::{self, Display, Formatter},
    num::NonZeroU32,
};

/// how much of one asset is held and what it cost, fees included
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    quantity: Decimal,
    cost: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub on: NaiveDate,
    pub change: Change,
}

/// a sale of more units than were held on its date
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Oversold {
    pub on: NaiveDate,
    pub held: Decimal,
    pub sold: Decimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// every `denominator` units become `numerator`, so a reverse split has the smaller number on top
    Split {
        numerator: NonZeroU32,
        denominator: NonZeroU32,
    },
    Buy {
        quantity: Decimal,
        price: Decimal,
        fees: Decimal,
    },
    Sell {
        quantity: Decimal,
    },
}

impl Position {
    /// works out the position left by the events of a single asset, given in
    /// any order
    /// trades have no time of day, so within a date splits come first, then buys, then sells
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

    fn apply(&mut self, Event { on, change }: Event) -> Result<(), Oversold> {
        Ok(match change {
            Change::Split { numerator, denominator } => {
                self.quantity = self.quantity * Decimal::from(numerator.get())
                    / Decimal::from(denominator.get());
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
                self.quantity -= sold;
                self.cost = self.cost * self.quantity / held;
            },
        })
    }
}

impl Change {
    const fn precedence(&self) -> u8 {
        match self {
            Self::Split { .. } => 0,
            Self::Buy { .. } => 1,
            Self::Sell { .. } => 2,
        }
    }
}

impl Error for Oversold {}

impl Display for Oversold {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Self { on, held, sold } = self;
        write!(f, "sold {sold} units on {on} while holding {held}")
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

    fn split(on: &str, numerator: u32, denominator: u32) -> Event {
        event(
            on,
            Change::Split {
                numerator: NonZeroU32::new(numerator).unwrap(),
                denominator: NonZeroU32::new(denominator).unwrap(),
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
}
