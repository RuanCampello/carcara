use super::{Api, App, Error, Result, attempts::Attempts, links, mail::Message, oauth::Provider};
use argon2::{Argon2, PasswordHasher, PasswordVerifier, password_hash::phc::PasswordHash};
use axum::{
    Json,
    extract::{FromRequestParts, State},
    http::{
        HeaderMap, StatusCode,
        header::{COOKIE, SET_COOKIE},
        request::Parts,
    },
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use std::{sync::LazyLock, time::Instant};
use tokio::{sync::Semaphore, task};

#[derive(Serialize, sqlx::FromRow)]
pub struct Account {
    name: String,
    email: String,
    email_confirmed: bool,
    has_password: bool,
    /// the ways in without it
    linked: Vec<Provider>,
}

#[derive(Serialize)]
pub struct Session {
    account: Option<Account>,
    can_sign_up: bool,
    /// whether a forgotten password can be recovered
    sends_email: bool,
    /// the ways in without a password that this server offers
    providers: Vec<Provider>,
}

#[derive(Deserialize)]
pub struct SignUp {
    #[serde(flatten)]
    profile: Profile,
    password: String,
}

#[derive(Deserialize)]
pub struct Profile {
    name: String,
    email: String,
}

#[derive(Deserialize)]
pub struct Changes {
    #[serde(flatten)]
    profile: Profile,
    /// only asked for to change the e-mail, and not from who never had one
    #[serde(default)]
    current: String,
}

#[derive(Deserialize)]
pub struct Credentials {
    email: String,
    password: String,
}

#[derive(Deserialize)]
pub struct NewPassword {
    /// not asked from who never had one
    #[serde(default)]
    current: String,
    new: String,
}

#[derive(Debug, thiserror::Error)]
pub enum InvalidAccount {
    #[error("the name must have from 1 to 100 characters")]
    Name,
    #[error("the e-mail is not valid")]
    Email,
    #[error("the password must have from 8 to 200 characters")]
    Password,
}

const COOKIE_NAME: &str = "carcara";
/// what is stored for who only comes in through a provider, as it is the hash of nothing
pub const NO_PASSWORD: &str = "none";
const DAYS: i32 = 90;
/// each password being checked takes 19 MiB, so a flood of them has to wait
static HASHING: Semaphore = Semaphore::const_new(2);
/// checked when there is no such account, so that the answer takes as long as when there is one
static NOBODY: LazyLock<String> = LazyLock::new(|| hash("nobody"));

pub async fn session(State(app): State<App>, headers: HeaderMap) -> Result<Json<Session>> {
    let account = match signed_in(&app.db, &headers).await? {
        Some(id) => Some(
            sqlx::query_as(
                "select name, email, email_confirmed, password_hash <> $2 as has_password,
                    array(select provider from identity where user_id = $1 order by 1) as linked
                from users
                where id = $1",
            )
            .bind(id)
            .bind(NO_PASSWORD)
            .fetch_one(&app.db)
            .await?,
        ),
        None => None,
    };
    let can_sign_up = app.open || is_unclaimed(&app.db).await?;

    Ok(Json(Session {
        account,
        can_sign_up,
        sends_email: app.mailer.is_some(),
        providers: app.oauth.providers(),
    }))
}

/// the first account takes over what was registered before there were accounts
pub async fn sign_up(
    State(app): State<App>,
    headers: HeaderMap,
    Json(SignUp { profile, password }): Json<SignUp>,
) -> Result<impl IntoResponse> {
    let Profile { name, email } = profile.validated()?;
    validate_password(&password)?;
    if !app.open && !is_unclaimed(&app.db).await? {
        return Err(Error::SignUpClosed);
    }
    let hash = hashed(password).await;

    let user_id = open(&mut *app.db.acquire().await?, app.open, &name, &email, &hash).await?;
    if let Some(mailer) = &app.mailer {
        // the account exists by now, and the link can be sent again
        if let Err(error) = links::send_confirmation(&app.db, mailer, user_id, &email).await {
            eprintln!("e-mail: {error}");
        }
    }

    Ok((StatusCode::CREATED, start_session(&app.db, user_id, &headers).await?))
}

/// the account that waits for the first person or, if anyone can have one, a new one
pub(super) async fn open(
    connection: &mut PgConnection,
    is_open: bool,
    name: &str,
    email: &str,
    hash: &str,
) -> Result<i64> {
    let email = normalised(email);
    let claimed: Option<i64> = sqlx::query_scalar(
        "update users set name = $1, email = $2, password_hash = $3
        where password_hash = ''
        returning id",
    )
    .bind(name)
    .bind(&email)
    .bind(hash)
    .fetch_optional(&mut *connection)
    .await?;

    match claimed {
        Some(id) => Ok(id),
        None if !is_open => Err(Error::SignUpClosed),
        None => sqlx::query_scalar(
            "insert into users (name, email, password_hash) values ($1, $2, $3)
            on conflict (email) do nothing
            returning id",
        )
        .bind(name)
        .bind(&email)
        .bind(hash)
        .fetch_optional(connection)
        .await?
        .ok_or(Error::EmailTaken),
    }
}

pub async fn sign_in(
    State(app): State<App>,
    headers: HeaderMap,
    Json(Credentials { email, password }): Json<Credentials>,
) -> Result<impl IntoResponse> {
    let email = normalised(&email);
    ensure_can_try(&app.attempts, &email)?;
    let found: Option<(i64, String)> = sqlx::query_as(
        "select id, password_hash from users where email = $1 and password_hash <> $2",
    )
    .bind(&email)
    .bind(NO_PASSWORD)
    .fetch_optional(&app.db)
    .await?;
    let (id, hash) = found.map_or_else(|| (None, NOBODY.clone()), |(id, hash)| (Some(id), hash));

    let is_right = matches(password, hash).await;
    let Some(id) = id.filter(|_| is_right) else {
        app.attempts.failed(&email, Instant::now());
        return Err(Error::WrongPassword);
    };
    app.attempts.succeeded(&email);

    Ok((StatusCode::NO_CONTENT, start_session(&app.db, id, &headers).await?))
}

pub async fn sign_out(State(app): State<App>, headers: HeaderMap) -> Result<impl IntoResponse> {
    if let Some(token) = token(&headers) {
        sqlx::query("delete from session where token_hash = $1")
            .bind(digest(token))
            .execute(&app.db)
            .await?;
    }

    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, cookie(COOKIE_NAME, "", 0, &headers))]))
}

