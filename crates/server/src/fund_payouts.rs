use crate::{
    cvm::{self, Owners},
    history::{self, DownloadError},
};
use carcara_importers::fund_notices::{self, Notice};
use futures_util::{StreamExt, future, stream};
use reqwest::Client;
use sqlx::PgPool;
use std::{
    collections::BTreeSet,
    path::Path,
    time::{Duration, Instant},
};
use tokio::time;

/// a fund that still lacks its old payouts, with every ticker it had
#[derive(sqlx::FromRow)]
struct Fund {
    asset_id: i64,
    ticker: String,
    tickers: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Owners(#[from] cvm::Error),
    #[error("could not check {0} funds")]
    Unchecked(usize),
}

/// why the notices of one fund could not be read
#[derive(Debug, thiserror::Error)]
enum CheckError {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Download(#[from] DownloadError),
    #[error(transparent)]
    Notices(#[from] fund_notices::Error),
}

const SITE: &str = "https://fnet.bmfbovespa.com.br/fnet/publico";
/// the structured notices of income and amortisation
const NOTICES: &str = "idCategoriaDocumento=14&idTipoDocumento=41&idEspecieDocumento=0";
const PAGE_SIZE: usize = 100;
const PAUSE: Duration = Duration::from_millis(250);
/// each fund takes about a minute, and what is left waits for the next update
const TIME: Duration = Duration::from_secs(10 * 60);
/// how many funds are asked about at the same time
const AT_ONCE: usize = 3;

/// stores what the funds have paid since their first notices, once for each fund and the ones that
/// the users trade first, as B3 only tells the last 12 months along with everything else
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let funds: Vec<Fund> = sqlx::query_as(
        "select asset.id as asset_id, ticker,
            ticker || array(
                select former_ticker.ticker from former_ticker where asset_id = asset.id
            ) as tickers
        from asset
        join issuer on code = left(ticker, 4) and not has_old_payouts
        left join lateral (
            select sum(volume) as volume from quote
            where asset_id = asset.id and quoted_on > current_date - 30
        ) traded on true
        where user_id is null and class = 'fii'
            and (id in (select asset_id from trade) or volume > 0)
        order by id not in (select asset_id from trade), volume desc nulls last, ticker",
    )
    .fetch_all(pool)
    .await?;
    if funds.is_empty() {
        return Ok(());
    }

    let client = history::client();
    let owners = cvm::fund_owners(&client, directory).await?;
    let started = Instant::now();
    let mut unchecked = 0;
    let mut checks = stream::iter(funds)
        .take_while(|_| future::ready(started.elapsed() < TIME))
        .map(|fund| {
            let (client, owners) = (&client, &owners);
            async move { (fund.check(pool, client, owners).await, fund.ticker) }
        })
        .buffer_unordered(AT_ONCE);
    while let Some((checked, ticker)) = checks.next().await {
        match checked {
            Ok(added) => println!("{ticker}: {added} old payouts added"),
            Err(error) => {
                eprintln!("{ticker}: {error}, skipped");
                unchecked += 1;
            },
        }
    }

    if unchecked > 0 {
        Err(Error::Unchecked(unchecked))
    } else {
        Ok(())
    }
}

impl Fund {
    async fn check(
        &self,
        pool: &PgPool,
        client: &Client,
        owners: &Owners,
    ) -> Result<u64, CheckError> {
        let companies: BTreeSet<_> = self
            .tickers
            .iter()
            .filter_map(|ticker| owners.get(ticker.get(..4)?))
            .flatten()
            .collect();
        let mut notices = Vec::new();
        for company in companies {
            notices.extend(download(client, company).await?);
        }
        notices.retain(|notice| self.tickers.contains(&notice.ticker));

        Ok(self.store(pool, &notices).await?)
    }

    /// leaves the days that are already known as they are
    async fn store(&self, pool: &PgPool, notices: &[Notice]) -> sqlx::Result<u64> {
        let mut transaction = pool.begin().await?;
        let added = sqlx::query(
            "insert into payout (asset_id, kind, record_date, pay_date, per_unit)
            select $1, 'fii_income', record_date, pay_date, per_unit
            from unnest($2::date[], $3::date[], $4::numeric[])
                as notice (record_date, pay_date, per_unit)
            where not exists (
                select from payout
                where asset_id = $1 and kind = 'fii_income'
                    and payout.record_date = notice.record_date
            )
            on conflict do nothing",
        )
        .bind(self.asset_id)
        .bind(notices.iter().map(|notice| notice.record_date).collect::<Vec<_>>())
        .bind(notices.iter().map(|notice| notice.pay_date).collect::<Vec<_>>())
        .bind(notices.iter().map(|notice| notice.per_unit).collect::<Vec<_>>())
        .execute(&mut *transaction)
        .await?
        .rows_affected();
        sqlx::query("update issuer set has_old_payouts = true where code = left($1, 4)")
            .bind(&self.ticker)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await?;

        Ok(added)
    }
}

/// every notice in force of a fund, given its CNPJ
async fn download(client: &Client, cnpj: &str) -> Result<Vec<Notice>, CheckError> {
    let cnpj: String = cnpj.chars().filter(char::is_ascii_digit).collect();
    let mut ids = Vec::new();
    let mut start = 0;
    loop {
        let url = format!(
            "{SITE}/pesquisarGerenciadorDocumentosDados?d=0&s={start}&l={PAGE_SIZE}\
            &o%5B0%5D%5BdataEntrega%5D=desc&cnpjFundo={cnpj}&{NOTICES}"
        );
        let page = fund_notices::page(&fetch(client, &url).await?)?;
        ids.extend(page.ids);
        start += PAGE_SIZE;
        if start >= page.total {
            break;
        }
    }

    let mut notices = Vec::new();
    for id in ids {
        let document = fetch(client, &format!("{SITE}/downloadDocumento?id={id}")).await?;
        match fund_notices::notices(&document) {
            Ok(found) => notices.extend(found),
            Err(error) => eprintln!("notice {id}: {error}, skipped"),
        }
    }

    Ok(notices)
}

async fn fetch(client: &Client, url: &str) -> Result<String, DownloadError> {
    history::with_retries(|| async {
        time::sleep(PAUSE).await;
        Ok(client.get(url).send().await?.error_for_status()?.text().await?)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[sqlx::test(migrations = "../../migrations")]
    async fn keeps_what_b3_already_told(pool: PgPool) {
        sqlx::raw_sql(
            "insert into asset (class, ticker, name) values ('fii', 'HGLG11', 'FII HGLG');
            insert into issuer (code, checked_at) values ('HGLG', now());
            insert into payout (asset_id, kind, record_date, pay_date, per_unit)
                values (1, 'fii_income', '2026-01-30', '2026-02-13', 1.1);",
        )
        .execute(&pool)
        .await
        .unwrap();
        let notice = |record_date: &str, per_unit: i64| Notice {
            ticker: "HGLG11".to_owned(),
            record_date: record_date.parse().unwrap(),
            pay_date: "2026-02-14".parse().unwrap(),
            per_unit: per_unit.into(),
        };
        let fund = Fund {
            asset_id: 1,
            ticker: "HGLG11".to_owned(),
            tickers: vec!["HGLG11".to_owned()],
        };

        // two payouts of one day are told apart by their value
        let notices = [notice("2026-01-30", 1), notice("2019-01-31", 1), notice("2019-01-31", 2)];
        assert_eq!(fund.store(&pool, &notices).await.unwrap(), 2);

        let is_done: bool = sqlx::query_scalar("select has_old_payouts from issuer")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(is_done);
    }
}
