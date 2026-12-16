//! Optional SMTP verification. Codes never appear in URLs, logs or plaintext storage.
use crate::{
    audit, db, diagnostics,
    sessions::{self, MANAGER, VISITOR},
    site,
    store::digest,
};
use axum::{
    Json,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use lettre::{
    Address, Message, SmtpTransport, Transport, transport::smtp::authentication::Credentials,
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{AnyConnection, AnyPool, Result, query, query_as, query_scalar};
use std::{env, sync::OnceLock, time::Duration};

struct Mail {
    from: Address,
    transport: SmtpTransport,
}
pub static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
static MAIL: OnceLock<Mail> = OnceLock::new();
static SEND: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(4);

pub fn configured() -> bool {
    MAIL.get().is_some()
}

pub fn configure() {
    let Ok(host) = env::var("TERRA_SMTP_HOST") else {
        return;
    };
    let from = env::var("TERRA_SMTP_FROM")
        .expect("Missing SMTP sender")
        .parse()
        .expect("Invalid SMTP sender");
    let mut transport = if host == "127.0.0.1" {
        SmtpTransport::builder_dangerous(host)
    } else {
        SmtpTransport::starttls_relay(&host).expect("Invalid SMTP relay")
    };
    if let Ok(port) = env::var("TERRA_SMTP_PORT") {
        transport = transport.port(port.parse().expect("Invalid SMTP port"))
    }
    if let Ok(user) = env::var("TERRA_SMTP_USER") {
        transport = transport.credentials(Credentials::new(
            user,
            env::var("TERRA_SMTP_PASSWORD").expect("Missing SMTP password"),
        ))
    }
    assert!(
        MAIL.set(Mail {
            from,
            transport: transport.timeout(Some(Duration::from_secs(10))).build()
        })
        .is_ok()
    )
}

pub async fn init(pool: &AnyPool) -> Result<()> {
    for stmt in [
        "CREATE TABLE IF NOT EXISTS mail_limits(recipient TEXT NOT NULL, issued BIGINT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS verified_mail(kind TEXT NOT NULL,account TEXT NOT NULL,email TEXT NOT NULL,PRIMARY KEY(kind,account))",
        "CREATE TABLE IF NOT EXISTS mail_codes(kind TEXT NOT NULL,account TEXT NOT NULL,purpose TEXT NOT NULL,email TEXT NOT NULL,secret TEXT NOT NULL UNIQUE,issued BIGINT NOT NULL,PRIMARY KEY(kind,account,purpose))",
    ] {
        query(stmt).execute(pool).await?;
    }
    Ok(())
}

pub async fn invalidate(
    conn: &mut AnyConnection,
    kind: &str,
    name: &str,
    forget: bool,
) -> Result<()> {
    query("DELETE FROM mail_codes WHERE kind=$1 AND account=$2")
        .bind(kind)
        .bind(name)
        .execute(&mut *conn)
        .await?;
    if forget {
        query("DELETE FROM verified_mail WHERE kind=$1 AND account=$2")
            .bind(kind)
            .bind(name)
            .execute(conn)
            .await?;
    }
    Ok(())
}

pub const FORM_MAIL: &str = "@form-mail";
fn recipient() -> Option<Address> {
    if !configured() {
        return None;
    }
    env::var("TERRA_FORM_NOTIFY").ok()?.parse().ok()
}
pub async fn queue_form(conn: &mut sqlx::AnyConnection, name: &str, id: &str) -> sqlx::Result<()> {
    let Some(to) = recipient() else { return Ok(()) };
    let body =
        format!("Form: {name}\nReceipt: {id}\nOpen the Terra inbox to review this submission.");
    sqlx::query("INSERT INTO deliveries(id,revision,recipient,pin,body,due,attempts,state) VALUES($1,0,$2,$3,$4,$5,0,'queued')")
.bind(format!("{:032x}",rand::random::<u128>())).bind(FORM_MAIL).bind(crate::store::digest(&to.to_string())).bind(body).bind(crate::site::now() as i64).execute(conn).await?;
    Ok(())
}
pub async fn deliver_form(pin: &str, body: String) -> bool {
    let Some(to) = recipient().filter(|to| crate::store::digest(&to.to_string()) == pin) else {
        return false;
    };
    transmit(to, "Terra: new submission", body).await
}

fn enqueue(to: Address, code: String, verify: bool) {
    let subject = if verify {
        "Terra: confirm email"
    } else {
        "Terra: reset password"
    };
    send(
        to,
        subject,
        format!(
            "Terra CMS\n{subject}\nCode: {code}\nValid for 15 minutes. Do not share it. Ignore this message if you did not request it."
        ),
    );
}

fn send(to: Address, subject: &'static str, body: String) {
    tokio::spawn(async move {
        if !transmit(to, subject, body).await {
            diagnostics::report("mail", 0, site().version, "Не удалось отправить письмо").await;
        }
    });
}
async fn transmit(to: Address, subject: &'static str, body: String) -> bool {
    let Ok(permit) = SEND.acquire().await else {
        return false;
    };
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let mail = MAIL.get()?;
        let msg = Message::builder()
            .from(mail.from.clone().into())
            .to(to.into())
            .subject(subject)
            .body(body)
            .ok()?;
        mail.transport.send(&msg).ok()
    })
    .await;
    matches!(result, Ok(Some(_)))
}

