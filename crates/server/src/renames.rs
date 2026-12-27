use crate::{
    cvm::{self, Owners},
    history,
};
use chrono::NaiveDate;
use sqlx::PgPool;
use std::{collections::BTreeSet, path::Path};

/// an asset that started trading as another of its class stopped, at about the same price
/// it may be the same one under a new ticker, or have nothing to do with it
#[derive(Debug, Clone, sqlx::FromRow)]
struct Succession {
    old_id: i64,
    old_ticker: String,
    old_name: String,
    /// the last day of the old ticker
    until: NaiveDate,
    new_id: i64,
    new_ticker: String,
    new_name: String,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Owners(#[from] cvm::Error),
}

/// changes that neither CVM's forms nor the names at B3 tell, mostly from before the forms had tickers
const KNOWN: [(&str, &str); 36] = [
    ("A1NT34", "E1LV34"),
    ("ABNB3", "VLID3"),
    ("ABRE3", "SEDU3"),
    ("BBPO11", "TVRI11"),
    ("BPNM4", "BPAN4"),
    ("BRIN3", "APER3"),
    ("BRTO3", "OIBR3"),
    ("BRTO4", "OIBR4"),
    ("CELP3", "EQPA3"),
    ("CELP5", "EQPA5"),
    ("CELP7", "EQPA7"),
    ("CSBC11", "HGCR11"),
    ("CVBI11", "PCIP11"),
    ("DROG3", "RADL3"),
    ("ECOD3", "VAGR3"),
    ("GVFF11", "FOFT11"),
    ("HRTP3", "PRIO3"),
    ("IMCH3", "MEAL3"),
    ("KROT3", "COGN3"),
    ("LLXL3", "PRML3"),
    ("MALL11", "PMLL11"),
    ("MARI3", "AMAR3"),
    ("MPXE3", "ENEV3"),
    ("MRFG3", "MBRF3"),
    ("NINJ3", "REAG3"),
    ("OHLB3", "ARTR3"),
    ("PARC3", "WIZS3"),
    ("RNAR3", "FRTA3"),
    ("RUMO3", "RAIL3"),
    ("TBLE3", "EGIE3"),
    ("TIMP3", "TIMS3"),
    ("TLPP3", "VIVT3"),
    ("TLPP4", "VIVT4"),
    ("VAGR3", "TESA3"),
    ("FBOK34", "M1TA34"),
    ("SMLE3", "SMLS3"),
];

/// makes one asset out of what changed tickers, keeping CVM's files in `directory`
pub async fn update(pool: &PgPool, directory: &Path) -> Result<(), Error> {
    let successions = successions(pool).await?;
    if successions.is_empty() {
        return Ok(());
    }
    let client = history::client();
    let mut owners = cvm::company_owners(&client, directory).await?;
    for (code, funds) in cvm::fund_owners(&client, directory).await? {
        owners.entry(code).or_default().extend(funds);
    }

    for rename in proven(successions, &owners) {
        merge(pool, &rename).await?;
        println!("{} is now {}", rename.old_ticker, rename.new_ticker);
    }

    Ok(())
}

/// from the oldest, and from the closest in days and price for each
async fn successions(pool: &PgPool) -> sqlx::Result<Vec<Succession>> {
    sqlx::query_as(
        "with span as materialized (
            select id, class, ticker, name, first.quoted_on as since, first.close as opened,
                last.quoted_on as until, last.close as closed
            from asset
            join lateral (
                select quoted_on, close from quote where asset_id = id order by quoted_on limit 1
            ) first on true
            join lateral (
                select quoted_on, close from quote where asset_id = id order by quoted_on desc limit 1
            ) last on true
            where user_id is null and ticker is not null and class <> 'crypto' and first.close > 0 and last.close > 0
        )
        select old.id as old_id, old.ticker as old_ticker, old.name as old_name, old.until,
            new.id as new_id, new.ticker as new_ticker, new.name as new_name
        from span old
        join span new on new.class = old.class
            and substr(new.ticker, 5) = substr(old.ticker, 5)
            and new.since between old.until + 1 and old.until + 7
            and new.opened / old.closed between 0.85 and 1.18
        order by old.until, new.since, abs(ln(new.opened / old.closed))",
    )
    .fetch_all(pool)
    .await
}

