mod revisions;
use crate::site::Site;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AnyPool, Result, any::AnyPoolOptions, query, query_as, query_scalar};

pub fn digest(text: &str) -> String {
    checksum(text.as_bytes())
}
pub(crate) fn checksum(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(bytes))
}

mod bodies;
pub struct Store(pub AnyPool, std::sync::Mutex<bodies::Cache>);
impl From<AnyPool> for Store {
    fn from(pool: AnyPool) -> Self {
        Self(pool, Default::default())
    }
}

impl Store {
    pub async fn init(url: &str, seed: impl FnOnce() -> Site) -> Result<(Self, Site)> {
        sqlx::any::install_default_drivers();
        let sqlite = url.starts_with("sqlite:");
        let pool = AnyPoolOptions::new()
            .max_connections(if sqlite { 1 } else { 5 })
            .connect(url)
            .await?;
        let mode = std::env::var("TERRA_SCHEMA_MODE").unwrap_or_else(|_| "apply".into());
        if !matches!(mode.as_str(), "apply" | "check") {
            return Err(sqlx::Error::Protocol("Invalid TERRA_SCHEMA_MODE".into()));
        }
        crate::schema::migrate(&pool, sqlite, &mode).await?;
        let ddl = if sqlite {
            "CREATE TABLE IF NOT EXISTS media(id INTEGER PRIMARY KEY AUTOINCREMENT,name TEXT NOT NULL,mime TEXT NOT NULL,bytes BLOB NOT NULL)"
        } else {
            "CREATE TABLE IF NOT EXISTS media(id BIGSERIAL PRIMARY KEY,name TEXT NOT NULL,mime TEXT NOT NULL,bytes BYTEA NOT NULL)"
        };
        for stmt in [
            ddl,
            "CREATE TABLE IF NOT EXISTS cache_clock(id BIGINT PRIMARY KEY,epoch BIGINT NOT NULL)",
            "INSERT INTO cache_clock(id,epoch) VALUES(1,0) ON CONFLICT(id) DO NOTHING",
            "CREATE TABLE IF NOT EXISTS accounts(name TEXT PRIMARY KEY,role TEXT NOT NULL,token TEXT NOT NULL UNIQUE)",
            "CREATE TABLE IF NOT EXISTS revisions(version BIGINT PRIMARY KEY,created TEXT NOT NULL,author TEXT NOT NULL,data TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS visitors(name TEXT PRIMARY KEY, memberships TEXT NOT NULL, token TEXT NOT NULL UNIQUE)",
            "CREATE TABLE IF NOT EXISTS previous_packages(name TEXT PRIMARY KEY,manifest TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS packages(name TEXT PRIMARY KEY,manifest TEXT NOT NULL,enabled BIGINT NOT NULL)",
        ] {
            query(stmt).execute(&pool).await?;
        }
        query(if sqlite {
            "CREATE TABLE IF NOT EXISTS thumbnails(id BIGINT PRIMARY KEY,bytes BLOB NOT NULL)"
        } else {
            "CREATE TABLE IF NOT EXISTS thumbnails(id BIGINT PRIMARY KEY,bytes BYTEA NOT NULL)"
        })
        .execute(&pool)
        .await?;
        let binary = if sqlite { "BLOB" } else { "BYTEA" };
        query(sqlx::AssertSqlSafe(format!("CREATE TABLE IF NOT EXISTS media_webp(id BIGINT NOT NULL REFERENCES media(id) ON DELETE CASCADE,width BIGINT NOT NULL,bytes {binary} NOT NULL,PRIMARY KEY(id,width))"))).execute(&pool).await?;
        query(sqlx::AssertSqlSafe(format!("CREATE TABLE IF NOT EXISTS named_crops(id BIGINT NOT NULL REFERENCES media(id) ON DELETE CASCADE,name TEXT NOT NULL,bytes {binary} NOT NULL,PRIMARY KEY(id,name))"))).execute(&pool).await?;
        query(sqlx::AssertSqlSafe(format!("CREATE TABLE IF NOT EXISTS image_crops(id BIGINT PRIMARY KEY REFERENCES media(id) ON DELETE CASCADE,x BIGINT NOT NULL,y BIGINT NOT NULL,square {binary} NOT NULL,wide {binary} NOT NULL)"))).execute(&pool).await?;
        crate::diagnostics::init(&pool).await?;
        crate::recovery::init(&pool).await?;
        crate::mfa::init(&pool).await?;
        crate::comments::init(&pool).await?;
        crate::webforms::init(&pool).await?;
        crate::jobs::init(&pool).await?;
        crate::delivery::init(&pool).await?;
        crate::drafts::init(&pool).await?;
        crate::sessions::init(&pool).await?;
        crate::registration::init(&pool).await?;
        crate::audit::init(&pool, sqlite).await?;
        crate::downloads::init(&pool, sqlite).await?;
        let store = Self::from(pool);
        let site = store.bootstrap(seed).await?;
        Ok((store, site))
    }

