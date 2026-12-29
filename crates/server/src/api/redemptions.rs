use super::{
    Api, Error, Result, fixed_income,
    trades::{self, Created, Side, Trade},
};
use axum::{
    Json,
    extract::{Path, Query},
    http::StatusCode,
};
use carcara_core::accrual::{self, Indices, Lot, Terms};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use sqlx::PgConnection;
use std::collections::VecDeque;

/// money taken out of an asset without units, told only by how much came out
#[derive(Deserialize)]
pub struct Redemption {
    #[serde(flatten)]
    source: Source,
    /// along with what it earned, before taxes, or none for everything there was
    amount: Option<Decimal>,
}

/// what money is taken out of
#[derive(Deserialize)]
pub struct Source {
    asset_id: i64,
    redeemed_on: NaiveDate,
}

#[derive(Deserialize)]
pub struct Replaced {
    /// a stored trade to be ignored, as it is being changed
    replaced: Option<i64>,
}

/// what was held at the start of the day of a redemption
struct Held {
    on: NaiveDate,
    terms: Terms,
    lots: VecDeque<Lot>,
    indices: Indices,
}

/// how much there was to redeem on a day, before taxes
pub async fn worth(
    api: Api,
    Query(source): Query<Source>,
    Query(Replaced { replaced }): Query<Replaced>,
) -> Result<Json<Decimal>> {
    let mut connection = api.db.acquire().await?;
    let held = source.held(&mut connection, api.user_id, replaced).await?;

    Ok(Json(held.worth()))
}

pub async fn create(
    api: Api,
    Json(redemption): Json<Redemption>,
) -> Result<(StatusCode, Json<Created>)> {
    let mut transaction = api.lock().await?;
    let trade = redemption.trade(&mut transaction, api.user_id, None).await?;
    let id = trade.insert(&mut transaction, api.user_id).await?;
    trades::commit_covered(transaction, api.user_id, &[trade.asset_id]).await?;

    Ok((StatusCode::CREATED, Json(Created { id })))
}

pub async fn update(
    api: Api,
    Path(id): Path<i64>,
    Json(redemption): Json<Redemption>,
) -> Result<StatusCode> {
    let mut transaction = api.lock().await?;
    let trade = redemption.trade(&mut transaction, api.user_id, Some(id)).await?;
    trade.replace(transaction, api.user_id, id).await?;

    Ok(StatusCode::NO_CONTENT)
}

impl Redemption {
    /// works out how much of the amount had been put in
    async fn trade(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        replaced: Option<i64>,
    ) -> Result<Trade> {
        let Source { asset_id, redeemed_on } = self.source;
        let held = self.source.held(connection, user_id, replaced).await?;
        if held.lots.is_empty() {
            return Err(Error::Uncovered(redeemed_on));
        }

        let (amount, principal) = match self.amount {
            Some(amount) => {
                trades::ensure_amount(amount)?;
                let principal =
                    held.terms.principal(redeemed_on, &held.lots, &held.indices, amount);
                (amount, principal.ok_or(Error::Uncovered(redeemed_on))?)
            },
            None => (held.worth(), held.lots.iter().map(|lot| lot.principal).sum()),
        };

        Ok(Trade {
            asset_id,
            side: Side::Sell,
            traded_on: redeemed_on,
            quantity: principal,
            price: (amount / principal).round_dp(8),
            fees: Decimal::ZERO,
        })
    }
}

impl Source {
    async fn held(
        &self,
        connection: &mut PgConnection,
        user_id: i64,
        replaced: Option<i64>,
    ) -> Result<Held> {
        let &Self { asset_id, redeemed_on } = self;
        let terms = fixed_income::terms(connection, &[asset_id])
            .await?
            .remove(&asset_id)
            .ok_or(Error::UnknownAsset(asset_id))?;
        let moved: Vec<Trade> = sqlx::query_as(
            "select asset_id, side, traded_on, quantity, price, fees
            from trade
            where user_id = $1 and asset_id = $2 and traded_on <= $3
                and id is distinct from $4",
        )
        .bind(user_id)
        .bind(asset_id)
        .bind(redeemed_on)
        .bind(replaced)
        .fetch_all(&mut *connection)
        .await?;

        let mut events: Vec<_> = moved.into_iter().map(Into::into).collect();
        let lots = accrual::lots(&mut events);
        let indices = match lots.front() {
            Some(oldest) => fixed_income::indices(connection, oldest.applied_on).await?,
            None => Indices::default(),
        };

        Ok(Held { on: redeemed_on, terms, lots, indices })
    }
}

impl Held {
    fn worth(&self) -> Decimal {
        self.terms
            .redeemable(self.on, &self.lots, &self.indices)
            .round_dp(2)
            .normalize()
    }
}
