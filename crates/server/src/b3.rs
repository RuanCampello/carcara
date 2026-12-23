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

/// asks one of the methods of b3's site, whose query goes encoded at the end of the path
/// an empty answer is retried, as b3 gives one both when failing and for what it does not list
pub async fn ask(client: &Client, method: &str, query: &Value) -> Result<String, DownloadError> {
    let url = format!("{SITE}/{method}/{}", STANDARD.encode(query.to_string()));

    history::with_retries(|| fetch(client, &url)).await
}

async fn fetch(client: &Client, url: &str) -> Result<String, DownloadError> {
    time::sleep(PAUSE).await;
    let response = client.get(url).header(USER_AGENT, BROWSER).send().await?;
    let answer = response.error_for_status()?.text().await?;

    (!answer.is_empty()).then_some(answer).ok_or(DownloadError::Empty)
}
