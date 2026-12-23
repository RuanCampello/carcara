mod api;
mod b3;
mod bonuses;
mod history;
mod indices;
mod payouts;
mod splits;

use sqlx::{PgPool, migrate::MigrateError, postgres::PgPoolOptions};
use std::{env, io, net::Ipv4Addr, path::Path, process::ExitCode};
use tokio::net::TcpListener;

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("DATABASE_URL must be set")]
    MissingDatabaseUrl,
    #[error("PORT must be a port number, not `{0}`")]
    InvalidPort(String),
    #[error(
        "unknown command `{0}`, expected `migrate`, `load-history`, `update-quotes`, `update-splits`, `update-payouts`, `update-indices` or none to serve"
    )]
    UnknownCommand(String),
    #[error("could not connect to the database: {0}")]
    Connection(#[source] sqlx::Error),
    #[error("could not migrate the database: {0}")]
    Migration(#[from] MigrateError),
    #[error("could not prepare the local user, has `carcara-server migrate` been run? {0}")]
    LocalUser(#[source] sqlx::Error),
    #[error(transparent)]
    History(#[from] history::Error),
    #[error(transparent)]
    Splits(#[from] splits::Error),
    #[error(transparent)]
    Indices(#[from] indices::Error),
    #[error(transparent)]
    Payouts(#[from] payouts::Error),
    #[error("could not serve: {0}")]
    Serve(#[from] io::Error),
}

const DEFAULT_PORT: u16 = 3000;
const MAX_CONNECTIONS: u32 = 5;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        },
    }
}

async fn run() -> Result<(), Error> {
    match env::args().nth(1).as_deref() {
        None => serve(connect().await?).await,
        Some("migrate") => migrate(&connect().await?).await,
        Some("load-history") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            Ok(history::load(&pool, Path::new("data/cotahist")).await?)
        },
        Some("update-quotes") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            Ok(history::update(&pool, Path::new("data/cotahist")).await?)
        },
        Some("update-splits") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            Ok(splits::update(&pool, Path::new("data/cvm")).await?)
        },
        Some("update-indices") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            Ok(indices::update(&pool).await?)
        },
        Some("update-payouts") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            Ok(payouts::update(&pool).await?)
        },
        Some(command) => Err(Error::UnknownCommand(command.to_owned())),
    }
}

async fn connect() -> Result<PgPool, Error> {
    let url = env::var("DATABASE_URL").map_err(|_| Error::MissingDatabaseUrl)?;

    PgPoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        .connect(&url)
        .await
        .map_err(Error::Connection)
}

async fn migrate(pool: &PgPool) -> Result<(), Error> {
    Ok(sqlx::migrate!("../../migrations").run(pool).await?)
}

async fn serve(pool: PgPool) -> Result<(), Error> {
    let port = match env::var("PORT") {
        Ok(port) => port.parse().map_err(|_| Error::InvalidPort(port))?,
        Err(_) => DEFAULT_PORT,
    };
    let router = api::router(pool).await.map_err(Error::LocalUser)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("listening on http://{}", listener.local_addr()?);

    Ok(axum::serve(listener, router).await?)
}