/// a new e-mail only takes the place of the old one once it is confirmed, if the server can ask
pub async fn update(
    State(app): State<App>,
    api: Api,
    Json(Changes { profile, current }): Json<Changes>,
) -> Result<StatusCode> {
    let Profile { name, email } = profile.validated()?;
    let (old, hash): (String, String) =
        sqlx::query_as("select email, password_hash from users where id = $1")
            .bind(api.user_id)
            .fetch_one(&api.db)
            .await?;
    let is_new = email != old;
    if is_new {
        ensure_is_owner(&app.attempts, &old, current, hash).await?;
        let is_taken: bool =
            sqlx::query_scalar("select exists (select from users where email = $1)")
                .bind(&email)
                .fetch_one(&api.db)
                .await?;
        if is_taken {
            return Err(Error::EmailTaken);
        }
    }

    let mailer = app.mailer.as_ref().filter(|_| is_new);
    sqlx::query(
        "update users set name = $1, email = $2, email_confirmed = email_confirmed and email = $2
        where id = $3",
    )
    .bind(name)
    .bind(if mailer.is_some() {
        &old
    } else {
        &email
    })
    .bind(api.user_id)
    .execute(&api.db)
    .await?;

    match mailer {
        Some(mailer) => {
            links::send_confirmation(&api.db, mailer, api.user_id, &email).await?;
            Ok(StatusCode::ACCEPTED)
        },
        None => Ok(StatusCode::NO_CONTENT),
    }
}

/// signs out everywhere else
pub async fn change_password(
    State(app): State<App>,
    api: Api,
    headers: HeaderMap,
    Json(NewPassword { current, new }): Json<NewPassword>,
) -> Result<StatusCode> {
    validate_password(&new)?;
    let (email, hash): (String, String) =
        sqlx::query_as("select email, password_hash from users where id = $1")
            .bind(api.user_id)
            .fetch_one(&api.db)
            .await?;
    ensure_is_owner(&app.attempts, &email, current, hash).await?;
    let hash = hashed(new).await;

    let mut transaction = api.db.begin().await?;
    sqlx::query("update users set password_hash = $1 where id = $2")
        .bind(hash)
        .bind(api.user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("delete from session where user_id = $1 and token_hash <> $2")
        .bind(api.user_id)
        .bind(digest(token(&headers).expect("a signed in user has a token")))
        .execute(&mut *transaction)
        .await?;
    drop_links(&mut transaction, api.user_id).await?;
    transaction.commit().await?;

    if let Some(mailer) = &app.mailer {
        mailer.notify(&email, Message::PasswordChanged).await;
    }

    Ok(StatusCode::NO_CONTENT)
}

/// leaves nothing that was sent before able to change the account
pub async fn drop_links(connection: &mut PgConnection, user_id: i64) -> sqlx::Result<()> {
    sqlx::query("delete from email_link where user_id = $1")
        .bind(user_id)
        .execute(connection)
        .await?;

    Ok(())
}

/// whether what was registered without an account still waits for one
async fn is_unclaimed(db: &PgPool) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select from users where password_hash = '')")
        .fetch_one(db)
        .await
}

