use super::{
    Api, Error, Result,
    assets::Asset,
    trades::{self, PRICE_LIMIT, fits},
};
use axum::{Json, extract::Path, http::StatusCode};
use carcara_core::position::{Event, Position};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use std::collections::BTreeMap;

/// a split, reverse split or bonus that changed how many units the user held
#[derive(Serialize)]
pub struct Applied {
    id: i64,
    asset: Asset,
    kind: Kind,
    ex_date: NaiveDate,
    held: Decimal,
    /// whole units held after it
    left: Decimal,
    /// the fraction of a unit that B3 auctioned
    leftover: Decimal,
    /// what the company declared each new unit of a bonus to be worth, when a public source tells
    declared_cost: Option<Decimal>,
    #[serde(flatten)]
    details: Details,
}

/// what only the user knows, from the company's notice and the broker's statement
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct Details {
    pub unit_cost: Option<Decimal>,
    pub auctioned: Option<Decimal>,
}

#[derive(sqlx::FromRow)]
struct Stored {
    event_id: i64,
    #[sqlx(flatten)]
    asset: Asset,
    kind: Kind,
    ex_date: NaiveDate,
    numerator: i32,
    denominator: i32,
    declared_cost: Option<Decimal>,
    #[sqlx(flatten)]
    details: Details,
}

#[derive(Clone, Copy, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "corporate_event_kind", rename_all = "snake_case")]
pub enum Kind {
    Split,
    ReverseSplit,
    Bonus,
}

#[derive(Debug, thiserror::Error)]
pub enum InvalidDetails {
    #[error("unit_cost must be from 0 to below 100 million, with up to 8 decimals")]
    UnitCost,
    #[error("auctioned must be from 0 to below 100 million, with up to 2 decimals")]
    Auctioned,
}

pub async fn list(api: Api) -> Result<Json<Vec<Applied>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;

    Ok(Json(applied(&mut connection, api.user_id, &events).await?))
}

pub async fn update(
    api: Api,
    Path(id): Path<i64>,
    Json(details): Json<Details>,
) -> Result<StatusCode> {
    details.validate()?;

    let stored = sqlx::query(
        "insert into corporate_event_detail (user_id, event_id, unit_cost, auctioned)
        select $1, id, $3, $4
        from corporate_event
        where id = $2 and asset_id in (select asset_id from trade where user_id = $1)
        on conflict (user_id, event_id) do update
        set unit_cost = excluded.unit_cost, auctioned = excluded.auctioned",
    )
    .bind(api.user_id)
    .bind(id)
    .bind(details.unit_cost)
    .bind(details.auctioned)
    .execute(&api.db)
    .await?;

    match stored.rows_affected() {
        0 => Err(Error::UnknownCorporateEvent(id)),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

/// of the assets in `events`, latest first, without the ones from before the user held the asset
pub async fn applied(
    connection: &mut PgConnection,
    user_id: i64,
    events: &BTreeMap<i64, Vec<Event>>,
) -> Result<Vec<Applied>> {
    let stored: Vec<Stored> = sqlx::query_as(
        "select corporate_event.id as event_id, asset.id, ticker, name, class::text,
            null as product, kind, ex_date, numerator, denominator,
            trim_scale(corporate_event.unit_cost) as declared_cost,
            trim_scale(detail.unit_cost) as unit_cost, auctioned
        from corporate_event
        join asset on asset.id = asset_id
        left join corporate_event_detail as detail
            on event_id = corporate_event.id and detail.user_id = $1
        where asset.id = any($2)
        order by ex_date desc, ticker, numerator < denominator, kind desc",
    )
    .bind(user_id)
    .bind(events.keys().copied().collect::<Vec<_>>())
    .fetch_all(connection)
    .await?;

    let mut applied = Vec::new();
    for stored in stored {
        let asset_id = stored.asset.id;
        let before = events[&asset_id].iter().filter(|event| {
            let comes_first =
                stored.numerator >= stored.denominator && event.change.is_reverse_split();
            event.on < stored.ex_date || event.on == stored.ex_date && comes_first
        });
        let position = Position::from_events(before.copied().collect())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            applied.push(Applied::new(stored, position.quantity()));
        }
    }

    Ok(applied)
}

impl Applied {
    pub const fn ex_date(&self) -> NaiveDate {
        self.ex_date
    }

    /// nothing when a later correction of the trades left no fraction to auction
    pub const fn asset_id(&self) -> i64 {
        self.asset.id
    }

    pub fn auctioned(&self) -> Decimal {
        self.details.auctioned.filter(|_| !self.leftover.is_zero()).unwrap_or_default()
    }

    fn new(stored: Stored, held: Decimal) -> Self {
        let exact = held * Decimal::from(stored.numerator) / Decimal::from(stored.denominator);

        Self {
            id: stored.event_id,
            asset: stored.asset,
            kind: stored.kind,
            ex_date: stored.ex_date,
            held: held.normalize(),
            left: exact.floor(),
            leftover: exact.fract().round_dp(8).normalize(),
            declared_cost: stored.declared_cost,
            details: stored.details,
        }
    }
}

impl Details {
    pub fn validate(&self) -> std::result::Result<(), InvalidDetails> {
        let is_valid = |value: Option<Decimal>, decimals| {
            value.is_none_or(|value| fits(value, PRICE_LIMIT, decimals))
        };

        if !is_valid(self.unit_cost, 8) {
            return Err(InvalidDetails::UnitCost);
        }
        if !is_valid(self.auctioned, 2) {
            return Err(InvalidDetails::Auctioned);
        }
        Ok(())
    }
}
