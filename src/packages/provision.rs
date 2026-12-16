use super::*;

#[derive(Deserialize)]
pub struct Request {
    name: String,
    version: u64,
    approval: Option<String>,
    #[serde(default)]
    update: bool,
}

pub async fn apply(s: Session, Json(req): Json<Request>) -> Response {
    let _save = crate::SAVE.lock().await;
    let _packages = UPDATE.lock().await;
    let Some(u) = user(&s).await.filter(|u| u.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(old) = crate::db().materialize(crate::site()).await else {
        return axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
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
    let previous = if req.update {
        let Ok(prior) =
            query_scalar::<_, String>("SELECT manifest FROM previous_packages WHERE name=$1")
                .bind(&req.name)
                .fetch_one(&db().0)
                .await
        else {
            return StatusCode::CONFLICT.into_response();
        };
        let Some(base) = decode(&prior).ok().and_then(|p| p.bundle) else {
            return StatusCode::CONFLICT.into_response();
        };
        Some(base)
    } else {
        None
    };
    let mut next = (*old).clone();
    let mut conflicts = bundle.stage(&mut next, previous.as_ref());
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
    let fingerprint = crate::store::digest(
        &serde_json::to_string(&("provision", old.version, &raw, &previous)).unwrap(),
    );
    let Some(token) = req.approval else {
        return (
            [("cache-control", "no-store")],
            Json(json!({"approval":fingerprint,"conflicts":conflicts,"requires":package.requires,"previous":previous,"items":bundle.inventory(req.update),"bundle":bundle})),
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