pub async fn signed_in(db: &PgPool, headers: &HeaderMap) -> sqlx::Result<Option<i64>> {
    let Some(token) = token(headers) else {
        return Ok(None);
    };

    sqlx::query_scalar("select user_id from session where token_hash = $1 and expires_at > now()")
        .bind(digest(token))
        .fetch_optional(db)
        .await
}

/// only the hash of the token is stored, so that reading the database signs nobody in
pub async fn start_session(
    db: &PgPool,
    user_id: i64,
    headers: &HeaderMap,
) -> sqlx::Result<[(axum::http::HeaderName, String); 1]> {
    let token = random_token();

    sqlx::query(
        "with expired as (delete from session where expires_at < now())
        insert into session (token_hash, user_id, expires_at)
        values ($1, $2, now() + make_interval(days => $3))",
    )
    .bind(digest(&token))
    .bind(user_id)
    .bind(DAYS)
    .execute(db)
    .await?;

    Ok([(SET_COOKIE, cookie(COOKIE_NAME, &token, DAYS * 24 * 60 * 60, headers))])
}

/// out of reach of scripts and of other sites, and of plain http when the server is behind https
pub fn cookie(name: &str, value: &str, seconds: i32, headers: &HeaderMap) -> String {
    let is_https = headers.get("x-forwarded-proto").is_some_and(|scheme| scheme == "https");
    let secure = if is_https {
        "; Secure"
    } else {
        ""
    };

    format!("{name}={value}; Path=/; Max-Age={seconds}; HttpOnly; SameSite=Lax{secure}")
}

/// being signed in is not enough for what could take the account from its owner
async fn ensure_is_owner(
    attempts: &Attempts,
    email: &str,
    password: String,
    hash: String,
) -> Result<()> {
    if hash == NO_PASSWORD {
        return Ok(());
    }
    ensure_can_try(attempts, email)?;
    if !matches(password, hash).await {
        attempts.failed(email, Instant::now());
        return Err(Error::WrongPassword);
    }
    attempts.succeeded(email);

    Ok(())
}

fn ensure_can_try(attempts: &Attempts, email: &str) -> Result<()> {
    match attempts.wait(email, Instant::now()) {
        Some(wait) => Err(Error::TooManyAttempts(wait)),
        None => Ok(()),
    }
}

pub fn random_token() -> String {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).expect("the system has randomness");

    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn token(headers: &HeaderMap) -> Option<&str> {
    cookie_value(headers, COOKIE_NAME)
}

pub fn cookie_value<'h>(headers: &'h HeaderMap, name: &str) -> Option<&'h str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|cookies| cookies.to_str().ok())
        .flat_map(|cookies| cookies.split(';'))
        .find_map(|cookie| cookie.trim().strip_prefix(name)?.strip_prefix('='))
}

pub fn digest(token: &str) -> Vec<u8> {
    Sha256::digest(token).to_vec()
}

pub async fn hashed(password: String) -> String {
    let _permit = HASHING.acquire().await.expect("never closed");
    task::spawn_blocking(move || hash(&password))
        .await
        .expect("hashing should not panic")
}

async fn matches(password: String, hash: String) -> bool {
    let _permit = HASHING.acquire().await.expect("never closed");
    task::spawn_blocking(move || {
        PasswordHash::new(&hash)
            .is_ok_and(|hash| Argon2::default().verify_password(password.as_bytes(), &hash).is_ok())
    })
    .await
    .expect("checking a password should not panic")
}

fn hash(password: &str) -> String {
    Argon2::default()
        .hash_password(password.as_bytes())
        .expect("the parameters are valid")
        .to_string()
}

pub fn normalised(email: &str) -> String {
    email.trim().to_lowercase()
}

pub fn validate_password(password: &str) -> std::result::Result<(), InvalidAccount> {
    match password.chars().count() {
        8..=200 => Ok(()),
        _ => Err(InvalidAccount::Password),
    }
}

impl Profile {
    fn validated(self) -> std::result::Result<Self, InvalidAccount> {
        let name = self.name.trim().to_owned();
        let email = normalised(&self.email);
        let is_email = email.split_once('@').is_some_and(|(user, domain)| {
            !user.is_empty() && !domain.is_empty() && !email.contains(char::is_whitespace)
        });

        if !(1..=100).contains(&name.chars().count()) {
            Err(InvalidAccount::Name)
        } else if !is_email || email.len() > 254 {
            Err(InvalidAccount::Email)
        } else {
            Ok(Self { name, email })
        }
    }
}

/// every route that takes an `Api` is only for who is signed in
impl FromRequestParts<App> for Api {
    type Rejection = Error;

    async fn from_request_parts(parts: &mut Parts, app: &App) -> Result<Self> {
        let user_id = signed_in(&app.db, &parts.headers).await?.ok_or(Error::SignedOut)?;

        Ok(Self { db: app.db.clone(), user_id })
    }
}
