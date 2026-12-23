use super::{Api, Error, Result, assets::Asset, positions::DECIMALS, trades};
use axum::{Json, extract::State};
use carcara_core::position::Position;
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;

/// what one payout meant for the user, before tax
#[derive(Serialize)]
pub struct Income {
    asset: Asset,
    kind: Kind,
    record_date: NaiveDate,
    pay_date: Option<NaiveDate>,
    per_unit: Decimal,
    quantity: Decimal,
    gross: Decimal,
}

/// a payout of an asset the user has traded, held then or not
#[derive(sqlx::FromRow)]
struct Payout {
    #[sqlx(flatten)]
    asset: Asset,
    kind: Kind,
    record_date: NaiveDate,
    pay_date: Option<NaiveDate>,
    per_unit: Decimal,
}

#[derive(Clone, Copy, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "payout_kind", rename_all = "snake_case")]
enum Kind {
    Dividend,
    Jcp,
    FiiIncome,
}

/// latest payment first, with those still without a day on top
pub async fn list(State(api): State<Api>) -> Result<Json<Vec<Income>>> {
    let mut connection = api.db.acquire().await?;
    let events = trades::events(&mut connection, api.user_id, None).await?;
    let payouts: Vec<Payout> = sqlx::query_as(
        "select asset.id, ticker, name, class::text, product, kind, record_date, pay_date,
            trim_scale(per_unit) as per_unit
        from payout
        join asset on asset.id = payout.asset_id
        left join fixed_income on fixed_income.asset_id = asset.id
        where asset.id in (select asset_id from trade where user_id = $1)
        order by pay_date desc nulls first, record_date desc, ticker, kind, per_unit",
    )
    .bind(api.user_id)
    .fetch_all(&mut *connection)
    .await?;

    let mut income = Vec::new();
    for payout in payouts {
        let asset_id = payout.asset.id;
        let held = events[&asset_id].iter().filter(|event| event.on <= payout.record_date);
        let position = Position::from_events(held.copied().collect())
            .map_err(|source| Error::Inconsistent { asset_id, source })?;
        if !position.quantity().is_zero() {
            income.push(Income::new(payout, position.quantity()));
        }
    }

    Ok(Json(income))
}

impl Income {
    fn new(payout: Payout, quantity: Decimal) -> Self {
        let tidy = |value: Decimal| value.round_dp(DECIMALS).normalize();
        let Payout { asset, kind, record_date, pay_date, per_unit } = payout;

        Self {
            asset,
            kind,
            record_date,
            pay_date,
            per_unit,
            quantity: tidy(quantity),
            gross: tidy(quantity * per_unit),
        }
    }
}
