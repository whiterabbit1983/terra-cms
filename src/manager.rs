use crate::{db, site, user};
use axum::{
    Json,
    extract::Path,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::prelude::{Router, Session};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Action {
    Dashboard,
    Suggestions {
        title: String,
        content: String,
    },
    Sections,
    Section {
        commit: Option<String>,
        name: String,
        query: String,
        values: Option<std::collections::BTreeMap<String, String>>,
    },
    Users,
    Agent {
        name: String,
        role: String,
        hours: u32,
    },
    Create {
        name: String,
        role: String,
    },
    Revoke {
        name: String,
    },
    History,
    Revision {
        version: u64,
    },
    PageHistory {
        id: u32,
        before: Option<i64>,
    },
    PageRevision {
        id: u32,
        version: i64,
    },
    Media,
    MediaPage {
        before: Option<i64>,
        limit: usize,
        #[serde(default)]
        q: String,
    },
    LinkAudit,
    Describe {
        ids: Vec<i64>,
        alt: String,
    },
    Crop {
        id: i64,
        x: u32,
        y: u32,
    },
    Upload {
        name: String,
        data: String,
    },
    Delete {
        id: i64,
    },
    Format {
        content: String,
    },
    Clear,
}

pub(crate) fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF89a") || bytes.starts_with(b"GIF87a") {
        Some("image/gif")
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some("image/webp")
    } else {
        None
    }
}

