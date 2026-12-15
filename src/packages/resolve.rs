//! Plan a new installation without upgrading or enabling already-installed code.
use super::{
    Package, Result, UPDATE, Value, activate, catalog, db, decode, json, prepare, replace,
};
use semver::{Version, VersionReq};
use std::collections::{BTreeMap, BTreeSet};

type Entries = Vec<(String, Package)>;

fn search(
    entries: &Entries,
    chosen: &mut BTreeMap<String, usize>,
    existing: &BTreeSet<String>,
    budget: &mut usize,
) -> bool {
    if *budget == 0 || chosen.len() > 16 {
        return false;
    }
    *budget -= 1;
    let mut missing = None;
    for &index in chosen.values() {
        for (name, range) in &entries[index].1.requires {
            if let Some(&i) = chosen.get(name) {
                if !VersionReq::parse(range).is_ok_and(|r| {
                    Version::parse(&entries[i].1.version).is_ok_and(|v| r.matches(&v))
                }) {
                    return false;
                }
            } else if missing.is_none() {
                missing = Some(name.clone())
            }
        }
    }
    let Some(name) = missing else { return true };
    for (i, (_, p)) in entries.iter().enumerate() {
        if p.name == name && !existing.contains(&name) {
            chosen.insert(name.clone(), i);
            if search(entries, chosen, existing, budget) {
                return true;
            }
            chosen.remove(&name);
        }
    }
    false
}

fn ordered(
    entries: &Entries,
    chosen: &BTreeMap<String, usize>,
    target: usize,
    order: &mut Vec<usize>,
    stack: &mut BTreeSet<usize>,
) -> Result<()> {
    if order.contains(&target) {
        return Ok(());
    }
    if !stack.insert(target) {
        return Err("Циклическая зависимость");
    }
    for name in entries[target].1.requires.keys() {
        ordered(entries, chosen, chosen[name], order, stack)?
    }
    stack.remove(&target);
    order.push(target);
    Ok(())
}

pub(super) async fn run(actor: &str, digest: String, approval: Option<String>) -> Result<Value> {
    let mut entries = catalog::scan().await?;
    entries.sort_by_cached_key(|(hash, p)| {
        (
            std::cmp::Reverse(Version::parse(&p.version).ok()),
            hash.clone(),
        )
    });
    let root = entries
        .iter()
        .position(|(hash, _)| hash == &digest)
        .ok_or("Каталог изменился")?;
    let catalog_len = entries.len();
    let _guard = UPDATE.lock().await;
    let mut tx = db().0.begin().await.map_err(|_| "Storage error")?;
    let installed =
        sqlx::query_as::<_, (String, i64)>("SELECT manifest,enabled FROM packages ORDER BY name")
            .fetch_all(&mut *tx)
            .await
            .map_err(|_| "Storage error")?;
    let mut existing = BTreeSet::new();
    let mut chosen = BTreeMap::new();
    for (raw, active) in installed {
        let p = decode(&raw)?;
        existing.insert(p.name.clone());
        if active == 1 {
            chosen.insert(p.name.clone(), entries.len());
            entries.push((crate::store::digest(&raw), p));
        }
    }
    if existing.contains(&entries[root].1.name) {
        return Err("Для установленного пакета используйте замену.");
    }
    chosen.insert(entries[root].1.name.clone(), root);
    if !search(&entries, &mut chosen, &existing, &mut 4096) {
        return Err(
            "Не удалось подобрать зависимости. Проверьте версии и включите необходимые установленные пакеты.",
        );
    }
    let mut order = vec![];
    ordered(&entries, &chosen, root, &mut order, &mut BTreeSet::new())?;
    if existing.len() + order.iter().filter(|&&i| i < catalog_len).count() > 16 {
        return Err("Maximum 16 packages");
    }
    let plan: Vec<_> = order
        .iter()
        .map(|&i| {
            let (hash, p) = &entries[i];
            json!({"name":p.name,"version":p.version,"digest":hash,"existing":i>=catalog_len})
        })
        .collect();
    let fingerprint = crate::store::digest(&json!(plan).to_string());
    let Some(approval) = approval else {
        return Ok(json!({"plan":plan,"approval":fingerprint}));
    };
    if fingerprint != approval {
        return Err("План изменился. Проверьте зависимости заново.");
    }
    let mut slots: Vec<_> = entries.into_iter().map(Some).collect();
    for i in order.into_iter().filter(|i| *i < catalog_len) {
        let (_, package) = slots[i].take().ok_or("Duplicate package")?;
        let name = package.name.clone();
        let target = format!("{name} {}", package.version);
        replace(&mut tx, package).await?;
        crate::audit::record(&mut tx, actor, "package.install", &target, 0)
            .await
            .map_err(|_| "Audit error")?;
    }
    let active = prepare(&mut tx).await?;
    crate::replica::bump(&mut tx)
        .await
        .map_err(|_| "Cache clock error")?;
    tx.commit().await.map_err(|_| "Storage error")?;
    activate(active);
    Ok(json!(true))
}
