//! RFC 6238, six digits with a single adjacent time step of clock tolerance.
use crate::{
    audit, db, recovery,
    sessions::{self, MANAGER, VISITOR},
    site,
    store::digest,
};
use axum::{
    Json,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use data_encoding::{BASE32_NOPAD, BASE64};
use laravel::prelude::{Router, Session};
use ring::{aead, hmac};
use serde::Deserialize;
use serde_json::json;
use sqlx::{AnyConnection, AnyPool, Result, query, query_as, query_scalar};

pub async fn init(pool: &AnyPool) -> Result<()> {
    query("CREATE TABLE IF NOT EXISTS second_factors(kind TEXT NOT NULL,account TEXT NOT NULL,seed TEXT NOT NULL,backup TEXT NOT NULL,last_step BIGINT NOT NULL,failures BIGINT NOT NULL,until_ts BIGINT NOT NULL,PRIMARY KEY(kind,account))").execute(pool).await?;
    Ok(())
}

pub async fn remove(conn: &mut AnyConnection, kind: &str, name: &str) -> Result<()> {
    query("DELETE FROM second_factors WHERE kind=$1 AND account=$2")
        .bind(kind)
        .bind(name)
        .execute(conn)
        .await?;
    Ok(())
}

fn key() -> Option<aead::LessSafeKey> {
    let bytes = BASE64
        .decode(std::env::var("TERRA_MFA_KEY").ok()?.as_bytes())
        .ok()?;
    Some(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, &bytes).ok()?,
    ))
}
static REQUIRED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
pub fn configure() {
    if let Some(raw) = std::env::var_os("TERRA_MFA_ROLES") {
        let roles: Vec<_> = raw
            .to_str()
            .expect("Invalid TERRA_MFA_ROLES")
            .split(',')
            .map(|s| s.trim().to_owned())
            .collect();
        assert!(
            enabled()
                && roles.iter().all(|r| !r.is_empty()
                    && r.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))),
            "Required roles need valid names and TERRA_MFA_KEY"
        );
        REQUIRED.set(roles).unwrap()
    }
}
pub fn required(role: &str) -> bool {
    REQUIRED
        .get()
        .is_some_and(|roles| roles.iter().any(|r| r == role || r == "all"))
}
pub async fn enrolled(name: &str) -> Result<bool> {
    Ok(
        query_scalar::<_, String>(
            "SELECT account FROM second_factors WHERE kind=$1 AND account=$2",
        )
        .bind(MANAGER)
        .bind(name)
        .fetch_optional(&db().0)
        .await?
        .is_some(),
    )
}

pub fn enabled() -> bool {
    key().is_some()
}

fn protect(seed: &[u8], account: &str) -> Option<String> {
    let nonce = rand::random::<[u8; 12]>();
    let mut sealed = seed.to_vec();
    key()?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(account.as_bytes()),
            &mut sealed,
        )
        .ok()?;
    Some(BASE64.encode(&[nonce.as_slice(), &sealed].concat()))
}
fn open(raw: &str, account: &str) -> Option<Vec<u8>> {
    let mut data = BASE64.decode(raw.as_bytes()).ok()?;
    let (nonce, sealed) = data.split_at_mut_checked(12)?;
    Some(
        key()?
            .open_in_place(
                aead::Nonce::try_assume_unique_for_key(nonce).ok()?,
                aead::Aad::from(account.as_bytes()),
                sealed,
            )
            .ok()?
            .to_vec(),
    )
}

fn otp(seed: &[u8], step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, seed);
    let mac = hmac::sign(&key, &step.to_be_bytes());
    let bytes = mac.as_ref();
    let i = (bytes[19] & 15) as usize;
    let n = u32::from_be_bytes(bytes[i..i + 4].try_into().unwrap()) & 0x7fff_ffff;
    format!("{:06}", n % 1_000_000)
}
fn verify(seed: &[u8], code: &str, now: i64, last: i64) -> Option<i64> {
    let t = now / 30;
    [t, t - 1, t + 1]
        .into_iter()
        .find(|&step| step > last && otp(seed, step) == code)
}

// Caller holds recovery::LOCK across authentication and session creation.
async fn consume(kind: &str, name: &str, code: &str, disable: bool) -> Result<bool> {
    let mut tx = db().0.begin().await?;
    let Some((raw,backup,last,failures,until))=query_as::<_,(String,String,i64,i64,i64)>("SELECT seed,backup,last_step,failures,until_ts FROM second_factors WHERE kind=$1 AND account=$2").bind(kind).bind(name).fetch_optional(&mut *tx).await? else{return Ok(!disable)};
    let now = site::now() as i64;
    let account = format!("{kind}:{name}");
    if until > now && failures >= 5 {
        return Ok(false);
    }
    let emergency = code.len() == 32 && digest(code) == backup;
    let step = open(&raw, &account).and_then(|seed| verify(&seed, code, now, last));
    if emergency || (disable && step.is_some()) {
        remove(&mut tx, kind, name).await?;
        sessions::clear(&mut tx, kind, name).await?;
        audit::record(
            &mut tx,
            &account,
            if emergency {
                "system.mfa_backup"
            } else {
                "system.mfa_off"
            },
            &account,
            0,
        )
        .await?;
    } else if let Some(step) = step {
        query("UPDATE second_factors SET last_step=$1,failures=0,until_ts=0 WHERE kind=$2 AND account=$3").bind(step).bind(kind).bind(name).execute(&mut *tx).await?;
    } else {
        let (count, until) = if until <= now {
            (1, now + 60)
        } else {
            (failures + 1, until)
        };
        query("UPDATE second_factors SET failures=$1,until_ts=$2 WHERE kind=$3 AND account=$4")
            .bind(count)
            .bind(until)
            .bind(kind)
            .bind(name)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(false);
    }
    tx.commit().await?;
    Ok(true)
}