/// each asset takes over from one other at most
fn proven(successions: Vec<Succession>, owners: &Owners) -> Vec<Succession> {
    let mut ended = BTreeSet::new();
    let mut started = BTreeSet::new();

    successions
        .into_iter()
        .filter(|succession| succession.is_proven(owners))
        .filter(|succession| {
            let is_free =
                !ended.contains(&succession.old_id) && !started.contains(&succession.new_id);
            if is_free {
                ended.insert(succession.old_id);
                started.insert(succession.new_id);
            }
            is_free
        })
        .collect()
}

/// moves everything about the old asset to the new one
async fn merge(pool: &PgPool, rename: &Succession) -> sqlx::Result<()> {
    let mut transaction = pool.begin().await?;

    for statement in [
        // what both have is the same event told twice
        "delete from payout using payout as kept
        where payout.asset_id = $1 and kept.asset_id = $2
            and (kept.kind, kept.record_date) = (payout.kind, payout.record_date)",
        "update corporate_event_detail as detail set event_id = kept.id
        from corporate_event as event
        join corporate_event as kept on (kept.kind, kept.ex_date) = (event.kind, event.ex_date)
        where event.id = detail.event_id and event.asset_id = $1 and kept.asset_id = $2
            and not exists (
                select from corporate_event_detail as other
                where other.event_id = kept.id and other.user_id = detail.user_id
            )",
        "delete from corporate_event as event using corporate_event as kept
        where event.asset_id = $1 and kept.asset_id = $2
            and (kept.kind, kept.ex_date) = (event.kind, event.ex_date)",
        "delete from answer using answer as kept
        where answer.asset_id = $1 and kept.asset_id = $2
            and (kept.criterion_id, kept.answered_on) = (answer.criterion_id, answer.answered_on)",
        "update quote set asset_id = $2 where asset_id = $1",
        "update payout set asset_id = $2 where asset_id = $1",
        "update corporate_event set asset_id = $2 where asset_id = $1",
        "delete from allotment using allotment as kept
        where allotment.asset_id = $1 and kept.asset_id = $2
            and (kept.kind, kept.ex_date) = (allotment.kind, allotment.ex_date)",
        "update allotment set asset_id = $2 where asset_id = $1",
        "update answer set asset_id = $2 where asset_id = $1",
        "update income set asset_id = $2 where asset_id = $1",
        // imported trades are recognised by the asset
        "update trade set asset_id = $2,
            fingerprint = regexp_replace(fingerprint, '^b3 ' || $1 || ' ', 'b3 ' || $2 || ' ')
        where asset_id = $1",
        "update former_ticker set asset_id = $2 where asset_id = $1",
    ] {
        sqlx::query(statement)
            .bind(rename.old_id)
            .bind(rename.new_id)
            .execute(&mut *transaction)
            .await?;
    }
    sqlx::query("insert into former_ticker (ticker, until, asset_id) values ($1, $2, $3)")
        .bind(&rename.old_ticker)
        .bind(rename.until)
        .bind(rename.new_id)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("delete from asset where id = $1")
        .bind(rename.old_id)
        .execute(&mut *transaction)
        .await?;

    transaction.commit().await
}

