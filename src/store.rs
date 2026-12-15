use crate::site::Site;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{AnyPool, Result, any::AnyPoolOptions, query, query_as, query_scalar};

pub fn digest(text: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes()))
}

pub struct Store(pub AnyPool);

impl Store {
    pub async fn init(url: &str, seed: impl FnOnce() -> Site) -> Result<(Self, Site)> {
        sqlx::any::install_default_drivers();
        let sqlite = url.starts_with("sqlite:");
        let pool = AnyPoolOptions::new()
            .max_connections(if sqlite { 1 } else { 5 })
            .connect(url)
            .await?;
        let ddl = if sqlite {
            "CREATE TABLE IF NOT EXISTS media(id INTEGER PRIMARY KEY AUTOINCREMENT,name TEXT NOT NULL,mime TEXT NOT NULL,bytes BLOB NOT NULL)"
        } else {
            "CREATE TABLE IF NOT EXISTS media(id BIGSERIAL PRIMARY KEY,name TEXT NOT NULL,mime TEXT NOT NULL,bytes BYTEA NOT NULL)"
        };
        for stmt in [
            ddl,
            "CREATE TABLE IF NOT EXISTS accounts(name TEXT PRIMARY KEY,role TEXT NOT NULL,token TEXT NOT NULL UNIQUE)",
            "CREATE TABLE IF NOT EXISTS revisions(version BIGINT PRIMARY KEY,created TEXT NOT NULL,author TEXT NOT NULL,data TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS visitors(name TEXT PRIMARY KEY, memberships TEXT NOT NULL, token TEXT NOT NULL UNIQUE)",
            "CREATE TABLE IF NOT EXISTS packages(name TEXT PRIMARY KEY,manifest TEXT NOT NULL,enabled BIGINT NOT NULL)",
        ] {
            query(stmt).execute(&pool).await?;
        }
        let store = Self(pool);
        let raw: Option<String> =
            query_scalar("SELECT data FROM revisions ORDER BY version DESC LIMIT 1")
                .fetch_optional(&store.0)
                .await?;
        let site = if let Some(raw) = raw {
            serde_json::from_str(&raw).expect("Повреждён снимок сайта")
        } else {
            let site = seed();
            site.validate().expect("Некорректный сайт");
            store.save(&site, "import").await?;
            site
        };
        Ok((store, site))
    }

    pub async fn save(&self, site: &Site, author: &str) -> Result<()> {
        let mut tx = self.0.begin().await?;
        query("INSERT INTO revisions(version,created,author,data) VALUES($1,CAST(CURRENT_TIMESTAMP AS TEXT),$2,$3)")
            .bind(site.version as i64).bind(author).bind(serde_json::to_string(site).unwrap()).execute(&mut *tx).await?;
        query("DELETE FROM revisions WHERE version <= (SELECT max(version)-50 FROM revisions)")
            .execute(&mut *tx)
            .await?;
        tx.commit().await
    }

    pub async fn history(&self) -> Result<Vec<Value>> {
        Ok(query_as::<_,(i64,String,String)>("SELECT version,created,author FROM revisions ORDER BY version DESC")
            .fetch_all(&self.0).await?.into_iter().map(|(version,created,author)|json!({"version":version,"created":created,"author":author})).collect())
    }

    pub async fn revision(&self, id: u64) -> Result<String> {
        query_scalar("SELECT data FROM revisions WHERE version=$1")
            .bind(id as i64)
            .fetch_one(&self.0)
            .await
    }

    pub async fn account(&self, token: &str) -> Result<Option<(String, String)>> {
        query_as("SELECT name,role FROM accounts WHERE token=$1")
            .bind(token)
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

    pub async fn create_user(&self, name: &str, role: &str) -> Result<String> {
        let key = format!(
            "{:032x}{:032x}",
            rand::random::<u128>(),
            rand::random::<u128>()
        );
        query("INSERT INTO accounts VALUES($1,$2,$3)")
            .bind(name)
            .bind(role)
            .bind(digest(&key))
            .execute(&self.0)
            .await?;
        Ok(key)
    }

    pub async fn revoke(&self, name: &str) -> Result<u64> {
        Ok(query("DELETE FROM accounts WHERE name=$1")
            .bind(name)
            .execute(&self.0)
            .await?
            .rows_affected())
    }

    pub async fn media(&self) -> Result<Vec<Value>> {
        Ok(query_as::<_, (i64, String, i64)>(
            "SELECT id,name,CAST(length(bytes) AS BIGINT) FROM media ORDER BY id DESC",
        )
        .fetch_all(&self.0)
        .await?
        .into_iter()
        .map(|(id, name, size)| json!({"id":id,"name":name,"size":size}))
        .collect())
    }

    pub async fn upload(&self, name: &str, mime: &str, data: &[u8]) -> Result<i64> {
        query_scalar("INSERT INTO media(name,mime,bytes) VALUES($1,$2,$3) RETURNING id")
            .bind(name)
            .bind(mime)
            .bind(data)
            .fetch_one(&self.0)
            .await
    }

    pub async fn image(&self, id: i64) -> Result<(String, Vec<u8>)> {
        query_as("SELECT mime,bytes FROM media WHERE id=$1")
            .bind(id)
            .fetch_one(&self.0)
            .await
    }

    pub async fn delete_image(&self, id: i64) -> Result<u64> {
        Ok(query("DELETE FROM media WHERE id=$1")
            .bind(id)
            .execute(&self.0)
            .await?
            .rows_affected())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn revisions_and_revocation() {
        let (db, mut site) = Store::init("sqlite::memory:", || {
            serde_json::from_str(include_str!("../demo.json")).unwrap()
        })
        .await
        .unwrap();
        let key = db.create_user("test", "editor").await.unwrap();
        assert_eq!(
            db.account(&digest(&key)).await.unwrap().unwrap().1,
            "editor"
        );
        db.revoke("test").await.unwrap();
        assert!(db.account(&digest(&key)).await.unwrap().is_none());
        site.version += 1;
        db.save(&site, "test").await.unwrap();
        assert!(db.save(&site, "test").await.is_err());
        assert_eq!(db.history().await.unwrap().len(), 2);
        assert!(db.revision(1).await.is_ok());
    }
}
