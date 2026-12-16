//! Site revisions contain the editor configuration and an ordered list of page
//! IDs. A resource gets a new immutable row only when its data actually changes.
use super::Store;
use crate::site::{Page, Site};
use futures_util::TryStreamExt;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sqlx::{Any, Error, Result, Transaction, query, query_as, query_scalar};
use std::collections::HashMap;

fn decode<T: DeserializeOwned>(raw: &str) -> Result<T> {
    serde_json::from_str(raw).map_err(|e| Error::Decode(Box::new(e)))
}

// Serialize all current and future Site fields except the separately stored pages.
fn metadata(site: &mut Site) -> Result<String> {
    let pages = std::mem::take(&mut site.pages);
    let data = serde_json::to_string(site);
    site.pages = pages;
    data.map_err(|e| Error::Encode(Box::new(e)))
}

// Externalization is a storage detail. Only persisted rows may reference a body;
// never interpret an editor-provided field as a database key.
async fn encode_page(tx: &mut Transaction<'_, Any>, p: &Page) -> Result<String> {
    if p.content.len() < 4096 || p.content.contains('\0') {
        return serde_json::to_string(p).map_err(|e| Error::Encode(Box::new(e)));
    }
    let key = super::digest(&p.content);
    query("INSERT INTO document_bodies(hash,source) VALUES($1,$2) ON CONFLICT(hash) DO NOTHING")
        .bind(&key)
        .bind(p.content.as_ref())
        .execute(&mut **tx)
        .await?;
    let mut header = p.clone();
    header.content = Default::default();
    let mut data = json!(header);
    data["body_hash"] = json!(key);
    Ok(data.to_string())
}
fn header(raw: &str) -> Result<(Page, Option<String>)> {
    #[derive(serde::Deserialize)]
    struct Ref {
        body_hash: Option<String>,
    }
    let p: Page = decode(raw)?;
    let hash = if p.content.is_empty() && raw.contains("\"body_hash\"") {
        decode::<Ref>(raw)?.body_hash
    } else {
        None
    };
    Ok((p, hash))
}
async fn hydrate(
    tx: &mut Transaction<'_, Any>,
    pages: &mut impl std::ops::IndexMut<usize, Output = Page>,
    pending: Vec<(usize, String)>,
) -> Result<()> {
    let mut groups = HashMap::<String, Vec<usize>>::new();
    for (pos, hash) in pending {
        groups.entry(hash).or_default().push(pos)
    }
    let keys = groups.keys().cloned().collect::<Vec<_>>();
    for batch in keys.chunks(64) {
        let slots = (1..=batch.len())
            .map(|i| format!("${i}"))
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!("SELECT hash,source FROM document_bodies WHERE hash IN ({slots})");
        let mut query = query_as::<_, (String, String)>(sqlx::AssertSqlSafe(sql));
        for key in batch {
            query = query.bind(key)
        }
        let mut rows = query.fetch(&mut **tx);
        while let Some((hash, source)) = rows.try_next().await? {
            if super::digest(&source) != hash {
                return Err(Error::Protocol("Document digest mismatch".into()));
            }
            let text: std::sync::Arc<str> = source.into();
            for index in groups.remove(&hash).ok_or(Error::RowNotFound)? {
                pages[index].content = text.clone()
            }
        }
    }
    if !groups.is_empty() {
        return Err(Error::RowNotFound);
    }
    Ok(())
}
async fn load(tx: &mut Transaction<'_, Any>, key: &str) -> Result<std::sync::Arc<str>> {
    let value: String = query_scalar("SELECT source FROM document_bodies WHERE hash=$1")
        .bind(key)
        .fetch_one(&mut **tx)
        .await?;
    if super::digest(&value) != key {
        return Err(Error::Protocol("Document digest mismatch".into()));
    }
    Ok(value.into())
}

