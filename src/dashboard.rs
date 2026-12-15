use crate::{CACHE, db, site};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

static REQUESTS: AtomicU64 = AtomicU64::new(0);
static HITS: AtomicU64 = AtomicU64::new(0);
static MISSING: AtomicU64 = AtomicU64::new(0);
static ERRORS: AtomicU64 = AtomicU64::new(0);

pub fn response(status: u16) {
    REQUESTS.fetch_add(1, Relaxed);
    if status == 404 {
        MISSING.fetch_add(1, Relaxed);
    }
    if status >= 500 {
        ERRORS.fetch_add(1, Relaxed);
    }
}

pub fn hit() {
    HITS.fetch_add(1, Relaxed);
}

pub fn scoped(role: &str) -> Option<Value> {
    let current = site();
    let widgets = current.dashboards.get(role)?;
    let now = site::now();
    let mut content = current.indicators(now, role);
    content.as_object_mut()?.retain(|key, _| {
        widgets.iter().any(|w| {
            w == if key == "schedule" {
                "schedule"
            } else {
                "content"
            }
        })
    });
    Some(json!({"version":current.version,"now":now,"widgets":widgets,"content":content}))
}

pub async fn summary() -> sqlx::Result<Value> {
    let (accounts,visitors,pending,images,packages,enabled,downloads)=sqlx::query_as::<_,(i64,i64,i64,i64,i64,i64,i64)>(
        "SELECT (SELECT COUNT(*) FROM accounts),(SELECT COUNT(*) FROM visitors),(SELECT COUNT(*) FROM applicants),
        (SELECT COUNT(*) FROM media),(SELECT COUNT(*) FROM packages),(SELECT COUNT(*) FROM packages WHERE enabled=1),(SELECT COUNT(*) FROM downloads)"
    ).fetch_one(&db().0).await?;
    let mut history = db().history().await?;
    history.truncate(5);
    let current = site();
    let now = site::now();
    let content = current.indicators(now, "admin");
    let input=json!({"version":current.version,"now":now,"active":content["active"],"published":content["published"]}).to_string();
    let extensions = tokio::task::spawn_blocking(move || crate::packages::dashboard(&input))
        .await
        .unwrap_or_default();
    let cache = CACHE.lock().unwrap();
    let fresh = cache.version == current.version && cache.expires > site::now();
    Ok(json!({
        "version":current.version,"now":now,"content":content,"history":history,"extensions":extensions,
        "accounts":accounts+1,"visitors":visitors,"pending":pending,"images":images,"downloads":downloads,
        "enabled":enabled,"packages":packages,"cache_pages":if fresh{cache.pages.len()}else{0},
        "cache_bytes":if fresh{cache.bytes}else{0},
        "search_index":current.index_status(),
        "fragment_hits":crate::render::fragments::hits(),"requests":REQUESTS.load(Relaxed),"hits":HITS.load(Relaxed),"missing":MISSING.load(Relaxed),"errors":ERRORS.load(Relaxed)
    }))
}
