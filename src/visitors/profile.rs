use super::{IntoResponse, Json, Response, Session, StatusCode as Code, db, json};
use serde::{Deserialize, Serialize};
use sqlx::{Result, query, query_as};

use std::collections::BTreeMap;
#[derive(Default, Serialize, Deserialize, PartialEq, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Community {
    pub(crate) fields: BTreeMap<String, String>,
    pub(crate) signup: Vec<String>,
    pub(crate) sections: BTreeMap<String, String>,
    pub(crate) after_login: Option<u32>,
    pub(crate) after_logout: Option<u32>,
}
impl Community {
    pub(crate) fn registration(&self, custom: BTreeMap<String, String>) -> Option<String> {
        let p = Profile {
            custom,
            ..Default::default()
        };
        (p.valid(self)
            && self.signup.len() == p.custom.len()
            && self.signup.iter().all(|k| {
                p.custom.get(k).is_some_and(|v| {
                    !v.trim().is_empty() && (self.fields[k] != "checkbox" || v == "1")
                })
            }))
        .then(|| json!(p).to_string())
    }
    pub(crate) fn controls(&self) -> String {
        self.signup
            .iter()
            .map(|k| {
                let kind = &self.fields[k];
                let attr = if kind == "number" { "step=any" } else { "" };
                format!(
                    r#"<label>{k}<input data-field="{k}" type="{kind}" required {attr}></label>"#
                )
            })
            .collect()
    }
    pub(crate) fn valid(&self) -> bool {
        self.sections.len() <= 8
            && self
                .sections
                .keys()
                .all(|k| !k.trim().is_empty() && k.len() <= 128)
            && self.signup.len() <= 16
            && self
                .signup
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                == self.signup.len()
            && self.signup.iter().all(|k| self.fields.contains_key(k))
            && self.fields.len() <= 16
            && self.fields.iter().all(|(k, t)| {
                !k.is_empty()
                    && k.len() <= 48
                    && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    && !matches!(k.as_str(), "constructor" | "prototype")
                    && matches!(t.as_str(), "text" | "number" | "date" | "checkbox")
            })
    }
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Profile {
    display: String,
    first: String,
    last: String,
    city: String,
    bio: String,
    custom: BTreeMap<String, String>,
}
impl Profile {
    fn section(&self, mut source: &str, name: &str) -> String {
        let mut text = String::new();
        while let Some((head, rest)) = source.split_once("[[+") {
            let Some((key, tail)) = rest.split_once("]]") else {
                break;
            };
            let value = match key {
                "name" => name,
                "display" => &self.display,
                "first" => &self.first,
                "last" => &self.last,
                "city" => &self.city,
                "bio" => &self.bio,
                k => k
                    .strip_prefix("custom.")
                    .and_then(|k| self.custom.get(k))
                    .map_or("", String::as_str),
            };
            if text.len() + head.len() + value.len() > 32768 {
                return String::new();
            }
            text.push_str(head);
            text.push_str(value);
            source = tail;
        }
        if text.len() + source.len() > 32768 {
            return String::new();
        }
        text.push_str(source);
        text
    }
    fn valid(&self, schema: &Community) -> bool {
        self.custom.iter().all(|(k, v)| {
            v.len() <= 512
                && !v.chars().any(char::is_control)
                && schema.fields.get(k).is_some_and(|t| {
                    v.is_empty()
                        || match t.as_str() {
                            "date" => crate::site::valid_date(v),
                            "number" => v.parse::<f64>().is_ok_and(f64::is_finite),
                            "checkbox" => matches!(v.as_str(), "0" | "1"),
                            _ => true,
                        }
                })
        }) && [&self.display, &self.first, &self.last, &self.city]
            .iter()
            .all(|v| v.len() <= 128 && !v.chars().any(char::is_control))
            && self.bio.len() <= 2000
            && !self.bio.contains('\0')
    }
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    Read,
    Save { token: String, profile: Profile },
}
async fn run(s: Session, cmd: Command) -> Result<Response> {
    let _lock = crate::recovery::LOCK.lock().await;
    let Some(visitor) = super::current(&s).await? else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let name = visitor.name;
    let site = crate::site();
    let mut tx = db().0.begin().await?;
    let (mut token, raw) =
        query_as::<_, (String, String)>("SELECT token,data FROM visitor_profile WHERE owner=$1")
            .bind(&name)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or_else(|| ("".into(), "{}".into()));
    let profile = match cmd {
        Command::Read => {
            serde_json::from_str::<Profile>(&raw).map_err(|e| sqlx::Error::Decode(Box::new(e)))?
        }
        Command::Save {
            token: expected,
            profile,
        } => {
            if expected != token {
                return Ok(Code::CONFLICT.into_response());
            }
            if !profile.valid(&site.community) {
                return Ok(Code::UNPROCESSABLE_ENTITY.into_response());
            }
            token = format!("{:032x}", rand::random::<u128>());
            query("INSERT INTO visitor_profile(owner,token,data) VALUES($1,$2,$3) ON CONFLICT(owner) DO UPDATE SET token=excluded.token,data=excluded.data").bind(&name).bind(&token).bind(json!(profile).to_string()).execute(&mut *tx).await?;
            crate::audit::record(&mut tx, "visitor", "visitor.profile", &name, 0).await?;
            profile
        }
    };
    let mail = sqlx::query_scalar::<_, String>(
        "SELECT email FROM verified_mail WHERE kind='visitor' AND account=$1",
    )
    .bind(&name)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let sections = site
        .community
        .sections
        .iter()
        .map(|(label, key)| {
            let source = site.account_chunk(key).unwrap_or_default();
            (label, profile.section(source, &name))
        })
        .collect::<BTreeMap<_, _>>();
    let data = json!({"sections":sections,"name":name,"token":token,"profile":profile,"schema":site.community.fields,"verified_email":mail,"mail_enabled":crate::recovery::configured()});
    Ok(([("cache-control", "private, no-store")], Json(data)).into_response())
}
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Logins {
    List,
    Revoke { id: String },
    Others,
}
async fn personal(s: Session, cmd: Logins) -> Result<Response> {
    let _guard = crate::recovery::LOCK.lock().await;
    let Some(visitor) = super::current(&s).await? else {
        return Ok(Code::UNAUTHORIZED.into_response());
    };
    let id = crate::sessions::handle(&s, "visitor").ok_or(sqlx::Error::RowNotFound)?;
    let mut tx = db().0.begin().await?;
    let name = visitor.name;
    if !matches!(cmd, Logins::List) {
        let all = matches!(cmd, Logins::Others);
        let target = if let Logins::Revoke { id } = cmd {
            id
        } else {
            String::new()
        };
        let n=query("DELETE FROM active_logins WHERE kind='visitor' AND account=$1 AND id<>$2 AND (id=$3 OR $4=1)").bind(&name).bind(&id).bind(target).bind(i64::from(all)).execute(&mut *tx).await?.rows_affected();
        if !all && n == 0 {
            return Ok(Code::NOT_FOUND.into_response());
        }
        crate::audit::record(&mut tx, "visitor", "visitor.sessions", &name, 0).await?;
    }
    let rows=query_as::<_,(String,i64,i64)>("SELECT id,started,seen FROM active_logins WHERE kind='visitor' AND account=$1 AND started>$2 ORDER BY seen DESC,id LIMIT 100").bind(name).bind(crate::site::now() as i64-crate::sessions::TTL).fetch_all(&mut *tx).await?;
    tx.commit().await?;
    Ok(([("cache-control","private, no-store")],Json(rows.into_iter().map(|(key,start,seen)|json!({"id":key,"current":id==key,"start":start,"seen":seen})).collect::<Vec<_>>())).into_response())
}
pub async fn sessions(s: Session, Json(cmd): Json<Logins>) -> Response {
    personal(s, cmd)
        .await
        .unwrap_or_else(|_| Code::SERVICE_UNAVAILABLE.into_response())
}
pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    run(s, cmd)
        .await
        .unwrap_or_else(|_| Code::SERVICE_UNAVAILABLE.into_response())
}