impl Store {
    pub(super) async fn bootstrap(&self, seed: impl FnOnce() -> Site) -> Result<Site> {
        let mut tx = self.0.begin().await?;
        for ddl in [
            "CREATE TABLE IF NOT EXISTS element_versions(reference TEXT NOT NULL,version BIGINT NOT NULL,created TEXT NOT NULL,author TEXT NOT NULL,source TEXT NOT NULL,removed BIGINT NOT NULL,PRIMARY KEY(reference,version))",
            "CREATE TABLE IF NOT EXISTS site_commits(version BIGINT PRIMARY KEY, created TEXT NOT NULL, author TEXT NOT NULL, metadata TEXT NOT NULL, page_order TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS resource_versions(resource_id BIGINT NOT NULL,version BIGINT NOT NULL,created TEXT NOT NULL,author TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(resource_id,version))",
        ] {
            query(ddl).execute(&mut *tx).await?;
        }
        let latest: Option<i64> =
            query_scalar("SELECT version FROM site_commits ORDER BY version DESC LIMIT 1")
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(v) = latest {
            let site = Self::assemble(
                &mut tx,
                v,
                std::env::var("TERRA_LAZY_WRITER").as_deref() == Ok("1"),
            )
            .await?;
            if query_scalar::<_, i64>("SELECT 1 FROM element_versions LIMIT 1")
                .fetch_optional(&mut *tx)
                .await?
                .is_none()
            {
                let now = Self::timestamp(&mut tx).await?;
                Self::elements(&mut tx, None, &site, "baseline", &now).await?;
            }
            // The index is derived. Check every relationship, not just its size.
            let mut rows =
                query_as::<_, (i64, i64)>("SELECT id,parent FROM tree_parents").fetch(&mut *tx);
            let mut count = 0;
            let mut valid = true;
            while let Some((id, parent)) = rows.try_next().await? {
                count += 1;
                valid &= u32::try_from(id)
                    .ok()
                    .and_then(|id| site.by_id(id))
                    .is_some_and(|p| i64::from(p.parent) == parent);
            }
            drop(rows);
            if !valid || count != site.pages.len() {
                query("DELETE FROM tree_parents").execute(&mut *tx).await?;
                Self::parents(&mut tx, None, &site).await?;
            }
            tx.commit().await?;
            return Ok(site);
        }

        // Import all available legacy revisions atomically, retaining their IDs,
        // authors and timestamps. Leave the old table untouched for recovery.
        let versions: Vec<i64> = query_scalar("SELECT version FROM revisions ORDER BY version")
            .fetch_all(&mut *tx)
            .await?;
        let mut previous = None;
        for version in versions {
            let (created, author, raw): (String, String, String) =
                query_as("SELECT created,author,data FROM revisions WHERE version=$1")
                    .bind(version)
                    .fetch_one(&mut *tx)
                    .await?;
            let mut site: Site = decode(&raw)?;
            if site.version as i64 != version {
                return Err(Error::Protocol("Legacy revision mismatch".into()));
            }
            Self::write(&mut tx, previous.as_ref(), &mut site, &author, &created).await?;
            previous = Some(site);
        }
        let site = if let Some(latest) = previous {
            latest
        } else {
            let mut initial = seed();
            let now = Self::timestamp(&mut tx).await?;
            Self::write(&mut tx, None, &mut initial, "import", &now).await?;
            initial
        };
        site.validate().map_err(|msg| Error::Protocol(msg.into()))?;
        tx.commit().await?;
        Ok(site)
    }

    async fn parents(
        tx: &mut Transaction<'_, Any>,
        before: Option<&Site>,
        site: &Site,
    ) -> Result<()> {
        let mut batch = Vec::with_capacity(256);
        for p in &site.pages {
            if before
                .and_then(|s| s.by_id(p.id))
                .is_some_and(|q| q.parent == p.parent)
            {
                continue;
            }
            batch.push((p.id, p.parent));
            if batch.len() == 256 {
                Self::parent_batch(tx, &batch).await?;
                batch.clear()
            }
        }
        if !batch.is_empty() {
            Self::parent_batch(tx, &batch).await?
        }
        Ok(())
    }
    async fn parent_batch(tx: &mut Transaction<'_, Any>, pairs: &[(u32, u32)]) -> Result<()> {
        let slots = (0..pairs.len())
            .map(|i| format!("(${},${})", 2 * i + 1, 2 * i + 2))
            .collect::<Vec<_>>()
            .join(",");
        let statement = format!(
            "INSERT INTO tree_parents(id,parent) VALUES {slots} ON CONFLICT(id) DO UPDATE SET parent=excluded.parent"
        );
        let mut q = query(sqlx::AssertSqlSafe(statement));
        for &(id, parent) in pairs {
            q = q.bind(i64::from(id)).bind(i64::from(parent))
        }
        q.execute(&mut **tx).await?;
        Ok(())
    }
    async fn timestamp(tx: &mut Transaction<'_, Any>) -> Result<String> {
        query_scalar("SELECT CAST(CURRENT_TIMESTAMP AS TEXT)")
            .fetch_one(&mut **tx)
            .await
    }

