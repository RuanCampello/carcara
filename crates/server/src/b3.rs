use crate::history::{self, DownloadError};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Client, header::USER_AGENT};
use serde_json::Value;
use std::time::Duration;
use tokio::time;

const SITE: &str = "https://sistemaswebb3-listados.b3.com.br";
// b3 turns away clients that do not look like a browser
const BROWSER: &str = "Mozilla/5.0 (X11; Linux x86_64) Gecko/20100101 Firefox/140.0";
const PAUSE: Duration = Duration::from_secs(1);
// what the page that b3 sends along with a 403 says
const MAINTENANCE: &str = "manutenção programada";

/// asks one of the methods of b3's site, whose query goes encoded at the end of the path
/// an empty answer is retried, as b3 gives one both when failing and for what it does not list
pub async fn ask(client: &Client, method: &str, query: &Value) -> Result<String, DownloadError> {
    let url = format!("{SITE}/{method}/{}", STANDARD.encode(query.to_string()));

    history::with_retries(|| fetch(client, &url)).await
}

async fn fetch(client: &Client, url: &str) -> Result<String, DownloadError> {
    time::sleep(PAUSE).await;
    let response = client.get(url).header(USER_AGENT, BROWSER).send().await?;
    let refusal = response.error_for_status_ref().err();
    let answer = response.text().await?;

    match refusal {
        Some(_) if answer.contains(MAINTENANCE) => Err(DownloadError::Maintenance),
        Some(refusal) => Err(refusal.into()),
        None if answer.is_empty() => Err(DownloadError::Empty),
        None => Ok(answer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{Router, http::StatusCode, routing::get};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn tells_maintenance_from_other_refusals() {
        let router = Router::new()
            .route(
                "/down",
                get((
                    StatusCode::FORBIDDEN,
                    "Sistema indisponível devido à manutenção programada.",
                )),
            )
            .route("/refused", get((StatusCode::FORBIDDEN, "Forbidden")))
            .route("/empty", get(""))
            .route("/fine", get("{}"));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let site = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await });

        let client = history::client();
        let ask = async |path| fetch(&client, &format!("{site}/{path}")).await;
        assert!(matches!(ask("down").await, Err(DownloadError::Maintenance)));
        assert!(matches!(ask("refused").await, Err(DownloadError::Http(_))));
        assert!(matches!(ask("empty").await, Err(DownloadError::Empty)));
        assert_eq!(ask("fine").await.unwrap(), "{}");
    }
}
