//! Only linked into Operator. Dynamic input is bound SQL data and returned as JSON, never HTML.
use crate::access::Access;
mod commerce;
mod discussion;
mod members;
mod migrations;
mod payments;
mod records;
mod uploads;
use crate::contract::{Definition, Values};
use anyhow::{Context, Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;
use sqlx::{AnyPool, any::AnyPoolOptions};
use std::collections::BTreeMap;
use std::{
    env,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
#[derive(Clone)]
struct Office {
    pool: AnyPool,
    inventory: Option<Arc<crate::core::Inventory>>,
    members: bool,
    relay: Option<Arc<members::mail::Relay>>,
    stripe: Option<Arc<payments::Stripe>>,
    models: Arc<BTreeMap<String, crate::core::Model>>,
    discussions: Arc<std::collections::BTreeSet<u32>>,
    forms: Arc<BTreeMap<String, Definition>>,
    auth: Arc<Access>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Submission {
    contact: String,
    message: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Change {
    version: i64,
    closed: bool,
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
type Reply = Result<Response, StatusCode>;
fn unavailable(_: sqlx::Error) -> StatusCode {
    StatusCode::SERVICE_UNAVAILABLE
}
async fn submit(State(o): State<Office>, Json(entry): Json<Submission>) -> Reply {
    if !(1..=250).contains(&entry.contact.trim().len())
        || !(1..=8000).contains(&entry.message.trim().len())
        || entry.message.contains('\0')
        || entry.contact.chars().any(char::is_control)
    {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    store(&o, entry).await
}
async fn form(
    State(o): State<Office>,
    Path(name): Path<String>,
    headers: HeaderMap,
    axum::Form(pairs): axum::Form<Vec<(String, String)>>,
) -> Reply {
    if headers
        .get("sec-fetch-site")
        .is_some_and(|v| v != "same-origin" && v != "none")
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let schema = o.forms.get(&name).ok_or(StatusCode::NOT_FOUND)?;
    let mut values = Values::new();
    for (k, v) in pairs {
        if values.insert(k, v).is_some() {
            return Err(StatusCode::BAD_REQUEST);
        }
    }
    if values.remove("_schema") != Some(schema.fingerprint()) {
        return Err(StatusCode::CONFLICT);
    }
    schema.normalize(&mut values);
    if !schema.accepts(&values) {
        return Err(StatusCode::UNPROCESSABLE_ENTITY);
    }
    store(
        &o,
        Submission {
            contact: format!("form:{name}"),
            message: json!(values).to_string(),
        },
    )
    .await?;
    Ok((
        StatusCode::CREATED,
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        schema.message.clone(),
    )
        .into_response())
}
async fn store(o: &Office, entry: Submission) -> Reply {
    let id = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 16]>());
    sqlx::query("INSERT INTO terra_inbox(id,created,contact,message,closed,revision) VALUES($1,$2,$3,$4,0,1)").bind(&id).bind(now()).bind(entry.contact).bind(entry.message).execute(&o.pool).await.map_err(unavailable)?;
    Ok((StatusCode::CREATED, Json(json!({"id":id}))).into_response())
}
async fn list(State(o): State<Office>, headers: HeaderMap) -> Reply {
    let actor = o.auth.actor(&headers, now())?;
    if !actor.read() {
        return Err(StatusCode::FORBIDDEN);
    }
    let items=sqlx::query_as::<_,(String,i64,String,String,i64,i64)>("SELECT id,created,contact,message,closed,revision FROM terra_inbox ORDER BY created DESC,id DESC LIMIT 100").fetch_all(&o.pool).await.map_err(unavailable)?;
    let items:Vec<_>=items.into_iter().map(|(id,created,contact,message,closed,version)|json!({"id":id,"created":created,"contact":contact,"message":message,"closed":closed!=0,"version":version})).collect();
    Ok((
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
            (
                "x-terra-can-change",
                if actor.write() { "yes" } else { "no" },
            ),
            (
                "x-terra-can-invite",
                if actor.owner() && o.members {
                    "yes"
                } else {
                    "no"
                },
            ),
        ],
        Json(items),
    )
        .into_response())
}
async fn change(
    State(o): State<Office>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(c): Json<Change>,
) -> Reply {
    let actor = o.auth.actor(&headers, now())?;
    if !actor.write() {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut tx = o.pool.begin().await.map_err(unavailable)?;
    let closed = i64::from(c.closed);
    let updated=sqlx::query("UPDATE terra_inbox SET closed=$1,revision=revision+1 WHERE id=$2 AND revision=$3 AND closed<>$1").bind(closed).bind(&id).bind(c.version).execute(&mut *tx).await.map_err(unavailable)?;
    if updated.rows_affected() != 1 {
        return Err(StatusCode::CONFLICT);
    }
    sqlx::query("INSERT INTO terra_inbox_events(id,revision,closed,changed) VALUES($1,$2,$3,$4)")
        .bind(&id)
        .bind(c.version + 1)
        .bind(closed)
        .bind(now())
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    sqlx::query("INSERT INTO terra_inbox_actors(id,revision,actor) VALUES($1,$2,$3)")
        .bind(id)
        .bind(c.version + 1)
        .bind(&actor.name)
        .execute(&mut *tx)
        .await
        .map_err(unavailable)?;
    tx.commit().await.map_err(unavailable)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
async fn audit(State(o): State<Office>, headers: HeaderMap) -> Reply {
    let actor = o.auth.actor(&headers, now())?;
    if !actor.audit() {
        return Err(StatusCode::FORBIDDEN);
    }
    let rows=sqlx::query_as::<_,(String,i64,i64,i64,Option<String>)>("SELECT e.id,e.revision,e.closed,e.changed,a.actor FROM terra_inbox_events e LEFT JOIN terra_inbox_actors a ON a.id=e.id AND a.revision=e.revision ORDER BY e.changed DESC,e.id DESC,e.revision DESC LIMIT 100").fetch_all(&o.pool).await.map_err(unavailable)?;
    let items:Vec<_>=rows.into_iter().map(|(id,version,closed,changed,actor)|json!({"id":id,"version":version,"closed":closed!=0,"changed":changed,"actor":actor})).collect();
    Ok((
        [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
        ],
        Json(items),
    )
        .into_response())
}
async fn panel() -> Response {
    ([("content-security-policy","default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),("cache-control","no-store"),("referrer-policy","no-referrer"),("x-content-type-options","nosniff")],Html(include_str!("office.html"))).into_response()
}
pub(super) async fn extend(routes: Router, release: &mut crate::core::Release) -> Result<Router> {
    let site = release.site.as_str();
    let schemas = std::mem::take(&mut release.forms);
    let members = release.members;
    let inventory = release.inventory.take();
    let mut forms = BTreeMap::new();
    for (name, data) in schemas {
        let form: Definition = serde_json::from_value(data)?;
        ensure!(
            form.enabled && form.valid(&name) && form.supported(),
            "Unsupported signed form"
        );
        forms.insert(name, form);
    }
    let auth = Arc::new(Access::load()?);
    let stripe = if release.features.stripe {
        Some(Arc::new(payments::Stripe::load(site)?))
    } else {
        None
    };
    let relay = if release.features.mail {
        Some(Arc::new(members::mail::Relay::load()?))
    } else {
        None
    };
    let url = env::var("TERRA_STATE_URL")?;
    ensure!(
        url.starts_with("postgres://")
            || url.starts_with("postgresql://")
            || url.starts_with("sqlite:///") && !url.contains("memory"),
        "Use a dedicated PostgreSQL database or absolute SQLite path"
    );
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(if url.starts_with("sqlite:") { 1 } else { 4 })
        .connect(&url)
        .await
        .context("Operator database unavailable")?;
    let mut tx = pool.begin().await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS terra_identity(singleton BIGINT PRIMARY KEY,site TEXT NOT NULL,schema_version BIGINT NOT NULL)").execute(&mut *tx).await?;
    sqlx::query("INSERT INTO terra_identity VALUES(1,$1,1) ON CONFLICT(singleton) DO NOTHING")
        .bind(site)
        .execute(&mut *tx)
        .await?;
    let identity = sqlx::query_as::<_, (String, i64)>(
        "SELECT site,schema_version FROM terra_identity WHERE singleton=1",
    )
    .fetch_one(&mut *tx)
    .await?;
    ensure!(
        identity.0 == site && identity.1 == 1,
        "Operator database identity or schema mismatch"
    );
    for sql in [
        "CREATE TABLE IF NOT EXISTS terra_inbox(id TEXT PRIMARY KEY,created BIGINT NOT NULL,contact TEXT NOT NULL,message TEXT NOT NULL,closed BIGINT NOT NULL,revision BIGINT NOT NULL)",
        "CREATE TABLE IF NOT EXISTS terra_inbox_actors(id TEXT NOT NULL,revision BIGINT NOT NULL,actor TEXT NOT NULL,PRIMARY KEY(id,revision))",
        "CREATE INDEX IF NOT EXISTS terra_inbox_recent ON terra_inbox(created,id)",
        "CREATE TABLE IF NOT EXISTS terra_inbox_events(id TEXT NOT NULL,revision BIGINT NOT NULL,closed BIGINT NOT NULL,changed BIGINT NOT NULL,PRIMARY KEY(id,revision))",
    ] {
        sqlx::query(sql).execute(&mut *tx).await?;
    }
    migrations::apply(&mut tx).await?;
    commerce::migrate(&mut tx, inventory.as_ref()).await?;
    if members {
        members::migrate(&mut tx).await?;
    }
    records::check(&mut tx, &release.features.models).await?;
    tx.commit().await?;
    let office = Office {
        models: Arc::new(std::mem::take(&mut release.features.models)),
        relay,
        stripe,
        inventory: inventory.map(Arc::new),
        discussions: Arc::new(std::mem::take(&mut release.discussions)),
        members,
        forms: Arc::new(forms),
        pool,
        auth,
    };
    let panel_routes = Router::new()
        .merge(commerce::routes())
        .merge(if office.stripe.is_some() {
            payments::routes()
        } else {
            Router::new()
        })
        .merge(if office.models.is_empty() {
            Router::new()
        } else {
            records::routes()
        })
        .merge(if office.relay.is_some() {
            members::mail::routes()
        } else {
            Router::new()
        })
        .merge(if members {
            members::routes()
        } else {
            Router::new()
        })
        .route("/office", get(panel))
        .route("/office/inbox", get(list))
        .route("/office/audit", get(audit))
        .route("/office/inbox/{id}", post(change))
        .route("/api/contact", post(submit))
        .route("/api/forms/{name}", post(form))
        .merge(if office.discussions.is_empty() {
            Router::new()
        } else {
            discussion::routes()
        })
        .layer(DefaultBodyLimit::max(16_384))
        .merge(if release.features.uploads {
            uploads::routes()
        } else {
            Router::new()
        })
        .with_state(office);
    Ok(routes.merge(panel_routes))
}
