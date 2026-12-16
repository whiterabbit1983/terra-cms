use super::{Index, Shard, checksum, recover};
use sqlx::{Result, query, query_as};
use std::sync::{Arc, Weak};

#[derive(Default)]
pub(super) struct Written {
    previous: Vec<(Weak<Shard>, String, usize)>,
    masks: Vec<String>,
}
fn hash(i: usize, raw: &str) -> String {
    crate::store::digest(&format!("posting-v1:{i}:{raw}"))
}

pub(super) async fn load(version: u64) -> Option<Index> {
    let manifest = recover::<[String; 32]>(version, 1).await?;
    use futures_util::TryStreamExt;
    let mut rows=query_as::<_,(i64,String)>("SELECT slot,payload FROM search_checkpoint WHERE slot BETWEEN 101 AND 132 AND length(payload)<=16000000 ORDER BY slot").fetch(&crate::db().0);
    let mut index = Index::default();
    let mut remaining = 16_000_000usize;
    for (i, expected) in manifest.iter().enumerate() {
        let (slot, raw) = rows.try_next().await.ok()??;
        remaining = remaining.checked_sub(raw.len())?;
        if slot != 101 + i as i64 || &hash(i, &raw) != expected {
            return None;
        }
        index.shards[i] = Arc::new(serde_json::from_str(&raw).ok()?);
    }
    Some(index)
}
impl Written {
    pub(super) async fn save(&mut self, version: u64, index: &Index) -> Result<()> {
        let mut remaining = 16_000_000usize;
        let mut next = Vec::new();
        let mut writes = Vec::new();
        for (i, shard) in index.shards.iter().enumerate() {
            let ptr = Arc::downgrade(shard);
            let (key, len) = if let Some((old, key, len)) = self.previous.get(i)
                && old.ptr_eq(&ptr)
            {
                (key.clone(), *len)
            } else {
                let raw =
                    serde_json::to_string(shard).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
                let len = raw.len();
                let key = hash(i, &raw);
                writes.push((101 + i as i64, key.clone(), raw));
                (key, len)
            };
            let Some(left) = remaining.checked_sub(len) else {
                return Ok(());
            };
            remaining = left;
            next.push((ptr, key, len))
        }
        let manifest =
            serde_json::to_string(&next.iter().map(|(_, key, _)| key).collect::<Vec<_>>()).unwrap();
        writes.push((1, checksum(1, version, &manifest), manifest));
        if write(version, writes).await? {
            self.previous = next;
        }
        Ok(())
    }

    pub(super) async fn save_masks(
        &mut self,
        version: u64,
        masks: &[super::grams::Mask],
    ) -> Result<()> {
        let mut keys = Vec::new();
        let mut writes = Vec::new();
        let mut remaining = 16_000_000usize;
        for (i, chunk) in masks.chunks(1024).enumerate() {
            let raw = serde_json::to_string(chunk).map_err(|e| sqlx::Error::Encode(Box::new(e)))?;
            let Some(left) = remaining.checked_sub(raw.len()) else {
                return Ok(());
            };
            remaining = left;
            let key = mask_hash(i, &raw);
            if self.masks.get(i) != Some(&key) {
                writes.push((201 + i as i64, key.clone(), raw))
            }
            keys.push(key);
        }
        let manifest = serde_json::to_string(&keys).unwrap();
        writes.push((2, checksum(2, version, &manifest), manifest));
        if write(version, writes).await? {
            self.masks = keys;
        }
        Ok(())
    }
}
fn mask_hash(i: usize, raw: &str) -> String {
    crate::store::digest(&format!("mask-v2:{i}:{raw}"))
}
pub(super) async fn load_masks(version: u64) -> Option<Vec<super::grams::Mask>> {
    use futures_util::TryStreamExt;
    let keys = recover::<Vec<String>>(version, 2).await?;
    if keys.len() > 157 {
        return None;
    }
    let mut rows=query_as::<_,(i64,String)>("SELECT slot,payload FROM search_checkpoint WHERE slot BETWEEN 201 AND 357 AND length(payload)<=16000000 ORDER BY slot").fetch(&crate::db().0);
    let mut result = Vec::new();
    let mut remaining = 16_000_000usize;
    for (i, key) in keys.iter().enumerate() {
        let (slot, raw) = rows.try_next().await.ok()??;
        remaining = remaining.checked_sub(raw.len())?;
        if slot != 201 + i as i64 || &mask_hash(i, &raw) != key {
            return None;
        }
        let chunk: Vec<super::grams::Mask> = serde_json::from_str(&raw).ok()?;
        if chunk.is_empty() || chunk.len() > 1024 || (i + 1 < keys.len() && chunk.len() != 1024) {
            return None;
        }
        result.extend(chunk);
    }
    Some(result)
}
async fn write(version: u64, writes: Vec<(i64, String, String)>) -> Result<bool> {
    let mut tx = crate::db().0.begin().await?;
    for (slot, key, raw) in writes {
        let done=query("INSERT INTO search_checkpoint(slot,revision,checksum,payload) VALUES($1,$2,$3,$4) ON CONFLICT(slot) DO UPDATE SET revision=excluded.revision,checksum=excluded.checksum,payload=excluded.payload WHERE search_checkpoint.revision<=excluded.revision")
     .bind(slot).bind(version as i64).bind(key).bind(raw).execute(&mut *tx).await?;
        if done.rows_affected() != 1 {
            tx.rollback().await?;
            return Ok(false);
        }
    }
    tx.commit().await?;
    Ok(true)
}
