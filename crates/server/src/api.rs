mod account;
mod assets;
mod attempts;
mod companies;
mod corporate_events;
mod details;
mod export;
mod figures;
mod fixed_income;
mod funds;
mod history;
mod imports;
mod income;
mod links;
mod mail;
mod maturities;
mod movements;
mod oauth;
mod positions;
mod redemptions;
mod restore;
mod revenues;
mod scores;
mod targets;
mod trades;

use crate::crypto::LivePrices;
use attempts::Attempts;
use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use carcara_core::position::Oversold;
use carcara_importers::spreadsheet;
use chrono::NaiveDate;
pub use mail::Mailer;
pub use oauth::{Oauth, Provider, Registration};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use std::{sync::Arc, time::Duration};

#[derive(Clone)]
struct App {
    db: PgPool,
    /// lets anyone create an account, and not only the first person
    open: bool,
    oauth: Arc<Oauth>,
    mailer: Option<Arc<Mailer>>,
    attempts: Arc<Attempts>,
    prices: Arc<LivePrices>,
}

/// what the routes of a signed in user need: the database and whose data to use
struct Api {
    db: PgPool,
    user_id: i64,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("sign in first")]
    SignedOut,
    #[error("wrong e-mail or password")]
    WrongPassword,
    #[error("too many wrong passwords, try again in {} seconds", .0.as_secs())]
    TooManyAttempts(Duration),
    #[error("this server does not send e-mails")]
    NoMailer,
    #[error("could not send the e-mail: {0}")]
    Email(#[from] reqwest::Error),
    #[error("too many e-mails, try again in an hour")]
    TooManyEmails,
    #[error("this link was already used or is too old")]
    DeadLink,
    #[error("this server does not offer this way in")]
    UnknownProvider,
    #[error("there would be no way in left, create a password first")]
    LastWayIn,
    #[error("this server does not take new accounts")]
    SignUpClosed,
    #[error("there is already an account with this e-mail")]
    EmailTaken,
    #[error(transparent)]
    InvalidAccount(#[from] account::InvalidAccount),
    #[error(transparent)]
    InvalidTrade(#[from] trades::InvalidTrade),
    #[error(transparent)]
    InvalidFixedIncome(#[from] fixed_income::InvalidFixedIncome),
    #[error(transparent)]
    InvalidTargets(#[from] targets::InvalidTargets),
    #[error(transparent)]
    InvalidCriterion(#[from] scores::InvalidCriterion),
    #[error("criterion {0} does not exist, or not for this asset")]
    UnknownCriterion(i64),
    #[error(transparent)]
    UnreadableStatement(#[from] spreadsheet::Error),
    #[error("these are not answers about titles: {0}")]
    UnreadableAnswers(#[source] serde_json::Error),
    #[error("this is not a backup of carcará: {0}")]
    UnreadableBackup(#[source] serde_json::Error),
    #[error("asset {0} does not exist")]
    UnknownAsset(i64),
    #[error(transparent)]
    InvalidDetails(#[from] corporate_events::InvalidDetails),
    #[error("corporate event {0} does not exist, or not for the user's assets")]
    UnknownCorporateEvent(i64),
    #[error("there is no stock `{0}`")]
    UnknownStock(String),
    #[error("there is no fund `{0}`")]
    UnknownFund(String),
    #[error("trade {0} does not exist")]
    UnknownTrade(i64),
    #[error("there was not as much to redeem on {0}")]
    Uncovered(NaiveDate),
    #[error(transparent)]
    Oversold(#[from] Oversold),
    /// trades are checked before they are stored, so this is a bug or a later correction
    #[error("the stored trades of asset {asset_id} do not add up: {source}")]
    Inconsistent { asset_id: i64, source: Oversold },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, Error>;

/// far above what decades of trades take
const STATEMENT_LIMIT: usize = 10 * 1024 * 1024;

pub async fn router(
    pool: PgPool,
    open: bool,
    oauth: Oauth,
    mailer: Option<Mailer>,
) -> sqlx::Result<Router> {
    create_first_user(&pool).await?;

    Ok(Router::new()
        .route(
            "/api/session",
            get(account::session).post(account::sign_in).delete(account::sign_out),
        )
        .route("/api/account", post(account::sign_up).put(account::update))
        .route("/api/account/password", put(account::change_password))
        .route(
            "/api/account/confirmation",
            post(links::resend_confirmation).put(links::confirm),
        )
        .route("/api/password-reset", post(links::request_reset).put(links::reset))
        .route("/api/oauth/{provider}", get(oauth::start).delete(oauth::unlink))
        .route("/api/oauth/{provider}/callback", get(oauth::finish))
        .route("/api/assets", get(assets::search))
        .route("/api/fixed-income", get(fixed_income::list).post(fixed_income::create))
        .route("/api/redemptions", get(redemptions::worth).post(redemptions::create))
        .route("/api/redemptions/{id}", put(redemptions::update))
        .route("/api/trades", get(trades::list).post(trades::create))
        .route("/api/trades/{id}", put(trades::update).delete(trades::delete))
        .route("/api/trades/batch", post(trades::create_all))
        .route("/api/companies", get(companies::compare))
        .route("/api/companies/{ticker}", get(companies::show))
        .route("/api/funds/{ticker}", get(funds::show))
        .route("/api/corporate-events", get(corporate_events::list))
        .route("/api/corporate-events/{id}", put(corporate_events::update))
        .route(
            "/api/imports",
            post(imports::create).layer(DefaultBodyLimit::max(STATEMENT_LIMIT)),
        )
        .route("/api/export", get(export::download))
        .route(
            "/api/restore",
            post(restore::create).layer(DefaultBodyLimit::max(STATEMENT_LIMIT)),
        )
        .route("/api/maturities", get(maturities::list))
        .route("/api/positions", get(positions::list))
        .route("/api/positions/figures", get(figures::list))
        .route("/api/positions/{asset_id}", get(details::show))
        .route("/api/history", get(history::list))
        .route("/api/history/contributions", get(history::contributions))
        .route("/api/income", get(income::list))
        .route("/api/targets", get(targets::list).put(targets::replace))
        .route("/api/scores", get(scores::list))
        .route("/api/criteria", post(scores::create))
        .route("/api/criteria/{id}", put(scores::update).delete(scores::archive))
        .route("/api/criteria/{id}/answers/{asset_id}", put(scores::answer))
        .with_state(App {
            db: pool,
            open,
            oauth: Arc::new(oauth),
            mailer: mailer.map(Arc::new),
            attempts: Arc::default(),
            prices: Arc::default(),
        }))
}

/// waits without a password, which matches none, for whoever creates the first account
async fn create_first_user(pool: &PgPool) -> sqlx::Result<()> {
    sqlx::query(
        "insert into users (name, email, password_hash)
        select 'Local', 'local', ''
        where not exists (select from users)
        on conflict (email) do nothing",
    )
    .execute(pool)
    .await?;

    Ok(())
}

impl App {
    fn mailer(&self) -> Result<&Mailer> {
        self.mailer.as_deref().ok_or(Error::NoMailer)
    }
}

impl Api {
    /// a transaction that holds back every other change to the user's trades and targets
    async fn lock(&self) -> sqlx::Result<Transaction<'static, Postgres>> {
        let mut transaction = self.db.begin().await?;
        sqlx::query("select from users where id = $1 for update")
            .bind(self.user_id)
            .execute(&mut *transaction)
            .await?;

        Ok(transaction)
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::UnknownTrade(_)
            | Self::UnknownStock(_)
            | Self::UnknownFund(_)
            | Self::UnknownCriterion(_)
            | Self::UnknownCorporateEvent(_)
            | Self::UnknownProvider
            | Self::NoMailer => (StatusCode::NOT_FOUND, self.to_string()),
            Self::SignedOut | Self::WrongPassword => (StatusCode::UNAUTHORIZED, self.to_string()),
            Self::SignUpClosed => (StatusCode::FORBIDDEN, self.to_string()),
            Self::DeadLink => (StatusCode::GONE, self.to_string()),
            Self::Email(_) => {
                eprintln!("{self}");
                (StatusCode::BAD_GATEWAY, "could not send the e-mail".to_owned())
            },
            Self::TooManyAttempts(_) | Self::TooManyEmails => {
                (StatusCode::TOO_MANY_REQUESTS, self.to_string())
            },
            Self::EmailTaken | Self::LastWayIn => (StatusCode::CONFLICT, self.to_string()),
            Self::InvalidTrade(_)
            | Self::InvalidAccount(_)
            | Self::InvalidFixedIncome(_)
            | Self::InvalidTargets(_)
            | Self::InvalidCriterion(_)
            | Self::InvalidDetails(_)
            | Self::UnreadableStatement(_)
            | Self::UnreadableAnswers(_)
            | Self::UnreadableBackup(_)
            | Self::UnknownAsset(_)
            | Self::Uncovered(_)
            | Self::Oversold(_) => (StatusCode::UNPROCESSABLE_ENTITY, self.to_string()),
            Self::Inconsistent { .. } | Self::Database(_) => {
                eprintln!("{self}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal error".to_owned())
            },
        };

        (status, Json(json!({ "error": message }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use axum::{
        body::{Body, to_bytes},
        http::{
            HeaderMap, HeaderValue, Method, Request,
            header::{CONTENT_TYPE, COOKIE, SET_COOKIE},
        },
        middleware::map_request,
    };
    use serde_json::Value;
    use sqlx::postgres::PgPoolOptions;
    use tokio::{
        net::TcpListener,
        sync::mpsc::{UnboundedReceiver, unbounded_channel},
    };
    use tower::ServiceExt;

    use super::*;

    /// signed in as the first user, with the single connection that each server has on vercel
    async fn router(pool: PgPool) -> sqlx::Result<Router> {
        let options = pool.connect_options().as_ref().clone();
        let single = PgPoolOptions::new().max_connections(1).connect_with(options).await?;
        let router = super::router(single, false, Oauth::default(), None).await?;
        let cookie = sign_up(&router, "ana@example.com").await.1.unwrap();

        Ok(router.layer(map_request(move |mut request: Request<Body>| {
            let cookie = HeaderValue::from_str(&cookie).unwrap();
            request.headers_mut().insert(COOKIE, cookie);
            async { request }
        })))
    }

    async fn sign_up(router: &Router, email: &str) -> (StatusCode, Option<String>) {
        let account = json!({ "name": "Ana", "email": email, "password": "long enough" });
        ask(router, Method::POST, "/api/account", None, account).await
    }

    /// the status and the cookie, without its attributes
    async fn ask(
        router: &Router,
        method: Method,
        uri: &str,
        cookie: Option<&str>,
        body: Value,
    ) -> (StatusCode, Option<String>) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(CONTENT_TYPE, "application/json")
            .header(COOKIE, format!("other=1; {}", cookie.unwrap_or_default()))
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = router.clone().oneshot(request).await.unwrap();
        let cookie = response.headers().get(SET_COOKIE).map(|cookie| {
            let cookie = cookie.to_str().unwrap();
            assert!(cookie.contains("HttpOnly; SameSite=Lax"), "{cookie}");
            cookie.split(';').next().unwrap().to_owned()
        });
        (response.status(), cookie)
    }

    async fn send(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body =
            serde_json::from_slice(&body).unwrap_or_else(|_| String::from_utf8_lossy(&body).into());
        (status, body)
    }

    async fn fetch(router: &Router, uri: &str) -> Value {
        let (status, body) = send(router, Request::get(uri).body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn send_json(
        router: &Router,
        method: Method,
        uri: &str,
        body: Value,
    ) -> (StatusCode, Value) {
        let request = Request::builder()
            .method(method)
            .uri(uri)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        send(router, request).await
    }

    async fn trade(router: &Router, trade: Value) -> (StatusCode, Value) {
        send_json(router, Method::POST, "/api/trades", trade).await
    }

    async fn edit(router: &Router, id: &Value, trade: Value) -> (StatusCode, Value) {
        send_json(router, Method::PUT, &format!("/api/trades/{id}"), trade).await
    }

    async fn remove(router: &Router, id: &Value) -> (StatusCode, Value) {
        let request = Request::delete(format!("/api/trades/{id}")).body(Body::empty()).unwrap();
        send(router, request).await
    }

    async fn asset(pool: &PgPool, ticker: &str, name: &str) -> i64 {
        sqlx::query_scalar(
            "insert into asset (class, ticker, name) values ('stock', $1, $2) returning id",
        )
        .bind(ticker)
        .bind(name)
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn values_positions_at_the_last_close(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        sqlx::query("insert into quote values ($1, '2026-03-02', 9), ($1, '2026-03-03', 6.5)")
            .bind(petr4)
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'split', '2026-02-02', 2, 1)",
        )
        .bind(petr4)
        .execute(&pool)
        .await
        .unwrap();

        for new in [
            json!({ "asset_id": petr4, "side": "buy", "traded_on": "2026-01-05",
                "quantity": "100", "price": "10", "fees": "5" }),
            json!({ "asset_id": petr4, "side": "sell", "traded_on": "2026-02-05",
                "quantity": "50", "price": "7" }),
        ] {
            let (status, body) = trade(&router, new).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
        }
        let mut cdb = new_cdb();
        cdb["amount"] = json!("451.5");
        send_json(&router, Method::POST, "/api/fixed-income", cdb).await;
        let cdb = fetch(&router, "/api/fixed-income").await[0]["asset"]["id"].clone();

        assert_eq!(
            fetch(&router, "/api/positions").await,
            json!([
                {
                    "asset": { "id": petr4, "ticker": "PETR4", "name": "PETROBRAS", "class": "stock", "product": null },
                    "quantity": "150", "average_price": "5.025", "cost": "753.75",
                    "last_close": { "price": "6.5", "on": "2026-03-03" },
                    "value": "975", "gain": "221.25", "valued_on": "2026-03-03",
                },
                {
                    "asset": { "id": cdb, "ticker": null, "name": "CDB Itaú 104,5% CDI", "class": "fixed_post", "product": "cdb" },
                    "quantity": "451.5", "average_price": "1", "cost": "451.5",
                    "last_close": null, "value": null, "gain": null, "valued_on": null,
                },
            ])
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_the_past_of_a_position_in_the_units_of_today(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        let wege3 = asset(&pool, "WEGE3", "WEG").await;
        sqlx::query(
            "insert into quote values ($1, current_date - 500, 60), ($1, current_date - 90, 30),
                ($1, current_date - 60, 15), ($1, current_date - 30, 12)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'split', current_date - 60, 2, 1), ($1, 'bonus', current_date - 30, 5, 4)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into payout (asset_id, kind, record_date, per_unit)
            values ($1, 'dividend', current_date - 400, 9), ($1, 'jcp', current_date - 80, 0.5),
                ($1, 'dividend', current_date - 10, 0.3)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        for id in [itsa4, wege3] {
            let bought = json!({ "asset_id": id, "side": "buy", "traded_on": "2020-01-02",
                "quantity": "10", "price": "30" });
            trade(&router, bought).await;
        }

        let details = fetch(&router, &format!("/api/positions/{itsa4}")).await;
        let cents = |value: &Value| (value.as_f64().unwrap() * 100.0).round() / 100.0;
        let closes = details["closes"].as_array().unwrap().iter();
        assert_eq!(closes.map(|close| cents(&close["price"])).collect::<Vec<_>>(), [12.0; 3]);
        assert_eq!(cents(&details["paid_per_unit"]), 0.5);
        // the jcp of 0.2 in the units of today, over a price of 12
        assert_eq!(cents(&details["closes"][2]["growth"]), 1.02);
        assert_eq!(cents(&details["closes"][2]["cdi"]), 1.0);
        assert_eq!(details["trades"].as_array().unwrap().len(), 1);
        assert_eq!(details["events"].as_array().unwrap().len(), 2);
        assert_eq!(details["income"].as_array().unwrap().len(), 3);
        assert_eq!(details["term"], Value::Null);

        send_json(&router, Method::POST, "/api/fixed-income", new_cdb()).await;
        let cdb = fetch(&router, "/api/fixed-income").await[0].clone();
        let id = &cdb["asset"]["id"];
        let details = fetch(&router, &format!("/api/positions/{id}")).await;
        assert_eq!(details["term"]["matures_on"], cdb["matures_on"]);

        assert_eq!(fetch(&router, "/api/positions/0").await["trades"], json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_the_return_of_a_position_like_the_one_of_a_portfolio(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        let wege3 = asset(&pool, "WEGE3", "WEG").await;
        let bova11: i64 = sqlx::query_scalar(
            "insert into asset (class, ticker, name) values ('etf', 'BOVA11', 'ISHARES') returning id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into quote values ($1, '2026-01-05', 10), ($1, '2026-01-06', 12),
                ($1, '2026-01-07', 9), ($2, '2026-01-07', 50)",
        )
        .bind(itsa4)
        .bind(wege3)
        .execute(&pool)
        .await
        .unwrap();
        for (on, price) in [("2026-01-05", "10"), ("2026-01-06", "12")] {
            let bought = json!({ "asset_id": itsa4, "side": "buy", "traded_on": on,
                "quantity": "10", "price": price });
            trade(&router, bought).await;
        }
        let alone = fetch(&router, "/api/history").await;
        let bought = json!({ "asset_id": wege3, "side": "buy", "traded_on": "2026-01-06",
            "quantity": "1", "price": "40" });
        trade(&router, bought).await;

        let details = fetch(&router, &format!("/api/positions/{itsa4}")).await;

        let days = details["history"].as_array().unwrap();
        assert_eq!(days.len(), 3);
        for (day, alone) in days.iter().zip(alone.as_array().unwrap()) {
            for key in ["on", "value", "flow", "growth"] {
                assert_eq!(day[key], alone[key]);
            }
        }
        // 100 and then 120 became 240, which fell to 180
        assert!((days[2]["growth"].as_f64().unwrap() - 9.0 / 11.0).abs() < 1e-9);

        sqlx::query(
            "insert into payout (asset_id, kind, record_date, pay_date, settled, per_unit)
            values ($1, 'dividend', current_date - 500, null, true, 1),
                ($1, 'dividend', current_date - 40, null, true, 2),
                ($1, 'jcp', current_date - 30, current_date - 5, false, 2),
                ($1, 'dividend', current_date - 20, current_date + 5, false, 7)",
        )
        .bind(wege3)
        .execute(&pool)
        .await
        .unwrap();
        let told = fetch(&router, "/api/positions/figures").await;
        let figures = &told["assets"];
        assert_eq!(figures.as_array().unwrap().len(), 2);
        let of =
            |id: i64| figures.as_array().unwrap().iter().find(|one| one["asset_id"] == id).unwrap();
        assert!((of(itsa4)["time_weighted"].as_f64().unwrap() + 2.0 / 11.0).abs() < 1e-9);
        // bought at 40 a day after the other one, and at 50 on the next
        assert!((of(wege3)["time_weighted"].as_f64().unwrap() - 0.25).abs() < 1e-9);
        assert!((of(wege3)["money_weighted"].as_f64().unwrap() - 0.25).abs() < 1e-5);
        assert_eq!(of(wege3)["first_bought_on"], "2026-01-06");
        assert_eq!(of(wege3)["indicators"], Value::Null);
        // before it was bought, after it was paid, and still to come
        assert_eq!(of(wege3)["received"], "3.65");
        assert_eq!(of(wege3)["received_lately"], "3.65");
        assert_eq!(of(wege3)["paid_per_unit"], json!(11.0));

        let etf = json!({ "asset_id": bova11, "side": "buy", "traded_on": "2026-01-07",
            "quantity": "1", "price": "100" });
        trade(&router, etf).await;
        let past = fetch(&router, "/api/positions/figures").await["past"].clone();
        assert_eq!(past["dates"], json!(["2026-01-05", "2026-01-06", "2026-01-07"]));
        assert_eq!(past["cdi"].as_array().unwrap().len(), 3);
        let stocks = &past["classes"]["stock"];
        assert_eq!(stocks[1], json!({ "value": 280.0, "bought": 160.0, "received": 0.0 }));
        assert_eq!(stocks[2]["value"], 230.0);
        let etfs = &past["classes"]["etf"];
        assert_eq!(etfs[1], json!({ "value": 0.0, "bought": 0.0, "received": 0.0 }));
        assert_eq!(etfs[2], json!({ "value": 100.0, "bought": 100.0, "received": 0.0 }));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn refuses_to_sell_more_than_is_held(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let new = |side: &str, on: &str, quantity: &str| {
            json!({ "asset_id": petr4, "side": side, "traded_on": on,
                "quantity": quantity, "price": "10" })
        };
        trade(&router, new("buy", "2026-01-05", "100")).await;
        trade(&router, new("sell", "2026-03-05", "80")).await;

        let (status, body) = trade(&router, new("sell", "2026-02-05", "30")).await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["error"], "sold 80 units on 2026-03-05 while holding 70");
        assert_eq!(fetch(&router, "/api/positions").await[0]["quantity"], "20");

        trade(&router, new("sell", "2026-03-06", "20")).await;
        assert_eq!(fetch(&router, "/api/positions").await, json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn refuses_invalid_trades(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;

        for (field, value) in [
            ("asset_id", json!(petr4 + 1)),
            ("traded_on", json!("2999-01-01")),
            ("quantity", json!("0")),
            ("quantity", json!("-1")),
            ("quantity", json!("0.000000001")),
            ("quantity", json!("1.5")),
            ("quantity", json!("10000000000")),
            ("price", json!("-1")),
            ("price", json!("100000000")),
            ("fees", json!("-1")),
            ("fees", json!("0.001")),
        ] {
            let mut new = json!({ "asset_id": petr4, "side": "buy",
                "traded_on": "2026-01-05", "quantity": "1", "price": "10" });
            new[field] = value;
            let (status, body) = trade(&router, new.clone()).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{new} {body}");
        }
        assert_eq!(fetch(&router, "/api/positions").await, json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn takes_fractions_only_of_what_is_not_listed(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let bitcoin: i64 = sqlx::query_scalar(
            "insert into asset (class, ticker, name) values ('crypto', 'BTC', 'Bitcoin') returning id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let buy = |asset_id: i64, quantity: &str| {
            json!({ "asset_id": asset_id, "side": "buy", "traded_on": "2026-01-05",
                "quantity": quantity, "price": "10" })
        };

        assert_eq!(trade(&router, buy(bitcoin, "0.5")).await.0, StatusCode::CREATED);
        let (status, created) = trade(&router, buy(petr4, "2.0")).await;
        assert_eq!(status, StatusCode::CREATED);

        let (status, _) = edit(&router, &created["id"], buy(petr4, "2.5")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn finds_assets_by_ticker_or_name(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        asset(&pool, "PETR4", "PETROBRAS").await;
        asset(&pool, "RECV3", "PETRORECSA").await;
        asset(&pool, "VALE3", "VALE").await;
        sqlx::query(
            "with other as (
                insert into users (name, email, password_hash)
                values ('Other', 'other', '') returning id
            )
            insert into asset (user_id, class, name)
            select id, 'fixed_post', 'CDB PETRO' from other",
        )
        .execute(&pool)
        .await
        .unwrap();

        let found = fetch(&router, "/api/assets?query=petr").await;
        let tickers: Vec<_> =
            found.as_array().unwrap().iter().map(|asset| &asset["ticker"]).collect();
        assert_eq!(tickers, ["PETR4", "RECV3"]);
        assert_eq!(fetch(&router, "/api/assets?query=%25").await, json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn groups_found_assets_by_class(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        sqlx::query(
            "with added as (
                insert into asset (class, ticker, name) values
                    ('stock', 'PET 3', 'OLD'), ('stock', 'PET 4', 'OLD'), ('stock', 'PETR3', 'PETROBRAS'),
                    ('stock', 'PETR4', 'PETROBRAS'), ('stock', 'AUAU3', 'PETZ'),
                    ('bdr', 'E1CO34', 'ECOPETROL')
                returning id, name
            )
            insert into quote
            select id, case name when 'OLD' then '2001-01-02' else current_date end, 6.5
            from added",
        )
        .execute(&pool)
        .await
        .unwrap();
        let summary = |found: Value| -> Vec<_> {
            let found = found.as_array().unwrap().iter();
            found.map(|found| (found["ticker"].clone(), found["matches"].clone())).collect()
        };
        let expected = |rows: &[(&str, i64)]| -> Vec<_> {
            rows.iter().map(|(ticker, matches)| (json!(ticker), json!(matches))).collect()
        };

        let found = fetch(&router, "/api/assets?query=pet").await;
        assert_eq!(found[0]["last_close"]["price"], "6.5");
        assert_eq!(
            summary(found),
            expected(&[("PETR3", 5), ("PETR4", 5), ("AUAU3", 5), ("PET 3", 5), ("E1CO34", 1)])
        );
        assert_eq!(
            summary(fetch(&router, "/api/assets?query=pet&class=stock").await),
            expected(&[("PETR3", 5), ("PETR4", 5), ("AUAU3", 5), ("PET 3", 5), ("PET 4", 5)])
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn ranks_direct_matches_and_forgives_typos(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        for (ticker, name) in [
            ("AUAU3", "PETZCOBASI"),
            ("BCH", "Bitcoin Cash"),
            ("BRST3", "BRISANET"),
            ("BTC", "Bitcoin"),
            ("HETA4", "HERCULES"),
            ("ITUB4", "ITAUUNIBANCO"),
            ("PETR4", "PETROBRAS"),
            ("RAIL3", "RUMO S.A."),
            ("SAPR4", "SANEPAR"),
            ("VALE3", "VALE"),
        ] {
            asset(&pool, ticker, name).await;
        }

        for (query, expected) in [
            ("sane", &["SAPR4", "BRST3"][..]),
            ("peta", &["PETR4", "AUAU3", "HETA4"]),
            ("petrobraz", &["PETR4"]),
            ("ita%C3%BA", &["ITUB4"]),
            ("vael3", &["VALE3", "RAIL3"]),
            ("bitcoin", &["BTC", "BCH"]),
            ("xqj", &[]),
        ] {
            let found = fetch(&router, &format!("/api/assets?query={query}")).await;
            let tickers: Vec<_> =
                found.as_array().unwrap().iter().map(|asset| &asset["ticker"]).collect();
            assert_eq!(tickers, expected, "{query}");
        }
        fetch(&router, &format!("/api/assets?query={}", "a".repeat(300))).await;

        // the exact ticker comes before the classes with others that only start with it
        asset(&pool, "BTCI11", "FII BTG CRI").await;
        sqlx::query("update asset set class = 'crypto' where ticker = 'BTC'")
            .execute(&pool)
            .await
            .unwrap();
        let found = fetch(&router, "/api/assets?query=btc").await;
        assert_eq!((&found[0]["ticker"], &found[1]["ticker"]), (&json!("BTC"), &json!("BTCI11")));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn lists_edits_and_deletes_trades(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let new = |side: &str, on: &str, quantity: &str| {
            json!({ "asset_id": petr4, "side": side, "traded_on": on,
                "quantity": quantity, "price": "10.50" })
        };
        let buy = trade(&router, new("buy", "2026-01-05", "100")).await.1["id"].clone();
        let sell = trade(&router, new("sell", "2026-02-05", "40")).await.1["id"].clone();
        let later = trade(&router, new("buy", "2026-01-05", "1")).await.1["id"].clone();
        sqlx::query(
            "with added as (
                insert into import (user_id, source, filename)
                select id, 'b3', 'trades.xlsx' from users returning id
            )
            update trade set import_id = added.id, fingerprint = 'first'
            from added where trade.id = $1",
        )
        .bind(buy.as_i64())
        .execute(&pool)
        .await
        .unwrap();
        let listed = |id: &Value, side: &str, on: &str, quantity: &str, price: &str, fees: &str| {
            json!({
                "id": id,
                "asset": { "id": petr4, "ticker": "PETR4", "name": "PETROBRAS", "class": "stock", "product": null },
                "side": side, "traded_on": on, "quantity": quantity, "price": price, "fees": fees,
            })
        };

        assert_eq!(
            fetch(&router, "/api/trades").await,
            json!([
                listed(&sell, "sell", "2026-02-05", "40", "10.5", "0"),
                listed(&later, "buy", "2026-01-05", "1", "10.5", "0"),
                listed(&buy, "buy", "2026-01-05", "100", "10.5", "0"),
            ])
        );

        let mut edited = new("buy", "2026-03-05", "50");
        edited["fees"] = json!("1.20");
        assert_eq!(edit(&router, &buy, edited).await.0, StatusCode::UNPROCESSABLE_ENTITY);
        let mut edited = new("buy", "2026-01-02", "50");
        edited["fees"] = json!("1.20");
        assert_eq!(edit(&router, &buy, edited).await.0, StatusCode::NO_CONTENT);
        assert_eq!(
            fetch(&router, "/api/trades").await[2],
            listed(&buy, "buy", "2026-01-02", "50", "10.5", "1.2")
        );
        let kept: (bool, String) =
            sqlx::query_as("select import_id is not null, fingerprint from trade where id = $1")
                .bind(buy.as_i64())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(kept, (true, "first".to_owned()));

        assert_eq!(remove(&router, &sell).await.0, StatusCode::NO_CONTENT);
        assert_eq!(fetch(&router, "/api/trades").await.as_array().unwrap().len(), 2);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_positions_covered_when_trades_change(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let vale3 = asset(&pool, "VALE3", "VALE").await;
        let new = |asset_id: i64, side: &str, on: &str| {
            json!({ "asset_id": asset_id, "side": side, "traded_on": on,
                "quantity": "10", "price": "10" })
        };
        let buy = trade(&router, new(petr4, "buy", "2026-01-05")).await.1["id"].clone();
        trade(&router, new(petr4, "sell", "2026-02-05")).await;
        let before = fetch(&router, "/api/trades").await;

        for (status, body) in [
            remove(&router, &buy).await,
            edit(&router, &buy, new(vale3, "buy", "2026-01-05")).await,
        ] {
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(body["error"], "sold 10 units on 2026-02-05 while holding 0");
        }
        let (status, _) = edit(&router, &buy, new(vale3, "sell", "2026-01-05")).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (status, body) = edit(&router, &buy, new(vale3 + 1, "buy", "2026-01-05")).await;
        assert_eq!(body["error"], format!("asset {} does not exist", vale3 + 1), "{status}");
        assert_eq!(fetch(&router, "/api/trades").await, before);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn hides_missing_and_foreign_trades(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let foreign: i64 = sqlx::query_scalar(
            "with other as (
                insert into users (name, email, password_hash)
                values ('Other', 'other', '') returning id
            )
            insert into trade (user_id, asset_id, side, traded_on, quantity, price)
            select id, $1, 'buy', '2026-01-05', 1, 10 from other
            returning id",
        )
        .bind(petr4)
        .fetch_one(&pool)
        .await
        .unwrap();
        let new = json!({ "asset_id": petr4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "2", "price": "10" });

        for id in [foreign, foreign + 1] {
            for (status, body) in
                [edit(&router, &json!(id), new.clone()).await, remove(&router, &json!(id)).await]
            {
                assert_eq!(status, StatusCode::NOT_FOUND);
                assert_eq!(body["error"], format!("trade {id} does not exist"));
            }
        }
        assert_eq!(fetch(&router, "/api/trades").await, json!([]));
        let untouched: i64 =
            sqlx::query_scalar("select count(*) from trade where id = $1 and quantity = 1")
                .bind(foreign)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(untouched, 1);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn replaces_the_targets(pool: PgPool) {
        let router = router(pool).await.unwrap();
        assert_eq!(fetch(&router, "/api/targets").await, json!([]));

        let first = json!([
            { "class": "crypto", "percent": "7.25" },
            { "class": "stock", "percent": "42.50" },
            { "class": "fixed_post", "percent": "50.25" },
        ]);
        let (status, body) = send_json(&router, Method::PUT, "/api/targets", first).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(
            fetch(&router, "/api/targets").await,
            json!([
                { "class": "stock", "percent": "42.5" },
                { "class": "fixed_post", "percent": "50.25" },
                { "class": "crypto", "percent": "7.25" },
            ])
        );

        let second = json!([
            { "class": "etf", "percent": "0" },
            { "class": "fii", "percent": "100" },
        ]);
        for targets in [second, json!([])] {
            let (status, body) =
                send_json(&router, Method::PUT, "/api/targets", targets.clone()).await;
            assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
            assert_eq!(fetch(&router, "/api/targets").await, targets);
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn refuses_invalid_targets(pool: PgPool) {
        let router = router(pool).await.unwrap();
        let kept = json!([{ "class": "stock", "percent": "100" }]);
        send_json(&router, Method::PUT, "/api/targets", kept.clone()).await;

        for targets in [
            &[("fii", "99.99")][..],
            &[("fii", "60"), ("etf", "60")],
            &[("fii", "0")],
            &[("fii", "101")],
            &[("fii", "-1"), ("etf", "100"), ("bdr", "1")],
            &[("fii", "99.995"), ("etf", "0.005")],
            &[("fii", "50"), ("fii", "50")],
            &[("gold", "100")],
        ] {
            let targets: Vec<_> = targets
                .iter()
                .map(|(class, percent)| json!({ "class": class, "percent": percent }))
                .collect();
            let (status, body) =
                send_json(&router, Method::PUT, "/api/targets", json!(targets)).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{targets:?} {body}");
        }
        assert_eq!(fetch(&router, "/api/targets").await, kept);
    }

    fn new_cdb() -> Value {
        json!({ "product": "cdb", "issuer": " Itaú ", "yield": "cdi_percent", "rate": "104.50",
            "matures_on": "2028-03-30", "liquidity_days": null,
            "applied_on": "2026-01-05", "amount": "1000" })
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn registers_fixed_income_with_its_first_application(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let (status, body) = send_json(&router, Method::POST, "/api/fixed-income", new_cdb()).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let application = body["id"].clone();

        let registered = fetch(&router, "/api/fixed-income").await;
        let id = registered[0]["asset"]["id"].clone();
        assert_eq!(
            registered,
            json!([{
                "asset": { "id": id, "ticker": null, "name": "CDB Itaú 104,5% CDI",
                    "class": "fixed_post", "product": "cdb" },
                "matures_on": "2028-03-30", "invested": "1000",
            }])
        );
        assert_eq!(fetch(&router, "/api/assets?query=itau").await[0]["id"], id);

        // redeeming 400 of the 1000 with what they earned
        let redemption = json!({ "asset_id": id, "side": "sell", "traded_on": "2026-02-05",
            "quantity": "400", "price": "1.1" });
        let (status, body) = trade(&router, redemption).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        assert_eq!(fetch(&router, "/api/fixed-income").await[0]["invested"], "600");

        remove(&router, &body["id"]).await;
        remove(&router, &application).await;
        assert_eq!(fetch(&router, "/api/assets?query=itau").await, json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn redeems_by_the_amount_that_came_out(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        sqlx::query(
            "insert into index_point values
                ('cdi', '2026-01-05', 5), ('cdi', '2026-01-06', 5), ('cdi', '2026-01-07', 5)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let mut new = new_cdb();
        new["rate"] = json!("100");
        let (status, body) = send_json(&router, Method::POST, "/api/fixed-income", new).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let registered = async || fetch(&router, "/api/fixed-income").await[0].clone();
        let id = registered().await["asset"]["id"].clone();
        let worth = async |rest: &str| {
            fetch(&router, &format!("/api/redemptions?asset_id={id}&redeemed_on={rest}")).await
        };
        assert_eq!(worth("2026-01-04").await, "0");
        assert_eq!(worth("2026-01-06").await, "1050");
        // two days of 5%, as the third is not over
        assert_eq!(worth("2026-01-07").await, "1102.5");

        let redemption = |amount: Option<&str>| json!({ "asset_id": id, "redeemed_on": "2026-01-07", "amount": amount });
        let redeem = async |redemption| {
            send_json(&router, Method::POST, "/api/redemptions", redemption).await
        };
        for refused in ["1102.52", "0"] {
            let (status, _) = redeem(redemption(Some(refused))).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        }

        let (status, body) = redeem(redemption(Some("110.25"))).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        assert_eq!(registered().await["invested"], "900");
        assert_eq!(worth("2026-01-07").await, "992.25");
        let replaced = format!("2026-01-07&replaced={}", body["id"]);
        assert_eq!(worth(&replaced).await, "1102.5");

        // the one being changed does not count as redeemed
        let path = format!("/api/redemptions/{}", body["id"]);
        let (status, body) = send_json(&router, Method::PUT, &path, redemption(None)).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(fetch(&router, "/api/fixed-income").await, json!([]));
        let changed = redemption(Some("220.5"));
        let (status, body) = send_json(&router, Method::PUT, &path, changed).await;
        assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        assert_eq!(registered().await["invested"], "800");
        let days = fetch(&router, "/api/history").await;
        let growth = days.as_array().unwrap().last().unwrap()["growth"].as_f64().unwrap();
        // what left earned nothing on the day it left
        assert!((growth - 1.1466).abs() < 1e-6, "{growth}");

        let (status, body) = redeem(redemption(None)).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        assert_eq!(fetch(&router, "/api/fixed-income").await, json!([]));
        let trades = fetch(&router, "/api/trades").await;
        assert_eq!(
            (&trades[0]["quantity"], &trades[0]["price"]),
            (&json!("800"), &json!("1.1025"))
        );
        assert_eq!(redeem(redemption(None)).await.0, StatusCode::UNPROCESSABLE_ENTITY);

        let stock = asset(&pool, "ITSA4", "ITAUSA").await;
        let mut of_stock = redemption(Some("10"));
        of_stock["asset_id"] = json!(stock);
        assert_eq!(redeem(of_stock).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn accrues_fixed_income_up_to_the_last_cdi_point(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        sqlx::query(
            "insert into index_point values
                ('cdi', '2026-12-11', 0.9), ('cdi', '2026-12-14', 0.05),
                ('cdi', '2026-12-15', 0.04), ('cdi', '2026-12-16', 0.03),
                ('ipca', '2026-10-01', 1), ('ipca', '2026-11-01', 0.5)",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (rate, yields, applied_on, amount) in [
            ("104", "cdi_percent", "2026-12-14", "3000"),
            ("12.4", "fixed", "2026-12-14", "1000"),
            ("6", "ipca_plus", "2026-11-16", "1000"),
        ] {
            let mut new = new_cdb();
            new["rate"] = json!(rate);
            new["yield"] = json!(yields);
            new["applied_on"] = json!(applied_on);
            new["amount"] = json!(amount);
            let (status, body) = send_json(&router, Method::POST, "/api/fixed-income", new).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
        }
        let id = fetch(&router, "/api/positions").await[0]["asset"]["id"].clone();
        let redemption = json!({ "asset_id": id, "side": "sell", "traded_on": "2026-12-16",
            "quantity": "1000", "price": "1.001" });
        let (status, body) = trade(&router, redemption).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");

        let positions = fetch(&router, "/api/positions").await;
        let valued: Vec<_> = positions
            .as_array()
            .unwrap()
            .iter()
            .map(|held| json!([held["asset"]["name"], held["cost"], held["value"], held["gain"]]))
            .collect();

        assert_eq!(
            json!(valued),
            json!([
                ["CDB Itaú 104% CDI", "2000", "2002.49701684", "2.49701684"],
                ["CDB Itaú 12,4%", "1000", "1001.39256099", "1.39256099"],
                ["CDB Itaú IPCA + 6%", "1000", "1006.01088232", "6.01088232"],
            ])
        );

        for held in positions.as_array().unwrap() {
            assert_eq!(held["valued_on"], "2026-12-16");
            let uri = format!("/api/positions/{}", held["asset"]["id"]);
            let details = fetch(&router, &uri).await;
            let number = |value: &Value| value.as_str().unwrap().parse::<f64>().unwrap();
            let value = number(&held["value"]);

            let last = details["history"].as_array().unwrap().last().unwrap();
            assert!((last["value"].as_f64().unwrap() - value).abs() < 1e-3, "{last} {value}");
            let redemption = &details["redemption"];
            let gross = number(&redemption["value"]) + number(&redemption["taxes"]);
            assert!((gross - value).abs() < 0.011, "{redemption} {value}");
            assert!(number(&redemption["taxes"]) > 0.0, "{redemption}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn refuses_invalid_fixed_income(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();

        for (field, value) in [
            ("issuer", json!(" ")),
            ("rate", json!("0")),
            ("rate", json!("1000")),
            ("rate", json!("1.00001")),
            ("matures_on", json!("2026-01-05")),
            ("liquidity_days", json!(-1)),
            ("applied_on", json!("2028-03-29")),
            ("amount", json!("0")),
        ] {
            let mut new = new_cdb();
            new[field] = value;
            let (status, body) =
                send_json(&router, Method::POST, "/api/fixed-income", new.clone()).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{new} {body}");
        }

        let assets: i64 =
            sqlx::query_scalar("select count(*) from asset").fetch_one(&pool).await.unwrap();
        assert_eq!(assets, 0);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn pays_what_was_held_at_the_end_of_the_record_date(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        sqlx::query(
            "with split as (
                insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
                values ($1, 'split', '2026-03-02', 2, 1)
            )
            insert into payout (asset_id, kind, record_date, pay_date, per_unit) values
                ($1, 'dividend', '2026-01-02', '2026-01-20', 1),
                ($1, 'dividend', '2026-01-05', '2026-02-20', 0.5),
                ($1, 'jcp', '2026-02-05', '2026-03-20', 0.12345678),
                ($1, 'jcp', '2026-02-05', '2026-04-20', 0.12345678),
                ($1, 'dividend', '2026-03-02', null, 0.25),
                ($1, 'dividend', '2026-04-06', '2026-05-20', 1)",
        )
        .bind(petr4)
        .execute(&pool)
        .await
        .unwrap();
        for (side, on, quantity) in [
            ("buy", "2026-01-05", "100"),
            ("sell", "2026-02-05", "40"),
            ("sell", "2026-04-06", "120"),
        ] {
            let new = json!({ "asset_id": petr4, "side": side, "traded_on": on,
                "quantity": quantity, "price": "10" });
            let (status, body) = trade(&router, new).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
        }
        let paid = |kind: &str,
                    record: &str,
                    pay: Value,
                    per_unit: &str,
                    held: &str,
                    gross: &str,
                    tax: &str| {
            json!({
                "asset": { "id": petr4, "ticker": "PETR4", "name": "PETROBRAS", "class": "stock", "product": null },
                "kind": kind, "record_date": record, "pay_date": pay, "settled": false,
                "per_unit": per_unit, "quantity": held, "gross": gross, "tax": tax,
            })
        };

        assert_eq!(
            fetch(&router, "/api/income").await,
            json!([
                paid("dividend", "2026-03-02", Value::Null, "0.25", "120", "30", "0"),
                paid(
                    "jcp",
                    "2026-02-05",
                    json!("2026-04-20"),
                    "0.12345678",
                    "60",
                    "7.4074068",
                    "1.29629619"
                ),
                paid(
                    "jcp",
                    "2026-02-05",
                    json!("2026-03-20"),
                    "0.12345678",
                    "60",
                    "7.4074068",
                    "1.29629619"
                ),
                paid("dividend", "2026-01-05", json!("2026-02-20"), "0.5", "100", "50", "0"),
            ])
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn stores_all_the_trades_of_a_batch_or_none(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let vale3 = asset(&pool, "VALE3", "VALE").await;
        let buy = |asset_id: i64, quantity: &str| {
            json!({ "asset_id": asset_id, "side": "buy", "traded_on": "2026-01-05",
                "quantity": quantity, "price": "10" })
        };
        let batch = |trades: Value| send_json(&router, Method::POST, "/api/trades/batch", trades);

        let (status, _) = batch(json!([buy(petr4, "10"), buy(vale3, "0")])).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(fetch(&router, "/api/trades").await, json!([]));

        let (status, _) = batch(json!([buy(petr4, "10"), buy(vale3, "20")])).await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(fetch(&router, "/api/trades").await.as_array().unwrap().len(), 2);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn scores_assets_by_the_criteria_of_their_class(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        let new = json!([
            { "class": "stock", "label": " Setor perene ", "weight": 1 },
            { "class": "stock", "label": "Lucro em 5 anos", "weight": 2 },
            { "class": "fii", "label": "Muitos imóveis", "weight": 1 },
        ]);
        let (status, _) = send_json(&router, Method::POST, "/api/criteria", new).await;
        assert_eq!(status, StatusCode::CREATED);
        let criteria = fetch(&router, "/api/scores").await["criteria"].clone();
        let id = |index: usize| criteria[index]["id"].as_i64().unwrap();
        assert_eq!(criteria[0]["label"], "Setor perene");
        let answer = async |criterion: i64, met: bool| {
            let uri = format!("/api/criteria/{criterion}/answers/{petr4}");
            send_json(&router, Method::PUT, &uri, json!({ "met": met })).await.0
        };

        // an answer from before today, which the ones of today replace
        sqlx::query("insert into answer values ($1, $2, '2026-01-05', true)")
            .bind(id(0))
            .bind(petr4)
            .execute(&pool)
            .await
            .unwrap();
        for (criterion, met) in [(0, false), (1, false), (1, true)] {
            assert_eq!(answer(id(criterion), met).await, StatusCode::NO_CONTENT);
        }
        assert_eq!(answer(id(2), true).await, StatusCode::NOT_FOUND, "petr4 is not a fii");
        assert_eq!(
            fetch(&router, "/api/scores").await["met"],
            json!([{ "criterion_id": id(1), "asset_id": petr4 }])
        );

        let uri = format!("/api/criteria/{}", id(1));
        let change = |weight: i32| json!({ "label": "Lucro em 10 anos", "weight": weight });
        let (status, _) = send_json(&router, Method::PUT, &uri, change(11)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        let (status, _) = send_json(&router, Method::PUT, &uri, change(3)).await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert_eq!(fetch(&router, "/api/scores").await["criteria"][1]["weight"], 3);

        let delete = || Request::delete(&uri).body(Body::empty()).unwrap();
        assert_eq!(send(&router, delete()).await.0, StatusCode::NO_CONTENT);
        assert_eq!(send(&router, delete()).await.0, StatusCode::NOT_FOUND);
        let scores = fetch(&router, "/api/scores").await;
        assert_eq!(scores["criteria"].as_array().unwrap().len(), 2);
        assert_eq!(scores["met"], json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn forgets_a_registered_asset_along_with_its_answers(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        send_json(&router, Method::POST, "/api/fixed-income", new_cdb()).await;
        let new = json!([{ "class": "fixed_post", "label": "Coberto pelo FGC", "weight": 1 }]);
        send_json(&router, Method::POST, "/api/criteria", new).await;
        let criterion = fetch(&router, "/api/scores").await["criteria"][0]["id"].clone();
        let trade = fetch(&router, "/api/trades").await[0].clone();
        let uri = format!("/api/criteria/{criterion}/answers/{}", trade["asset"]["id"]);
        let (status, _) = send_json(&router, Method::PUT, &uri, json!({ "met": true })).await;
        assert_eq!(status, StatusCode::NO_CONTENT);

        assert_eq!(remove(&router, &trade["id"]).await.0, StatusCode::NO_CONTENT);
        assert_eq!(fetch(&router, "/api/scores").await["met"], json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_the_past_of_the_portfolio(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        assert_eq!(fetch(&router, "/api/history").await, json!([]));

        let petr4 = asset(&pool, "PETR4", "PETROBRAS").await;
        for statement in [
            "insert into quote
            values ($1, '2026-01-05', 10), ($1, '2026-01-06', 11), ($1, '2026-01-07', 10)",
            "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
            values ($1, 'dividend', '2026-01-06', '2026-02-02', 1)",
        ] {
            sqlx::query(statement).bind(petr4).execute(&pool).await.unwrap();
        }
        sqlx::query(
            "insert into index_point values
                ('cdi', '2026-01-05', 0.05), ('cdi', '2026-01-06', 0.05),
                ('ibovespa', '2026-01-02', 100), ('ibovespa', '2026-01-06', 110),
                ('ifix', '2026-01-06', 50)",
        )
        .execute(&pool)
        .await
        .unwrap();
        trade(
            &router,
            json!({ "asset_id": petr4, "side": "buy", "traded_on": "2026-01-05",
                "quantity": "100", "price": "8" }),
        )
        .await;

        let rounded: Vec<_> = fetch(&router, "/api/history")
            .await
            .as_array()
            .unwrap()
            .iter()
            .map(|day| {
                let round = |key: &str| (day[key].as_f64().unwrap() * 1e6).round() / 1e6;
                json!([
                    day["on"],
                    round("value"),
                    round("cost"),
                    round("flow"),
                    round("growth"),
                    round("cdi"),
                    day["ibovespa"],
                    day["ifix"]
                ])
            })
            .collect();

        assert_eq!(
            json!(rounded),
            json!([
                ["2026-01-05", 1000.0, 800.0, 800.0, 1.25, 1.0005, 1.0, null],
                ["2026-01-06", 1100.0, 800.0, 0.0, 1.375, 1.001, 1.1, null],
                ["2026-01-07", 1000.0, 800.0, -100.0, 1.375, 1.001, 1.1, null],
            ])
        );

        let contributions = fetch(&router, "/api/history/contributions").await;
        assert_eq!(contributions[0]["asset"]["ticker"], "PETR4");
        assert!((contributions[0]["points"].as_f64().unwrap() - 0.375).abs() < 1e-9);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn completes_a_bonus_with_what_only_the_user_knows(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        let id: i64 = sqlx::query_scalar(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'bonus', '2026-03-02', 5, 4), ($1, 'split', '2025-01-02', 2, 1)
            returning id",
        )
        .bind(itsa4)
        .fetch_one(&pool)
        .await
        .unwrap();
        let bought = json!({ "asset_id": itsa4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "12" });
        trade(&router, bought).await;
        let complete = async |id: i64, details: Value| {
            let uri = format!("/api/corporate-events/{id}");
            send_json(&router, Method::PUT, &uri, details).await.0
        };

        let events = fetch(&router, "/api/corporate-events").await;
        assert_eq!(events.as_array().unwrap().len(), 1, "{events}");
        assert_eq!(events[0]["held"], "10");
        assert_eq!(events[0]["left"], "12");
        assert_eq!(events[0]["leftover"], "0.5");
        assert_eq!(events[0]["auctioned"], Value::Null);
        assert_eq!(fetch(&router, "/api/positions").await[0]["cost"], "115.2");

        let details = json!({ "unit_cost": "8", "auctioned": "5.9" });
        assert_eq!(complete(id, details).await, StatusCode::NO_CONTENT);
        assert_eq!(fetch(&router, "/api/positions").await[0]["cost"], "134.4");
        let flow = |history: Value| {
            history
                .as_array()
                .unwrap()
                .iter()
                .map(|day| day["flow"].as_f64().unwrap())
                .sum::<f64>()
        };
        sqlx::query("insert into quote (asset_id, quoted_on, close) values ($1, '2026-03-02', 10)")
            .bind(itsa4)
            .execute(&pool)
            .await
            .unwrap();
        assert!((flow(fetch(&router, "/api/history").await) - 114.1).abs() < 1e-9);

        // the declared value wins once it is known
        sqlx::query("update corporate_event set unit_cost = 4 where id = $1")
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(fetch(&router, "/api/positions").await[0]["cost"], "124.8");

        // the same day groups 12 into 2 and then splits them, whatever the order they were stored in
        sqlx::query(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'split', '2026-03-03', 5, 1), ($1, 'reverse_split', '2026-03-03', 1, 5)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        let events = fetch(&router, "/api/corporate-events").await;
        assert_eq!((&events[0]["held"], &events[0]["left"]), (&json!("2"), &json!("10")));
        assert_eq!((&events[1]["held"], &events[1]["leftover"]), (&json!("12"), &json!("0.4")));
        assert_eq!(fetch(&router, "/api/positions").await[0]["quantity"], "10");

        let invalid = json!({ "unit_cost": null, "auctioned": "-1" });
        assert_eq!(complete(id, invalid).await, StatusCode::UNPROCESSABLE_ENTITY);
        let nothing = json!({ "unit_cost": null, "auctioned": null });
        assert_eq!(complete(0, nothing).await, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn lists_and_trades_the_titles_of_the_treasury(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        asset(&pool, "TESO3", "TESOURO SA").await;
        sqlx::query(
            "with title as (
                insert into asset (class, name) values
                    ('fixed_post', 'Tesouro Selic 2031'), ('fixed_pre', 'Tesouro Prefixado 2029')
                returning id, class
            )
            insert into quote (asset_id, quoted_on, close)
            select id, day, 20000 from title, (values (current_date), ('2026-06-01')) as days (day)
            where class = 'fixed_post' or day < current_date",
        )
        .execute(&pool)
        .await
        .unwrap();

        let all = fetch(&router, "/api/assets?query=&class=treasury").await;
        assert_eq!(all.as_array().unwrap().len(), 1, "{all}");
        let matured = fetch(&router, "/api/assets?query=prefixado&class=treasury").await;
        assert_eq!(matured[0]["name"], "Tesouro Prefixado 2029");
        let selic = fetch(&router, "/api/assets?query=selic&class=treasury").await;
        assert_eq!(selic[0]["name"], "Tesouro Selic 2031");

        let bought = json!({ "asset_id": selic[0]["id"], "side": "buy",
            "traded_on": "2026-05-04", "quantity": "0.05", "price": "19800" });
        assert_eq!(trade(&router, bought).await.0, StatusCode::CREATED);
        let position = &fetch(&router, "/api/positions").await[0];
        assert_eq!((&position["cost"], &position["value"]), (&json!("990"), &json!("1000")));

        // more of a class than any other search shows
        sqlx::query(
            "with title as (
                insert into asset (class, name)
                select 'fixed_inflation', 'Tesouro IPCA+ ' || year
                from generate_series(2030, 2069) as year
                returning id
            )
            insert into quote (asset_id, quoted_on, close) select id, current_date, 1000 from title",
        )
        .execute(&pool)
        .await
        .unwrap();
        for (query, count) in [("", 41), ("ipca", 40)] {
            let uri = format!("/api/assets?query={query}&class=treasury");
            assert_eq!(fetch(&router, &uri).await.as_array().unwrap().len(), count, "{query}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn imports_each_trade_of_a_statement_once(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        asset(&pool, "PETR4", "PETROBRAS").await;
        let axia3 = asset(&pool, "AXIA3", "AXIA ENERGIA").await;
        // someone else got the ticker later
        asset(&pool, "ELET3", "ELETRONICA").await;
        sqlx::query("insert into former_ticker values ('ELET3', '2026-01-05', $1)")
            .bind(axia3)
            .execute(&pool)
            .await
            .unwrap();
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();
        let header = ["Data do Negócio", "Tipo de Movimentação", "Mercado", "Código de Negociação"];
        sheet
            .write_row(0, 0, header)
            .unwrap()
            .write_row(0, 4, ["Quantidade", "Preço"])
            .unwrap();
        // newest first, as b3 does
        for (row, (on, side, ticker, quantity)) in (1..).zip([
            ("06/01/2026", "Venda", "PETR4", 5),
            ("05/01/2026", "Compra", "ITSA4", 10),
            ("05/01/2026", "Compra", "ITSA4", 10),
            ("05/01/2026", "Compra", "ITSA4", 10),
            ("05/01/2026", "Compra", "PETR4", 3),
            ("05/01/2026", "Compra", "PETR1", 5),
            ("05/01/2026", "Compra", "ELET3", 5),
            ("02/01/2026", "Venda", "ITSA4", 6),
        ]) {
            let texts = [on, side, "Mercado à Vista", ticker];
            sheet
                .write_row(row, 0, texts)
                .unwrap()
                .write_row(row, 4, [quantity, 12])
                .unwrap();
        }
        let file = workbook.save_to_buffer().unwrap();
        let import = async |preview: bool| {
            let uri = format!("/api/imports?filename=negociacao.xlsx&preview={preview}");
            let (status, report) =
                send(&router, Request::post(uri).body(file.clone().into()).unwrap()).await;
            assert_eq!(status, StatusCode::OK, "{report}");
            report
        };
        let quantity = async || {
            let positions = fetch(&router, "/api/positions").await;
            let mut held = positions.as_array().unwrap().iter();
            held.find(|held| held["asset"]["ticker"] == "ITSA4").unwrap()["quantity"].clone()
        };

        let typed = json!({ "asset_id": itsa4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "12", "fees": "0.5" });
        trade(&router, typed).await;
        let expected = json!({ "added": 3, "lending": 0, "known": 1, "derivatives": 0, "listed": 0,
            "since": "2026-01-02", "earlier_sales": 1, "earlier": ["ITSA4"],
            "unknown_tickers": ["PETR1"], "uncovered_tickers": ["PETR4"], "typed": [],
            "unrecognised": [], "titles": [] });

        assert_eq!(import(true).await, expected);
        assert_eq!(quantity().await, "10");
        assert_eq!(import(false).await, expected);
        assert_eq!(quantity().await, "30");

        let again = import(false).await;
        assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(4)));
        let positions = fetch(&router, "/api/positions").await;
        let held: Vec<_> = positions
            .as_array()
            .unwrap()
            .iter()
            .map(|held| &held["asset"]["ticker"])
            .collect();
        assert!(held.contains(&&json!("AXIA3")) && !held.contains(&&json!("ELET3")), "{held:?}");
        let found = fetch(&router, "/api/assets?query=elet3").await;
        assert_eq!(found.as_array().unwrap().len(), 2, "{found}");
        assert_eq!((&found[1]["ticker"], &found[1]["former"]), (&json!("AXIA3"), &json!("ELET3")));

        let garbage = Request::post("/api/imports?filename=a.xlsx").body("a".into()).unwrap();
        assert_eq!(send(&router, garbage).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn imports_fixed_income_once_the_user_tells_what_it_pays(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let treasury: i64 = sqlx::query_scalar(
            "with title as (
                insert into asset (class, name) values ('fixed_pre', 'Tesouro Prefixado 2032')
                returning id
            ), dated as (
                insert into treasury_title select id, 'fixed', '2032-01-01' from title
            )
            select id from title",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();
        let header = [
            "Entrada/Saída",
            "Data",
            "Movimentação",
            "Produto",
            "Instituição",
            "Quantidade",
            "Preço unitário",
            "Valor da Operação",
        ];
        sheet.write_row(0, 0, header).unwrap();
        for (row, (direction, on, kind, product, numbers)) in (1..).zip([
            (
                "Debito",
                "12/01/2026",
                "RESGATE ANTECIPADO/",
                "CDB - NEW - B",
                [10000.0, 0.0101, 101.0],
            ),
            (
                "Debito",
                "12/01/2026",
                "RESGATE ANTECIPADO/",
                "CDB - OLD - B",
                [500.0, 0.0101, 5.05],
            ),
            (
                "Debito",
                "09/01/2026",
                "COMPRA / VENDA",
                "LCA - LCA1 - C",
                [3.0, 107.2125, 321.64],
            ),
            (
                "Credito",
                "08/01/2026",
                "COMPRA / VENDA",
                "LCA - LCA1",
                [20.0, 107.1215, 2142.43],
            ),
            (
                "Credito",
                "07/01/2026",
                "Compra",
                "Tesouro Prefixado 2032",
                [0.25, 521.46, 130.37],
            ),
            ("Credito", "06/01/2026", "APLICAÇÃO", "CDB - NEW", [30000.0, 0.01, 300.0]),
            ("Credito", "06/01/2026", "Empréstimo", "GONE3 - GONE", [0.0, 0.0, 1.0]),
            (
                "Credito",
                "05/01/2026",
                "Transferência - Liquidação",
                "ITSA4 - ITAUSA",
                [1.0, 12.0, 12.0],
            ),
        ]) {
            sheet
                .write_row(row, 0, [direction, on, kind, product, "BANCO"])
                .unwrap()
                .write_row(row, 5, numbers)
                .unwrap();
        }
        let file = workbook.save_to_buffer().unwrap();
        let import = async |preview: bool, titles: &str| {
            let uri = format!("/api/imports?filename=m.xlsx&preview={preview}&titles={titles}");
            send(&router, Request::post(uri).body(file.clone().into()).unwrap()).await
        };

        // already typed by hand, on the day before and a cent off, which tells what is the title of that code
        let lca = json!({ "product": "lca", "issuer": "Inter", "yield": "cdi_percent",
            "rate": "90", "matures_on": "2030-01-08", "liquidity_days": 0,
            "applied_on": "2026-01-07", "amount": "2142.42" });
        send_json(&router, Method::POST, "/api/fixed-income", lca).await;

        let (status, report) = import(true, "[]").await;
        assert_eq!(status, StatusCode::OK, "{report}");
        assert_eq!(
            report["titles"],
            json!([{ "code": "NEW", "product": "cdb", "issuer": "BANCO",
                "applied_on": "2026-01-06", "amount": "300" }])
        );
        assert_eq!(
            (&report["added"], &report["known"], &report["listed"], &report["earlier"]),
            (&json!(2), &json!(1), &json!(1), &json!(["CDB OLD"]))
        );

        let answers =
            "[%7B%22code%22:%22NEW%22,%22issuer%22:%22Inter%22,%22yield%22:%22cdi_percent%22,\
            %22rate%22:%22100%22,%22matures_on%22:%222028-01-06%22,%22liquidity_days%22:0%7D]"
                .replace([' ', '\n'], "");
        let (status, report) = import(false, &answers).await;
        assert_eq!(status, StatusCode::OK, "{report}");
        assert_eq!((&report["added"], &report["titles"]), (&json!(4), &json!([])));

        let trades = fetch(&router, "/api/trades").await;
        let trade = |name: &str, side: &str| {
            let found = trades
                .as_array()
                .unwrap()
                .iter()
                .find(|trade| trade["asset"]["name"] == name && trade["side"] == side);
            let trade = found.unwrap_or_else(|| panic!("no {side} of {name} in {trades}"));
            (trade["quantity"].clone(), trade["price"].clone())
        };
        assert_eq!(trade("CDB Inter 100% CDI", "sell"), (json!("100"), json!("1.01")));
        assert_eq!(trade("LCA Inter 90% CDI", "sell").0, "321.36");
        assert_eq!(trade("Tesouro Prefixado 2032", "buy").0, "0.25");
        assert!(trades.as_array().unwrap().iter().any(|trade| trade["asset"]["id"] == treasury));

        let (_, again) = import(false, "[]").await;
        assert_eq!((&again["added"], &again["known"]), (&json!(0), &json!(5)));
        assert_eq!(import(false, "nonsense").await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn counts_what_lent_shares_paid_as_income(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let viva3 = asset(&pool, "VIVA3", "VIVARA").await;
        for day in ["2026-01-05", "2026-01-06", "2026-01-07"] {
            sqlx::query(
                "with quoted as (insert into quote values ($1, $2::date, 10))
                insert into index_point values ('cdi', $2::date, 0.05)",
            )
            .bind(viva3)
            .bind(day)
            .execute(&pool)
            .await
            .unwrap();
        }
        let mut workbook = rust_xlsxwriter::Workbook::new();
        let sheet = workbook.add_worksheet();
        let header = [
            "Entrada/Saída",
            "Data",
            "Movimentação",
            "Produto",
            "Instituição",
            "Quantidade",
            "Preço unitário",
            "Valor da Operação",
        ];
        sheet.write_row(0, 0, header).unwrap();
        // two equal ones on the same day are two, and what gives a dividend back is already counted
        for (row, (on, kind, amount)) in (1..).zip([
            ("06/01/2026", "Empréstimo", 2.0),
            ("06/01/2026", "Empréstimo", 2.0),
            ("06/01/2026", "Reembolso", 9.0),
            ("02/01/2026", "Empréstimo", 5.0),
        ]) {
            sheet
                .write_row(row, 0, ["Credito", on, kind, "VIVA3 - VIVARA", "BANCO"])
                .unwrap()
                .write_row(row, 5, [0.0, 0.0, amount])
                .unwrap();
        }
        let file = workbook.save_to_buffer().unwrap();
        let import = async |preview: bool| {
            let uri = format!("/api/imports?filename=m.xlsx&preview={preview}");
            send(&router, Request::post(uri).body(file.clone().into()).unwrap()).await.1
        };

        assert_eq!(import(true).await["lending"], 3);
        let report = import(false).await;
        assert_eq!((&report["lending"], &report["listed"]), (&json!(3), &json!(1)));
        let again = import(false).await;
        assert_eq!((&again["lending"], &again["known"]), (&json!(0), &json!(3)));
        assert_eq!(fetch(&router, "/api/income").await, json!([]));

        let bought = json!({ "asset_id": viva3, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "10" });
        trade(&router, bought).await;

        // the one from before the purchase is left out
        let income = fetch(&router, "/api/income").await;
        assert_eq!(income.as_array().unwrap().len(), 2);
        assert_eq!(
            (
                &income[0]["kind"],
                &income[0]["pay_date"],
                &income[0]["gross"],
                &income[0]["tax"]
            ),
            (&json!("lending"), &json!("2026-01-06"), &json!("2"), &json!("0.45"))
        );
        assert_eq!(
            (&income[0]["record_date"], &income[0]["per_unit"]),
            (&json!(null), &json!(null))
        );

        // 3.10 after taxes over 100, on the day it was paid
        let history = fetch(&router, "/api/history").await;
        let growth = |day: usize| history[day]["growth"].as_f64().unwrap();
        assert!((growth(0) - 1.0).abs() < 1e-9, "{history}");
        assert!((growth(1) - 1.031).abs() < 1e-9, "{history}");
        assert!((growth(2) - 1.031).abs() < 1e-9, "{history}");
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn exports_what_the_user_registered(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let empty = fetch(&router, "/api/export").await;
        assert_eq!((&empty["trades"], &empty["targets"]), (&json!([]), &json!({})));

        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        let bought = json!({ "asset_id": itsa4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "12.5" });
        trade(&router, bought).await;

        let trades = &fetch(&router, "/api/export").await["trades"];
        assert_eq!((&trades[0]["ticker"], &trades[0]["price"]), (&json!("ITSA4"), &json!("12.5")));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn only_shows_data_to_who_signed_in(pool: PgPool) {
        let router = super::router(pool.clone(), false, Oauth::default(), None).await.unwrap();
        let get = async |uri: &str, cookie: Option<&str>| {
            ask(&router, Method::GET, uri, cookie, Value::Null).await.0
        };
        let sign_in = async |password: &str| {
            let credentials = json!({ "email": " ANA@example.com", "password": password });
            ask(&router, Method::POST, "/api/session", None, credentials).await
        };
        let local: i64 = sqlx::query_scalar("select id from users").fetch_one(&pool).await.unwrap();

        for uri in ["/api/positions", "/api/trades", "/api/history", "/api/export"] {
            assert_eq!(get(uri, None).await, StatusCode::UNAUTHORIZED, "{uri}");
            assert_eq!(get(uri, Some("carcara=guess")).await, StatusCode::UNAUTHORIZED, "{uri}");
        }
        assert_eq!(fetch(&router, "/api/session").await["can_sign_up"], true);

        let (status, first) = sign_up(&router, "ana@example.com").await;
        assert_eq!(status, StatusCode::CREATED);
        assert_eq!(get("/api/positions", first.as_deref()).await, StatusCode::OK);
        let ids: Vec<i64> =
            sqlx::query_scalar("select id from users").fetch_all(&pool).await.unwrap();
        assert_eq!(ids, [local]);
        assert_eq!(fetch(&router, "/api/session").await["can_sign_up"], false);
        assert_eq!(sign_up(&router, "bia@example.com").await.0, StatusCode::FORBIDDEN);

        assert_eq!(sign_in("not this one").await, (StatusCode::UNAUTHORIZED, None));
        let (status, second) = sign_in("long enough").await;
        assert_eq!(status, StatusCode::NO_CONTENT);

        let change = json!({ "current": "long enough", "new": "even longer" });
        let uri = "/api/account/password";
        let wrong = json!({ "current": "not this one", "new": "even longer" });
        let changed = ask(&router, Method::PUT, uri, second.as_deref(), wrong).await.0;
        assert_eq!(changed, StatusCode::UNAUTHORIZED);
        let changed = ask(&router, Method::PUT, uri, second.as_deref(), change).await.0;
        assert_eq!(changed, StatusCode::NO_CONTENT);
        assert_eq!(get("/api/positions", first.as_deref()).await, StatusCode::UNAUTHORIZED);
        assert_eq!(get("/api/positions", second.as_deref()).await, StatusCode::OK);
        assert_eq!(sign_in("long enough").await.0, StatusCode::UNAUTHORIZED);

        for _ in 0..4 {
            assert_eq!(sign_in("guess again").await.0, StatusCode::UNAUTHORIZED);
        }
        assert_eq!(sign_in("even longer").await, (StatusCode::TOO_MANY_REQUESTS, None));

        ask(&router, Method::DELETE, "/api/session", second.as_deref(), Value::Null).await;
        assert_eq!(get("/api/positions", second.as_deref()).await, StatusCode::UNAUTHORIZED);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_each_account_to_itself(pool: PgPool) {
        let router = super::router(pool.clone(), true, Oauth::default(), None).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        let ana = sign_up(&router, "ana@example.com").await.1;
        let bia = sign_up(&router, "bia@example.com").await.1;
        assert_eq!(sign_up(&router, "Bia@Example.com").await.0, StatusCode::CONFLICT);

        let bought = json!({ "asset_id": itsa4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "12" });
        ask(&router, Method::POST, "/api/trades", ana.as_deref(), bought.clone()).await;
        let id: i64 = sqlx::query_scalar("select id from trade").fetch_one(&pool).await.unwrap();
        let uri = format!("/api/trades/{id}");

        let stolen = ask(&router, Method::PUT, &uri, bia.as_deref(), bought).await.0;
        assert_eq!(stolen, StatusCode::NOT_FOUND);
        let deleted = ask(&router, Method::DELETE, &uri, bia.as_deref(), Value::Null).await.0;
        assert_eq!(deleted, StatusCode::NOT_FOUND);
        let taken = json!({ "name": "Bia", "email": "ana@example.com", "current": "long enough" });
        let taken = ask(&router, Method::PUT, "/api/account", bia.as_deref(), taken).await.0;
        assert_eq!(taken, StatusCode::CONFLICT);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn pays_back_what_matured(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        sqlx::raw_sql(
            "insert into asset (class, name) values
                ('fixed_pre', 'Tesouro Prefixado 2026'), ('fixed_inflation', 'Tesouro Educa+ 2026');
            insert into treasury_title values (1, 'fixed', '2026-01-01'), (2, 'education', '2030-12-15');
            insert into quote values (1, '2025-06-02', 900), (1, '2025-12-30', 999), (1, '2026-01-01', 1000),
                (2, '2025-12-30', 3700), (2, '2026-01-15', 3650);
            insert into payout (asset_id, kind, record_date, pay_date, per_unit)
                values (2, 'installment', '2026-01-14', '2026-01-15', 75);
            insert into index_point values ('cdi', '2025-12-30', 0.05), ('cdi', '2026-01-15', 0.05);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let buy = |asset_id: i64, on: &str| json!({ "asset_id": asset_id, "side": "buy", "traded_on": on, "quantity": "2", "price": "900" });
        assert_eq!(trade(&router, buy(1, "2025-06-02")).await.0, StatusCode::CREATED);
        assert_eq!(trade(&router, buy(2, "2025-12-30")).await.0, StatusCode::CREATED);
        assert_eq!(trade(&router, buy(1, "2026-01-01")).await.0, StatusCode::UNPROCESSABLE_ENTITY);

        let matured = fetch(&router, "/api/maturities").await;
        assert_eq!(matured.as_array().unwrap().len(), 1, "{matured}");
        assert_eq!(
            (&matured[0]["on"], &matured[0]["quantity"], &matured[0]["amount"]),
            (&json!("2026-01-01"), &json!("2"), &json!("2000"))
        );
        let positions = fetch(&router, "/api/positions").await;
        assert_eq!(positions.as_array().unwrap().len(), 1, "{positions}");
        assert_eq!(positions[0]["asset"]["id"], 2);

        // a sixtieth of the 900 comes back untaxed, and it stayed for less than 180 days
        let income = fetch(&router, "/api/income").await;
        assert_eq!((&income[0]["gross"], &income[0]["tax"]), (&json!("150"), &json!("27")));

        // the money that came back is not a loss
        let history = fetch(&router, "/api/history").await;
        let day = |on: &str| {
            history.as_array().unwrap().iter().find(|day| day["on"] == on).unwrap().clone()
        };
        assert_eq!(day("2026-01-01")["flow"], -2000.0);
        assert_eq!(day("2026-01-01")["value"], 7400.0);
        let growth = |on| day(on)["growth"].as_f64().unwrap();
        assert!(growth("2026-01-01") > growth("2025-12-30"));
        assert!((growth("2026-01-15") / growth("2026-01-01") - 7423.0 / 7400.0).abs() < 1e-9);

        // written after the maturity, a redemption takes its place
        let sale = json!({ "asset_id": 1, "side": "sell", "traded_on": "2026-01-02",
            "quantity": "2", "price": "1000" });
        assert_eq!(trade(&router, sale).await.0, StatusCode::CREATED);
        assert_eq!(fetch(&router, "/api/maturities").await, json!([]));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn restores_exactly_what_it_exported(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let itsa4 = asset(&pool, "ITSA4", "ITAUSA").await;
        sqlx::query(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'bonus', '2026-02-02', 21, 20)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        let bought = json!({ "asset_id": itsa4, "side": "buy", "traded_on": "2026-01-05",
            "quantity": "10", "price": "12.5", "fees": "0.3" });
        trade(&router, bought.clone()).await;
        // two of the same name are still two
        send_json(&router, Method::POST, "/api/fixed-income", new_cdb()).await;
        send_json(&router, Method::POST, "/api/fixed-income", new_cdb()).await;
        sqlx::query(
            "insert into income (user_id, asset_id, kind, paid_on, gross)
            values (1, $1, 'lending', '2026-01-20', 0.08)",
        )
        .bind(itsa4)
        .execute(&pool)
        .await
        .unwrap();
        let half =
            json!([{ "class": "stock", "percent": "60" }, { "class": "fii", "percent": "40" }]);
        send_json(&router, Method::PUT, "/api/targets", half).await;
        let criteria = json!([{ "class": "stock", "label": "ROE acima de 10%", "weight": 3 },
            { "class": "fixed_post", "label": "Tem FGC", "weight": 1 }]);
        send_json(&router, Method::POST, "/api/criteria", criteria).await;
        let cdb = fetch(&router, "/api/fixed-income").await[0]["asset"]["id"].clone();
        for uri in [
            format!("/api/criteria/1/answers/{itsa4}"),
            format!("/api/criteria/2/answers/{cdb}"),
        ] {
            let (status, body) =
                send_json(&router, Method::PUT, &uri, json!({ "met": true })).await;
            assert_eq!(status, StatusCode::NO_CONTENT, "{body}");
        }
        let details = json!({ "unit_cost": "9", "auctioned": "4.5" });
        send_json(&router, Method::PUT, "/api/corporate-events/1", details).await;

        /// the ids are new each time
        fn without_ids(mut export: Value) -> Value {
            fn strip(value: &mut Value) {
                match value {
                    Value::Object(fields) => {
                        for (key, value) in fields {
                            if (key == "id" || key == "registered") && !value.is_null() {
                                *value = json!(0);
                            }
                            strip(value);
                        }
                    },
                    Value::Array(values) => values.iter_mut().for_each(strip),
                    _ => {},
                }
            }
            strip(&mut export);
            export
        }
        let backup = fetch(&router, "/api/export").await;
        let restore = async |uri: &str, backup: &Value| {
            send_json(&router, Method::POST, uri, backup.clone()).await
        };

        trade(&router, bought).await;
        let changed = fetch(&router, "/api/export").await;
        let (status, report) = restore("/api/restore?preview=true", &backup).await;
        assert_eq!(status, StatusCode::OK, "{report}");
        let expected =
            json!({ "trades": 3, "criteria": 2, "unknown_assets": [], "unknown_events": [] });
        assert_eq!(report, expected);
        assert_eq!(fetch(&router, "/api/export").await, changed);

        assert_eq!(restore("/api/restore", &backup).await.1, expected);
        let restored = fetch(&router, "/api/export").await;
        assert_eq!(without_ids(restored), without_ids(backup.clone()));

        let mut foreign = backup.clone();
        foreign["trades"][0]["ticker"] = json!("GONE3");
        let before = fetch(&router, "/api/export").await;
        let (_, report) = restore("/api/restore", &foreign).await;
        assert_eq!(report["unknown_assets"], json!(["GONE3"]));
        assert_eq!(fetch(&router, "/api/export").await, before);
        assert_eq!(restore("/api/restore", &json!([])).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn signs_in_through_a_provider(pool: PgPool) {
        use axum::{Form, extract::State, http::header::LOCATION};
        use std::{collections::HashMap, sync::Mutex};

        // a github whose user has the id in `subject`, and that checks what it is told
        let subject = Arc::new(Mutex::new(1));
        let provider = Router::new()
            .route(
                "/token",
                post(async |Form(form): Form<HashMap<String, String>>| {
                    let is_right = form["code"] == "a code"
                        && form["client_secret"] == "secret"
                        && form["code_verifier"].len() == 64
                        && form["redirect_uri"] == "http://here/api/oauth/github/callback";
                    Json(if is_right {
                        json!({ "access_token": "t" })
                    } else {
                        json!({ "error": "no" })
                    })
                }),
            )
            .route(
                "/user",
                get(async |State(subject): State<Arc<Mutex<i64>>>| {
                    Json(json!({ "id": *subject.lock().unwrap(), "login": "ana", "name": null }))
                }),
            )
            .route(
                "/user/emails",
                get(async |State(subject): State<Arc<Mutex<i64>>>| {
                    let email = format!("Ana{}@example.com", subject.lock().unwrap());
                    Json(json!([{ "email": "old@example.com", "primary": false, "verified": true },
                        { "email": email, "primary": true, "verified": true }]))
                }),
            )
            .with_state(subject.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async { axum::serve(listener, provider).await });

        let router = async |open: bool| {
            let mut client =
                Registration::new(Provider::Github, "id".to_owned(), "secret".to_owned());
            client.endpoints.token = format!("{site}/token");
            client.endpoints.user = format!("{site}/user");
            let oauth = Oauth { clients: vec![client], public_url: "http://here/".to_owned() };
            super::router(pool.clone(), open, oauth, None).await.unwrap()
        };
        let follow = async |router: &Router, uri: &str, cookies: &str| {
            let request = Request::get(uri).header(COOKIE, cookies).body(Body::empty()).unwrap();
            let response = router.clone().oneshot(request).await.unwrap();
            let cookies: Vec<_> = response
                .headers()
                .get_all(SET_COOKIE)
                .iter()
                .map(|cookie| cookie.to_str().unwrap().split(';').next().unwrap().to_owned())
                .filter(|cookie| !cookie.ends_with('='))
                .collect();
            let to = response.headers().get(LOCATION).map(|to| to.to_str().unwrap().to_owned());
            (to.unwrap_or_default(), cookies.join("; "))
        };
        // to the provider and back, with the cookies of a browser
        let come_in = async |router: &Router, session: &str| {
            let (to, remembered) = follow(router, "/api/oauth/github", session).await;
            assert!(
                to.starts_with("https://github.com/login/oauth/authorize?client_id=id&"),
                "{to}"
            );
            let state = to.split("&state=").nth(1).unwrap().split('&').next().unwrap();
            let uri = format!("/api/oauth/github/callback?code=a+code&state={state}");
            follow(router, &uri, &format!("{session}; {remembered}")).await
        };
        let closed = router(false).await;

        let forged = follow(&closed, "/api/oauth/github/callback?code=a+code&state=x", "").await;
        assert_eq!(forged.0, "/login?refused=failed");
        assert_eq!(follow(&closed, "/api/oauth/google", "").await.0, "");

        // the first person takes the account that waits, and comes back to it
        let (to, first) = come_in(&closed, "").await;
        assert_eq!(to, "/");
        assert_eq!(come_in(&closed, "").await.0, "/");
        let session = async |cookies: &str| {
            let request = Request::get("/api/session").header(COOKIE, cookies);
            send(&closed, request.body(Body::empty()).unwrap()).await.1
        };
        assert_eq!(
            session(&first).await["account"],
            json!({ "name": "ana", "email": "ana1@example.com", "email_confirmed": true, "has_password": false, "linked": ["github"] })
        );
        let guess = json!({ "email": "ana1@example.com", "password": "none" });
        assert_eq!(
            ask(&closed, Method::POST, "/api/session", None, guess).await.0,
            StatusCode::UNAUTHORIZED
        );
        let unlink = async |cookies: &str| {
            ask(&closed, Method::DELETE, "/api/oauth/github", Some(cookies), Value::Null)
                .await
                .0
        };
        assert_eq!(unlink(&first).await, StatusCode::CONFLICT);

        *subject.lock().unwrap() = 2;
        assert_eq!(come_in(&closed, "").await.0, "/login?refused=closed");
        assert_eq!(come_in(&closed, &first).await.0, "/preferences?refused=linked");

        // an e-mail that has an account does not open it, but its owner can link them
        let open = router(true).await;
        let (_, bia) = sign_up(&open, "ana2@example.com").await;
        let bia = bia.unwrap();
        assert_eq!(come_in(&open, "").await.0, "/login?refused=taken");
        assert_eq!(come_in(&open, &bia).await.0, "/preferences");
        assert_eq!(come_in(&open, "").await.0, "/");
        assert_eq!(unlink(&bia).await, StatusCode::NO_CONTENT);

        *subject.lock().unwrap() = 3;
        assert_eq!(come_in(&open, "").await.0, "/");
        let users: i64 =
            sqlx::query_scalar("select count(*) from users").fetch_one(&pool).await.unwrap();
        assert_eq!(users, 3);

        // a first password is not asked for the one there was not
        let password = json!({ "new": "long enough" });
        let created = ask(&closed, Method::PUT, "/api/account/password", Some(&first), password)
            .await
            .0;
        assert_eq!(created, StatusCode::NO_CONTENT);
        assert_eq!(unlink(&first).await, StatusCode::NO_CONTENT);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_all_about_a_stock(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let weg = asset(&pool, "WEGE3", "WEG").await;
        let taurus = asset(&pool, "TASA4", "TAURUS ARMAS").await;
        for (id, ratio) in [(weg, 1), (taurus, 2)] {
            sqlx::query(
                "insert into quote (asset_id, quoted_on, close, volume)
                values ($1, '2024-12-30', 20, null), ($1, '2025-12-30', 10 * $2, null),
                    ($1, current_date - 3, 12, 1000), ($1, current_date - 2, 15, 3000)",
            )
            .bind(id)
            .bind(ratio)
            .execute(&pool)
            .await
            .unwrap();
        }
        sqlx::raw_sql(
            "insert into company (code, cnpj, cvm_code, name, subsector) values
                ('WEGE', '1', 1, 'WEG', 'Máquinas'), ('TASA', '2', 2, 'TAURUS', 'Máquinas');
            update asset set has_payout_history = true where ticker = 'WEGE3';
            insert into statement
            select code, ends_on, starts_on, false, profit * 10, profit * 4, profit * 2, profit,
                0, 0, 0, 2000, 900, 600, 100, 300, 1000, 100, 0
            from (values ('WEGE'), ('TASA')) companies (code)
            cross join (values
                (date '2024-01-01', date '2024-12-31', 80),
                (date '2025-01-01', date '2025-03-31', 20),
                (date '2025-01-01', date '2025-12-31', 100),
                (date '2026-01-01', date '2026-03-31', 45)
            ) periods (starts_on, ends_on, profit);
            insert into shareholder values ('WEGE', 'WPA', 50.1);
            insert into company_document values ('WEGE', 'https://example.com', '2026-12-15', 'JCP')",
        )
        .execute(&pool)
        .await
        .unwrap();
        // two for one after the last report, so each share is half of what it was
        sqlx::query(
            "insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            values ($1, 'split', current_date - 3, 2, 1)",
        )
        .bind(weg)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
            values ($1, 'dividend', '2025-06-10', '2025-06-20', 2),
                ($1, 'capital_return', '2025-06-10', '2025-06-20', 1)",
        )
        .bind(weg)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into allotment (asset_id, kind, ex_date, worth)
            values ($1, 'shares', '2025-12-30', 3), ($1, 'right', '2025-12-30', 1)",
        )
        .bind(weg)
        .execute(&pool)
        .await
        .unwrap();

        let page = fetch(&router, "/api/companies/wege3").await;
        assert_eq!(page["about"]["shareholders"], json!([{ "name": "WPA", "percent": 50.1 }]));
        assert_eq!(page["about"]["shares"], json!(200.0));
        assert_eq!(page["liquidity"], json!(2000.0));
        assert_eq!(page["days"][0]["price"], json!(10.0));
        // five of price, one of dividend and two of what is not income, over ten
        assert_eq!(page["days"][1]["growth"], json!(0.8));
        assert_eq!(page["days"][1]["paid"], json!(3.0));
        assert_eq!(page["days"][1]["rights"], json!(0.5));
        assert_eq!(page["days"][1]["rights_growth"], json!(1.0625));

        // 200 shares at 15 over 100 + 45 - 20 of profit
        let now = &page["periods"][0];
        assert_eq!(now["year"], Value::Null);
        assert_eq!(now["profit"], json!(125.0));
        assert_eq!(now["indicators"]["price_to_earnings"], json!(24.0));
        let last = &page["periods"][1];
        assert_eq!(last["year"], json!(2025));
        // a hundred shares at ten, each now two of five
        assert_eq!(last["indicators"]["price_to_earnings"], json!(10.0));
        assert_eq!(last["indicators"]["earnings_per_unit"], json!(0.5));
        assert_eq!(last["indicators"]["dividend_yield"], json!(0.2));
        assert_eq!(last["indicators"]["payout"], json!(2.0));
        assert_eq!(page["trailing"][0]["profit"], json!(125.0));

        let peers = page["peers"].as_array().unwrap();
        assert_eq!(peers.len(), 2);
        assert_eq!(peers[0]["ticker"], json!("WEGE3"));
        assert_eq!(peers[1]["value"], json!(1500.0));
        let found = fetch(&router, "/api/companies?tickers=tasa4,NADA3").await;
        assert_eq!(found, json!([peers[1]]));

        // nobody asked b3 about it yet
        let other = fetch(&router, "/api/companies/TASA4").await;
        assert_eq!(other["payouts_known"], json!(false));
        assert_eq!(other["periods"][0]["indicators"]["dividend_yield"], Value::Null);

        sqlx::raw_sql(
            "insert into issuer (code, checked_at, has_old_payouts) values ('TASA', now(), true)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let other = fetch(&router, "/api/companies/TASA4").await;
        assert_eq!(other["payouts_known"], json!(true));

        let unknown = Request::get("/api/companies/XXXX3").body(Body::empty()).unwrap();
        assert_eq!(send(&router, unknown).await.0, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_all_about_a_fund(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        for (ticker, name) in [("AAAA11", "FII TIJOLO"), ("BBBB11", "FII PAPEL")] {
            let id = asset(&pool, ticker, name).await;
            sqlx::query("update asset set class = 'fii' where id = $1")
                .bind(id)
                .execute(&pool)
                .await
                .unwrap();
            sqlx::query(
                "insert into quote (asset_id, quoted_on, close, volume)
                values ($1, '2024-12-30', 100, null), ($1, current_date - 2, 50, 2000)",
            )
            .bind(id)
            .execute(&pool)
            .await
            .unwrap();
        }
        // each unit became two after the last reports
        sqlx::raw_sql(
            r#"insert into corporate_event (asset_id, kind, ex_date, numerator, denominator)
            select id, 'split', current_date - 3, 2, 1 from asset where ticker = 'AAAA11';
            insert into payout (asset_id, kind, record_date, pay_date, per_unit)
            select id, 'fii_income', current_date - 40, current_date - 30, 1
            from asset where ticker = 'AAAA11';
            insert into issuer (code, checked_at, has_old_payouts) values ('AAAA', now(), true);
            insert into fund (code, cnpj, segment, reported_on, assets) values
                ('AAAA', '1', 'Logística', '2026-09-30', '{"buildings": 90, "certificates": 10,
                    "funds": 0, "letters": 0, "cash": 5, "others": 0}'),
                ('BBBB', '2', null, '2026-09-30', '{"buildings": 0, "certificates": 80,
                    "funds": 20, "letters": 0, "cash": 5, "others": 0}');
            insert into fund_month
            select code, date_trunc('month', current_date) - interval '2 months', 1000, 10, 100, 7
            from fund;
            insert into fund_quarter (code, ends_on, buildings, deals) values
                ('AAAA', '2026-06-30', '[{"name": "Galpão", "address": "", "state": "SP",
                    "area": 100, "vacancy": 0.9, "share": 1, "tenants": []}]', '[]'),
                ('AAAA', '2026-09-30', '[{"name": "Galpão", "address": "", "state": "SP",
                    "area": 100, "vacancy": 0.1, "share": 1, "tenants": []}]', '[]');
            insert into fund_report values (1, 'AAAA', '2026-06-01', now(), 10, 12),
                (2, 'AAAA', '2026-09-01', now(), 10.4, null), (3, 'AAAA', '2026-08-01', now(), null, null);
            insert into certificate (cetip, issuer_cnpj, issue, series, details)
            select cetip, '9', '3', '1', jsonb_build_object('cetip', cetip, 'issuer_cnpj', '9',
                'issuer', 'OPEA', 'issue', '3', 'series', '1', 'class', 'Sênior',
                'rate', '{"index": "cdi", "spread": 2}'::jsonb, 'matures_on', '2030-01-15',
                'backing', 'lease', 'rating', null, 'duration', 2, 'overdue', 0,
                'reported_on', '2026-10-01')
            from (values ('26B1'), (null)) codes (cetip);
            insert into fund_quarter (code, ends_on, buildings, deals, papers)
            select 'BBBB', '2026-09-30', '[]', '[]', jsonb_agg(jsonb_build_object(
                'kind', kind, 'issuer', 'OPEA', 'issuer_cnpj', '9', 'issue', issue,
                'series', series, 'cetip', cetip, 'name', '', 'matures_on', null, 'value', value))
            from (values
                ('certificate', '', '', '26B1', 30),
                ('certificate', '', '', '26B1', 20),
                ('certificate', '3', '1', null, 15),
                ('certificate', '', '', null, 8),
                ('certificate', '', '', null, 7),
                ('fund', '', '', null, 20)
            ) papers (kind, issue, series, cetip, value)"#,
        )
        .execute(&pool)
        .await
        .unwrap();

        let brick = fetch(&router, "/api/funds/aaaa11").await;
        assert_eq!(brick["about"]["kind"], json!("brick"));
        assert_eq!(brick["liquidity"], json!(2000.0));
        assert_eq!(brick["payouts_since"], json!("1990-01-01"));
        // told before the split
        assert_eq!(brick["payouts"][0]["per_unit"], json!(0.5));
        assert_eq!(brick["months"][0]["units"], json!(20.0));
        assert_eq!(brick["months"][0]["book_per_unit"], json!(50.0));
        // only the one that agrees with the manager
        assert_eq!(brick["quarters"][0]["buildings"][0]["vacancy"], Value::Null);
        assert_eq!(brick["quarters"][1]["buildings"][0]["vacancy"], json!(0.1));
        assert_eq!(brick["vacancies"].as_array().unwrap().len(), 2);
        let peers = brick["peers"].as_array().unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0]["price_to_book"], json!(1.0));

        let paper = fetch(&router, "/api/funds/BBBB11").await;
        assert_eq!(paper["about"]["kind"], json!("paper"));
        assert_eq!(paper["payouts_since"], Value::Null);
        assert_eq!(paper["peers"][0]["dividend_yield"], Value::Null);
        let papers = paper["papers"].as_array().unwrap();
        let values: Vec<_> = papers.iter().map(|paper| paper["value"].as_f64().unwrap()).collect();
        assert_eq!(values, [50.0, 20.0, 15.0, 8.0, 7.0]);
        assert_eq!(papers[0]["certificate"]["class"], json!("Sênior"));
        assert_eq!(papers[0]["matures_on"], json!("2030-01-15"));
        assert_eq!(papers[1]["certificate"], Value::Null);
        assert_eq!(papers[2]["certificate"]["rate"]["spread"], json!(2.0));
        assert_eq!(papers[3]["certificate"], Value::Null);

        let unknown = Request::get("/api/funds/XXXX11").body(Body::empty()).unwrap();
        assert_eq!(send(&router, unknown).await.0, StatusCode::NOT_FOUND);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn values_each_class_of_a_company_by_what_it_earns(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        for (ticker, close) in [("IGTI3", 3), ("IGTI4", 9), ("IGTI11", 21)] {
            let id = asset(&pool, ticker, "IGUATEMI").await;
            sqlx::query(
                "insert into quote (asset_id, quoted_on, close) values ($1, current_date, $2)",
            )
            .bind(id)
            .bind(close)
            .execute(&pool)
            .await
            .unwrap();
        }
        sqlx::raw_sql(
            "insert into company (code, cnpj, cvm_code, name) values ('IGTI', '1', 1, 'IGUATEMI');
            insert into statement values
                ('IGTI', '2025-12-31', '2025-01-01', false, 900, 400, 200, 90,
                    0, 0, 0, 2000, 900, 600, 100, 300, 900, 300, 200)",
        )
        .execute(&pool)
        .await
        .unwrap();

        // 300 common shares earn as much as 100 preferred ones
        for (ticker, book) in [("IGTI3", 1.0), ("IGTI4", 3.0), ("IGTI11", 7.0)] {
            let page = fetch(&router, &format!("/api/companies/{ticker}")).await;
            let indicators = &page["periods"][0]["indicators"];
            let told = indicators["book_per_unit"].as_f64().unwrap();
            assert!((told - book).abs() < 1e-9, "{ticker} has {told}");
            assert_eq!(indicators["price_to_book"], json!(3.0), "{ticker}");
            assert_eq!(page["about"]["shares"], json!(500.0), "{ticker}");
        }
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn counts_a_payout_when_the_price_drops_even_if_coins_trade_before(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let weg = asset(&pool, "WEGE3", "WEG").await;
        let bitcoin = asset(&pool, "BTC", "Bitcoin").await;
        // the 12th was a holiday, only of b3
        sqlx::query(
            "insert into quote (asset_id, quoted_on, close) values
                ($1, '2026-10-09', 10), ($1, '2026-10-13', 8),
                ($2, '2026-10-09', 100), ($2, '2026-10-12', 100), ($2, '2026-10-13', 100)",
        )
        .bind(weg)
        .bind(bitcoin)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
            values ($1, 'dividend', '2026-10-09', '2026-10-20', 2)",
        )
        .bind(weg)
        .execute(&pool)
        .await
        .unwrap();
        for (asset_id, price) in [(weg, "10"), (bitcoin, "100")] {
            let buy = json!({ "asset_id": asset_id, "side": "buy", "traded_on": "2026-10-09",
                "quantity": "10", "price": price });
            assert_eq!(trade(&router, buy).await.0, StatusCode::CREATED);
        }

        let history = fetch(&router, "/api/history").await;
        let days: Vec<_> = history
            .as_array()
            .unwrap()
            .iter()
            .map(|day| (&day["on"], &day["growth"]))
            .collect();
        assert_eq!(
            days[..3],
            [
                (&json!("2026-10-09"), &json!(1.0)),
                (&json!("2026-10-12"), &json!(1.0)),
                (&json!("2026-10-13"), &json!(1.0)),
            ]
        );
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn tells_history_by_business_days_and_where_the_cdi_stops(pool: PgPool) {
        let router = router(pool.clone()).await.unwrap();
        let bitcoin = asset(&pool, "BTC", "Bitcoin").await;
        // the 12th was a holiday and the cdi of the 14th is not out
        sqlx::query(
            "insert into quote (asset_id, quoted_on, close) values
                ($1, '2026-10-09', 100), ($1, '2026-10-10', 105), ($1, '2026-10-12', 110),
                ($1, '2026-10-13', 120), ($1, '2026-10-14', 130)",
        )
        .bind(bitcoin)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "insert into index_point (code, point_on, value)
            values ('cdi', '2026-10-09', 0.05), ('cdi', '2026-10-13', 0.05)",
        )
        .execute(&pool)
        .await
        .unwrap();
        let buy = json!({ "asset_id": bitcoin, "side": "buy", "traded_on": "2026-10-09",
            "quantity": "1", "price": "100" });
        assert_eq!(trade(&router, buy).await.0, StatusCode::CREATED);

        let history = fetch(&router, "/api/history").await;
        let days: Vec<_> = history
            .as_array()
            .unwrap()
            .iter()
            .map(|day| (&day["on"], &day["value"], &day["cdi_published"]))
            .collect();
        assert_eq!(
            days,
            [
                (&json!("2026-10-09"), &json!(100.0), &json!(true)),
                (&json!("2026-10-13"), &json!(120.0), &json!(true)),
                (&json!("2026-10-14"), &json!(130.0), &json!(false)),
            ]
        );
    }

    /// a server that sends its e-mails to the returned channel, as `(to, page)`
    async fn mailing_router(pool: PgPool) -> (Router, UnboundedReceiver<(String, String)>) {
        let (sender, inbox) = unbounded_channel();
        let brevo = Router::new().route(
            "/",
            post(async move |headers: HeaderMap, Json(mail): Json<Value>| {
                assert_eq!(headers["api-key"], "key");
                assert_eq!(mail["sender"]["email"], "carcara@example.com");
                let text = |value: &Value| value.as_str().unwrap().to_owned();
                sender
                    .send((text(&mail["to"][0]["email"]), text(&mail["htmlContent"])))
                    .unwrap();
                StatusCode::CREATED
            }),
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/", listener.local_addr().unwrap());
        tokio::spawn(async { axum::serve(listener, brevo).await });
        let mailer = Mailer {
            endpoint,
            ..Mailer::new("key".into(), "carcara@example.com".into(), "http://here/".into())
        };

        (super::router(pool, true, Oauth::default(), Some(mailer)).await.unwrap(), inbox)
    }

    fn token(page: &str, path: &str) -> String {
        let link = format!("http://here/{path}#");
        page.split_once(&link).unwrap().1.split('"').next().unwrap().to_owned()
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn recovers_a_forgotten_password_once(pool: PgPool) {
        let (router, mut inbox) = mailing_router(pool.clone()).await;
        let uri = "/api/password-reset";
        let session = sign_up(&router, "ana@example.com").await.1;
        inbox.recv().await.unwrap();
        assert_eq!(fetch(&router, "/api/session").await["sends_email"], true);

        let forget = async |email: &str| {
            ask(&router, Method::POST, uri, None, json!({ "email": email })).await.0
        };
        assert_eq!(forget("nobody@example.com").await, StatusCode::NO_CONTENT);
        assert!(inbox.try_recv().is_err());
        for _ in 0..4 {
            assert_eq!(forget(" ANA@example.com").await, StatusCode::NO_CONTENT);
        }
        let (to, page) = inbox.try_recv().unwrap();
        assert_eq!(to, "ana@example.com");
        let old = token(&page, "reset");
        let new = token(&inbox.try_recv().unwrap().1, "reset");
        inbox.try_recv().unwrap();
        assert!(inbox.try_recv().is_err(), "no more than three at once");

        let reset = async |token: &str, password: &str| {
            let body = json!({ "token": token, "password": password });
            ask(&router, Method::PUT, uri, None, body).await
        };
        assert_eq!(reset("guess", "brand new one").await, (StatusCode::GONE, None));
        assert_eq!(reset(&new, "short").await.0, StatusCode::UNPROCESSABLE_ENTITY);
        let confirm = json!({ "token": new });
        let confirmed = ask(&router, Method::PUT, "/api/account/confirmation", None, confirm).await;
        assert_eq!(confirmed.0, StatusCode::GONE, "a link only does what it was sent for");

        let (status, fresh) = reset(&new, "brand new one").await;
        assert_eq!(status, StatusCode::NO_CONTENT);
        assert!(inbox.recv().await.unwrap().1.contains("Sua senha mudou"));
        for used in [&new, &old] {
            assert_eq!(reset(used, "yet another one").await.0, StatusCode::GONE);
        }
        let get = async |cookie: Option<String>| {
            ask(&router, Method::GET, "/api/positions", cookie.as_deref(), Value::Null)
                .await
                .0
        };
        assert_eq!(get(session).await, StatusCode::UNAUTHORIZED);
        assert_eq!(get(fresh).await, StatusCode::OK);
        let credentials = json!({ "email": "ana@example.com", "password": "brand new one" });
        let signed_in = ask(&router, Method::POST, "/api/session", None, credentials).await.0;
        assert_eq!(signed_in, StatusCode::NO_CONTENT);

        assert_eq!(forget("ana@example.com").await, StatusCode::NO_CONTENT);
        let late = token(&inbox.try_recv().unwrap().1, "reset");
        sqlx::query("update email_link set expires_at = now() - interval '1 second'")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(reset(&late, "far too late").await.0, StatusCode::GONE);
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn changes_the_email_once_the_new_one_is_confirmed(pool: PgPool) {
        let (router, mut inbox) = mailing_router(pool.clone()).await;
        let ana = sign_up(&router, "ana@example.com").await.1;
        let account = async || -> (String, bool) {
            sqlx::query_as("select email, email_confirmed from users")
                .fetch_one(&pool)
                .await
                .unwrap()
        };
        let confirm = async |token: &str| {
            let uri = "/api/account/confirmation";
            ask(&router, Method::PUT, uri, None, json!({ "token": token })).await.0
        };
        assert_eq!(account().await, ("ana@example.com".to_owned(), false));
        let first = token(&inbox.recv().await.unwrap().1, "confirm");
        assert_eq!(confirm(&first).await, StatusCode::NO_CONTENT);
        assert_eq!(account().await, ("ana@example.com".to_owned(), true));

        let change = async |email: &str, current: &str| {
            let body = json!({ "name": "Ana", "email": email, "current": current });
            ask(&router, Method::PUT, "/api/account", ana.as_deref(), body).await.0
        };
        assert_eq!(change("ana@example.com", "").await, StatusCode::NO_CONTENT);
        assert_eq!(change("new@example.com", "a guess").await, StatusCode::UNAUTHORIZED);
        assert!(inbox.try_recv().is_err());
        assert_eq!(change("new@example.com", "long enough").await, StatusCode::ACCEPTED);
        assert_eq!(account().await.0, "ana@example.com");
        let (to, page) = inbox.recv().await.unwrap();
        assert_eq!(to, "new@example.com");
        assert_eq!(confirm(&token(&page, "confirm")).await, StatusCode::NO_CONTENT);
        assert_eq!(account().await, ("new@example.com".to_owned(), true));
        let (to, page) = inbox.recv().await.unwrap();
        assert_eq!(to, "ana@example.com");
        assert!(page.contains("mudou"));

        assert_eq!(change("other@example.com", "long enough").await, StatusCode::ACCEPTED);
        let pending = token(&inbox.recv().await.unwrap().1, "confirm");
        let password = json!({ "current": "long enough", "new": "even longer" });
        let uri = "/api/account/password";
        ask(&router, Method::PUT, uri, ana.as_deref(), password).await;
        assert_eq!(inbox.recv().await.unwrap().0, "new@example.com");
        assert_eq!(confirm(&pending).await, StatusCode::GONE, "a new password cancels it");
    }
}
