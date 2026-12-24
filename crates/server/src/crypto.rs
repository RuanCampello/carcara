use crate::history::{self, DownloadError};
use carcara_importers::mercado_bitcoin;
use chrono::{Days, NaiveDate, NaiveTime, Utc};
use rust_decimal::Decimal;
use sqlx::PgPool;
use std::{
    collections::BTreeMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{sync::Mutex, time};

type Prices = Arc<BTreeMap<String, Decimal>>;

/// what each coin is worth right now, asked for at most once a minute no matter by how many
#[derive(Default)]
pub struct LivePrices(Mutex<Option<(Instant, Prices)>>);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("could not download the {ticker} closes: {source}")]
    Download { ticker: &'static str, source: DownloadError },
    #[error("could not read the {ticker} closes: {source}")]
    Answer { ticker: &'static str, source: serde_json::Error },
}

const SOURCE: &str = "https://api.mercadobitcoin.net/api/v4";
/// the source takes one request a second
const PAUSE: Duration = Duration::from_secs(1);
const LIVE_FOR: Duration = Duration::from_secs(60);
/// a page would rather show the last close than wait any longer
const PATIENCE: Duration = Duration::from_secs(3);
/// before anything traded at the source
const FIRST_DAY: NaiveDate = NaiveDate::from_ymd_opt(2013, 1, 1).expect("valid date");
const COINS: [(&str, &str); 20] = [
    ("BTC", "Bitcoin"),
    ("ETH", "Ethereum"),
    ("USDT", "Tether"),
    ("XRP", "XRP"),
    ("SOL", "Solana"),
    ("USDC", "USD Coin"),
    ("TRX", "Tron"),
    ("DOGE", "Dogecoin"),
    ("ADA", "Cardano"),
    ("LINK", "Chainlink"),
    ("XLM", "Stellar"),
    ("BCH", "Bitcoin Cash"),
    ("SUI", "Sui"),
    ("AVAX", "Avalanche"),
    ("LTC", "Litecoin"),
    ("UNI", "Uniswap"),
    ("AAVE", "Aave"),
    ("NEAR", "Near"),
    ("HBAR", "Hedera"),
    ("PAXG", "PAX Gold"),
];

/// stores the closes of each coin since the latest stored one, whose days end at midnight in UTC
pub async fn update(pool: &PgPool) -> Result<(), Error> {
    let (tickers, names): (Vec<_>, Vec<_>) = COINS.into_iter().unzip();
    sqlx::query(
        "insert into asset (class, ticker, name)
        select 'crypto', * from unnest($1::text[], $2::text[])
        on conflict (ticker) do nothing",
    )
    .bind(tickers)
    .bind(names)
    .execute(pool)
    .await?;

    let client = history::client();
    let yesterday = Utc::now().date_naive() - Days::new(1);
    let mut added = 0;

    for (ticker, _) in COINS {
        let latest: Option<NaiveDate> = sqlx::query_scalar(
            "select max(quoted_on) from quote join asset on id = asset_id where ticker = $1",
        )
        .bind(ticker)
        .fetch_one(pool)
        .await?;
        let from = latest.map_or(FIRST_DAY, |latest| latest + Days::new(1));
        if from > yesterday {
            continue;
        }

        let url = format!(
            "{SOURCE}/candles?symbol={ticker}-BRL&resolution=1d&from={}&to={}",
            midnight(from),
            midnight(yesterday),
        );
        time::sleep(PAUSE).await;
        let answer = history::with_retries(async || {
            Ok(client.get(&url).send().await?.error_for_status()?.text().await?)
        })
        .await
        .map_err(|source| Error::Download { ticker, source })?;
        let closes = mercado_bitcoin::closes(&answer)
            .map_err(|source| Error::Answer { ticker, source })?
            .into_iter()
            .filter(|close| (from..=yesterday).contains(&close.on));
        let (days, values): (Vec<_>, Vec<_>) = closes.map(|close| (close.on, close.value)).unzip();

        added += sqlx::query(
            "insert into quote (asset_id, quoted_on, close)
            select id, day, value
            from asset, unnest($2::date[], $3::numeric[]) as closes (day, value)
            where ticker = $1
            on conflict do nothing",
        )
        .bind(ticker)
        .bind(days)
        .bind(values)
        .execute(pool)
        .await?
        .rows_affected();
    }
    println!("crypto: {added} closes added");

    Ok(())
}

fn midnight(day: NaiveDate) -> i64 {
    day.and_time(NaiveTime::MIN).and_utc().timestamp()
}

async fn ask() -> Prices {
    let pairs = COINS.map(|(ticker, _)| format!("{ticker}-BRL")).join(",");
    let request = history::client().get(format!("{SOURCE}/tickers?symbols={pairs}"));
    let answer = async { request.timeout(PATIENCE).send().await?.error_for_status()?.text().await };

    match answer.await.map(|answer| mercado_bitcoin::prices(&answer)) {
        Ok(Ok(prices)) => return Arc::new(prices),
        Ok(Err(error)) => eprintln!("live prices: {error}"),
        Err(error) => eprintln!("live prices: {error}"),
    }

    Prices::default()
}

impl LivePrices {
    /// leaves out what could not be asked for, which is tried again only after a minute as well
    pub async fn get(&self) -> Prices {
        self.get_or(ask).await
    }

    async fn get_or(&self, ask: impl AsyncFnOnce() -> Prices) -> Prices {
        // held while asking, so that whoever comes in the meantime gets the same answer
        let mut kept = self.0.lock().await;
        if let Some((asked_at, prices)) = &*kept
            && asked_at.elapsed() < LIVE_FOR
        {
            return prices.clone();
        }
        let prices = ask().await;
        *kept = Some((Instant::now(), prices.clone()));

        prices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn asks_once_for_everyone_in_the_same_minute() {
        let live = LivePrices::default();
        let bitcoin = Prices::new(BTreeMap::from([("BTC".to_owned(), Decimal::TEN)]));

        assert_eq!(live.get_or(async || bitcoin.clone()).await, bitcoin);
        assert_eq!(live.get_or(async || unreachable!()).await, bitcoin);
    }

    #[tokio::test]
    async fn asks_again_after_a_minute() {
        let long_ago = Instant::now().checked_sub(LIVE_FOR).unwrap();
        let live = LivePrices(Mutex::new(Some((long_ago, Prices::default()))));
        let bitcoin = Prices::new(BTreeMap::from([("BTC".to_owned(), Decimal::TEN)]));

        assert_eq!(live.get_or(async || bitcoin.clone()).await, bitcoin);
    }
}