#[derive(Deserialize)]
struct Request {
    kind: String,
    name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    code: String,
    action: String,
}

async fn signed_in(s: &Session, kind: &str, name: &str) -> bool {
    match kind {
        MANAGER => crate::user(s).await.is_some_and(|u| u.name == name),
        VISITOR => crate::visitors::current(s)
            .await
            .ok()
            .flatten()
            .is_some_and(|v| v.name == name),
        _ => false,
    }
}

async fn issue(input: &Request, verify: bool) -> Result<()> {
    let Ok(address) = input.email.parse::<Address>() else {
        return Err(sqlx::Error::RowNotFound);
    };
    let kind = &input.kind;
    let name = &input.name;
    let mut tx = db().0.begin().await?;
    let now = site::now() as i64;
    let valid = if verify {
        let sql = if kind == MANAGER {
            "SELECT name FROM accounts WHERE name=$1 AND token=$2"
        } else {
            "SELECT name FROM visitors WHERE name=$1 AND token=$2"
        };
        query_scalar::<_, String>(sql)
            .bind(name)
            .bind(digest(&input.password))
            .fetch_optional(&mut *tx)
            .await?
            .is_some()
    } else {
        query_scalar::<_, String>(
            "SELECT account FROM verified_mail WHERE kind=$1 AND account=$2 AND email=$3",
        )
        .bind(kind)
        .bind(name)
        .bind(&input.email)
        .fetch_optional(&mut *tx)
        .await?
        .is_some()
    };
    if !valid {
        return Err(sqlx::Error::RowNotFound);
    }
    query("DELETE FROM mail_limits WHERE issued<=$1")
        .bind(now - 60)
        .execute(&mut *tx)
        .await?;
    let recipient = digest(&input.email.to_lowercase());
    let count: i64 = query_scalar("SELECT COUNT(*) FROM mail_limits")
        .fetch_one(&mut *tx)
        .await?;
    let sent: i64 = query_scalar("SELECT COUNT(*) FROM mail_limits WHERE recipient=$1")
        .bind(&recipient)
        .fetch_one(&mut *tx)
        .await?;
    if count >= 60 || sent >= 4 {
        return Err(sqlx::Error::Protocol("rate".into()));
    }
    let purpose = if verify { "verify" } else { "reset" };
    let code = format!("{:032x}", rand::random::<u128>());
    let n=query("INSERT INTO mail_codes(kind,account,purpose,email,secret,issued) VALUES($1,$2,$3,$4,$5,$6)
        ON CONFLICT(kind,account,purpose) DO UPDATE SET email=excluded.email,secret=excluded.secret,issued=excluded.issued WHERE mail_codes.issued<=$7")
        .bind(kind).bind(name).bind(purpose).bind(&input.email).bind(digest(&code)).bind(now).bind(now-60).execute(&mut *tx).await?.rows_affected();
    if n == 0 {
        return Err(sqlx::Error::Protocol("rate".into()));
    }
    query("INSERT INTO mail_limits(recipient,issued) VALUES($1,$2)")
        .bind(recipient)
        .bind(now)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    enqueue(address, code, verify);
    Ok(())
}

async fn confirm(input: &Request, verify: bool) -> Result<Option<String>> {
    let kind = &input.kind;
    let name = &input.name;
    let mut tx = db().0.begin().await?;
    let email=query_scalar::<_,String>("DELETE FROM mail_codes WHERE kind=$1 AND account=$2 AND purpose=$3 AND secret=$4 AND issued>$5 RETURNING email")
        .bind(kind).bind(name).bind(if verify{"verify"}else{"reset"}).bind(digest(&input.code)).bind(site::now() as i64-900).fetch_one(&mut *tx).await?;
    let result = if verify {
        query("INSERT INTO verified_mail(kind,account,email) VALUES($1,$2,$3) ON CONFLICT(kind,account) DO UPDATE SET email=excluded.email")
            .bind(kind).bind(name).bind(email).execute(&mut *tx).await?;
        None
    } else {
        query_as::<_, (String,)>(
            "SELECT account FROM verified_mail WHERE kind=$1 AND account=$2 AND email=$3",
        )
        .bind(kind)
        .bind(name)
        .bind(email)
        .fetch_one(&mut *tx)
        .await?;
        let key = format!(
            "{:032x}{:032x}",
            rand::random::<u128>(),
            rand::random::<u128>()
        );
        let sql = if kind == MANAGER {
            "UPDATE accounts SET token=$1 WHERE name=$2"
        } else {
            "UPDATE visitors SET token=$1 WHERE name=$2"
        };
        if query(sql)
            .bind(digest(&key))
            .bind(name)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            != 1
        {
            return Err(sqlx::Error::RowNotFound);
        }
        sessions::clear(&mut tx, kind, name).await?;
        Some(key)
    };
    invalidate(&mut tx, kind, name, false).await?;
    let event = if verify {
        "system.verify"
    } else {
        "system.recover"
    };
    audit::record(&mut tx, "mail", event, &format!("{kind} · {name}"), 0).await?;
    tx.commit().await?;
    Ok(result)
}

async fn handle(s: Session, Json(input): Json<Request>) -> Response {
    if !configured() {
        return StatusCode::NOT_FOUND.into_response();
    }
    if !matches!(input.kind.as_str(), MANAGER | VISITOR)
        || input.kind == MANAGER && input.name == "root"
        || input.name.len() > 96
        || input.email.len() > 254
        || input.code.len() > 64
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let _guard = LOCK.lock().await;
    let verify = matches!(input.action.as_str(), "bind" | "verify");
    if verify && !signed_in(&s, &input.kind, &input.name).await {
        return StatusCode::FORBIDDEN.into_response();
    }
    let result = match input.action.as_str() {
        "request" => {
            let _ = issue(&input, false).await;
            return StatusCode::ACCEPTED.into_response();
        }
        "bind" => issue(&input, true).await.map(|_| None),
        "verify" | "reset" => confirm(&input, verify).await,
        _ => return StatusCode::BAD_REQUEST.into_response(),
    };
    match result {
        Ok(key) => (
            [("cache-control", "private, no-store")],
            Json(json!({"key":key})),
        )
            .into_response(),
        Err(sqlx::Error::Protocol(_)) => StatusCode::TOO_MANY_REQUESTS.into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::BAD_REQUEST.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn screen(s: Session) -> Response {
    if !configured() {
        return StatusCode::NOT_FOUND.into_response();
    }
    (
        [
            ("cache-control", "no-store"),
            ("x-frame-options", "DENY"),
            ("referrer-policy", "no-referrer"),
        ],
        Html(
            include_str!("../resources/views/recovery.html")
                .replace("__STYLE__", include_str!("../resources/css/recovery.css"))
                .replace("__TOKEN__", &s.token()),
        ),
    )
        .into_response()
}

pub fn routes(r: &mut Router) {
    r.get("/account/recovery", screen);
    r.post("/account/recovery", handle);
}
