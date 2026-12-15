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
}

#[derive(Serialize, Deserialize, PartialEq, Clone)]
#[serde(deny_unknown_fields)]
struct Field {
    key: String,
    label: String,
    kind: String,
    required: bool,
}

type Values = BTreeMap<String, String>;

impl Definition {
    pub fn valid(&self, name: &str) -> bool {
        let valid = |k: &str| {
            !k.is_empty()
                && k.len() <= 48
                && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        let mut keys = HashSet::new();
        valid(name)
            && !self.title.trim().is_empty()
            && self.title.len() <= 240
            && !self.message.trim().is_empty()
            && self.message.len() <= 1024
            && (1..=16).contains(&self.fields.len())
            && self.fields.iter().all(|f| {
                valid(&f.key)
                    && keys.insert(&f.key)
                    && !f.label.trim().is_empty()
                    && f.label.len() <= 240
                    && matches!(
                        f.kind.as_str(),
                        "text" | "email" | "textarea" | "tel" | "checkbox"
                    )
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
            let required = if f.required { " required" } else { "" };
            let key = escape(&f.key);
            html.push_str(&format!("<label>{}", escape(&f.label)));
            if f.kind == "textarea" {
                html.push_str(&format!(
                    r#"<textarea name="{key}" maxlength="4000"{required}></textarea>"#
                ))
            } else {
                let attr = if f.kind == "checkbox" {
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
        html.push_str(
            r#"<button type="submit">Отправить</button><p role="status"></p></fieldset>"#,
        );
        if asynchronous {
            html.push_str(concat!(
                "<script>",
                include_str!("../submit.js"),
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
    let n=query("INSERT INTO form_entries(id,form_name,created,sender,payload,state) VALUES($1,$2,$3,$4,$5,'new') ON CONFLICT(id) DO NOTHING")
        .bind(receipt).bind(name).bind(now).bind(sender).bind(serde_json::to_string(values).unwrap()).execute(pool).await?.rows_affected();
    Ok(if n == 1 {
        StatusCode::CREATED
    } else {
        StatusCode::CONFLICT
    })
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
    match store(&name, &receipt, &digest(&s.token()), &values).await {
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
pub fn routes(r: &mut Router) {
    r.post("/account/forms/{name}", submit);
}
