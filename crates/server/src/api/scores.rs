use super::{Api, Error, Result, targets::Class};
use crate::history;
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};

/// everything the score of an asset is made of: the weights of the criteria it meets
#[derive(Serialize)]
pub struct Scores {
    criteria: Vec<Criterion>,
    met: Vec<Met>,
}

/// a yes or no question the user asks about every asset of a class
#[derive(Serialize, sqlx::FromRow)]
struct Criterion {
    id: i64,
    class: Class,
    label: String,
    weight: i32,
}

/// an asset whose latest answer to a criterion is yes
#[derive(Serialize, sqlx::FromRow)]
struct Met {
    criterion_id: i64,
    asset_id: i64,
}

#[derive(Deserialize)]
pub struct NewCriterion {
    class: Class,
    #[serde(flatten)]
    wording: Wording,
}

/// what can change in a criterion without making its answers meaningless
#[derive(Deserialize)]
pub struct Wording {
    label: String,
    weight: i32,
}

#[derive(Deserialize)]
pub struct Answer {
    met: bool,
}

/// the rule a criterion broke, worded for the user
#[derive(Debug, thiserror::Error)]
pub enum InvalidCriterion {
    #[error("label must have from 1 to 60 characters")]
    Label,
    #[error("weight must be from 1 to 10")]
    Weight,
}

const LABEL_LIMIT: usize = 60;

pub async fn list(State(api): State<Api>) -> Result<Json<Scores>> {
    let criteria = sqlx::query_as(
        "select id, class, label, weight
        from criterion
        where user_id = $1 and not archived
        order by class, position",
    )
    .bind(api.user_id)
    .fetch_all(&api.db)
    .await?;
    let met = sqlx::query_as(
        "select criterion_id, asset_id
        from (
            select distinct on (criterion_id, asset_id) criterion_id, asset_id, met
            from answer
            join criterion on criterion.id = criterion_id
            where user_id = $1 and not archived
            order by criterion_id, asset_id, answered_on desc
        ) latest
        where met",
    )
    .bind(api.user_id)
    .fetch_all(&api.db)
    .await?;

    Ok(Json(Scores { criteria, met }))
}

pub async fn create(
    State(api): State<Api>,
    Json(criteria): Json<Vec<NewCriterion>>,
) -> Result<StatusCode> {
    let mut transaction = api.lock().await?;
    for NewCriterion { class, wording } in criteria {
        wording.validate()?;
        sqlx::query(
            "insert into criterion (user_id, class, label, weight, position)
            select $1, $2, $3, $4, coalesce(max(position), 0) + 1
            from criterion
            where user_id = $1",
        )
        .bind(api.user_id)
        .bind(class)
        .bind(wording.label.trim())
        .bind(wording.weight)
        .execute(&mut *transaction)
        .await?;
    }
    transaction.commit().await?;

    Ok(StatusCode::CREATED)
}

pub async fn update(
    State(api): State<Api>,
    Path(id): Path<i64>,
    Json(wording): Json<Wording>,
) -> Result<StatusCode> {
    wording.validate()?;

    let updated = sqlx::query(
        "update criterion set label = $3, weight = $4
        where id = $1 and user_id = $2 and not archived",
    )
    .bind(id)
    .bind(api.user_id)
    .bind(wording.label.trim())
    .bind(wording.weight)
    .execute(&api.db)
    .await?;

    found(updated.rows_affected(), id)
}

/// keeps the answers, as past scores are to be compared with what the assets returned
pub async fn archive(State(api): State<Api>, Path(id): Path<i64>) -> Result<StatusCode> {
    let archived = sqlx::query(
        "update criterion set archived = true where id = $1 and user_id = $2 and not archived",
    )
    .bind(id)
    .bind(api.user_id)
    .execute(&api.db)
    .await?;

    found(archived.rows_affected(), id)
}

/// the last answer of a day replaces the others of that day
pub async fn answer(
    State(api): State<Api>,
    Path((id, asset_id)): Path<(i64, i64)>,
    Json(Answer { met }): Json<Answer>,
) -> Result<StatusCode> {
    let answered = sqlx::query(
        "insert into answer (criterion_id, asset_id, answered_on, met)
        select criterion.id, asset.id, $4, $5
        from criterion
        join asset on asset.class = criterion.class
        where criterion.id = $1 and asset.id = $2 and criterion.user_id = $3 and not archived
            and (asset.user_id is null or asset.user_id = $3)
        on conflict (criterion_id, asset_id, answered_on) do update set met = excluded.met",
    )
    .bind(id)
    .bind(asset_id)
    .bind(api.user_id)
    .bind(history::today())
    .bind(met)
    .execute(&api.db)
    .await?;

    found(answered.rows_affected(), id)
}

fn found(rows: u64, id: i64) -> Result<StatusCode> {
    (rows > 0).then_some(StatusCode::NO_CONTENT).ok_or(Error::UnknownCriterion(id))
}

impl Wording {
    fn validate(&self) -> std::result::Result<(), InvalidCriterion> {
        let ensure = |rule: bool, error| rule.then_some(()).ok_or(error);

        ensure(
            (1..=LABEL_LIMIT).contains(&self.label.trim().chars().count()),
            InvalidCriterion::Label,
        )?;
        ensure((1..=10).contains(&self.weight), InvalidCriterion::Weight)
    }
}