    pub async fn account(&self, token: &str) -> Result<Option<(String, String)>> {
        query_as("SELECT a.name,a.role FROM accounts a LEFT JOIN agent_expiry e ON a.name=e.owner WHERE a.token=$1 AND (e.expires IS NULL OR e.expires>$2)")
            .bind(token)
            .bind(crate::site::now() as i64)
            .fetch_optional(&self.0)
            .await
    }

    pub async fn users(&self) -> Result<Vec<Value>> {
        Ok(
            query_as::<_, (String, String)>("SELECT name,role FROM accounts ORDER BY name")
                .fetch_all(&self.0)
                .await?
                .into_iter()
                .map(|(name, role)| json!({"name":name,"role":role}))
                .collect(),
        )
    }

    pub async fn create_user(&self, actor: &str, name: &str, role: &str) -> Result<String> {
        self.issue_user(actor, name, role, None).await
    }

    pub async fn issue_user(
        &self,
        actor: &str,
        name: &str,
        role: &str,
        expires: Option<i64>,
    ) -> Result<String> {
        let key = format!(
            "{:032x}{:032x}",
            rand::random::<u128>(),
            rand::random::<u128>()
        );
        let mut tx = self.0.begin().await?;
        query("INSERT INTO accounts VALUES($1,$2,$3)")
            .bind(name)
            .bind(role)
            .bind(digest(&key))
            .execute(&mut *tx)
            .await?;
        if let Some(deadline) = expires {
            query("INSERT INTO agent_expiry(owner,expires) VALUES($1,$2)")
                .bind(name)
                .bind(deadline)
                .execute(&mut *tx)
                .await?;
        }
        crate::audit::record(
            &mut tx,
            actor,
            "manager.create",
            &format!("{name} · {role}"),
            0,
        )
        .await?;
        tx.commit().await?;
        Ok(key)
    }

    pub async fn revoke(&self, actor: &str, name: &str) -> Result<u64> {
        let _guard = crate::recovery::LOCK.lock().await;
        let mut tx = self.0.begin().await?;
        let n = query("DELETE FROM accounts WHERE name=$1")
            .bind(name)
            .execute(&mut *tx)
            .await?
            .rows_affected();
        if n > 0 {
            query("DELETE FROM agent_expiry WHERE owner=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM staff_cover WHERE owner=$1 OR substitute=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM staff_access WHERE owner=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM staff_profiles WHERE owner=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM manager_preferences WHERE owner=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM manager_tabs WHERE owner=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM manager_notices WHERE recipient=$1")
                .bind(name)
                .execute(&mut *tx)
                .await?;
            crate::mfa::remove(&mut tx, crate::sessions::MANAGER, name).await?;
            crate::recovery::invalidate(&mut tx, crate::sessions::MANAGER, name, true).await?;
            crate::sessions::clear(&mut tx, crate::sessions::MANAGER, name).await?;
            crate::audit::record(&mut tx, actor, "manager.revoke", name, 0).await?;
        }
        tx.commit().await?;
        if n > 0 {
            crate::site::team::forget(name)
        }
        Ok(n)
    }

