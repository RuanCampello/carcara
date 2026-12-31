use super::{
    Result,
    assets::Product,
    fixed_income::Agreement,
    imports::{Import, Report},
    trades::{Side, Trade},
};
use carcara_importers::movement::{self, Lending, Movement, Registered, Statement, Title};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::{BTreeMap, HashMap};

/// what the user tells about a title, as B3 does not
#[derive(Deserialize)]
pub struct Answer {
    code: String,
    #[serde(flatten)]
    agreement: Agreement,
}

/// a title that cannot be stored before the user tells what it pays
#[derive(Debug, Serialize)]
pub struct Unanswered {
    code: String,
    product: Product,
    issuer: String,
    /// the first time and all that was put into it
    applied_on: NaiveDate,
    amount: Decimal,
}

/// what is stored of a title under its code
#[derive(sqlx::FromRow)]
struct Coded {
    side: Side,
    units: Decimal,
    principal: Decimal,
}

/// b3 dates a movement by when the money moved, some days after the user ordered it, when there is
/// a weekend or a holiday in between
const DAYS_TO_SETTLE: i32 = 5;
/// between what b3 and the broker made of the same movement
const ROUNDING: Decimal = Decimal::from_parts(2, 0, 0, false, 2);

/// stores what the user put into and took out of fixed income, and got for lending shares
/// a title without an answer is left out and told in the report
pub async fn store(
    import: &mut Import<'_>,
    Statement { mut movements, lending, since, listed, unrecognised }: Statement,
    answers: Vec<Answer>,
) -> Result<Report> {
    let mut report = Report { since, listed, unrecognised, ..Report::default() };
    let answers: HashMap<_, _> =
        answers.into_iter().map(|answer| (answer.code, answer.agreement)).collect();
    // oldest first and purchases before sales, so that each sale finds what was held
    movements.sort_by_key(|movement| (movement.on, Side::from(movement.side) == Side::Sell));
    let mut unanswered = BTreeMap::new();

    for movement in &movements {
        match &movement.title {
            Title::Treasury(name) => treasury(import, &mut report, movement, name).await?,
            Title::Registered(title) => {
                registered(import, &mut report, movement, title, &answers, &mut unanswered).await?;
            },
        }
    }
    lent(import, &mut report, &lending).await?;
    report.titles = unanswered.into_values().collect();

    Ok(report)
}

async fn lent(
    import: &mut Import<'_>,
    report: &mut Report,
    lending: &[Lending],
) -> sqlx::Result<()> {
    let mut seen: HashMap<_, i64> = HashMap::new();

    for Lending { ticker, on, gross } in lending {
        // a ticker may have been of one asset up to some day, and of another since
        let asset_id: Option<i64> = sqlx::query_scalar(
            "select id from (
                select asset_id as id, until from former_ticker where ticker = $1 and until >= $2
                union all
                select id, 'infinity' from asset where user_id is null and ticker = $1
            ) found
            order by until
            limit 1",
        )
        .bind(ticker)
        .bind(on)
        .fetch_optional(&mut *import.connection)
        .await?;
        let Some(asset_id) = asset_id else {
            report.unknown_tickers.insert(ticker.clone());
            continue;
        };

        // equal payments of one day are told apart by how many there are
        let times = seen.entry((asset_id, on, gross)).or_default();
        *times += 1;
        if import.add_lending(asset_id, *on, *gross, *times).await? {
            report.lending += 1;
        } else {
            report.known += 1;
        }
    }

    Ok(())
}

