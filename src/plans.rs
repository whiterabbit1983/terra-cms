//! Short-lived review receipts. A restart invalidates all outstanding approvals.
use super::*;
use data_encoding::HEXLOWER;
use ring::hmac;
use serde_json::json;
use std::sync::LazyLock;

static SIGNER: LazyLock<hmac::Key> =
    LazyLock::new(|| hmac::Key::new(hmac::HMAC_SHA256, &rand::random::<[u8; 32]>()));

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    site: Site,
    approval: Option<Approval>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    until: u64,
    signature: String,
}

pub async fn review(s: Session, Json(req): Json<Request>) -> Response {
    let _guard = SAVE.lock().await;
    let Some(u) = user(&s).await.filter(|v| v.editor() && v.allows("direct")) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(old) = db().materialize(site()).await else {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    };
    let mut next = req.site;
    if next.version != old.version {
        return StatusCode::CONFLICT.into_response();
    }
    if !u.admin()
        && (!old.restore_sources(&mut next, &u.role) || !old.restore_masked(&mut next, &u.role))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !site::editorial::direct_allowed(&old, &next, &u.role) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let now = site::now();
    let until = req.approval.as_ref().map_or(now + 900, |a| a.until);
    let Ok(payload) = serde_json::to_vec(&("site-plan-v1", until, &u.name, &u.role, &next)) else {
        return StatusCode::UNPROCESSABLE_ENTITY.into_response();
    };
    if let Some(approval) = req.approval {
        if until <= now
            || !HEXLOWER
                .decode(approval.signature.as_bytes())
                .is_ok_and(|tag| hmac::verify(&SIGNER, &payload, &tag).is_ok())
        {
            return StatusCode::CONFLICT.into_response();
        }
        // commit re-runs permissions, validation, locks and extensions under SAVE.
        return commit(&u, &old, next, false).await;
    }
    if let Err(response) = prepare_commit(&u, &old, &mut next).await {
        return response;
    }
    let events = old.audit_changes(&next);
    let signature = HEXLOWER.encode(hmac::sign(&SIGNER, &payload).as_ref());
    ([("cache-control","no-store")],Json(json!({"version":old.version,"count":events.len(),"events":events.into_iter().take(200).collect::<Vec<_>>(),"approval":{"until":until,"signature":signature}}))).into_response()
}