async fn action(s: Session, Json(op): Json<Action>) -> Response {
    let Some(u) = user(&s).await else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if matches!(op, Action::Dashboard) && !u.admin() {
        return match crate::dashboard::scoped(&u.role) {
            Some(data) => ([("cache-control", "no-store")], Json(data)).into_response(),
            None => StatusCode::FORBIDDEN.into_response(),
        };
    }
    let allowed = match op {
        Action::Media | Action::MediaPage { .. } => u.allows("media"),
        Action::Format { .. } => true,
        Action::Upload { .. } => {
            u.allows("upload")
                && (u.admin() || u.role == "editor" || site().policy(&u.role, "upload"))
        }
        _ => u.admin(),
    };
    if !allowed {
        return StatusCode::FORBIDDEN.into_response();
    }
    let result: sqlx::Result<Value> = match op {
        Action::LinkAudit => Ok(site().link_audit()),
        Action::Dashboard => crate::dashboard::summary().await,
        Action::Suggestions { title, content } => {
            match crate::packages::suggestions(&title, &content) {
                Ok(data) => Ok(data),
                Err(msg) => return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response(),
            }
        }
        Action::Sections => Ok(crate::packages::sections()),
        Action::Section {
            name,
            commit,
            query,
            values,
        } => match crate::packages::section(&u.name, commit, &name, &query, values).await {
            Ok(data) => Ok(data),
            Err(msg) => return (StatusCode::UNPROCESSABLE_ENTITY, msg).into_response(),
        },
        Action::Users => db().users().await.map(|list| json!(list)),
        Action::Agent { name, role, hours } => {
            if name.is_empty()
                || name.len() > 48
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                || !(1..=720).contains(&hours)
                || role == "admin"
                || !(matches!(role.as_str(), "viewer" | "editor") || site().has_role(&role))
            {
                return StatusCode::UNPROCESSABLE_ENTITY.into_response();
            }
            let name = format!("agent:{name}");
            let expires = crate::site::now() as i64 + i64::from(hours) * 3600;
            db().issue_user(&u.name, &name, &role, Some(expires))
                .await
                .map(|key| json!({"name":name,"token":key,"expires":expires,"role":role}))
        }
        Action::Create { name, role } => {
            if name == "root"
                || name.starts_with("agent:")
                || name.trim().is_empty()
                || name.len() > 64
                || !(matches!(role.as_str(), "admin" | "editor" | "viewer")
                    || site().has_role(&role))
            {
                return (StatusCode::BAD_REQUEST, "Проверьте имя и группу").into_response();
            }
            db().create_user(&u.name, &name, &role)
                .await
                .map(|key| json!({"key":key}))
        }
        Action::Revoke { name } => db().revoke(&u.name, &name).await.map(|n| json!(n)),
        Action::History => db().history().await.map(|list| json!(list)),
        Action::Revision { version } => db().revision(version).await.map(|s| json!(s)),
        Action::PageHistory { id, before } => db().page_history(id, before).await.map(Value::Array),
        Action::PageRevision { id, version } => db().page_revision(id, version).await,
        Action::Describe { ids, alt } => {
            if ids.is_empty()
                || ids.len() > 50
                || ids.iter().collect::<std::collections::HashSet<_>>().len() != ids.len()
                || alt.len() > 512
                || alt.chars().any(char::is_control)
            {
                return StatusCode::UNPROCESSABLE_ENTITY.into_response();
            }
            let _guard = crate::SAVE.lock().await;
            async{
           let mut tx=db().0.begin().await?;
           for id in ids{
            if sqlx::query("INSERT INTO media_descriptions(id,alt) SELECT id,$1 FROM media WHERE id=$2 ON CONFLICT(id) DO UPDATE SET alt=excluded.alt").bind(&alt).bind(id).execute(&mut *tx).await?.rows_affected()!=1{
              tx.rollback().await?;
              return Ok(json!(false))
            }
            crate::audit::record(&mut tx,&u.name,"media.describe",&format!("#{id}"),0).await?;
           }
           tx.commit().await?;
           Ok(json!(true))
         }.await
        }
        Action::Crop { id, x, y } => {
            let _guard = crate::SAVE.lock().await;
            let Ok((_, raw)) = db().image(id).await else {
                return StatusCode::NOT_FOUND.into_response();
            };
            let Some(crate::thumbnails::Crops {
                square,
                wide,
                custom,
            }) = crate::thumbnails::variants(raw, x, y, site().crop_presets.clone()).await
            else {
                return StatusCode::UNPROCESSABLE_ENTITY.into_response();
            };
            async{
                let mut tx=db().0.begin().await?;
                sqlx::query("INSERT INTO image_crops(id,x,y,square,wide) VALUES($1,$2,$3,$4,$5) ON CONFLICT(id) DO UPDATE SET x=excluded.x,y=excluded.y,square=excluded.square,wide=excluded.wide")
                  .bind(id).bind(i64::from(x)).bind(i64::from(y)).bind(square).bind(wide).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM crop_queue WHERE id=$1").bind(id).execute(&mut *tx).await?;
                sqlx::query("DELETE FROM named_crops WHERE id=$1").bind(id).execute(&mut *tx).await?;
                for(name,bytes)in custom{
                    sqlx::query("INSERT INTO named_crops(id,name,bytes) VALUES($1,$2,$3)").bind(id).bind(name).bind(bytes).execute(&mut *tx).await?;
                }
                crate::audit::record(&mut tx,&u.name,"media.crop",&format!("#{id}"),0).await?;
                tx.commit().await?;
                Ok(json!(true))
            }.await
        }
        Action::MediaPage { before, limit, q } => {
            if !(1..=100).contains(&limit) || q.len() > 256 {
                return StatusCode::BAD_REQUEST.into_response();
            }
            db().media_page(before.unwrap_or(i64::MAX), limit, &q).await
        }
        Action::Media => db().media().await.map(|list| json!(list)),
        Action::Delete { id } => {
            let _guard = crate::SAVE.lock().await;
            db().delete_image(&u.name, id).await.map(|n| json!(n))
        }
        Action::Upload { name, data } => {
            if let Err(e) = crate::packages::validate("upload", name.clone()) {
                return (StatusCode::UNPROCESSABLE_ENTITY, e).into_response();
            }
            let Ok(bytes) = STANDARD.decode(data) else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            if bytes.len() > 1_000_000 || name.len() > 255 {
                return (StatusCode::BAD_REQUEST, "Максимум 1 МБ").into_response();
            }
            let Some(mime) = image_type(&bytes) else {
                return (StatusCode::BAD_REQUEST, "Только PNG, JPEG, GIF, WebP").into_response();
            };
            let Some(upload) = crate::thumbnails::prepare(bytes).await else {
                return (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "Повреждённое или слишком большое изображение",
                )
                    .into_response();
            };
            db().upload(&u.name, &name, mime, upload)
                .await
                .map(|n| json!(n))
        }
        Action::Format { content } => Ok(json!(site::markdown(&content))),
        Action::Clear => {
            if crate::audit::event(&u.name, "system.clear", "cache")
                .await
                .is_err()
            {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            if crate::replica::clear().await.is_err() {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            Ok(json!(true))
        }
    };
    match result {
        Ok(v) => ([("cache-control", "no-store")], Json(v)).into_response(),
        Err(_) => (StatusCode::CONFLICT, "Ошибка записи или имя уже занято").into_response(),
    }
}

async fn image(Path(id): Path<i64>) -> Response {
    match db().image(id).await {
        Ok((mime, bytes)) => (
            [
                ("content-type", mime.as_str()),
                ("cache-control", "no-cache"),
                ("x-content-type-options", "nosniff"),
                ("content-security-policy", "default-src 'none'; sandbox"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn thumbnail(Path(id): Path<i64>) -> Response {
    match sqlx::query_scalar::<_, Vec<u8>>("SELECT bytes FROM thumbnails WHERE id=$1")
        .bind(id)
        .fetch_optional(&db().0)
        .await
    {
        Ok(Some(bytes)) => (
            [
                ("content-type", "image/png"),
                ("x-content-type-options", "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => image(Path(id)).await, // Legacy media have no derivative.
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

async fn variant(Path((id, kind)): Path<(i64, String)>) -> Response {
    let query = match kind.as_str() {
        "wide" => {
            sqlx::query_scalar::<_, Vec<u8>>("SELECT wide FROM image_crops WHERE id=$1").bind(id)
        }
        "square" => sqlx::query_scalar("SELECT square FROM image_crops WHERE id=$1").bind(id),
        _ if site().crop_presets.contains_key(&kind) => {
            sqlx::query_scalar("SELECT bytes FROM named_crops WHERE id=$1 AND name=$2")
                .bind(id)
                .bind(kind)
        }
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    match query.fetch_optional(&db().0).await {
        Ok(Some(bytes)) => (
            [
                ("content-type", "image/png"),
                ("cache-control", "no-cache"),
                ("x-content-type-options", "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn webp(Path((id, width)): Path<(i64, i64)>) -> Response {
    match sqlx::query_scalar::<_, Vec<u8>>("SELECT bytes FROM media_webp WHERE id=$1 AND width=$2")
        .bind(id)
        .bind(width)
        .fetch_optional(&db().0)
        .await
    {
        Ok(Some(bytes)) => (
            [
                ("content-type", "image/webp"),
                ("x-content-type-options", "nosniff"),
                ("cache-control", "no-cache"),
            ],
            bytes,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn optimized(Path(id): Path<i64>) -> Response {
    match sqlx::query_scalar::<_,Vec<u8>>("SELECT w.bytes FROM media_info i JOIN media_webp w ON i.id=w.id AND w.width=i.optimized WHERE i.id=$1 AND i.optimized>0").bind(id).fetch_optional(&db().0).await{
 Ok(Some(bytes))=>([("content-type","image/webp"),("x-content-type-options","nosniff"),("cache-control","no-cache")],bytes).into_response(),
 Ok(None)=>image(Path(id)).await,
 Err(_)=>StatusCode::SERVICE_UNAVAILABLE.into_response()
 }
}
pub fn routes(r: &mut Router) {
    r.get("/media/{id}/optimized", optimized);
    r.get("/media/{id}/webp/{width}", webp);
    r.get("/media/{id}/crop/{kind}", variant);
    r.get("/media/{id}/thumb", thumbnail);
    r.post("/admin/action", action);
    r.get("/media/{id}", image);
}
