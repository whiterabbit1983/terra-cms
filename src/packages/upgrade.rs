//! Stage the exact active set in a transaction. The first call always rolls back.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub(super) async fn run(
    actor: &str,
    digests: Vec<String>,
    approval: Option<String>,
    rollback: bool,
) -> Result<Value> {
    if !(1..=16).contains(&digests.len()) {
        return Err("Выберите от 1 до 16 обновлений.");
    }
    let mut catalog: BTreeMap<_, _> = if rollback {
        BTreeMap::new()
    } else {
        catalog::scan().await?.into_iter().collect()
    };
    let _guard = UPDATE.lock().await;
    let mut tx = db().0.begin().await.map_err(|_| "Storage error")?;
    let records =
        query_scalar::<_, String>("SELECT manifest FROM packages WHERE enabled=1 ORDER BY name")
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| "Storage error")?;
    let mut previous = BTreeMap::new();
    for raw in records {
        let package = decode(&raw)?;
        previous.insert(package.name, (package.version, crate::store::digest(&raw)));
    }
    let mut selected = BTreeSet::new();
    let mut plan = vec![];
    for key in digests {
        let (digest, pkg) = if rollback {
            let raw =
                query_scalar::<_, String>("SELECT manifest FROM previous_packages WHERE name=$1")
                    .bind(&key)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|_| "Нет предыдущей версии.")?;
            let pkg = decode(&raw)?;
            if pkg.name != key {
                return Err("Invalid backup manifest");
            }
            (crate::store::digest(&raw), pkg)
        } else {
            let pkg = catalog
                .remove(&key)
                .ok_or("Каталог изменился или выбран дубликат.")?;
            (key, pkg)
        };
        let name = pkg.name.clone();
        let (version, _) = previous
            .get(&name)
            .ok_or("Пакет должен быть установлен и включён.")?;
        if !selected.insert(name.clone())
            || !rollback
                && !semver::Version::parse(&pkg.version)
                    .unwrap()
                    .cmp_precedence(
                        &semver::Version::parse(version)
                            .map_err(|_| "Invalid installed version")?,
                    )
                    .is_gt()
        {
            return Err("Выберите по одной новой версии каждого пакета.");
        }
        plan.push(json!({"name":name,"from":version,"to":pkg.version,"digest":digest,"repository":pkg.repository,"requires":pkg.requires}));
        replace(&mut tx, pkg).await?;
        query("UPDATE packages SET enabled=1 WHERE name=$1")
            .bind(&name)
            .execute(&mut *tx)
            .await
            .map_err(|_| "Storage error")?;
    }
    let active = prepare(&mut tx).await?;
    let mut checked = BTreeSet::new();
    loop {
        let before = checked.len();
        for g in &active {
            if g.manifest.requires.keys().all(|n| checked.contains(n)) {
                checked.insert(g.manifest.name.clone());
            }
        }
        if checked.len() == active.len() {
            break;
        }
        if before == checked.len() {
            return Err("Циклическая зависимость.");
        }
    }
    let token = crate::store::digest(&json!([rollback, previous, plan]).to_string());
    let Some(approval) = approval else {
        tx.rollback().await.map_err(|_| "Storage error")?;
        return Ok(json!({"plan":plan,"approval":token}));
    };
    if token != approval {
        return Err("План обновления изменился.");
    }
    for item in &plan {
        let target = format!(
            "{} {}",
            item["name"].as_str().unwrap(),
            item["to"].as_str().unwrap()
        );
        crate::audit::record(
            &mut tx,
            actor,
            if rollback {
                "package.rollback_group"
            } else {
                "package.upgrade"
            },
            &target,
            0,
        )
        .await
        .map_err(|_| "Audit error")?;
    }
    crate::replica::bump(&mut tx)
        .await
        .map_err(|_| "Cache clock error")?;
    tx.commit().await.map_err(|_| "Storage error")?;
    activate(active);
    Ok(json!(true))
}
