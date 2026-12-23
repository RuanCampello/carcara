mod assets;
mod positions;
mod trades;

use axum::{
    Json, Router,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use carcara_core::position::Oversold;
use serde_json::json;
use sqlx::PgPool;

/// what every route needs: the database and whose data to use
#[derive(Clone)]
struct Api {
    db: PgPool,
    user_id: i64,
}

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    InvalidTrade(#[from] trades::InvalidTrade),
    #[error("asset {0} does not exist")]
    UnknownAsset(i64),
    #[error(transparent)]
    Oversold(#[from] Oversold),
    /// trades are checked before they are stored, so this is a bug or a later correction
    #[error("the stored trades of asset {asset_id} do not add up: {source}")]
    Inconsistent { asset_id: i64, source: Oversold },
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

type Result<T> = std::result::Result<T, Error>;

pub async fn router(pool: PgPool) -> sqlx::Result<Router> {
    let user_id = local_user(&pool).await?;

    Ok(Router::new()
        .route("/api/assets", get(assets::search))
        .route("/api/trades", post(trades::create))
        .route("/api/positions", get(positions::list))
        .with_state(Api { db: pool, user_id }))
}

/// everything belongs to this user until there is a login its empty password hash matches no password
async fn local_user(pool: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "insert into users (name, email, password_hash)
        values ('Local', 'local', '')
        on conflict (email) do update set email = excluded.email
        returning id",
    )
    .fetch_one(pool)
    .await
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::InvalidTrade(_) | Self::UnknownAsset(_) | Self::Oversold(_) => {
                (StatusCode::UNPROCESSABLE_ENTITY, self.to_string())
            },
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
        http::{Request, header::CONTENT_TYPE},
    };
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    async fn send(router: &Router, request: Request<Body>) -> (StatusCode, Value) {
        let response = router.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&body).unwrap())
    }

    async fn fetch(router: &Router, uri: &str) -> Value {
        let (status, body) = send(router, Request::get(uri).body(Body::empty()).unwrap()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        body
    }

    async fn trade(router: &Router, trade: Value) -> (StatusCode, Value) {
        let request = Request::post("/api/trades")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(trade.to_string()))
            .unwrap();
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
        let hglg11 = asset(&pool, "HGLG11", "FII CSHG LOG").await;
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
            json!({ "asset_id": hglg11, "side": "buy", "traded_on": "2026-01-05",
                "quantity": "3", "price": "150.5" }),
        ] {
            let (status, body) = trade(&router, new).await;
            assert_eq!(status, StatusCode::CREATED, "{body}");
        }

        assert_eq!(
            fetch(&router, "/api/positions").await,
            json!([
                {
                    "asset": { "id": hglg11, "ticker": "HGLG11", "name": "FII CSHG LOG", "class": "stock" },
                    "quantity": "3", "average_price": "150.5", "cost": "451.5",
                    "last_close": null, "value": null, "gain": null,
                },
                {
                    "asset": { "id": petr4, "ticker": "PETR4", "name": "PETROBRAS", "class": "stock" },
                    "quantity": "150", "average_price": "5.025", "cost": "753.75",
                    "last_close": { "price": "6.5", "on": "2026-03-03" },
                    "value": "975", "gain": "221.25",
                },
            ])
        );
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
            ("BRST3", "BRISANET"),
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
            ("xqj", &[]),
        ] {
            let found = fetch(&router, &format!("/api/assets?query={query}")).await;
            let tickers: Vec<_> =
                found.as_array().unwrap().iter().map(|asset| &asset["ticker"]).collect();
            assert_eq!(tickers, expected, "{query}");
        }
        fetch(&router, &format!("/api/assets?query={}", "a".repeat(300))).await;
    }
}
