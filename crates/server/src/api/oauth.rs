use super::{Api, App, Error, Result, account};
use axum::{
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode, header::SET_COOKIE},
    response::{IntoResponse, Redirect, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Url, header::ACCEPT};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

/// the ways in without a password that this server was given keys for
#[derive(Default)]
pub struct Oauth {
    pub clients: Vec<Registration>,
    /// where people reach this server, such as `https://carcara.example.com`
    pub public_url: String,
}

/// this server as registered at a provider
pub struct Registration {
    pub provider: Provider,
    pub endpoints: Endpoints,
    pub client_id: String,
    pub secret: String,
}

pub struct Endpoints {
    pub authorise: String,
    pub token: String,
    pub user: String,
}

/// who someone is at a provider
#[derive(Debug, PartialEq, Eq)]
struct Person {
    subject: String,
    name: String,
    /// verified by the provider
    email: Option<String>,
}

#[derive(Deserialize)]
pub struct Callback {
    code: Option<String>,
    state: Option<String>,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
}

#[derive(Deserialize)]
struct GithubUser {
    id: i64,
    login: String,
    name: Option<String>,
}

#[derive(Deserialize)]
struct GithubEmail {
    email: String,
    primary: bool,
    verified: bool,
}

#[derive(Deserialize)]
struct GoogleUser {
    sub: String,
    name: Option<String>,
    email: Option<String>,
    #[serde(default)]
    email_verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Provider {
    Github,
    Google,
}

/// why someone could not come in, which goes in the address of the page they return to
#[derive(Debug, Clone, Copy)]
enum Refusal {
    /// the provider or the person gave up, or the answer was not to this browser
    Failed,
    /// no new accounts here
    Closed,
    /// an account with a password has this e-mail, and only who is signed in to it can link them
    Taken,
    NoEmail,
    /// already links to someone else
    Linked,
}

/// why the provider did not tell who someone is
#[derive(Debug, thiserror::Error)]
enum AskError {
    #[error(transparent)]
    Http(#[from] reqwest::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

const COOKIE_NAME: &str = "carcara_oauth";
const MINUTES: i32 = 10;

/// sends the browser to the provider, and remembers in it what the answer has to match
pub async fn start(
    State(app): State<App>,
    Path(provider): Path<Provider>,
    headers: HeaderMap,
) -> Result<Response> {
    let registration = app.oauth.registration(provider)?;
    let state = account::random_token();
    let verifier = account::random_token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
    let url = Url::parse_with_params(
        &registration.endpoints.authorise,
        [
            ("client_id", registration.client_id.as_str()),
            ("redirect_uri", &app.oauth.redirect_uri(provider)),
            ("response_type", "code"),
            ("scope", provider.scope()),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ],
    )
    .expect("the endpoints are valid addresses");
    let remembered =
        account::cookie(COOKIE_NAME, &format!("{state}.{verifier}"), MINUTES * 60, &headers);

    Ok(([(SET_COOKIE, remembered)], Redirect::to(url.as_str())).into_response())
}

/// where the provider sends the browser back to
/// links the person to who is signed in, or else signs them in, with a new account if needed
pub async fn finish(
    State(app): State<App>,
    Path(provider): Path<Provider>,
    Query(callback): Query<Callback>,
    headers: HeaderMap,
) -> Result<Response> {
    let registration = app.oauth.registration(provider)?;
    let signed_in = account::signed_in(&app.db, &headers).await?;
    let page = match signed_in {
        Some(_) => "/preferences",
        None => "/login",
    };
    let forget = (SET_COOKIE, account::cookie(COOKIE_NAME, "", 0, &headers));
    let refuse = |refusal: Refusal| {
        let page = format!("{page}?refused={}", refusal.code());
        Ok(([forget.clone()], Redirect::to(&page)).into_response())
    };

    let remembered = account::cookie_value(&headers, COOKIE_NAME)
        .and_then(|remembered| remembered.split_once('.'));
    let (Some((state, verifier)), Some(code)) = (remembered, callback.code) else {
        return refuse(Refusal::Failed);
    };
    if callback.state.as_deref() != Some(state) {
        return refuse(Refusal::Failed);
    }
    let redirect_uri = app.oauth.redirect_uri(provider);
    let person = match registration.person(&code, verifier, &redirect_uri).await {
        Ok(person) => person,
        Err(error) => {
            eprintln!("{}: {error}", provider.code());
            return refuse(Refusal::Failed);
        },
    };

    let known: Option<i64> =
        sqlx::query_scalar("select user_id from identity where provider = $1 and subject = $2")
            .bind(provider)
            .bind(&person.subject)
            .fetch_optional(&app.db)
            .await?;
    let user_id = match (signed_in, known) {
        (Some(user_id), None) => {
            let linked = link(&app, provider, &person, user_id).await?;
            return if linked {
                Ok(([forget], Redirect::to(page)).into_response())
            } else {
                refuse(Refusal::Linked)
            };
        },
        (Some(user_id), Some(known)) if user_id != known => return refuse(Refusal::Linked),
        (_, Some(known)) => known,
        (None, None) => match welcome(&app, provider, person).await? {
            Ok(user_id) => user_id,
            Err(refusal) => return refuse(refusal),
        },
    };

    let mut response = Redirect::to("/").into_response();
    let [(name, session)] = account::start_session(&app.db, user_id, &headers).await?;
    for cookie in [session, forget.1] {
        let cookie = cookie.parse().expect("a cookie made of ascii");
        response.headers_mut().append(name.clone(), cookie);
    }
    Ok(response)
}

/// stops accepting a provider for the user, unless there would be no way in left
pub async fn unlink(api: Api, Path(provider): Path<Provider>) -> Result<StatusCode> {
    let unlinked = sqlx::query(
        "delete from identity
        where user_id = $1 and provider = $2 and (
            exists (select from users where id = $1 and password_hash <> $3)
            or exists (select from identity where user_id = $1 and provider <> $2)
        )",
    )
    .bind(api.user_id)
    .bind(provider)
    .bind(account::NO_PASSWORD)
    .execute(&api.db)
    .await?;

    match unlinked.rows_affected() {
        0 => Err(Error::LastWayIn),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

/// `false` when the user already has someone else from the same provider
async fn link(app: &App, provider: Provider, person: &Person, user_id: i64) -> sqlx::Result<bool> {
    let linked = sqlx::query(
        "insert into identity (provider, subject, user_id) values ($1, $2, $3)
        on conflict do nothing",
    )
    .bind(provider)
    .bind(&person.subject)
    .bind(user_id)
    .execute(&app.db)
    .await?;

    Ok(linked.rows_affected() > 0)
}

/// a new account, or the one that waits for the first person
async fn welcome(
    app: &App,
    provider: Provider,
    person: Person,
) -> sqlx::Result<std::result::Result<i64, Refusal>> {
    let Some(email) = &person.email else {
        return Ok(Err(Refusal::NoEmail));
    };
    let mut transaction = app.db.begin().await?;
    let user_id =
        match account::open(&mut transaction, app.open, &person.name, email, account::NO_PASSWORD)
            .await
        {
            Ok(user_id) => user_id,
            Err(Error::SignUpClosed) => return Ok(Err(Refusal::Closed)),
            Err(Error::EmailTaken) => return Ok(Err(Refusal::Taken)),
            Err(Error::Database(error)) => return Err(error),
            Err(error) => unreachable!("opening an account does not fail with {error}"),
        };
    sqlx::query("update users set email_confirmed = true where id = $1")
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("insert into identity (provider, subject, user_id) values ($1, $2, $3)")
        .bind(provider)
        .bind(&person.subject)
        .bind(user_id)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;

    Ok(Ok(user_id))
}

impl Oauth {
    pub fn providers(&self) -> Vec<Provider> {
        self.clients.iter().map(|client| client.provider).collect()
    }

    fn registration(&self, provider: Provider) -> Result<&Registration> {
        self.clients
            .iter()
            .find(|client| client.provider == provider)
            .ok_or(Error::UnknownProvider)
    }

    fn redirect_uri(&self, provider: Provider) -> String {
        let site = self.public_url.trim_end_matches('/');

        format!("{site}/api/oauth/{}/callback", provider.code())
    }
}

impl Registration {
    pub fn new(provider: Provider, client_id: String, secret: String) -> Self {
        let [authorise, token, user] = match provider {
            Provider::Github => [
                "https://github.com/login/oauth/authorize",
                "https://github.com/login/oauth/access_token",
                "https://api.github.com/user",
            ],
            Provider::Google => [
                "https://accounts.google.com/o/oauth2/v2/auth",
                "https://oauth2.googleapis.com/token",
                "https://openidconnect.googleapis.com/v1/userinfo",
            ],
        }
        .map(str::to_owned);

        Self {
            provider,
            endpoints: Endpoints { authorise, token, user },
            client_id,
            secret,
        }
    }

    async fn person(
        &self,
        code: &str,
        verifier: &str,
        redirect_uri: &str,
    ) -> std::result::Result<Person, AskError> {
        // github refuses who does not say its name
        let client = Client::builder().user_agent("carcara").build()?;
        let answer = client
            .post(&self.endpoints.token)
            .header(ACCEPT, "application/json")
            .form(&[
                ("grant_type", "authorization_code"),
                ("client_id", &self.client_id),
                ("client_secret", &self.secret),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect_uri),
            ])
            .send()
            .await?;
        // github answers 200 even when it refuses, but then without a token
        let answer = answer.error_for_status()?.text().await?;
        let Token { access_token } = serde_json::from_str(&answer)?;
        let user = &self.endpoints.user;

        Ok(match self.provider {
            Provider::Github => {
                let GithubUser { id, login, name } = ask(&client, user, &access_token).await?;
                let emails: Vec<GithubEmail> =
                    ask(&client, &format!("{user}/emails"), &access_token).await?;
                Person {
                    subject: id.to_string(),
                    name: name.unwrap_or(login),
                    email: emails
                        .into_iter()
                        .find(|email| email.primary && email.verified)
                        .map(|email| email.email),
                }
            },
            Provider::Google => {
                let GoogleUser { sub, name, email, email_verified } =
                    ask(&client, user, &access_token).await?;
                let email = email.filter(|_| email_verified);
                Person {
                    subject: sub,
                    name: name.or_else(|| email.clone()).unwrap_or_default(),
                    email,
                }
            },
        })
    }
}

async fn ask<T: DeserializeOwned>(
    client: &Client,
    url: &str,
    token: &str,
) -> std::result::Result<T, AskError> {
    let answer = client.get(url).bearer_auth(token).send().await?;

    Ok(serde_json::from_str(&answer.error_for_status()?.text().await?)?)
}

impl Provider {
    const fn code<'c>(self) -> &'c str {
        match self {
            Self::Github => "github",
            Self::Google => "google",
        }
    }

    const fn scope<'s>(self) -> &'s str {
        match self {
            Self::Github => "read:user user:email",
            Self::Google => "openid email profile",
        }
    }
}

impl Refusal {
    const fn code<'c>(self) -> &'c str {
        match self {
            Self::Failed => "failed",
            Self::Closed => "closed",
            Self::Taken => "taken",
            Self::NoEmail => "no_email",
            Self::Linked => "linked",
        }
    }
}
