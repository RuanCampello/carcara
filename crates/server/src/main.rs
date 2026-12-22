mod history;

use std::{env, path::Path};

use anyhow::{Context, bail};
use sqlx::PgPool;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let Some("load-history") = env::args().nth(1).as_deref() else {
        bail!("usage: carcara-server load-history");
    };

    let url = env::var("DATABASE_URL").context("DATABASE_URL must be set")?;
    let pool = PgPool::connect(&url).await?;
    sqlx::migrate!("../../migrations").run(&pool).await?;

    history::load(&pool, Path::new("data/cotahist")).await
}