impl Succession {
    /// by who is behind both or, when CVM does not tell, by B3 having already given the old
    /// ticker its new name, as an asset may also take the name of another that joined it
    fn is_proven(&self, owners: &Owners) -> bool {
        let owners_of = |ticker: &str| ticker.get(..4).and_then(|code| owners.get(code));

        KNOWN.contains(&(&self.old_ticker, &self.new_ticker))
            || match (owners_of(&self.old_ticker), owners_of(&self.new_ticker)) {
                (Some(old), Some(new)) => !old.is_disjoint(new),
                _ => self.old_name == self.new_name,
            }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn succession(old: (i64, &str, &str), new: (i64, &str, &str)) -> Succession {
        Succession {
            old_id: old.0,
            old_ticker: old.1.into(),
            old_name: old.2.into(),
            until: "2025-11-07".parse().unwrap(),
            new_id: new.0,
            new_ticker: new.1.into(),
            new_name: new.2.into(),
        }
    }

    #[test]
    fn only_takes_proven_changes() {
        let owners = [("ELET", "1"), ("AXIA", "1"), ("BRFS", "2"), ("MBRF", "3")]
            .map(|(code, company)| (code.to_owned(), BTreeSet::from([company.to_owned()])))
            .into();
        let successions = vec![
            succession((1, "ELET3", "ELETROBRAS"), (2, "AXIA3", "AXIA ENERGIA")),
            succession((3, "BRFS3", "BRF SA"), (4, "MBRF3", "MARFRIG")),
            succession((5, "MRFG3", "MARFRIG"), (4, "MBRF3", "MARFRIG")),
            succession((6, "HSRE11", "FII BTRU"), (7, "BTRU11", "FII BTRU")),
            succession((6, "HSRE11", "FII BTRU"), (8, "BTRV11", "FII BTRU")),
            succession((11, "BRFS3", "MBRF"), (12, "MBRF3", "MBRF")),
            succession((9, "KROT3", "KROTON"), (10, "COGN3", "COGNA ON")),
        ];

        let taken: Vec<_> = proven(successions, &owners)
            .into_iter()
            .map(|rename| (rename.old_ticker, rename.new_ticker))
            .collect();
        let expected =
            [("ELET3", "AXIA3"), ("MRFG3", "MBRF3"), ("HSRE11", "BTRU11"), ("KROT3", "COGN3")];
        assert_eq!(taken, expected.map(|(old, new)| (old.to_owned(), new.to_owned())));
    }

    #[sqlx::test(migrations = "../../migrations")]
    async fn moves_everything_to_the_new_asset(pool: PgPool) {
        sqlx::raw_sql(
            "insert into users (name, email, password_hash) values ('a', 'a', '');
            insert into asset (class, ticker, name) values
                ('stock', 'ELET3', 'ELETROBRAS'), ('stock', 'AXIA3', 'AXIA'), ('stock', 'AXIA6', 'AXIA');
            insert into quote values
                (1, '2025-11-06', 58), (1, '2025-11-07', 59), (2, '2025-11-10', 60), (3, '2025-11-10', 60);
            insert into payout (asset_id, kind, record_date, per_unit) values
                (1, 'dividend', '2025-05-01', 1), (1, 'dividend', '2025-08-01', 1),
                (2, 'dividend', '2025-08-01', 1.000001);
            insert into corporate_event (asset_id, kind, ex_date, numerator, denominator) values
                (1, 'split', '2025-02-03', 2, 1), (2, 'split', '2025-02-03', 2, 1);
            insert into corporate_event_detail (user_id, event_id, auctioned) values (1, 1, 5);
            insert into trade (user_id, asset_id, side, traded_on, quantity, price, fingerprint)
                values (1, 1, 'buy', '2025-01-02', 10, 50, 'b3 1 2025-01-02 buy 10 50 1');",
        )
        .execute(&pool)
        .await
        .unwrap();

        let found = successions(&pool).await.unwrap();
        assert_eq!(found.len(), 1, "{found:?}");
        merge(&pool, &found[0]).await.unwrap();

        let count = async |query: &'static str| -> i64 {
            sqlx::query_scalar(query).fetch_one(&pool).await.unwrap()
        };
        assert_eq!(count("select count(*) from asset where ticker = 'ELET3'").await, 0);
        assert_eq!(count("select count(*) from quote where asset_id = 2").await, 3);
        assert_eq!(count("select count(*) from payout where asset_id = 2").await, 2);
        assert_eq!(count("select event_id from corporate_event_detail").await, 2);
        assert_eq!(count("select asset_id from former_ticker where ticker = 'ELET3'").await, 2);
        let fingerprint: String =
            sqlx::query_scalar("select fingerprint from trade where asset_id = 2")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(fingerprint, "b3 2 2025-01-02 buy 10 50 1");
        assert!(successions(&pool).await.unwrap().is_empty());
    }
}