    async fn elements(
        tx: &mut Transaction<'_, Any>,
        before: Option<&Site>,
        site: &Site,
        author: &str,
        created: &str,
    ) -> Result<()> {
        let mut old = before.map(Site::sources).unwrap_or_default();
        let mut changed = Vec::new();
        for (key, value) in site.sources() {
            if old.remove(&key) != Some(value) {
                changed.push((key, value, 0i64))
            }
        }
        changed.extend(old.into_keys().map(|key| (key, "", 1)));
        for (key, value, removed) in changed {
            query("INSERT INTO element_versions(reference,version,created,author,source,removed) VALUES($1,$2,$3,$4,$5,$6)")
                .bind(key).bind(site.version as i64).bind(created).bind(author).bind(value).bind(removed).execute(&mut **tx).await?;
        }
        Ok(())
    }

    async fn write(
        tx: &mut Transaction<'_, Any>,
        before: Option<&Site>,
        site: &mut Site,
        author: &str,
        created: &str,
    ) -> Result<()> {
        let version =
            i64::try_from(site.version).map_err(|_| Error::Protocol("Invalid version".into()))?;
        Self::elements(tx, before, site, author, created).await?;
        Self::parents(tx, before, site).await?;
        let order: Vec<u32> = site.pages.iter().map(|p| p.id).collect();
        query("INSERT INTO site_commits(version,created,author,metadata,page_order) VALUES($1,$2,$3,$4,$5)")
            .bind(version).bind(created).bind(author).bind(metadata(site)?).bind(serde_json::to_string(&order).map_err(|e|Error::Encode(Box::new(e)))?).execute(&mut **tx).await?;
        let mut previous: HashMap<_, _> = before
            .into_iter()
            .flat_map(|s| &s.pages)
            .map(|p| (p.id, p))
            .collect();
        for p in &site.pages {
            if previous.remove(&p.id) == Some(p) {
                continue;
            }
            let raw = encode_page(tx, p).await?;
            query("INSERT INTO resource_versions(resource_id,version,created,author,data) VALUES($1,$2,$3,$4,$5)")
                .bind(i64::from(p.id)).bind(version).bind(created).bind(author).bind(raw).execute(&mut **tx).await?;
        }
        // A tombstone separates a future reuse of an ID from its previous lifetime.
        for id in previous.keys() {
            query("DELETE FROM tree_parents WHERE id=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM manager_tabs WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM manager_notices WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM editorial_dates WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM editorial WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM comments WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("DELETE FROM autosaves WHERE page=$1")
                .bind(i64::from(*id))
                .execute(&mut **tx)
                .await?;
            query("INSERT INTO resource_versions(resource_id,version,created,author,data) VALUES($1,$2,$3,'system','')")
                .bind(i64::from(*id)).bind(version).bind(created).execute(&mut **tx).await?;
        }
        query("DELETE FROM site_commits WHERE version <= $1")
            .bind(version - 50)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    async fn assemble(tx: &mut Transaction<'_, Any>, v: i64, reader: bool) -> Result<Site> {
        let (raw, order): (String, String) =
            query_as("SELECT metadata,page_order FROM site_commits WHERE version=$1")
                .bind(v)
                .fetch_one(&mut **tx)
                .await?;
        let mut site: Site = decode(&raw)?;
        let ids: Vec<u32> = decode(&order)?;
        let mut rows=query_as::<_,(i64,String)>(
            "SELECT r.resource_id,r.data FROM resource_versions r
             JOIN (SELECT resource_id,MAX(version) AS last_version FROM resource_versions WHERE version<=$1 GROUP BY resource_id) latest
             ON latest.resource_id=r.resource_id AND latest.last_version=r.version WHERE r.data<>''")
             .bind(v).fetch(&mut **tx);
        // Keep only the decoded pages and a small ID-to-position index.
        let mut positions: HashMap<_, _> = ids
            .iter()
            .copied()
            .enumerate()
            .map(|(i, id)| (id, i))
            .collect();
        let mut pages = Vec::with_capacity(ids.len());
        let mut deferred = Vec::new();
        while let Some((id, raw)) = rows.try_next().await? {
            let (page, key) = header(&raw)?;
            if let Some(key) = key {
                deferred.push((pages.len(), key))
            }
            if i64::from(page.id) != id || !positions.contains_key(&page.id) {
                return Err(Error::Protocol("Resource identity mismatch".into()));
            }
            pages.push(page);
        }
        drop(rows);
        if reader && site.can_defer() {
            site.deferred = std::sync::Arc::new(
                deferred
                    .into_iter()
                    .map(|(i, k)| (pages[i].id, k))
                    .collect(),
            );
        } else {
            hydrate(tx, &mut pages, deferred).await?;
        }
        if pages.len() != ids.len() || positions.len() != ids.len() {
            return Err(Error::Protocol(format!(
                "Resource order mismatch at revision {v}"
            )));
        }
        // Each swap puts one page in its final slot without cloning its contents.
        for i in 0..pages.len() {
            while pages[i].id != ids[i] {
                let target = positions
                    .remove(&pages[i].id)
                    .ok_or_else(|| Error::Protocol("Duplicate ID".into()))?;
                pages.swap(i, target);
            }
        }
        site.pages = pages.into();
        Ok(site)
    }

    /// Called only with a server-built, single-record snapshot under SAVE.
    pub(crate) async fn save_local(
        &self,
        site: &mut Site,
        page: &Page,
        author: &str,
        action: &'static str,
    ) -> Result<()> {
        let v =
            i64::try_from(site.version).map_err(|_| Error::Protocol("Version overflow".into()))?;
        let mut tx = self.0.begin().await?;
        let created = Self::timestamp(&mut tx).await?;
        let count=query("INSERT INTO site_commits(version,created,author,metadata,page_order) SELECT $1,$2,$3,$4,page_order FROM site_commits WHERE version=$5")
.bind(v).bind(&created).bind(author).bind(metadata(site)?).bind(v-1).execute(&mut *tx).await?.rows_affected();
        if count != 1 {
            return Err(Error::RowNotFound);
        }
        let raw = encode_page(&mut tx, page).await?;
        query("INSERT INTO resource_versions(resource_id,version,created,author,data) VALUES($1,$2,$3,$4,$5)").bind(i64::from(page.id)).bind(v).bind(&created).bind(author).bind(raw).execute(&mut *tx).await?;
        query("DELETE FROM site_commits WHERE version <= $1")
            .bind(v - 50)
            .execute(&mut *tx)
            .await?;
        let target = format!("#{}", page.id);
        crate::delivery::enqueue(&mut tx, site.version, &[(action, target.clone())]).await?;
        crate::audit::record(&mut tx, author, action, &target, site.version).await?;
        tx.commit().await
    }

    pub async fn save(
        &self,
        before: &Site,
        site: &mut Site,
        author: &str,
        draft: Option<u32>,
    ) -> Result<()> {
        let mut tx = self.0.begin().await?;
        let now = Self::timestamp(&mut tx).await?;
        Self::write(&mut tx, Some(before), site, author, &now).await?;
        if let Some(id) = draft {
            crate::site::editorial::publication(&mut tx, id, author, "publish").await?;
            query("DELETE FROM editorial_dates WHERE page=$1")
                .bind(i64::from(id))
                .execute(&mut *tx)
                .await?;
            if query("DELETE FROM editorial WHERE page=$1")
                .bind(i64::from(id))
                .execute(&mut *tx)
                .await?
                .rows_affected()
                != 1
            {
                return Err(Error::RowNotFound);
            }
            crate::audit::record(
                &mut tx,
                author,
                "editorial.publish",
                &id.to_string(),
                site.version,
            )
            .await?;
        }
        if before.crop_presets != site.crop_presets {
            query("INSERT INTO crop_queue(id,revision,attempts) SELECT id,$1,0 FROM image_crops WHERE 1=1 ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,attempts=0").bind(site.version as i64).execute(&mut *tx).await?;
        }
        let changes = before.audit_changes(site);
        crate::delivery::enqueue(&mut tx, site.version, &changes).await?;
        for (action, target) in changes {
            crate::audit::record(&mut tx, author, action, &target, site.version).await?;
        }
        tx.commit().await
    }

    pub async fn history(&self) -> Result<Vec<Value>> {
        let rows: Vec<(i64, String, String)> =
            query_as("SELECT version,created,author FROM site_commits ORDER BY version DESC")
                .fetch_all(&self.0)
                .await?;
        Ok(summaries(rows))
    }

    // Partial snapshot for selected rollback only. Never publish or validate it as a site.
    pub(crate) async fn revision_subset(&self, version: u64, selected: &[u32]) -> Result<Site> {
        if selected.is_empty() || selected.len() > 256 {
            return Err(Error::Protocol("Invalid history selection".into()));
        }
        let mut tx = self.0.begin().await?;
        let (raw, order): (String, String) =
            query_as("SELECT metadata,page_order FROM site_commits WHERE version=$1")
                .bind(version as i64)
                .fetch_one(&mut *tx)
                .await?;
        let mut subset: Site = decode(&raw)?;
        let mut expected: std::collections::HashSet<_> = selected.iter().copied().collect();
        let ids: Vec<u32> = decode(&order)?;
        let included = ids
            .into_iter()
            .filter(|id| expected.contains(id))
            .collect::<Vec<_>>();
        expected = included.iter().copied().collect();
        if !expected.is_empty() {
            let slots = (2..=included.len() + 1)
                .map(|i| format!("${i}"))
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT r.resource_id,r.data FROM resource_versions r JOIN (SELECT resource_id,MAX(version) AS last_version FROM resource_versions WHERE version<=$1 AND resource_id IN ({slots}) GROUP BY resource_id) latest ON latest.resource_id=r.resource_id AND latest.last_version=r.version WHERE r.data<>''"
            );
            let mut query =
                query_as::<_, (i64, String)>(sqlx::AssertSqlSafe(sql)).bind(version as i64);
            for id in included {
                query = query.bind(i64::from(id))
            }
            let mut pending = Vec::new();
            for (id, data) in query.fetch_all(&mut *tx).await? {
                let (p, key) = header(&data)?;
                if let Some(key) = key {
                    pending.push((subset.pages.len(), key))
                }
                if i64::from(p.id) != id || !expected.remove(&p.id) {
                    return Err(Error::Protocol("History ID mismatch".into()));
                }
                subset.pages.push(p)
            }
            hydrate(&mut tx, &mut subset.pages, pending).await?;
            if !expected.is_empty() {
                return Err(Error::Protocol("Missing history".into()));
            }
        }
        tx.commit().await?;
        Ok(subset)
    }

    pub(crate) async fn materialize(
        &self,
        current: std::sync::Arc<Site>,
    ) -> Result<std::sync::Arc<Site>> {
        if current.deferred.is_empty() {
            return Ok(current);
        }
        let mut full = (*current).clone();
        let pending = full
            .pages
            .iter()
            .enumerate()
            .filter_map(|(i, p)| current.deferred.get(&p.id).map(|key| (i, key.clone())))
            .collect();
        let mut tx = self.0.begin().await?;
        hydrate(&mut tx, &mut full.pages, pending).await?;
        tx.commit().await?;
        full.deferred = Default::default();
        full.prepare_routes();
        Ok(std::sync::Arc::new(full))
    }
    pub(crate) async fn document_body(&self, key: &str) -> Result<std::sync::Arc<str>> {
        if let Some(value) = self.1.lock().unwrap().get(key) {
            return Ok(value);
        }
        let mut tx = self.0.begin().await?;
        let value = load(&mut tx, key).await?;
        tx.commit().await?;
        self.1.lock().unwrap().insert(key, value.clone());
        Ok(value)
    }
    pub async fn revision(&self, id: u64) -> Result<Site> {
        self.snapshot(id, false).await
    }
    pub(crate) async fn snapshot(&self, id: u64, reader: bool) -> Result<Site> {
        let mut tx = self.0.begin().await?;
        let site = Self::assemble(&mut tx, id as i64, reader).await?;
        tx.commit().await?;
        Ok(site)
    }

    pub async fn page_history(&self, id: u32, before: Option<i64>) -> Result<Vec<Value>> {
        let rows=query_as("SELECT version,created,author FROM resource_versions WHERE resource_id=$1 AND version<$2 AND version>COALESCE((SELECT MAX(version) FROM resource_versions WHERE resource_id=$1 AND data=''),-1) ORDER BY version DESC LIMIT 25")
            .bind(i64::from(id)).bind(before.unwrap_or(i64::MAX)).fetch_all(&self.0).await?;
        Ok(summaries(rows))
    }

    pub async fn page_revision(&self, id: u32, version: i64) -> Result<Value> {
        let mut tx = self.0.begin().await?;
        let raw: String =
            query_scalar("SELECT data FROM resource_versions WHERE resource_id=$1 AND version=$2 AND version>COALESCE((SELECT MAX(version) FROM resource_versions WHERE resource_id=$1 AND data=''),-1)")
                .bind(i64::from(id))
                .bind(version)
                .fetch_one(&mut *tx)
                .await?;
        let (mut p, key) = header(&raw)?;
        if p.id != id {
            return Err(Error::Protocol("Wrong historical page".into()));
        }
        if let Some(key) = key {
            p.content = load(&mut tx, &key).await?
        }
        tx.commit().await?;
        Ok(json!(p))
    }
}

fn summaries(rows: Vec<(i64, String, String)>) -> Vec<Value> {
    rows.into_iter().map(|(version,created,author)|json!({"version":version,"created":created,"author":author})).collect()
}
