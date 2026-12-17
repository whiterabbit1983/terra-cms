//! High-entropy single-use email proofs. Never put secrets into URLs or SQL logs.
use super::*;
use lettre::{
    Address, Message, SmtpTransport, Transport, transport::smtp::authentication::Credentials,
};
use std::time::Duration;
use tokio::sync::Semaphore;

pub(crate) struct Relay {
    from: Address,
    transport: SmtpTransport,
    limit: Arc<Semaphore>,
}
impl Relay {
    pub(crate) fn load() -> Result<Self> {
        let host = env::var("TERRA_SMTP_HOST")?;
        let from = env::var("TERRA_SMTP_FROM")?.parse()?;
        let mut builder = if host == "127.0.0.1" {
            ensure!(
                env::var_os("TERRA_SMTP_USER").is_none(),
                "Loopback testing must not use credentials"
            );
            SmtpTransport::builder_dangerous(host)
        } else {
            SmtpTransport::starttls_relay(&host)?
        };
        if let Ok(port) = env::var("TERRA_SMTP_PORT") {
            builder = builder.port(port.parse()?);
        }
        if let Ok(name) = env::var("TERRA_SMTP_USER") {
            builder = builder.credentials(Credentials::new(name, env::var("TERRA_SMTP_PASSWORD")?));
        }
        Ok(Self {
            from,
            transport: builder.timeout(Some(Duration::from_secs(8))).build(),
            limit: Arc::new(Semaphore::new(4)),
        })
    }
}
pub(crate) fn routes() -> Router<Office> {
    Router::new()
        .route("/api/member/mail/verify", post(verify))
        .route("/api/member/mail/confirm", post(confirm))
        .route("/api/member/mail/recover", post(recover))
        .route("/api/member/mail/reset", post(reset))
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {
    email: String,
    key: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recover {
    email: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proof {
    code: String,
}
async fn verify(State(o): State<Office>, h: HeaderMap, Json(input): Json<Verify>) -> Reply {
    same_origin(&h)?;
    let token = session(&h)?.ok_or(StatusCode::UNAUTHORIZED)?;
    issue(o, input.email, Some((token, input.key))).await
}
async fn recover(State(o): State<Office>, h: HeaderMap, Json(input): Json<Recover>) -> Reply {
    same_origin(&h)?;
    issue(o, input.email, None).await
}
async fn issue(o: Office, email: String, member: Option<(String, String)>) -> Reply {
    let relay = o.relay.clone().ok_or(StatusCode::NOT_FOUND)?;
    let permit = relay
        .limit
        .clone()
        .try_acquire_owned()
        .map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    let email = email.trim();
    if email.len() > 254 || email.chars().any(char::is_control) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    let to = email
        .parse::<Address>()
        .map_err(|_| StatusCode::UNPROCESSABLE_ENTITY)?;
    let time = now();
    let purpose = if member.is_some() {
        "verify"
    } else {
        "recover"
    };
    let code = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let member = match member {
        Some((token, key)) => Some(lock_session(&mut tx, &token, &key).await?),
        None => None,
    };
    sqlx::query("DELETE FROM terra_member_proofs WHERE expires<=$1")
        .bind(time)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    let id = if let Some(id) = member {
        let bound = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM terra_member_mail WHERE member=$1 OR email=$2",
        )
        .bind(&id)
        .bind(email)
        .fetch_one(&mut *tx)
        .await
        .map_err(unavailable)?;
        (bound == 0).then_some(id)
    } else {
        sqlx::query_scalar::<_, String>("SELECT member FROM terra_member_mail JOIN terra_members ON id=member WHERE email=$1 AND disabled=0")
            .bind(email)
            .fetch_optional(&mut *tx)
            .await
            .map_err(unavailable)?
    };
    let mut send = false;
    if let Some(id) = id {
        let result=sqlx::query("INSERT INTO terra_member_proofs(member,purpose,email,digest,expires) VALUES($1,$2,$3,$4,$5) ON CONFLICT(member,purpose) DO UPDATE SET email=excluded.email,digest=excluded.digest,expires=excluded.expires WHERE terra_member_proofs.expires<=$6")
    .bind(id).bind(purpose).bind(email).bind(digest(purpose,&code)).bind(time+900).bind(time+840).execute(&mut *tx).await.map_err(unavailable)?;
        send = result.rows_affected() == 1;
    }
    tx.commit().await.map_err(unavailable)?;
    if send {
        let message=Message::builder().from(relay.from.clone().into()).to(to.into()).subject(format!("Terra account: {purpose}")).body(format!("Code: {code}\nValid for 15 minutes. If you did not request this, ignore this message.")).map_err(|_|StatusCode::SERVICE_UNAVAILABLE)?;
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            if relay.transport.send(&message).is_err() {
                eprintln!("Member mail delivery failed");
            }
        });
    }
    Ok(StatusCode::ACCEPTED.into_response())
}
async fn confirm(State(o): State<Office>, h: HeaderMap, Json(input): Json<Proof>) -> Reply {
    same_origin(&h)?;
    let user = current(&o, &h).await?.ok_or(StatusCode::UNAUTHORIZED)?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let email=sqlx::query_scalar::<_,String>("DELETE FROM terra_member_proofs WHERE purpose='verify' AND member=$1 AND digest=$2 AND expires>$3 RETURNING email")
 .bind(&user).bind(digest("verify",&input.code)).bind(now()).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(StatusCode::FORBIDDEN)?;
    let inserted = sqlx::query(
        "INSERT INTO terra_member_mail(member,email) VALUES($1,$2) ON CONFLICT DO NOTHING",
    )
    .bind(user)
    .bind(email)
    .execute(&mut *tx)
    .await
    .map_err(unavailable)?;
    if inserted.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
async fn reset(State(o): State<Office>, h: HeaderMap, Json(input): Json<Proof>) -> Reply {
    same_origin(&h)?;
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    // Same lock order as credential rotation. Recheck the proof after waiting.
    sqlx::query("UPDATE terra_members SET disabled=disabled WHERE id=(SELECT member FROM terra_member_proofs WHERE purpose='recover' AND digest=$1 AND expires>$2)").bind(digest("recover",&input.code)).bind(now()).execute(&mut *tx).await.map_err(unavailable)?;
    let (id,email)=sqlx::query_as::<_,(String,String)>("DELETE FROM terra_member_proofs WHERE purpose='recover' AND digest=$1 AND expires>$2 RETURNING member,email").bind(digest("recover",&input.code)).bind(now()).fetch_optional(&mut *tx).await.map_err(unavailable)?.ok_or(StatusCode::FORBIDDEN)?;
    let key = random();
    let changed=sqlx::query("UPDATE terra_members SET secret=$1 WHERE id=$2 AND disabled=0 AND EXISTS (SELECT 1 FROM terra_member_mail WHERE member=$2 AND email=$3)").bind(digest("key",&key)).bind(&id).bind(email).execute(&mut *tx).await.map_err(unavailable)?;
    if changed.rows_affected() != 1 {
        return Err(StatusCode::FORBIDDEN);
    }
    for stmt in [
        "DELETE FROM terra_member_sessions WHERE member=$1",
        "DELETE FROM terra_member_proofs WHERE member=$1",
    ] {
        sqlx::query(stmt)
            .bind(&id)
            .execute(&mut *tx)
            .await
            .map_err(unavailable)?;
    }
    tx.commit().await.map_err(unavailable)?;
    Ok(data(json!({"key":key})))
}
