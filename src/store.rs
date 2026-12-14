use crate::site::Site;
use rusqlite::{Connection, OptionalExtension, Result, params};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub fn digest(text: &str) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(Sha256::digest(text.as_bytes()))
}

pub struct Store(Connection);

impl Store {
    pub fn init(db: Connection, seed: impl FnOnce() -> Site) -> Result<(Self, Site)> {
        db.execute_batch(
            "
        CREATE TABLE IF NOT EXISTS revisions(
            version INTEGER PRIMARY KEY, created TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            author TEXT NOT NULL, data TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS accounts(
            name TEXT PRIMARY KEY, role TEXT NOT NULL, token TEXT NOT NULL UNIQUE);
        CREATE TABLE IF NOT EXISTS media(
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, mime TEXT NOT NULL,
            bytes BLOB NOT NULL);",
        )?;
        let store = Self(db);
        let raw: Option<String> = store
            .0
            .query_row(
                "SELECT data FROM revisions ORDER BY version DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let site = if let Some(raw) = raw {
            serde_json::from_str(&raw).expect("Повреждён снимок сайта")
        } else {
            let site = seed();
            site.validate().expect("Некорректный сайт");
            store.save(&site, "import")?;
            site
        };
        Ok((store, site))
    }

    pub fn save(&self, site: &Site, author: &str) -> Result<()> {
        let tx = self.0.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO revisions(version,author,data) VALUES(?,?,?)",
            params![
                site.version as i64,
                author,
                serde_json::to_string(site).unwrap()
            ],
        )?;
        tx.execute(
            "DELETE FROM revisions WHERE version <= (SELECT max(version)-50 FROM revisions)",
            [],
        )?;
        tx.commit()
    }

    pub fn history(&self) -> Result<Vec<Value>> {
        self.0.prepare("SELECT version,created,author FROM revisions ORDER BY version DESC")?.query_map([],|r|
            Ok(json!({"version":r.get::<_,i64>(0)?,"created":r.get::<_,String>(1)?,"author":r.get::<_,String>(2)?}))
        )?.collect()
    }

    pub fn revision(&self, id: u64) -> Result<String> {
        self.0.query_row(
            "SELECT data FROM revisions WHERE version=?",
            [id as i64],
            |r| r.get(0),
        )
    }

    pub fn account(&self, token: &str) -> Result<Option<(String, String)>> {
        self.0
            .query_row(
                "SELECT name,role FROM accounts WHERE token=?",
                [token],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
    }

    pub fn users(&self) -> Result<Vec<Value>> {
        self.0
            .prepare("SELECT name,role FROM accounts ORDER BY name")?
            .query_map([], |r| {
                Ok(json!({"name":r.get::<_,String>(0)?,"role":r.get::<_,String>(1)?}))
            })?
            .collect()
    }

    pub fn create_user(&self, name: &str, role: &str) -> Result<String> {
        let key = format!(
            "{:032x}{:032x}",
            rand::random::<u128>(),
            rand::random::<u128>()
        );
        self.0.execute(
            "INSERT INTO accounts VALUES(?,?,?)",
            params![name, role, digest(&key)],
        )?;
        Ok(key)
    }

    pub fn revoke(&self, name: &str) -> Result<usize> {
        self.0.execute("DELETE FROM accounts WHERE name=?", [name])
    }

    pub fn media(&self) -> Result<Vec<Value>> {
        self.0.prepare("SELECT id,name,length(bytes) FROM media ORDER BY id DESC")?.query_map([],|r|
            Ok(json!({"id":r.get::<_,i64>(0)?,"name":r.get::<_,String>(1)?,"size":r.get::<_,i64>(2)?}))
        )?.collect()
    }

    pub fn upload(&self, name: &str, mime: &str, data: &[u8]) -> Result<i64> {
        self.0.execute(
            "INSERT INTO media(name,mime,bytes) VALUES(?,?,?)",
            params![name, mime, data],
        )?;
        Ok(self.0.last_insert_rowid())
    }

    pub fn image(&self, id: i64) -> Result<(String, Vec<u8>)> {
        self.0
            .query_row("SELECT mime,bytes FROM media WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
    }

    pub fn delete_image(&self, id: i64) -> Result<usize> {
        self.0.execute("DELETE FROM media WHERE id=?", [id])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn revisions_and_revocation() {
        let (db, mut site) = Store::init(Connection::open_in_memory().unwrap(), || {
            serde_json::from_str(include_str!("../demo.json")).unwrap()
        })
        .unwrap();
        let key = db.create_user("test", "editor").unwrap();
        assert_eq!(db.account(&digest(&key)).unwrap().unwrap().1, "editor");
        db.revoke("test").unwrap();
        assert!(db.account(&digest(&key)).unwrap().is_none());
        site.version += 1;
        db.save(&site, "test").unwrap();
        assert!(db.save(&site, "test").is_err());
        assert_eq!(db.history().unwrap().len(), 2);
        assert!(db.revision(1).is_ok());
    }
}
