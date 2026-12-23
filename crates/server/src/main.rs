mod api;
mod b3;
mod bonuses;
mod history;
mod indices;
mod issuers;
mod treasury;
mod updates;

use sqlx::{PgPool, migrate::MigrateError, postgres::PgPoolOptions};
use std::{env, io, net::Ipv4Addr, path::Path, process::ExitCode};
use tokio::net::TcpListener;

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("DATABASE_URL must be set")]
    MissingDatabaseUrl,
    #[error("PORT must be a port number, not `{0}`")]
    InvalidPort(String),
    #[error("unknown command `{0}`, expected `migrate`, `load-history`, `update` or none to serve")]
    UnknownCommand(String),
    #[error("could not connect to the database: {0}")]
    Connection(#[source] sqlx::Error),
    #[error("could not migrate the database: {0}")]
    Migration(#[from] MigrateError),
    #[error("could not prepare the first user, has `carcara-server migrate` been run? {0}")]
    FirstUser(#[source] sqlx::Error),
    #[error(transparent)]
    History(#[from] history::Error),
    #[error("some updates failed")]
    Update,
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
            Ok(history::load(&pool, Path::new(updates::COTAHIST)).await?)
        },
        Some("update") => {
            let pool = connect().await?;
            migrate(&pool).await?;
            updates::run(&pool).await.then_some(()).ok_or(Error::Update)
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
    let open = env::var("OPEN_SIGN_UP").is_ok_and(|value| value == "true");
    let router = api::router(pool.clone(), open).await.map_err(Error::FirstUser)?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
    println!("listening on http://{}", listener.local_addr()?);

    tokio::select! {
        served = axum::serve(listener, router) => Ok(served?),
        never = updates::keep_running(&pool) => match never {},
    }
}
