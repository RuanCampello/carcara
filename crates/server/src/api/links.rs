use super::{
    Api, App, Error, Result, account,
    mail::{Mailer, Message},
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
};
use serde::Deserialize;
use sqlx::PgPool;
use std::time::Duration;
use tokio::{join, time::sleep};

#[derive(Deserialize)]
pub struct Forgotten {
    email: String,
}

#[derive(Deserialize)]
pub struct Reset {
    token: String,
    password: String,
}

#[derive(Deserialize)]
pub struct Confirmation {
    token: String,
}

#[derive(Debug, Clone, Copy, sqlx::Type)]
#[sqlx(type_name = "text", rename_all = "snake_case")]
enum Purpose {
    Reset,
    /// makes the address the user's, whether it is new or the one from the sign-up
    Confirm,
}

const MINUTES: i32 = 60;
/// how many links of a kind a user can have at once, so that nobody's inbox is flooded
const LIVE: i64 = 3;
/// longer than sending usually takes, so that the wait does not tell who has an account
const ANSWER: Duration = Duration::from_secs(1);

/// answers the same whether or not there is such an account
pub async fn request_reset(
    State(app): State<App>,
    Json(Forgotten { email }): Json<Forgotten>,
) -> Result<StatusCode> {
    let mailer = app.mailer()?;
    let email = account::normalised(&email);

    let (sent, ()) = join!(send_reset(&app.db, mailer, &email), sleep(ANSWER));
    match sent {
        Ok(()) | Err(Error::TooManyEmails) => {},
        Err(Error::Email(error)) => eprintln!("e-mail: {error}"),
        Err(error) => return Err(error),
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn send_reset(db: &PgPool, mailer: &Mailer, email: &str) -> Result<()> {
    let user_id: Option<i64> =
        sqlx::query_scalar("select id from users where email = $1 and password_hash <> ''")
            .bind(email)
            .fetch_optional(db)
            .await?;
    let Some(user_id) = user_id else {
        return Ok(());
    };
    let token = issue(db, user_id, Purpose::Reset, email).await?;

    Ok(mailer.send(email, Message::Reset { token: &token }).await?)
}

/// signs in here and out everywhere else
pub async fn reset(
    State(app): State<App>,
    headers: HeaderMap,
    Json(Reset { token, password }): Json<Reset>,
) -> Result<impl IntoResponse> {
    account::validate_password(&password)?;
    let token = account::digest(&token);
    // hashing is slow, so a made up token should not get that far
    let is_live: bool = sqlx::query_scalar(
        "select exists (
            select from email_link
            where token_hash = $1 and purpose = $2 and expires_at > now()
        )",
    )
    .bind(&token)
    .bind(Purpose::Reset)
    .fetch_one(&app.db)
    .await?;
    if !is_live {
        return Err(Error::DeadLink);
    }
    let hash = account::hashed(password).await;

    let mut transaction = app.db.begin().await?;
    let (user_id, email): (i64, String) = sqlx::query_as(
        "with used as (
            delete from email_link
            where token_hash = $1 and purpose = $2 and expires_at > now()
            returning user_id, email
        )
        update users set password_hash = $3, email_confirmed = true
        from used
        where users.id = used.user_id and users.email = used.email
        returning users.id, users.email",
    )
    .bind(&token)
    .bind(Purpose::Reset)
    .bind(hash)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(Error::DeadLink)?;
    sqlx::query("delete from session where user_id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    account::drop_links(&mut transaction, user_id).await?;
    transaction.commit().await?;

    app.attempts.succeeded(&email);
    if let Some(mailer) = &app.mailer {
        mailer.notify(&email, Message::PasswordChanged).await;
    }

    Ok((
        StatusCode::NO_CONTENT,
        account::start_session(&app.db, user_id, &headers).await?,
    ))
}

/// sends the link of the sign-up again
pub async fn resend_confirmation(State(app): State<App>, api: Api) -> Result<StatusCode> {
    let email: String = sqlx::query_scalar("select email from users where id = $1")
        .bind(api.user_id)
        .fetch_one(&api.db)
        .await?;
    send_confirmation(&api.db, app.mailer()?, api.user_id, &email).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn send_confirmation(
    db: &PgPool,
    mailer: &Mailer,
    user_id: i64,
    email: &str,
) -> Result<()> {
    let token = issue(db, user_id, Purpose::Confirm, email).await?;

    Ok(mailer.send(email, Message::Confirm { token: &token }).await?)
}

/// whoever has the link can read the e-mail, which is all there is to prove
pub async fn confirm(
    State(app): State<App>,
    Json(Confirmation { token }): Json<Confirmation>,
) -> Result<StatusCode> {
    let mut transaction = app.db.begin().await?;
    let (user_id, email): (i64, String) = sqlx::query_as(
        "delete from email_link
        where token_hash = $1 and purpose = $2 and expires_at > now()
        returning user_id, email",
    )
    .bind(account::digest(&token))
    .bind(Purpose::Confirm)
    .fetch_optional(&mut *transaction)
    .await?
    .ok_or(Error::DeadLink)?;
    let previous: String = sqlx::query_scalar("select email from users where id = $1 for update")
        .bind(user_id)
        .fetch_one(&mut *transaction)
        .await?;
    let updated = sqlx::query(
        "update users set email = $1, email_confirmed = true
        where id = $2 and not exists (select from users where email = $1 and id <> $2)",
    )
    .bind(&email)
    .bind(user_id)
    .execute(&mut *transaction)
    .await?;
    if updated.rows_affected() == 0 {
        return Err(Error::EmailTaken);
    }
    account::drop_links(&mut transaction, user_id).await?;
    transaction.commit().await?;

    if let Some(mailer) = app.mailer.as_ref().filter(|_| previous != email) {
        mailer.notify(&previous, Message::EmailChanged).await;
    }

    Ok(StatusCode::NO_CONTENT)
}

/// a new token, of which only the hash is stored
async fn issue(db: &PgPool, user_id: i64, purpose: Purpose, email: &str) -> Result<String> {
    let token = account::random_token();

    let mut transaction = db.begin().await?;
    sqlx::query("select from users where id = $1 for update")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("delete from email_link where expires_at < now()")
        .execute(&mut *transaction)
        .await?;
    let issued = sqlx::query(
        "insert into email_link (token_hash, user_id, purpose, email, expires_at)
        select $1, $2, $3, $4, now() + make_interval(mins => $5)
        where (select count(*) from email_link where user_id = $2 and purpose = $3) < $6",
    )
    .bind(account::digest(&token))
    .bind(user_id)
    .bind(purpose)
    .bind(email)
    .bind(MINUTES)
    .bind(LIVE)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;

    match issued.rows_affected() {
        0 => Err(Error::TooManyEmails),
        _ => Ok(token),
    }
}