pub async fn login(kind: &str, name: &str, code: &str) -> bool {
    consume(kind, name, code, false).await.unwrap_or(false)
}

#[derive(Deserialize)]
struct Change {
    kind: String,
    action: String,
    password: String,
    #[serde(default)]
    code: String,
}

async fn change(s: Session, Json(input): Json<Change>) -> Response {
    let _guard = recovery::LOCK.lock().await;
    let kind = input.kind.as_str();
    let name = match kind {
        MANAGER => {
            let Some(u) = crate::manager_identity(&s).await else {
                return StatusCode::UNAUTHORIZED.into_response();
            };
            if input.action == "disable" && required(&u.role) {
                return (StatusCode::FORBIDDEN, "Для этой роли проверка обязательна.")
                    .into_response();
            }
            Some(u.name)
        }
        VISITOR => crate::visitors::current(&s)
            .await
            .ok()
            .flatten()
            .map(|v| v.name),
        _ => None,
    };
    let Some(name) = name else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let hash = digest(&input.password);
    if sessions::credential(&s, kind).await.ok().flatten().as_ref() != Some(&hash) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if input.action == "disable" {
        return if consume(kind, &name, &input.code, true)
            .await
            .unwrap_or(false)
        {
            StatusCode::NO_CONTENT
        } else {
            StatusCode::FORBIDDEN
        }
        .into_response();
    }
    if !enabled() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    if !matches!(
        query_scalar::<_, String>(
            "SELECT account FROM second_factors WHERE kind=$1 AND account=$2"
        )
        .bind(kind)
        .bind(&name)
        .fetch_optional(&db().0)
        .await,
        Ok(None)
    ) {
        return StatusCode::CONFLICT.into_response();
    }
    let account = format!("{kind}:{name}");
    let pending = format!("{kind}_mfa_pending");
    let now = site::now() as i64;
    let reply = |data| ([("cache-control", "private, no-store")], Json(data)).into_response();
    if input.action == "begin" {
        let seed = rand::random::<[u8; 20]>();
        let Some(sealed) = protect(&seed, &account) else {
            return StatusCode::SERVICE_UNAVAILABLE.into_response();
        };
        s.put(&pending, (hash, now, sealed));
        return reply(json!({"secret":BASE32_NOPAD.encode(&seed)}));
    }
    let Some((owner, issued, raw)) = s.get::<(String, i64, String)>(&pending) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if input.action != "confirm" || hash != owner || !(0..300).contains(&(now - issued)) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Some(step) = open(&raw, &account).and_then(|seed| verify(&seed, &input.code, now, -1))
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let backup = format!("{:032x}", rand::random::<u128>());
    let save = async {
        let mut tx = db().0.begin().await?;
        query("INSERT INTO second_factors(kind,account,seed,backup,last_step,failures,until_ts) VALUES($1,$2,$3,$4,$5,0,0)").bind(kind).bind(&name).bind(raw).bind(digest(&backup)).bind(step).execute(&mut *tx).await?;
        sessions::clear(&mut tx, kind, &name).await?;
        audit::record(&mut tx, &account, "system.mfa_on", &account, 0).await?;
        tx.commit().await
    };
    if save.await.is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    s.put(&pending, "");
    reply(json!({"backup":backup}))
}

async fn screen(s: Session) -> Response {
    (
        [("cache-control", "no-store"), ("x-frame-options", "DENY")],
        Html(
            include_str!("../resources/views/mfa.html")
                .replace("__STYLE__", include_str!("../resources/css/mfa.css"))
                .replace("__TOKEN__", &s.token()),
        ),
    )
        .into_response()
}
pub fn routes(r: &mut Router) {
    r.get("/account/mfa", screen);
    r.post("/account/mfa", change);
}

#[cfg(test)]
mod tests {
    #[test]
    fn rfc_vector_and_replay() {
        let seed = b"12345678901234567890";
        assert_eq!(super::otp(seed, 1), "287082");
        assert_eq!(super::verify(seed, "287082", 59, -1), Some(1));
        assert_eq!(super::verify(seed, "287082", 59, 1), None);
    }
}
