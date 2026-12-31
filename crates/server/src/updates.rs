use crate::{
    companies, crypto, fund_payouts, fund_reports, funds, history, indices, issuers, renames,
    treasury,
};
use sqlx::PgPool;
use std::{convert::Infallible, fmt::Display, path::Path, time::Duration};
use tokio::{sync::Notify, time};

pub const COTAHIST: &str = "data/cotahist";
const CVM: &str = "data/cvm";
const TREASURY: &str = "data/tesouro.csv";
const INTERVAL: Duration = Duration::from_secs(60 * 60);

/// asks for an update right away, for what was never traded before
pub static WAKE: Notify = Notify::const_new();

/// updates every hour for as long as the server runs, which also retries what failed
pub async fn keep_running(pool: &PgPool) -> Infallible {
    loop {
        run(pool).await;
        // either is a reason to go on
        let _ = time::timeout(INTERVAL, WAKE.notified()).await;
    }
}

/// brings everything from outside up to date, asking only for what is missing
/// one source that fails does not hold back the others, but makes this `false`
pub async fn run(pool: &PgPool) -> bool {
    let quotes = succeeded("quotes", history::update(pool, Path::new(COTAHIST)).await);
    let renames = succeeded("new tickers", renames::update(pool, Path::new(CVM)).await);
    let rates = succeeded("cdi and ipca", indices::update_rates(pool).await);
    let closes = succeeded("b3 indices", indices::update_closes(pool).await);
    let numbers = succeeded("ipca numbers", indices::update_ipca_numbers(pool).await);
    let treasury = succeeded("tesouro", treasury::update(pool, Path::new(TREASURY)).await);
    let coins = succeeded("crypto", crypto::update(pool).await);
    let companies = succeeded("companies", companies::update(pool, Path::new(CVM)).await);
    let funds = succeeded("funds", funds::update(pool, Path::new(CVM)).await);
    let issuers = succeeded("issuers", issuers::update(pool, Path::new(CVM)).await);
    let reports = succeeded("fund reports", fund_reports::update(pool, Path::new(CVM)).await);
    let payouts = succeeded("fund payouts", fund_payouts::update(pool, Path::new(CVM)).await);

    quotes
        && renames
        && rates
        && closes
        && numbers
        && treasury
        && coins
        && companies
        && issuers
        && funds
        && reports
        && payouts
}

fn succeeded<E: Display>(job: &str, result: Result<(), E>) -> bool {
    result.inspect_err(|error| eprintln!("{job}: {error}")).is_ok()
}