    pub async fn media_page(&self, before: i64, limit: usize, q: &str) -> Result<Value> {
        use futures_util::TryStreamExt;
        let mut items = Vec::new();
        let query = q.to_lowercase();
        let mut rows=query_as::<_, (i64,String,i64,i64,i64,String,String,String,String,String,String)>("SELECT m.id,m.name,CAST(length(m.bytes) AS BIGINT),COALESCE(c.x,-1),COALESCE(c.y,-1),COALESCE(d.alt,''),COALESCE(meta.folder,''),COALESCE(meta.tags,'[]'),m.mime,COALESCE(meta.caption,''),COALESCE(meta.credit,'') FROM media m LEFT JOIN media_meta meta ON meta.id=m.id LEFT JOIN media_descriptions d ON d.id=m.id LEFT JOIN image_crops c ON c.id=m.id WHERE m.id<$1 ORDER BY m.id DESC").bind(before).fetch(&self.0);
        while let Some((id, name, size, x, y, alt, folder, tags, mime, caption, credit)) =
            rows.try_next().await?
        {
            if !query.is_empty() {
                let text = format!("#{id} {name} {folder} {tags} {alt} {caption} {credit} {mime}")
                    .to_lowercase();
                if !query.split_whitespace().all(|word| text.contains(word)) {
                    continue;
                }
            }
            items.push((id,json!({"caption":caption,"credit":credit,"mime":mime,"tags":serde_json::from_str::<Vec<String>>(&tags).unwrap_or_default(),"folder":folder,"alt":alt,"id":id,"name":name,"size":size,"x":x,"y":y})));
            if items.len() > limit {
                break;
            }
        }
        drop(rows);
        let more = items.len() > limit;
        items.truncate(limit);
        if !items.is_empty() {
            let ids = items
                .iter()
                .map(|(id, _)| id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let mut widths = std::collections::HashMap::<i64, Vec<i64>>::new();
            for (id, width) in query_as::<_, (i64, i64)>(sqlx::AssertSqlSafe(format!(
                "SELECT id,width FROM media_webp WHERE id IN ({ids}) ORDER BY width"
            )))
            .fetch_all(&self.0)
            .await?
            {
                widths.entry(id).or_default().push(width)
            }
            for (id, item) in &mut items {
                item["webp"] = json!(widths.get(id))
            }
        }
        Ok(json!({"more":more,"items":items.into_iter().map(|(_,v)|v).collect::<Vec<_>>()}))
    }
    pub async fn media(&self) -> Result<Vec<Value>> {
        let mut widths = std::collections::HashMap::<i64, Vec<i64>>::new();
        for (id, width) in
            query_as::<_, (i64, i64)>("SELECT id,width FROM media_webp ORDER BY width")
                .fetch_all(&self.0)
                .await?
        {
            widths.entry(id).or_default().push(width)
        }
        Ok(query_as::<_, (i64, String, i64,i64,i64,String,String,String,String,String,String)>(
            "SELECT m.id,m.name,CAST(length(m.bytes) AS BIGINT),COALESCE(c.x,-1),COALESCE(c.y,-1),COALESCE(d.alt,''),COALESCE(meta.folder,''),COALESCE(meta.tags,'[]'),m.mime,COALESCE(meta.caption,''),COALESCE(meta.credit,'') FROM media m LEFT JOIN media_meta meta ON meta.id=m.id LEFT JOIN media_descriptions d ON d.id=m.id LEFT JOIN image_crops c ON c.id=m.id ORDER BY m.id DESC",
        )
        .fetch_all(&self.0)
        .await?
        .into_iter()
        .map(|(id, name, size,x,y,alt,folder,tags,mime,caption,credit)| json!({"caption":caption,"credit":credit,"mime":mime,"tags":serde_json::from_str::<Vec<String>>(&tags).unwrap_or_default(),"folder":folder,"alt":alt,"id":id,"name":name,"size":size,"x":x,"y":y,"webp":widths.get(&id)}))
        .collect())
    }

    pub async fn upload(
        &self,
        actor: &str,
        name: &str,
        mime: &str,
        upload: crate::thumbnails::Upload,
    ) -> Result<i64> {
        let mut tx = self.0.begin().await?;
        let id: i64 =
            query_scalar("INSERT INTO media(name,mime,bytes) VALUES($1,$2,$3) RETURNING id")
                .bind(name)
                .bind(mime)
                .bind(upload.bytes.as_slice())
                .fetch_one(&mut *tx)
                .await?;
        Self::derivatives(&mut tx, id, upload).await?;
        crate::audit::record(&mut tx, actor, "media.upload", &format!("#{id} {name}"), 0).await?;
        tx.commit().await?;
        Ok(id)
    }

    pub(crate) async fn derivatives(
        tx: &mut sqlx::AnyConnection,
        id: i64,
        upload: crate::thumbnails::Upload,
    ) -> Result<()> {
        let checksum = checksum(&upload.bytes);
        query("INSERT INTO media_info(id,width,height,optimized,checksum) VALUES($1,$2,$3,$4,$5)")
            .bind(id)
            .bind(i64::from(upload.width))
            .bind(i64::from(upload.height))
            .bind(i64::from(upload.optimized))
            .bind(checksum)
            .execute(&mut *tx)
            .await?;
        for (width, bytes) in upload.webp {
            query("INSERT INTO media_webp(id,width,bytes) VALUES($1,$2,$3)")
                .bind(id)
                .bind(i64::from(width))
                .bind(bytes)
                .execute(&mut *tx)
                .await?;
        }
        query("INSERT INTO thumbnails(id,bytes) VALUES($1,$2)")
            .bind(id)
            .bind(upload.thumb)
            .execute(&mut *tx)
            .await?;
        Ok(())
    }
    pub async fn image(&self, id: i64) -> Result<(String, Vec<u8>)> {
        query_as("SELECT mime,bytes FROM media WHERE id=$1")
            .bind(id)
            .fetch_one(&self.0)
            .await
    }

    pub async fn delete_image(&self, actor: &str, id: i64) -> Result<u64> {
        let mut tx = self.0.begin().await?;
        let name: Option<String> = query_scalar("DELETE FROM media WHERE id=$1 RETURNING name")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
        if let Some(ref name) = name {
            query("DELETE FROM media_info WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM media_meta WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM media_descriptions WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM crop_queue WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM media_webp WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM named_crops WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM image_crops WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            query("DELETE FROM thumbnails WHERE id=$1")
                .bind(id)
                .execute(&mut *tx)
                .await?;
            crate::audit::record(&mut tx, actor, "media.delete", &format!("#{id} {name}"), 0)
                .await?;
        }
        tx.commit().await?;
        Ok(u64::from(name.is_some()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn migrate_and_reconstruct_retained_history() {
        sqlx::any::install_default_drivers();
        let db = Store::from(
            AnyPoolOptions::new()
                .max_connections(1)
                .connect("sqlite::memory:")
                .await
                .unwrap(),
        );
        query("CREATE TABLE revisions(version BIGINT PRIMARY KEY, created TEXT,author TEXT,data TEXT)").execute(&db.0).await.unwrap();
        crate::drafts::init(&db.0).await.unwrap();
        crate::comments::init(&db.0).await.unwrap();
        crate::schema::migrate(&db.0, true, "apply").await.unwrap();
        crate::audit::init(&db.0, true).await.unwrap();
        let mut old: Site = serde_json::from_str(include_str!("../demo.json")).unwrap();
        for v in [10_i64, 11] {
            old.version = v as u64;
            query("INSERT INTO revisions VALUES($1,'2026-01-01','owner',$2)")
                .bind(v)
                .bind(json!(old).to_string())
                .execute(&db.0)
                .await
                .unwrap();
            old.pages.swap(1, 2);
        }
        let mut state = db.bootstrap(|| panic!("seed not needed")).await.unwrap();
        assert_eq!(state.pages[1].id, 3);
        assert_eq!(db.revision(10).await.unwrap().pages[1].id, 2);
        for _ in 0..52 {
            let prev = state.clone();
            state.version += 1;
            db.save(&prev, &mut state, "test", None).await.unwrap();
        }
        assert_eq!(db.history().await.unwrap().len(), 50);
        assert!(db.revision(10).await.is_err());
        assert_eq!(db.page_history(2, None).await.unwrap().len(), 1);
        assert_eq!(db.page_revision(2, 10).await.unwrap()["id"], 2);
        let restart = db.bootstrap(|| panic!("must not reimport")).await.unwrap();
        assert_eq!(json!(restart), json!(state));
        let n: i64 = query_scalar("SELECT COUNT(*) FROM resource_versions")
            .fetch_one(&db.0)
            .await
            .unwrap();
        assert_eq!(n as usize, state.pages.len());
        let prev = state.clone();
        let removed = state.pages.pop().unwrap();
        state.version += 1;
        db.save(&prev, &mut state, "test", None).await.unwrap();
        assert!(db.page_revision(removed.id, 10).await.is_err());
        assert!(db.revision(prev.version).await.unwrap().pages.last() == Some(&removed));
    }

    #[tokio::test]
    async fn shared_bodies() {
        let body = "лес".repeat(1500);
        let (db, mut site) = Store::init("sqlite::memory:", || {
            let mut s: Site = serde_json::from_str(include_str!("../demo.json")).unwrap();
            s.pages[1].content = body.as_str().into();
            s
        })
        .await
        .unwrap();
        let old = site.clone();
        site.pages[1].content = body.as_str().into();
        site.pages[2].content = body.as_str().into();
        site.version += 1;
        db.save(&old, &mut site, "test", None).await.unwrap();
        assert_eq!(
            query_scalar::<_, i64>("SELECT COUNT(*) FROM document_bodies")
                .fetch_one(&db.0)
                .await
                .unwrap(),
            1
        );
        assert_eq!(
            db.page_revision(2, old.version as i64).await.unwrap()["content"],
            body
        );
        assert_eq!(
            db.revision_subset(site.version, &[3]).await.unwrap().pages[0]
                .content
                .as_ref(),
            body
        );
        assert_eq!(json!(db.revision(site.version).await.unwrap()), json!(site));
        let loaded = db.revision(site.version).await.unwrap();
        assert!(std::sync::Arc::ptr_eq(
            &loaded.pages[1].content,
            &loaded.pages[2].content
        ));
        let reader = db.snapshot(site.version, true).await.unwrap();
        assert!(reader.pages[1].content.is_empty());
        assert_eq!(
            db.document_body(&reader.deferred[&2])
                .await
                .unwrap()
                .as_ref(),
            body
        );
        query("UPDATE document_bodies SET source='bad'")
            .execute(&db.0)
            .await
            .unwrap();
        assert!(db.revision(site.version).await.is_err());
    }
    #[tokio::test]
    async fn revisions_and_revocation() {
        let (db, mut site) = Store::init("sqlite::memory:", || {
            serde_json::from_str(include_str!("../demo.json")).unwrap()
        })
        .await
        .unwrap();
        let key = db.create_user("root", "test", "editor").await.unwrap();
        assert_eq!(
            db.account(&digest(&key)).await.unwrap().unwrap().1,
            "editor"
        );
        db.revoke("root", "test").await.unwrap();
        assert!(db.account(&digest(&key)).await.unwrap().is_none());
        let before = site.clone();
        site.version += 1;
        db.save(&before, &mut site, "test", None).await.unwrap();
        assert!(db.save(&before, &mut site, "test", None).await.is_err());
        assert_eq!(db.history().await.unwrap().len(), 2);
        assert!(db.revision(1).await.is_ok());
    }
}
