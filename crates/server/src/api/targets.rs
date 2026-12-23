use super::{Api, Result};
use axum::{Json, extract::State, http::StatusCode};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// the share of the portfolio the user wants in one asset class
#[derive(Deserialize, Serialize, sqlx::FromRow)]
pub struct Target {
    class: Class,
    percent: Decimal,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "asset_class", rename_all = "snake_case")]
pub enum Class {
    Stock,
    Etf,
    Fii,
    Fund,
    Bdr,
    FixedPost,
    FixedPre,
    FixedInflation,
    Crypto,
}

/// the rule a set of targets broke, worded for the user
#[derive(Debug, thiserror::Error)]
pub enum InvalidTargets {
    #[error("percent must be from 0 to 100, with up to 2 decimals")]
    Percent,
    #[error("each class can only appear once")]
    RepeatedClass,
    #[error("the percentages must add up to 100")]
    Total,
}

pub async fn list(State(api): State<Api>) -> Result<Json<Vec<Target>>> {
    let targets = sqlx::query_as(
        "select class, trim_scale(percent) as percent
        from class_target
        where user_id = $1
        order by class",
    )
    .bind(api.user_id)
    .fetch_all(&api.db)
    .await?;

    Ok(Json(targets))
}

pub async fn replace(
    State(api): State<Api>,
    Json(targets): Json<Vec<Target>>,
) -> Result<StatusCode> {
    validate(&targets)?;

    // two replacements at once would each miss the rows the other inserts
    let mut transaction = api.lock().await?;
    sqlx::query("delete from class_target where user_id = $1")
        .bind(api.user_id)
        .execute(&mut *transaction)
        .await?;
    for target in targets {
        sqlx::query("insert into class_target (user_id, class, percent) values ($1, $2, $3)")
            .bind(api.user_id)
            .bind(target.class)
            .bind(target.percent)
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;

    Ok(StatusCode::NO_CONTENT)
}

fn validate(targets: &[Target]) -> Result<()> {
    let ensure = |rule: bool, error: InvalidTargets| rule.then_some(()).ok_or(error);
    let is_percent = |percent: Decimal| {
        (Decimal::ZERO..=Decimal::ONE_HUNDRED).contains(&percent)
            && percent.normalize().scale() <= 2
    };
    let classes: BTreeSet<_> = targets.iter().map(|target| target.class).collect();

    ensure(targets.iter().all(|target| is_percent(target.percent)), InvalidTargets::Percent)?;
    ensure(classes.len() == targets.len(), InvalidTargets::RepeatedClass)?;
    let total: Decimal = targets.iter().map(|target| target.percent).sum();
    ensure(targets.is_empty() || total == Decimal::ONE_HUNDRED, InvalidTargets::Total)?;

    Ok(())
}