async fn treasury(
    import: &mut Import<'_>,
    report: &mut Report,
    movement: &Movement,
    name: &str,
) -> Result<()> {
    let asset_id: Option<i64> = sqlx::query_scalar(
        "select id from asset where user_id is null and ticker is null and name = $1",
    )
    .bind(name)
    .fetch_optional(&mut *import.connection)
    .await?;
    let Some(asset_id) = asset_id else {
        report.unknown_tickers.insert(name.to_owned());
        return Ok(());
    };
    let trade = Trade {
        asset_id,
        side: movement.side.into(),
        traded_on: movement.on,
        quantity: movement.units,
        price: movement.price,
        fees: Decimal::ZERO,
    };
    let fingerprint = import.fingerprint(&trade.describe());

    // the price may have been typed out of the total
    let typed = sqlx::query(
        "update trade set fingerprint = $1
        where id = (
            select id from trade
            where user_id = $2 and asset_id = $3 and side = $4
                and traded_on between $5::date - $7 and $5
                and quantity = $6 and fingerprint is null
            order by traded_on desc, id
            limit 1
        )",
    );
    if import.has(&fingerprint).await? {
        report.known += 1;
        return Ok(());
    }
    let typed = typed
        .bind(&fingerprint)
        .bind(import.user_id)
        .bind(asset_id)
        .bind(trade.side)
        .bind(trade.traded_on)
        .bind(trade.quantity)
        .bind(DAYS_TO_SETTLE)
        .execute(&mut *import.connection)
        .await?;
    if typed.rows_affected() > 0 {
        report.known += 1;
    } else if trade.side == Side::Sell && import.holds_nothing(asset_id, trade.traded_on).await? {
        report.leave_out_sale(name);
    } else {
        import.add(&trade, name, &fingerprint).await?;
    }

    Ok(())
}

async fn registered(
    import: &mut Import<'_>,
    report: &mut Report,
    movement: &Movement,
    title: &Registered,
    answers: &HashMap<String, Agreement>,
    unanswered: &mut BTreeMap<String, Unanswered>,
) -> Result<()> {
    let Movement { on, units, amount, .. } = *movement;
    let Registered { code, issuer, .. } = title;
    let side = Side::from(movement.side);
    let product = Product::from(title.product);
    let fingerprint =
        import.fingerprint(&format!("{code} {on} {} {} {amount}", side.name(), units.normalize()));

    if import.has(&fingerprint).await?
        || mark_typed(import, movement, product, code, &fingerprint).await?
    {
        report.known += 1;
        return Ok(());
    }

    let stored: Option<i64> =
        sqlx::query_scalar("select asset_id from trade where user_id = $1 and code = $2 limit 1")
            .bind(import.user_id)
            .bind(code)
            .fetch_optional(&mut *import.connection)
            .await?;
    let (asset_id, trade) = match side {
        Side::Buy => {
            let asset_id = match (stored, answers.get(code)) {
                (Some(asset_id), _) => asset_id,
                (None, Some(agreement)) => {
                    agreement
                        .find_or_register(&mut *import.connection, import.user_id, product, on)
                        .await?
                },
                (None, None) => {
                    let title = unanswered.entry(code.clone()).or_insert_with(|| Unanswered {
                        code: code.clone(),
                        product,
                        issuer: issuer.clone(),
                        applied_on: on,
                        amount: Decimal::ZERO,
                    });
                    title.amount += amount;
                    return Ok(());
                },
            };
            (asset_id, Trade::application(asset_id, on, amount))
        },
        Side::Sell if unanswered.contains_key(code) => return Ok(()),
        Side::Sell => {
            let principal = redeemed(import.connection, import.user_id, code, units).await?;
            let Some((asset_id, principal)) = stored.zip(principal) else {
                report.leave_out_sale(&format!("{product} {code}"));
                return Ok(());
            };
            let trade = Trade {
                asset_id,
                side,
                traded_on: on,
                quantity: principal,
                price: (amount / principal).round_dp(8),
                fees: Decimal::ZERO,
            };
            (asset_id, trade)
        },
    };

    let name: String = sqlx::query_scalar("select name from asset where id = $1")
        .bind(asset_id)
        .fetch_one(&mut *import.connection)
        .await?;
    let id = import.add(&trade, &name, &fingerprint).await?;
    sqlx::query("update trade set code = $1, units = $2 where id = $3")
        .bind(code)
        .bind(units)
        .bind(id)
        .execute(&mut *import.connection)
        .await?;

    Ok(())
}

