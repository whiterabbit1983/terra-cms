//! Public contact forms are opt-in, independent from registration and sign-in.
use crate::{db, render::escape, site, store::digest};
use axum::{
    Form,
    extract::Path,
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};
use laravel::prelude::{Router, Session};
use serde::{Deserialize, Serialize};
use sqlx::{AnyPool, query, query_scalar};
use std::collections::{BTreeMap, HashSet};

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    title: String,
    message: String,
    enabled: bool,
    fields: Vec<Field>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    attachment: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handlers: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retention_days: Option<u32>,
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Field {
    key: String,
    label: String,
    kind: String,
    required: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    when: Option<(String, String)>,
}

type Values = BTreeMap<String, String>;

impl Definition {
    fn handles(&self, step: &str) -> bool {
        self.handlers
            .as_ref()
            .map_or(step == "email", |items| items.iter().any(|k| k == step))
    }
    fn valid_chain(&self) -> bool {
        let Some(items) = &self.handlers else {
            return true;
        };
        let mut steps = ["trim", "verified", "notice", "audit", "email"].into_iter();
        items.iter().all(|key| steps.any(|step| step == key))
    }
    pub fn valid(&self, name: &str) -> bool {
        let valid = |k: &str| {
            !k.is_empty()
                && k.len() <= 48
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let mut keys = HashSet::new();
        valid(name)
            && self.valid_chain()
            && self.retention_days.is_none_or(|d| (1..=36500).contains(&d))
            && !self.title.trim().is_empty()
            && self.title.len() <= 240
            && !self.message.trim().is_empty()
            && self.message.len() <= 1024
            && (1..=16).contains(&self.fields.len())
            && self.fields.iter().all(|f| {
                valid(&f.key)
                    && f.when.as_ref().is_none_or(|(key, value)| {
                        keys.contains(key)
                            && self.fields.iter().any(|other| {
                                &other.key == key
                                    && other.when.is_none()
                                    && ((other.kind == "checkbox" && value == "1")
                                        || (other.kind == "select"
                                            && other.options.contains(value)))
                            })
                    })
                    && keys.insert(&f.key)
                    && !f.label.trim().is_empty()
                    && f.label.len() <= 240
                    && if f.kind == "select" {
                        (1..=32).contains(&f.options.len())
                            && f.options.iter().collect::<HashSet<_>>().len() == f.options.len()
                            && f.options.iter().all(|s| {
                                !s.trim().is_empty()
                                    && s.len() <= 128
                                    && !s.chars().any(char::is_control)
                            })
                    } else {
                        f.options.is_empty()
                            && matches!(
                                f.kind.as_str(),
                                "text"
                                    | "email"
                                    | "textarea"
                                    | "tel"
                                    | "checkbox"
                                    | "date"
                                    | "number"
                                    | "time"
                            )
                    }
            })
    }
    fn accepts(&self, values: &Values) -> bool {
        if values
            .keys()
            .any(|k| !self.fields.iter().any(|f| &f.key == k))
        {
            return false;
        }
        self.fields.iter().all(|f| {
            let v = values.get(&f.key).map(String::as_str).unwrap_or_default();
            if f.when
                .as_ref()
                .is_some_and(|(key, expected)| values.get(key) != Some(expected))
            {
                return v.is_empty();
            }
            if v.trim().is_empty() {
                return !f.required && v.len() <= 256;
            }
            if v.contains('\0') {
                return false;
            }
            match f.kind.as_str() {
                "textarea" => v.chars().count() <= 4000,
                "email" => v.len() <= 254 && v.parse::<lettre::Address>().is_ok(),
                "checkbox" => v == "1",
                "select" => f.options.iter().any(|o| o == v),
                "date" => site::valid_date(v),
                "number" => v.len() <= 64 && v.parse::<f64>().is_ok_and(f64::is_finite),
                "time" => {
                    v.len() == 5
                        && v.as_bytes()[2] == b':'
                        && v.bytes()
                            .enumerate()
                            .all(|(i, b)| i == 2 || b.is_ascii_digit())
                        && &v[..2] < "24"
                        && &v[3..] < "60"
                }
                _ => v.chars().count() <= 256 && !v.chars().any(char::is_control),
            }
        })
    }
    pub fn html(&self, name: &str, token: &str, asynchronous: bool) -> String {
        if !self.enabled {
            return String::new();
        }
        let mut html = format!(
            r#"<form class="terra-form" method="post" action="/account/forms/{}"><fieldset><legend>{}</legend><input type="hidden" name="_token" value="{}"><input type="hidden" name="_schema" value="{}"><input type="hidden" name="_receipt" value="{:032x}">"#,
            escape(name),
            escape(&self.title),
            escape(token),
            digest(&serde_json::to_string(self).unwrap()),
            rand::random::<u128>()
        );
        for f in &self.fields {
            let required = if f.required && f.when.is_none() {
                " required"
            } else {
                ""
            };
            let key = escape(&f.key);
            if let Some((field, value)) = &f.when {
                html.push_str(&format!(
                    r#"<label data-if="{}" data-equals="{}" data-needed="{}">{} ({} = {})"#,
                    escape(field),
                    escape(value),
                    f.required,
                    escape(&f.label),
                    escape(field),
                    escape(value)
                ));
            } else {
                html.push_str(&format!("<label>{}", escape(&f.label)));
            }
            if f.kind == "select" {
                html.push_str(&format!(
                    r#"<select name="{key}"{required}><option value="">—</option>"#
                ));
                for v in &f.options {
                    let label = escape(v);
                    html.push_str(&format!(r#"<option value="{label}">{label}</option>"#))
                }
                html.push_str("</select>");
            } else if f.kind == "textarea" {
                html.push_str(&format!(
                    r#"<textarea name="{key}" maxlength="4000"{required}></textarea>"#
                ))
            } else {
                let attr = if f.kind == "number" {
                    "step=any"
                } else if f.kind == "checkbox" {
                    r#"value="1""#
                } else {
                    r#"maxlength="256""#
                };
                html.push_str(&format!(
                    r#"<input name="{key}" type="{}" {attr}{required}>"#,
                    f.kind
                ))
            }
            html.push_str("</label>");
        }
        if self.attachment {
            html.push_str(r#"<label>Вложение TXT, PNG или JPEG до 96 КБ<input type="file" data-private accept=".txt,.png,.jpg,.jpeg"></label>"#)
        }
        html.push_str(
            r#"<button type="submit">Отправить</button><p role="status"></p></fieldset>"#,
        );
        if self.fields.iter().any(|f| f.when.is_some()) {
            html.push_str(concat!(
                "<script>",
                include_str!("../resources/js/public/conditions.js"),
                "</script>"
            ))
        }
        if asynchronous || self.attachment {
            html.push_str(concat!(
                "<script>",
                include_str!("../resources/js/public/submit.js"),
                "</script>"
            ));
        }
        html.push_str("</form>");
        html
    }
}

pub async fn init(pool: &AnyPool) -> sqlx::Result<()> {
    query("CREATE TABLE IF NOT EXISTS form_entries(id TEXT PRIMARY KEY,form_name TEXT NOT NULL,created BIGINT NOT NULL,sender TEXT NOT NULL,payload TEXT NOT NULL,state TEXT NOT NULL)").execute(pool).await?;
    query("CREATE INDEX IF NOT EXISTS form_dates ON form_entries(created)")
        .execute(pool)
        .await?;
    Ok(())
}

static WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
async fn store(
    form: &Definition,
    name: &str,
    receipt: &str,
    sender: &str,
    values: &Values,
) -> sqlx::Result<StatusCode> {
    let _guard = WRITE.lock().await;
    let now = site::now() as i64;
    let pool = &db().0;
    let count: i64 = query_scalar("SELECT COUNT(*) FROM form_entries")
        .fetch_one(pool)
        .await?;
    let recent: i64 =
        query_scalar("SELECT COUNT(*) FROM form_entries WHERE created>$1 AND sender=$2")
            .bind(now - 60)
            .bind(sender)
            .fetch_one(pool)
            .await?;
    let global: i64 = query_scalar("SELECT COUNT(*) FROM form_entries WHERE created>$1")
        .bind(now - 60)
        .fetch_one(pool)
        .await?;
    if count >= 10000 || recent >= 5 || global >= 60 {
        return Ok(StatusCode::TOO_MANY_REQUESTS);
    }
    let mut tx = pool.begin().await?;
    let n=query("INSERT INTO form_entries(id,form_name,created,sender,payload,state) VALUES($1,$2,$3,$4,$5,'new') ON CONFLICT(id) DO NOTHING")
        .bind(receipt).bind(name).bind(now).bind(sender).bind(serde_json::to_string(values).unwrap()).execute(&mut *tx).await?.rows_affected();
    if n == 1 {
        if form.handles("notice") {
            crate::notices::push(
                &mut tx,
                "system.forms",
                "root",
                &format!("Новая заявка: {name} · {receipt}"),
                0,
            )
            .await?;
        }
        if form.handles("audit") {
            crate::audit::record(&mut tx, "system.forms", "inbox.accept", receipt, 0).await?
        }
    }
    tx.commit().await?;
    Ok(if n == 1 {
        StatusCode::CREATED
    } else {
        StatusCode::CONFLICT
    })
}

fn valid_file(raw: &str) -> bool {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if raw.len() > 128_000 {
        return false;
    }
    let Some((ext, encoded)) = raw.split_once(':') else {
        return false;
    };
    let Ok(bytes) = STANDARD.decode(encoded) else {
        return false;
    };
    if bytes.is_empty() {
        return false;
    }
    if ext == "txt" {
        return std::str::from_utf8(&bytes).is_ok_and(|s| !s.contains('\0'));
    }
    let format = match ext {
        "png" => image::ImageFormat::Png,
        "jpg" => image::ImageFormat::Jpeg,
        _ => return false,
    };
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(2048);
    limits.max_image_height = Some(2048);
    limits.max_alloc = Some(16 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().is_ok()
}
async fn submit(
    s: Session,
    Path(name): Path<String>,
    headers: axum::http::HeaderMap,
    Form(mut values): Form<Values>,
) -> Response {
    let current = site();
    let Some(form) = current.webforms.get(&name).filter(|f| f.enabled) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    values.remove("_token");
    let schema = values.remove("_schema").unwrap_or_default();
    let receipt = values.remove("_receipt").unwrap_or_default();
    if schema != digest(&serde_json::to_string(form).unwrap()) {
        return (StatusCode::CONFLICT, "Форма изменилась. Обновите страницу.").into_response();
    }
    if form.handles("trim") {
        for f in &form.fields {
            if matches!(f.kind.as_str(), "text" | "email" | "tel" | "textarea")
                && let Some(v) = values.get_mut(&f.key)
            {
                *v = v.trim().to_owned()
            }
        }
    }
    if form.handles("verified") {
        let _lock = crate::recovery::LOCK.lock().await;
        let Ok(Some(visitor)) = crate::visitors::current(&s).await else {
            return StatusCode::FORBIDDEN.into_response();
        };
        if !matches!(
            query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM verified_mail WHERE kind='visitor' AND account=$1"
            )
            .bind(visitor.name)
            .fetch_one(&db().0)
            .await,
            Ok(1)
        ) {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let attachment = values.remove("_attachment");
    if receipt.len() != 32
        || !receipt.bytes().all(|b| b.is_ascii_hexdigit())
        || !form.accepts(&values)
    {
        return (
            StatusCode::UNPROCESSABLE_ENTITY,
            "Проверьте обязательные поля, длину и формат значений.",
        )
            .into_response();
    }
    if let Some(raw) = attachment {
        if !form.attachment || !valid_file(&raw) {
            return StatusCode::UNPROCESSABLE_ENTITY.into_response();
        }
        values.insert("_attachment".into(), raw);
    }
    let result = store(form, &name, &receipt, &digest(&s.token()), &values).await;
    if form.handles("email") && matches!(result, Ok(StatusCode::CREATED)) {
        crate::recovery::notify_form(&name, &receipt);
    }
    match result {
        Ok(StatusCode::CREATED)
            if headers
                .get("accept")
                .is_some_and(|v| v == "application/json") =>
        {
            (
                StatusCode::CREATED,
                [("cache-control", "no-store")],
                axum::Json(serde_json::json!({"message":form.message})),
            )
                .into_response()
        }
        Ok(StatusCode::CREATED) => (
            StatusCode::CREATED,
            [("cache-control", "no-store")],
            Html(format!(
                r#"<!doctype html><meta charset="utf-8"><p>{}</p><a href="/">На главную</a>"#,
                escape(&form.message)
            )),
        )
            .into_response(),
        Ok(status) => status.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Export {
        offset: u32,
        #[serde(default)]
        form: String,
        #[serde(default)]
        unread: bool,
    },
    List {
        offset: u32,
        #[serde(default)]
        form: String,
        #[serde(default)]
        unread: bool,
    },
    Read {
        id: String,
    },
    Delete {
        id: String,
    },
}

async fn inbox(command: Command, actor: &str) -> sqlx::Result<serde_json::Value> {
    use serde_json::json;
    use sqlx::Row;
    let pool = &db().0;
    if let Command::List {
        offset,
        form,
        unread,
    } = command
    {
        let rows=query("SELECT id,form_name,created,state FROM form_entries WHERE ($1='' OR form_name=$1) AND ($2='' OR state=$2) ORDER BY created DESC,id DESC LIMIT 26 OFFSET $3")
        .bind(form).bind(if unread{"new"}else{""}).bind(offset as i64).fetch_all(pool).await?;
        let entries:Vec<_>=rows.iter().take(25).map(|row|json!({
            "id":row.get::<String,_>(0),"form":row.get::<String,_>(1),"created":row.get::<i64,_>(2),"state":row.get::<String,_>(3)
        })).collect();
        return Ok(json!({"entries":entries,"more":rows.len()>25}));
    }
    let mut tx = pool.begin().await?;
    let (id, action, result) = match command {
        Command::Export {
            offset,
            form,
            unread,
        } => {
            let rows=query("SELECT id,form_name,created,state,payload FROM form_entries WHERE ($1='' OR form_name=$1) AND ($2='' OR state=$2) ORDER BY created DESC,id DESC LIMIT 25 OFFSET $3").bind(form).bind(if unread{"new"}else{""}).bind(i64::from(offset)).fetch_all(&mut *tx).await?;
            let mut entries = Vec::new();
            for row in rows {
                let mut values: Values = serde_json::from_str(row.get::<&str, _>(4))
                    .map_err(|_| sqlx::Error::RowNotFound)?;
                let attached = values.remove("_attachment").is_some();
                entries.push(json!({"id":row.get::<String,_>(0),"form":row.get::<String,_>(1),"created":row.get::<i64,_>(2),"state":row.get::<String,_>(3),"values":values,"attached":attached}));
            }
            (
                format!("{offset}:{}", entries.len()),
                "inbox.export",
                json!({"entries":entries}),
            )
        }
        Command::Read { id } => {
            let payload: String =
                query_scalar("UPDATE form_entries SET state='read' WHERE id=$1 RETURNING payload")
                    .bind(&id)
                    .fetch_one(&mut *tx)
                    .await?;
            let mut fields =
                serde_json::from_str::<Values>(&payload).map_err(|_| sqlx::Error::RowNotFound)?;
            let file = fields.remove("_attachment");
            (id, "inbox.read", json!({"values":fields,"attachment":file}))
        }
        Command::Delete { id } => {
            query("DELETE FROM form_entries WHERE id=$1 RETURNING id")
                .bind(&id)
                .fetch_one(&mut *tx)
                .await?;
            (id, "inbox.delete", json!({"deleted":true}))
        }
        _ => unreachable!(),
    };
    crate::audit::record(&mut tx, actor, action, &id, 0).await?;
    tx.commit().await?;
    Ok(result)
}
async fn manage(s: Session, axum::Json(command): axum::Json<Command>) -> Response {
    let Some(u) = crate::user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match inbox(command, &u.name).await {
        Ok(value) => ([("cache-control", "private, no-store")], axum::Json(value)).into_response(),
        Err(sqlx::Error::RowNotFound) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
async fn remove_old(
    conn: &mut sqlx::AnyConnection,
    name: &str,
    days: u32,
    time: i64,
) -> sqlx::Result<u64> {
    Ok(
        query("DELETE FROM form_entries WHERE form_name=$1 AND created<=$2")
            .bind(name)
            .bind(time - 86400 * i64::from(days))
            .execute(conn)
            .await?
            .rows_affected(),
    )
}
pub(crate) async fn expire(conn: &mut sqlx::AnyConnection, time: i64) -> sqlx::Result<u64> {
    let mut total = 0;
    for (name, form) in &site().webforms {
        if let Some(days) = form.retention_days {
            let n = remove_old(conn, name, days, time).await?;
            if n > 0 {
                crate::audit::record(conn, "system", "inbox.expire", &format!("{name}:{n}"), 0)
                    .await?;
                total += n
            }
        }
    }
    Ok(total)
}
#[tokio::test]
async fn expiry_is_scoped_and_inclusive() {
    sqlx::any::install_default_drivers();
    let pool = sqlx::any::AnyPoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    init(&pool).await.unwrap();
    let mut tx = pool.begin().await.unwrap();
    query("INSERT INTO form_entries VALUES('a','book',10,'','','new'),('b','book',11,'','','read'),('c','other',1,'','','new')").execute(&mut *tx).await.unwrap();
    assert_eq!(remove_old(&mut tx, "book", 1, 86410).await.unwrap(), 1);
    assert_eq!(
        query_scalar::<_, String>("SELECT id FROM form_entries WHERE form_name='book'")
            .fetch_one(&mut *tx)
            .await
            .unwrap(),
        "b"
    );
}
pub fn routes(r: &mut Router) {
    r.post("/admin/inbox", manage);
    r.post("/account/forms/{name}", submit);
}
