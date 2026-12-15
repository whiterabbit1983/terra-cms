use super::*;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Bundle {
    #[serde(default)]
    pub(crate) templates: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) chunks: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) settings: BTreeMap<String, String>,
}

impl Bundle {
    pub(super) fn valid(&self) -> bool {
        let n = self.templates.len() + self.chunks.len() + self.settings.len();
        (1..=64).contains(&n)
            && serde_json::to_vec(self).is_ok_and(|v| v.len() <= 256000)
            && self
                .templates
                .keys()
                .chain(self.chunks.keys())
                .chain(self.settings.keys())
                .all(|k| {
                    !k.is_empty()
                        && k.len() <= 64
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                })
    }
}

#[derive(Deserialize)]
pub struct Request {
    name: String,
    version: u64,
    approval: Option<String>,
}

pub async fn apply(s: Session, Json(req): Json<Request>) -> Response {
    let _save = crate::SAVE.lock().await;
    let _packages = UPDATE.lock().await;
    let Some(u) = user(&s).await.filter(|u| u.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let old = crate::site();
    if old.version != req.version {
        return StatusCode::CONFLICT.into_response();
    }
    let Ok(raw) = query_scalar::<_, String>("SELECT manifest FROM packages WHERE name=$1")
        .bind(&req.name)
        .fetch_one(&db().0)
        .await
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Some(bundle) = decode(&raw).ok().and_then(|p| p.bundle) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let fingerprint = crate::store::digest(&raw);
    let Some(token) = req.approval else {
        return (
            [("cache-control", "no-store")],
            Json(json!({"approval":fingerprint,"bundle":bundle})),
        )
            .into_response();
    };
    if token != fingerprint {
        return StatusCode::CONFLICT.into_response();
    }
    let mut next = (*old).clone();
    if !next.provision(bundle.templates, bundle.chunks, bundle.settings) {
        return (
            StatusCode::CONFLICT,
            "Элемент уже существует. Ничего не установлено.",
        )
            .into_response();
    }
    crate::commit(&u, &old, next, false).await
}
