mod api;
mod b3;
mod bonuses;
mod companies;
mod crypto;
mod cvm;
mod fund_payouts;
mod fund_reports;
mod funds;
mod history;
mod indices;
mod issuers;
mod renames;
mod treasury;
mod updates;

use api::{Mailer, Oauth, Provider, Registration};
use sqlx::{PgPool, migrate::MigrateError, postgres::PgPoolOptions};
use std::{
    env, io,
    net::{IpAddr, Ipv4Addr},
    path::Path,
    process::ExitCode,
};
use tokio::net::TcpListener;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("DATABASE_URL must be set")]
    MissingDatabaseUrl,
    #[error("PORT must be a port number, not `{0}`")]
    InvalidPort(String),
    #[error("HOST must be an IP address, not `{0}`")]
    InvalidHost(String),
    #[error(
        "PUBLIC_URL must be set to send e-mails or to sign in with GitHub or Google, such as https://carcara.example.com"
    )]
    MissingPublicUrl,
    #[error("EMAIL_SENDER must be set to the address that Brevo verified")]
    MissingSender,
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

/// a setting that compose passes on empty when it is not set
fn setting(name: &str) -> Option<String> {
    env::var(name).ok().filter(|value| !value.is_empty())
}

/// without a key no e-mails are sent, and what depends on them is not offered
fn mailer() -> Result<Option<Mailer>, Error> {
    let Some(key) = setting("BREVO_API_KEY") else {
        return Ok(None);
    };
    let sender = setting("EMAIL_SENDER").ok_or(Error::MissingSender)?;
    let public_url = setting("PUBLIC_URL").ok_or(Error::MissingPublicUrl)?;

    Ok(Some(Mailer::new(key, sender, public_url)))
}

/// each provider is offered once both of its keys are set
fn oauth() -> Result<Oauth, Error> {
    let clients: Vec<_> = [
        (Provider::Github, "GITHUB_CLIENT_ID", "GITHUB_CLIENT_SECRET"),
        (Provider::Google, "GOOGLE_CLIENT_ID", "GOOGLE_CLIENT_SECRET"),
    ]
    .into_iter()
    .filter_map(|(provider, id, secret)| {
        Some(Registration::new(provider, setting(id)?, setting(secret)?))
    })
    .collect();
    let public_url = setting("PUBLIC_URL");
    if !clients.is_empty() && public_url.is_none() {
        return Err(Error::MissingPublicUrl);
    }

    Ok(Oauth { clients, public_url: public_url.unwrap_or_default() })
}

/// vercel runs many short-lived servers at once, which share the connections of one database
fn on_vercel() -> bool {
    env::var_os("VERCEL").is_some()
}

async fn connect() -> Result<PgPool, Error> {
    let url = env::var("DATABASE_URL").map_err(|_| Error::MissingDatabaseUrl)?;
    let connections = if on_vercel() {
        1
    } else {
        MAX_CONNECTIONS
    };

    PgPoolOptions::new()
        .max_connections(connections)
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
    let host = match env::var("HOST") {
        Ok(host) => host.parse().map_err(|_| Error::InvalidHost(host))?,
        Err(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
    };
    let open = env::var("OPEN_SIGN_UP").is_ok_and(|value| value == "true");
    let mut router = api::router(pool.clone(), open, oauth()?, mailer()?)
        .await
        .map_err(Error::FirstUser)?;
    // in development vite serves these
    if let Ok(directory) = env::var("WEB_DIR") {
        let page = ServeFile::new(Path::new(&directory).join("index.html"));
        router = router.fallback_service(ServeDir::new(directory).fallback(page));
    }
    let listener = TcpListener::bind((host, port)).await?;
    println!("listening on http://{}", listener.local_addr()?);

    if on_vercel() {
        return Ok(axum::serve(listener, router).await?);
    }

    tokio::select! {
        served = axum::serve(listener, router) => Ok(served?),
        never = updates::keep_running(&pool) => match never {},
    }
}