/// a movement typed by hand with the same amount is taken to be this one, which tells the code of its title
async fn mark_typed(
    import: &mut Import<'_>,
    movement: &Movement,
    product: Product,
    code: &str,
    fingerprint: &str,
) -> sqlx::Result<bool> {
    let marked = sqlx::query(
        "update trade set fingerprint = $1, code = $2, units = $3
        where id = (
            select trade.id
            from trade
            join fixed_income using (asset_id)
            where user_id = $4 and product = $5 and side = $6
                and traded_on between $7::date - $9 and $7
                and abs(round(quantity * price, 2) - $8) <= $10 and fingerprint is null
            order by traded_on desc, asset_id in (
                select asset_id from trade where user_id = $4 and code = $2
            ) desc, trade.id
            limit 1
        )",
    )
    .bind(fingerprint)
    .bind(code)
    .bind(movement.units)
    .bind(import.user_id)
    .bind(product)
    .bind(Side::from(movement.side))
    .bind(movement.on)
    .bind(movement.amount)
    .bind(DAYS_TO_SETTLE)
    .bind(ROUNDING)
    .execute(&mut *import.connection)
    .await?;

    Ok(marked.rows_affected() > 0)
}

/// how much had been put into the units that leave, the oldest first
/// `None` when more leave than are known to be held
async fn redeemed(
    connection: &mut PgConnection,
    user_id: i64,
    code: &str,
    units: Decimal,
) -> sqlx::Result<Option<Decimal>> {
    let moved: Vec<Coded> = sqlx::query_as(
        "select side, units, quantity as principal
        from trade
        where user_id = $1 and code = $2
        order by traded_on, side, id",
    )
    .bind(user_id)
    .bind(code)
    .fetch_all(connection)
    .await?;

    Ok(principal_of(&moved, units))
}

fn principal_of(moved: &[Coded], units: Decimal) -> Option<Decimal> {
    let total = |side, amount: fn(&Coded) -> Decimal| -> Decimal {
        moved.iter().filter(|moved| moved.side == side).map(amount).sum()
    };
    let left = |amount| total(Side::Buy, amount) - total(Side::Sell, amount);
    let held = left(|moved| moved.units);
    if units >= held {
        // whatever was rounded along the way leaves with the last units
        return (units == held).then(|| left(|moved| moved.principal));
    }

    let mut gone = total(Side::Sell, |moved| moved.units);
    let mut leaving = units;
    let mut principal = Decimal::ZERO;
    for bought in moved.iter().filter(|moved| moved.side == Side::Buy) {
        let skipped = gone.min(bought.units);
        gone -= skipped;
        let taken = leaving.min(bought.units - skipped);
        leaving -= taken;
        principal += bought.principal * taken / bought.units;
    }

    Some(principal.round_dp(2))
}

impl From<movement::Product> for Product {
    fn from(product: movement::Product) -> Self {
        match product {
            movement::Product::Cdb => Self::Cdb,
            movement::Product::Lci => Self::Lci,
            movement::Product::Lca => Self::Lca,
            movement::Product::Debenture => Self::Debenture,
            movement::Product::Cri => Self::Cri,
            movement::Product::Cra => Self::Cra,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_oldest_units_first() {
        let moved = |side, units: i64, principal: &str| Coded {
            side,
            units: units.into(),
            principal: principal.parse().unwrap(),
        };
        let held = [
            moved(Side::Buy, 10, "1000"),
            moved(Side::Buy, 10, "1100"),
            moved(Side::Sell, 7, "700"),
        ];
        let principal =
            |units: i64| principal_of(&held, units.into()).map(|it| it.normalize().to_string());

        assert_eq!(principal(2).as_deref(), Some("200"));
        assert_eq!(principal(5).as_deref(), Some("520"));
        assert_eq!(principal(13).as_deref(), Some("1400"));
        assert_eq!(principal(14), None);
    }
}
