//! Transactional commit notifications. Only the single writer dispatches them.
use crate::{audit, db, packages, site};
use serde_json::json;
use sqlx::{AnyConnection, AnyPool, Result, query, query_as};

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS deliveries(id TEXT PRIMARY KEY,revision BIGINT NOT NULL,recipient TEXT NOT NULL,pin TEXT NOT NULL,body TEXT NOT NULL,due BIGINT NOT NULL,attempts BIGINT NOT NULL,state TEXT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS delivery_due ON deliveries(state,due)")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn enqueue(
    conn: &mut AnyConnection,
    revision: u64,
    changes: &[(&str, String)],
) -> Result<()> {
    let recipients = packages::listeners();
    if recipients.is_empty() {
        return Ok(());
    }
    let mut counts = std::collections::BTreeMap::new();
    for (event, _) in changes {
        *counts.entry(event).or_insert(0u64) += 1;
    }
    let now = site::now() as i64;
    for (recipient, pin) in recipients {
        let id = format!("{:032x}", rand::random::<u128>());
        let body = json!({"id":id,"version":revision,"ts":now,"changes":counts}).to_string();
        query("INSERT INTO deliveries(id,revision,recipient,pin,body,due,attempts,state) VALUES($1,$2,$3,$4,$5,$6,0,'queued')")
        .bind(id).bind(revision as i64).bind(recipient).bind(pin).bind(body).bind(now).execute(&mut *conn).await?;
    }
    Ok(())
}

async fn tick() -> Result<bool> {
    let now = site::now() as i64;
    let Some((id,v,name,pin,body))=query_as::<_,(String,i64,String,String,String)>("SELECT id,revision,recipient,pin,body FROM deliveries WHERE state='queued' AND due<=$1 AND revision<=$2 ORDER BY revision,id LIMIT 1").bind(now).bind(site().version as i64).fetch_optional(&db().0).await? else{return Ok(false)};
    let ok = packages::notify(&name, &pin, &body);
    let mut tx = db().0.begin().await?;
    if ok {
        query("DELETE FROM deliveries WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    } else {
        query("UPDATE deliveries SET state='failed',attempts=1 WHERE id=$1")
            .bind(&id)
            .execute(&mut *tx)
            .await?;
    }
    audit::record(
        &mut tx,
        "system",
        if ok {
            "delivery.done"
        } else {
            "delivery.failed"
        },
        &format!("{name} {id}"),
        v as u64,
    )
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn worker() {
    loop {
        match tick().await {
            Ok(true) => continue,
            Ok(false) => {}
            Err(_) => eprintln!("Delivery queue unavailable"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
}
