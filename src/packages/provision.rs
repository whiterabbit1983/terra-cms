use super::*;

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
    let Ok(package) = decode(&raw) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    let Some(bundle) = package.bundle else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut next = (*old).clone();
    let mut conflicts = bundle.stage(&mut next);
    for (name, requirement) in &package.requires {
        let active = ACTIVE.read().unwrap();
        if !active.iter().any(|g| {
            g.manifest.name == *name
                && semver::Version::parse(&g.manifest.version).is_ok_and(|v| {
                    semver::VersionReq::parse(requirement).is_ok_and(|r| r.matches(&v))
                })
        }) {
            conflicts.push(format!("requires:{name} {requirement}"));
        }
    }
    let fingerprint = crate::store::digest(&format!("provision:{}:{}", old.version, raw));
    let Some(token) = req.approval else {
        return (
            [("cache-control", "no-store")],
            Json(json!({"approval":fingerprint,"conflicts":conflicts,"requires":package.requires,"items":bundle.inventory(),"bundle":bundle})),
        )
            .into_response();
    };
    if token != fingerprint {
        return StatusCode::CONFLICT.into_response();
    }
    if !conflicts.is_empty() {
        return (StatusCode::CONFLICT, Json(conflicts)).into_response();
    }
    crate::commit(&u, &old, next, false).await
}
