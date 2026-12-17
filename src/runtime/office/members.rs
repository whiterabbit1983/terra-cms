//! Opt-in accounts. The visitor key, sessions and single-use invitations are distinct random capabilities.
use super::*;
use crate::core::hash;
mod directory;
pub(super) mod mail;
const COOKIE: &str = "__Host-terra_member";
fn random() -> String {
    data_encoding::HEXLOWER.encode(&rand::random::<[u8; 32]>())
}
fn digest(purpose: &str, value: &str) -> String {
    hash(format!("{purpose}:{value}").as_bytes())
}
fn secret(value: &str) -> bool {
    value.len() == 64 && data_encoding::HEXLOWER.decode(value.as_bytes()).is_ok()
}
pub(super) async fn migrate(db: &mut sqlx::AnyConnection) -> Result<()> {
    for &sql in super::schema::MEMBERS {
        sqlx::query(sql).execute(&mut *db).await?;
    }
    Ok(())
}
pub(super) fn routes() -> Router<Office> {
    Router::new()
        .merge(directory::routes())
        .route("/account", get(panel))
        .route("/office/invitations", post(invite))
        .route("/api/member/register", post(register))
        .route("/api/member/login", post(login))
        .route("/api/member/logout", post(logout))
        .route("/api/member/logout-all", post(logout_all))
        .route("/api/member/rotate", post(rotate))
        .route("/api/member", get(profile))
        .route(
            "/api/member/features",
            get(|State(o): State<Office>| async move {
                data(json!({"mail":o.relay.is_some(),"gallery":o.gallery}))
            }),
        )
}
async fn panel() -> Response {
    ([("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),("cache-control","private, no-store"),("referrer-policy","no-referrer"),("x-content-type-options","nosniff")],Html(include_str!("account.html"))).into_response()
}
fn data(value: serde_json::Value) -> Response {
    (
        [
            ("cache-control", "private, no-store"),
            ("x-content-type-options", "nosniff"),
            ("vary", "cookie"),
        ],
        Json(value),
    )
        .into_response()
}
pub(super) fn same_origin(headers: &HeaderMap) -> Result<(), StatusCode> {
    if headers
        .get("sec-fetch-site")
        .is_some_and(|s| s != "same-origin" && s != "none")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(())
}
async fn invite(State(o): State<Office>, h: HeaderMap) -> Reply {
    let actor = o.auth.actor(&h, now())?;
    if !actor.owner() {
        return Err(StatusCode::FORBIDDEN);
    }
    let invitation = random();
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let time = now();
    sqlx::query("DELETE FROM terra_invites WHERE expires<=$1")
        .bind(time)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    sqlx::query("INSERT INTO terra_invites(digest,expires,issuer) VALUES($1,$2,$3)")
        .bind(digest("invite", &invitation))
        .bind(time + 86400)
        .bind(&actor.name)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(data(json!({"invitation":invitation,"expires":time+86400})))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    display: String,
    invitation: String,
}
async fn register(State(o): State<Office>, h: HeaderMap, Json(input): Json<Registration>) -> Reply {
    same_origin(&h)?;
    let display = input.display.trim();
    if !secret(&input.invitation)
        || display.is_empty()
        || display.len() > 120
        || display.chars().any(char::is_control)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let issuer = sqlx::query_scalar::<_, String>(
        "DELETE FROM terra_invites WHERE digest=$1 AND expires>$2 RETURNING issuer",
    )
    .bind(digest("invite", &input.invitation))
    .bind(now())
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::FORBIDDEN)?;
    let key = random();
    let id = random();
    sqlx::query("INSERT INTO terra_members(id,display,secret,created,disabled,issuer) VALUES($1,$2,$3,$4,0,$5)").bind(&id).bind(display).bind(digest("key",&key)).bind(now()).bind(issuer).execute(&mut *tx).await.map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok((StatusCode::CREATED, data(json!({"id":id,"key":key}))).into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Login {
    key: String,
}
async fn login(State(o): State<Office>, h: HeaderMap, Json(input): Json<Login>) -> Reply {
    same_origin(&h)?;
    if !secret(&input.key) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let member = sqlx::query_scalar::<_, String>(
        "UPDATE terra_members SET disabled=disabled WHERE secret=$1 AND disabled=0 RETURNING id",
    )
    .bind(digest("key", &input.key))
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::UNAUTHORIZED)?;
    let token = random();
    let time = now();
    sqlx::query("DELETE FROM terra_member_sessions WHERE expires<=$1")
        .bind(time)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    sqlx::query("DELETE FROM terra_member_sessions WHERE member=$1 AND digest NOT IN (SELECT digest FROM terra_member_sessions WHERE member=$1 ORDER BY expires DESC,digest DESC LIMIT 7)").bind(&member).execute(&mut *tx).await.map_err(unavailable)?;
    sqlx::query("INSERT INTO terra_member_sessions(digest,member,expires) VALUES($1,$2,$3)")
        .bind(digest("session", &token))
        .bind(member)
        .bind(time + 3600)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(cookie(&token, 3600))
}
fn cookie(value: &str, max: u32) -> Response {
    (
        StatusCode::NO_CONTENT,
        [
            (
                "set-cookie",
                format!(
                    "{COOKIE}={value}; Path=/; Max-Age={max}; Secure; HttpOnly; SameSite=Strict"
                ),
            ),
            ("cache-control", "no-store".to_owned()),
        ],
    )
        .into_response()
}
fn session(headers: &HeaderMap) -> Result<Option<String>, StatusCode> {
    let mut key = None;
    for v in headers.get_all("cookie") {
        for pair in v.to_str().map_err(|_| StatusCode::BAD_REQUEST)?.split(';') {
            if let Some((COOKIE, token)) = pair.trim().split_once('=') {
                if key.is_some() || !secret(token) {
                    return Err(StatusCode::UNAUTHORIZED);
                }
                key = Some(digest("session", token));
            }
        }
    }
    Ok(key)
}
pub(super) async fn current(o: &Office, h: &HeaderMap) -> Result<Option<String>, StatusCode> {
    if !o.members {
        return Ok(None);
    }
    let Some(key) = session(h)? else {
        return Ok(None);
    };
    let user=sqlx::query_scalar::<_,String>("SELECT m.id FROM terra_member_sessions s JOIN terra_members m ON s.member=m.id WHERE s.digest=$1 AND s.expires>$2 AND m.disabled=0").bind(key).bind(now()).fetch_optional(&o.pool).await.map_err(unavailable)?.ok_or(StatusCode::UNAUTHORIZED)?;
    Ok(Some(user))
}
async fn logout(State(o): State<Office>, h: HeaderMap, Json(_): Json<serde_json::Value>) -> Reply {
    same_origin(&h)?;
    if let Some(key) = session(&h)? {
        sqlx::query("DELETE FROM terra_member_sessions WHERE digest=$1")
            .bind(key)
            .execute(&o.pool)
            .await
            .map_err(unavailable)?;
    }
    Ok(cookie("", 0))
}
async fn logout_all(State(o): State<Office>, h: HeaderMap, Json(input): Json<Login>) -> Reply {
    revoke(&o, &h, input, false).await
}
async fn rotate(State(o): State<Office>, h: HeaderMap, Json(input): Json<Login>) -> Reply {
    revoke(&o, &h, input, true).await
}
async fn lock_session(
    tx: &mut sqlx::AnyConnection,
    session: &str,
    key: &str,
) -> Result<String, StatusCode> {
    if !secret(key) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    // Serialize with login and reset. Re-check the session after acquiring the member lock.
    let id = sqlx::query_scalar::<_, String>(
        "UPDATE terra_members SET disabled=disabled WHERE secret=$1 AND disabled=0 RETURNING id",
    )
    .bind(digest("key", key))
    .fetch_optional(&mut *tx)
    .await
    .map_err(unavailable)?
    .ok_or(StatusCode::UNAUTHORIZED)?;
    let valid = sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM terra_member_sessions WHERE digest=$1 AND member=$2 AND expires>$3",
    )
    .bind(session)
    .bind(&id)
    .bind(now())
    .fetch_one(&mut *tx)
    .await
    .map_err(unavailable)?;
    if valid != 1 {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(id)
}
async fn revoke(o: &Office, h: &HeaderMap, input: Login, rotate: bool) -> Reply {
    same_origin(h)?;
    let session = session(h)?.ok_or(StatusCode::UNAUTHORIZED)?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let id = lock_session(&mut tx, &session, &input.key).await?;
    let mut response = cookie("", 0);
    if rotate {
        let key = random();
        sqlx::query("UPDATE terra_members SET secret=$1 WHERE id=$2")
            .bind(digest("key", &key))
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
        response = data(json!({"key":key}));
        response
            .headers_mut()
            .insert("set-cookie", cookie("", 0).headers()["set-cookie"].clone());
    }
    for sql in [
        "DELETE FROM terra_member_sessions WHERE member=$1",
        "DELETE FROM terra_member_proofs WHERE member=$1",
    ] {
        sqlx::query(sql)
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(response)
}
async fn profile(State(o): State<Office>, h: HeaderMap) -> Reply {
    let id = current(&o, &h).await?.ok_or(StatusCode::UNAUTHORIZED)?;
    let display = sqlx::query_scalar::<_, String>(
        "SELECT display FROM terra_members WHERE id=$1 AND disabled=0",
    )
    .bind(&id)
    .fetch_one(&o.pool)
    .await
    .map_err(unavailable)?;
    let rows=sqlx::query_as::<_,(String,String,i64,String,i64,i64)>("SELECT o.id,o.status,o.created,o.quote,COALESCE(paid,0),COALESCE(s.refunded,0) FROM terra_orders o LEFT JOIN terra_checkouts p ON p.order_id=o.id LEFT JOIN terra_charge_state s ON s.order_id=o.id JOIN terra_member_orders m ON m.order_id=o.id WHERE m.member=$1 ORDER BY o.created DESC,o.id DESC LIMIT 100").bind(&id).fetch_all(&o.pool).await.map_err(unavailable)?;
    let mut orders = vec![];
    for (order, status, created, raw, paid, refunded) in rows {
        let quote: super::commerce::Quote =
            serde_json::from_str(&raw).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        orders.push(json!({"id":order,"status":status,"created":created,"quote":quote,"paid":paid!=0,"refunded_minor":refunded,"checkout":o.stripe.is_some()&&status=="accepted"&&paid==0}));
    }
    Ok(data(json!({"id":id,"display":display,"orders":orders})))
}
