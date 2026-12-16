//! A fresh guest per callback. The linker deliberately provides no imports.
use crate::{db, user};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use laravel::prelude::Session;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{
    Arc, LazyLock, RwLock,
    atomic::{AtomicU64, Ordering},
};
use wasmi::{Config, Engine, Instance, Linker, Module, Store, StoreLimits, StoreLimitsBuilder};

type Result<T> = std::result::Result<T, &'static str>;
static ENGINE: LazyLock<Engine> = LazyLock::new(|| {
    let mut config = Config::default();
    config.consume_fuel(true);
    Engine::new(&config)
});
static ACTIVE: RwLock<Vec<Arc<Guest>>> = RwLock::new(Vec::new());
static GENERATION: AtomicU64 = AtomicU64::new(0);
static UPDATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const EVENTS: [&str; 22] = [
    "tv_validate",
    "storage",
    "after_commit",
    "editor",
    "update",
    "move_resource",
    "schedule",
    "resource",
    "section",
    "dashboard",
    "content",
    "template",
    "render",
    "save",
    "upload",
    "snippet",
    "create",
    "purge",
    "publish",
    "unpublish",
    "trash",
    "restore",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Package {
    #[serde(skip)]
    repository: String,
    name: String,
    version: String,
    events: Vec<String>,
    #[serde(default)]
    priority: i32,
    #[serde(default)]
    requires: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bundle: Option<crate::site::bundle::Bundle>,
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    form: std::collections::BTreeMap<String, Control>,
    wasm: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Control {
    label: String,
    kind: String,
    #[serde(default)]
    options: Vec<String>,
    #[serde(default)]
    required: bool,
}
impl Control {
    fn valid(&self) -> bool {
        !self.label.trim().is_empty()
            && self.label.len() <= 160
            && match self.kind.as_str() {
                "select" => {
                    (1..=32).contains(&self.options.len())
                        && self.options.iter().all(|v| !v.is_empty() && v.len() <= 128)
                }
                "text" | "number" | "checkbox" => self.options.is_empty(),
                _ => false,
            }
    }
    fn accepts(&self, value: &str) -> bool {
        if value.len() > 512 {
            return false;
        }
        if value.trim().is_empty() {
            return !self.required;
        }
        match self.kind.as_str() {
            "checkbox" => value == "1" || (!self.required && value == "0"),
            "select" => self.options.iter().any(|v| v == value),
            "number" => value.parse::<f64>().is_ok_and(f64::is_finite),
            "text" => true,
            _ => false,
        }
    }
}
struct Guest {
    pin: String,
    manifest: Package,
    module: Module,
}

impl Guest {
    fn compile(mut manifest: Package) -> Result<Self> {
        if manifest.name.is_empty()
            || manifest.name.len() > 48
            || !manifest
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || manifest.version.is_empty()
            || manifest.version.len() > 48
            || manifest.events.is_empty()
            || manifest.events.len() > EVENTS.len()
            || !manifest.events.iter().all(|e| EVENTS.contains(&e.as_str()))
        {
            return Err("Invalid manifest or event name");
        }
        if manifest.form.len() > 16
            || (!manifest.form.is_empty() && !manifest.events.iter().any(|e| e == "section"))
            || manifest.form.iter().any(|(k, f)| {
                k.is_empty()
                    || k.len() > 48
                    || !k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                    || !f.valid()
            })
        {
            return Err("Invalid section form");
        }
        if manifest.bundle.as_ref().is_some_and(|b| !b.valid()) {
            return Err("Invalid element bundle");
        }
        if manifest.requires.len() > 15
            || manifest.requires.iter().any(|(name, req)| {
                name == &manifest.name
                    || name.is_empty()
                    || name.len() > 48
                    || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
                    || req.len() > 128
                    || semver::VersionReq::parse(req).is_err()
            })
        {
            return Err("Invalid dependency specification");
        }
        let bytes = STANDARD
            .decode(&manifest.wasm)
            .map_err(|_| "Invalid Base64")?;
        if bytes.len() > 1_000_000 {
            return Err("Module exceeds 1 MB");
        }
        let pin = crate::store::digest(&serde_json::to_string(&manifest).unwrap());
        manifest.wasm.clear();
        let module = Module::new(&ENGINE, bytes).map_err(|_| "Invalid module")?;
        if module.imports().next().is_some() {
            return Err("Imports are not supported");
        }
        let guest = Self {
            module,
            manifest,
            pin,
        };
        let (store, instance) = guest.start()?;
        instance
            .get_memory(&store, "memory")
            .ok_or("Missing memory")?;
        instance
            .get_typed_func::<i32, i32>(&store, "alloc")
            .map_err(|_| "Missing alloc")?;
        for event in &guest.manifest.events {
            instance
                .get_typed_func::<(i32, i32), i64>(&store, event)
                .map_err(|_| "Missing event export")?;
        }
        Ok(guest)
    }

    fn start(&self) -> Result<(Store<StoreLimits>, Instance)> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(16 << 20)
            .table_elements(4096)
            .memories(1)
            .tables(1)
            .instances(1)
            .build();
        let mut store = Store::new(&ENGINE, limits);
        store.limiter(|s| s);
        store
            .set_fuel(8_000_000)
            .map_err(|_| "Guest budget unavailable")?;
        let instance = Linker::new(&ENGINE)
            .instantiate_and_start(&mut store, &self.module)
            .map_err(|_| "Cannot start guest")?;
        Ok((store, instance))
    }

    fn call(&self, event: &str, input: &str) -> Result<String> {
        if input.len() > 4_000_000 {
            return Err("Guest input limit");
        }
        let (mut store, instance) = self.start()?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or("Missing memory")?;
        let alloc = instance
            .get_typed_func::<i32, i32>(&store, "alloc")
            .map_err(|_| "Missing alloc")?;
        let len = input.len() as i32;
        let ptr = alloc
            .call(&mut store, len)
            .map_err(|_| "Guest allocation failed")?;
        memory
            .write(&mut store, ptr as usize, input.as_bytes())
            .map_err(|_| "Guest input range")?;
        let f = instance
            .get_typed_func::<(i32, i32), i64>(&store, event)
            .map_err(|_| "Missing callback")?;
        let pair = f
            .call(&mut store, (ptr, len))
            .map_err(|_| "Guest trap or fuel limit")? as u64;
        let length = pair as u32 as usize;
        if length > 4_000_000 {
            return Err("Guest output limit");
        }
        let mut bytes = vec![0; length];
        memory
            .read(&store, (pair >> 32) as usize, &mut bytes)
            .map_err(|_| "Guest output range")?;
        String::from_utf8(bytes).map_err(|_| "Invalid guest UTF-8")
    }
}

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

pub fn emit(event: &str, mut body: String) -> Result<String> {
    let guests = ACTIVE.read().unwrap().clone();
    for g in guests {
        if g.manifest.events.iter().any(|e| e == event) {
            body = g.call(event, &body)?;
        }
    }
    Ok(body)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Section {
    title: String,
    columns: Vec<String>,
    rows: Vec<Vec<String>>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Suggestion {
    label: String,
    field: String,
    value: String,
}

pub fn suggestions(title: &str, content: &str) -> Result<Value> {
    if title.len() > 4096 || content.len() > 256_000 {
        return Err("Слишком большой документ.");
    }
    let input = json!({"title":title,"content":content}).to_string();
    let mut result = vec![];
    let guests = ACTIVE.read().unwrap().clone();
    for g in guests
        .iter()
        .filter(|g| g.manifest.events.iter().any(|e| e == "editor"))
    {
        let raw = g.call("editor", &input)?;
        if raw.len() > 8192 {
            return Err("Editor response too large");
        }
        let items: Vec<Suggestion> =
            serde_json::from_str(&raw).map_err(|_| "Invalid editor response")?;
        if items.len() > 8
            || items.iter().any(|s| {
                s.label.trim().is_empty()
                    || s.label.len() > 120
                    || !matches!(s.field.as_str(), "title" | "description")
                    || s.value.trim().is_empty()
                    || s.value.len() > 512
            })
        {
            return Err("Invalid editor suggestions");
        }
        result.push(json!({"name":g.manifest.name,"items":items}));
    }
    Ok(json!(result))
}

pub fn sections() -> Value {
    json!(
        ACTIVE
            .read()
            .unwrap()
            .iter()
            .filter(|g| g.manifest.events.iter().any(|e| e == "section"))
            .map(|g| &g.manifest.name)
            .collect::<Vec<_>>()
    )
}

pub async fn section(
    actor: &str,
    commit: Option<String>,
    name: &str,
    query: &str,
    values: Option<std::collections::BTreeMap<String, String>>,
) -> Result<Value> {
    if query.len() > 256 {
        return Err("Слишком длинный запрос.");
    }
    let _guard = UPDATE.lock().await;
    let guest = ACTIVE
        .read()
        .unwrap()
        .iter()
        .find(|g| g.manifest.name == name && g.manifest.events.iter().any(|e| e == "section"))
        .cloned()
        .ok_or("Раздел не найден.")?;
    let site = crate::site();
    let schema = &guest.manifest.form;
    if let Some(fields) = &values
        && (fields.keys().any(|k| !schema.contains_key(k))
            || schema
                .iter()
                .any(|(k, c)| !c.accepts(fields.get(k).map_or("", String::as_str))))
    {
        return Err("Проверьте поля формы расширения.");
    }
    let mut input =
        json!({"query":query,"resources":site.pages.len(),"version":site.version,"values":values});
    let storage = guest.manifest.events.iter().any(|v| v == "storage");
    let mut pending = None;
    let mut token = guest.pin.clone();
    if storage {
        if let Some((saved, data)) = query_as::<_, (String, String)>(
            "SELECT token,data FROM package_state WHERE name=$1 AND pin=$2",
        )
        .bind(name)
        .bind(&guest.pin)
        .fetch_optional(&db().0)
        .await
        .map_err(|_| "Storage error")?
        {
            token = saved;
            input["state"] = serde_json::from_str(&data).map_err(|_| "Invalid stored state")?;
        } else {
            input["state"] = json!({});
        }
    }
    if let Some(expected) = commit {
        if !storage || token != expected || values.is_none() {
            return Err("Данные изменились. Откройте раздел заново.");
        }
        let text = guest.call("storage", &input.to_string())?;
        if text.len() > 65536 {
            return Err("Storage quota exceeded");
        }
        let data: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&text).map_err(|_| "Invalid storage result")?;
        if data.len() > 128 || data.keys().any(|k| k.is_empty() || k.len() > 128) {
            return Err("Invalid storage keys");
        }
        input["state"] = json!(data);
        pending = Some(input["state"].to_string());
    }
    let text = guest.call("section", &input.to_string())?;
    let invalid = "Некорректный ответ раздела.";
    if text.len() > 65536 {
        return Err(invalid);
    }
    let view: Section = serde_json::from_str(&text).map_err(|_| invalid)?;
    if view.title.trim().is_empty()
        || !(1..=12).contains(&view.columns.len())
        || view.rows.len() > 100
        || view.rows.iter().any(|row| row.len() != view.columns.len())
    {
        return Err(invalid);
    }
    let mut result = json!(view);
    if let Some(data) = pending {
        token = format!("{:032x}", rand::random::<u128>());
        let mut tx = db().0.begin().await.map_err(|_| "Storage error")?;
        sqlx::query("INSERT INTO package_state(name,pin,token,data) VALUES($1,$2,$3,$4) ON CONFLICT(name,pin) DO UPDATE SET token=excluded.token,data=excluded.data").bind(name).bind(&guest.pin).bind(&token).bind(data).execute(&mut *tx).await.map_err(|_|"Storage error")?;
        crate::audit::record(&mut tx, actor, "package.storage", name, 0)
            .await
            .map_err(|_| "Audit error")?;
        tx.commit().await.map_err(|_| "Storage error")?;
    }
    if storage {
        result["token"] = json!(token)
    }
    result["form"] = json!(schema);
    Ok(result)
}

pub fn dashboard(input: &str) -> Vec<Value> {
    let guests = ACTIVE.read().unwrap().clone();
    guests
        .into_iter()
        .filter(|g| g.manifest.events.iter().any(|e| e == "dashboard"))
        .filter_map(|g| {
            let text = g
                .call("dashboard", input)
                .ok()
                .filter(|body| body.len() <= 4096 && body.lines().count() <= 16)
                .unwrap_or_else(|| "Виджет недоступен".to_owned());
            if text.trim().is_empty() {
                return None;
            }
            Some(json!({"name":g.manifest.name,"lines":text.lines().collect::<Vec<_>>()}))
        })
        .collect()
}

pub fn snippet(name: &str, input: &str) -> Result<String> {
    named(name, "snippet", input)
}
pub(crate) fn named(name: &str, event: &str, input: &str) -> Result<String> {
    let g = ACTIVE
        .read()
        .unwrap()
        .iter()
        .find(|g| g.manifest.name == name && g.manifest.events.iter().any(|e| e == event))
        .cloned()
        .ok_or("Missing extension")?;
    g.call(event, input)
}

pub fn validate(event: &str, body: String) -> Result<()> {
    validate_lazy(event, || body)
}

pub(crate) fn needs_snapshot() -> bool {
    ACTIVE
        .read()
        .unwrap()
        .iter()
        .any(|g| g.manifest.events.iter().any(|e| e == "save"))
}
pub fn validate_lazy(event: &str, build: impl FnOnce() -> String) -> Result<()> {
    let body = std::cell::LazyCell::new(build);
    for g in ACTIVE
        .read()
        .unwrap()
        .iter()
        .filter(|g| g.manifest.events.iter().any(|e| e == event))
    {
        if !g.call(event, &body)?.is_empty() {
            return Err("Действие отклонено расширением");
        }
    }
    Ok(())
}

fn pin(g: &Guest) -> String {
    g.pin.clone()
}
pub(crate) fn listeners() -> Vec<(String, String)> {
    ACTIVE
        .read()
        .unwrap()
        .iter()
        .filter(|g| g.manifest.events.iter().any(|e| e == "after_commit"))
        .map(|g| (g.manifest.name.clone(), pin(g)))
        .collect()
}
pub(crate) fn notify(name: &str, expected: &str, body: &str) -> bool {
    let guest = ACTIVE
        .read()
        .unwrap()
        .iter()
        .find(|g| g.manifest.name == name && pin(g) == expected)
        .cloned();
    guest.is_some_and(|g| g.call("after_commit", body).is_ok_and(|s| s.is_empty()))
}

mod catalog;
pub mod provision;
mod resolve;
mod upgrade;
use serde_json::Value;
use sqlx::{AnyConnection, query, query_as, query_scalar};

fn decode(raw: &str) -> Result<Package> {
    serde_json::from_str(raw).map_err(|_| "Invalid manifest")
}

async fn prepare(conn: &mut AnyConnection) -> Result<Vec<Arc<Guest>>> {
    let rows =
        query_scalar::<_, String>("SELECT manifest FROM packages WHERE enabled=1 ORDER BY name")
            .fetch_all(conn)
            .await
            .map_err(|_| "Storage error")?;
    let mut active = Vec::new();
    for raw in rows {
        active.push(Arc::new(Guest::compile(decode(&raw)?)?));
    }
    for guest in &active {
        for (name, req) in &guest.manifest.requires {
            let version = active
                .iter()
                .find(|g| &g.manifest.name == name)
                .and_then(|g| semver::Version::parse(&g.manifest.version).ok());
            if !version.is_some_and(|v| semver::VersionReq::parse(req).is_ok_and(|r| r.matches(&v)))
            {
                return Err(
                    "Нужная зависимость не включена или её версия не подходит. Перед обновлением отключите зависимые пакеты.",
                );
            }
        }
    }
    active.sort_by_key(|g| g.manifest.priority);
    Ok(active)
}

fn activate(active: Vec<Arc<Guest>>) {
    *ACTIVE.write().unwrap() = active;
    GENERATION.fetch_add(1, Ordering::Release);
}

pub async fn load() -> Result<()> {
    let mut conn = db().0.acquire().await.map_err(|_| "Storage error")?;
    activate(prepare(&mut conn).await?);
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Command {
    List,
    Catalog,
    RollbackGroup {
        names: Vec<String>,
        approval: Option<String>,
    },
    Upgrade {
        digests: Vec<String>,
        approval: Option<String>,
    },
    Resolve {
        digest: String,
        approval: Option<String>,
    },
    Select {
        digest: String,
    },
    Install {
        package: Box<Package>,
    },
    Rollback {
        name: String,
    },
    Enable {
        name: String,
        enabled: bool,
    },
    Remove {
        name: String,
    },
}

async fn installed() -> Result<Value> {
    let rows=query_as::<_,(String,i64,String)>("SELECT p.manifest,p.enabled,COALESCE(b.manifest,'') FROM packages p LEFT JOIN previous_packages b ON p.name=b.name ORDER BY p.name")
        .fetch_all(&db().0).await.map_err(|_|"Storage error")?;
    let mut list = Vec::new();
    for (raw, enabled, backup) in rows {
        let p = decode(&raw)?;
        let previous = if backup.is_empty() {
            None
        } else {
            Some(decode(&backup)?.version)
        };
        list.push(json!({"name":p.name,"version":p.version,"priority":p.priority,"events":p.events,"requires":p.requires,"enabled":enabled==1,"previous":previous,"bundle":p.bundle.is_some()}));
    }
    Ok(json!(list))
}

async fn replace(conn: &mut AnyConnection, p: Package) -> Result<()> {
    let raw = serde_json::to_string(&p).unwrap();
    let guest = Guest::compile(p)?;
    let name = &guest.manifest.name;
    let count: i64 = query_scalar("SELECT COUNT(*) FROM packages WHERE name<>$1")
        .bind(name)
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| "Storage error")?;
    if count >= 16 {
        return Err("Maximum 16 packages");
    }
    query("INSERT INTO previous_packages(name,manifest) SELECT name,manifest FROM packages WHERE name=$1 ON CONFLICT(name) DO UPDATE SET manifest=excluded.manifest")
        .bind(name).execute(&mut *conn).await.map_err(|_|"Backup error")?;
    query("INSERT INTO packages(name,manifest,enabled) VALUES($1,$2,0) ON CONFLICT(name) DO UPDATE SET manifest=excluded.manifest,enabled=0")
        .bind(name).bind(raw).execute(conn).await.map_err(|_|"Storage error")?;
    Ok(())
}

async fn update(cmd: Command, actor: &str) -> Result<Value> {
    let cmd = match cmd {
        Command::List => return installed().await,
        Command::Upgrade { digests, approval } => {
            return upgrade::run(actor, digests, approval, false).await;
        }
        Command::RollbackGroup { names, approval } => {
            return upgrade::run(actor, names, approval, true).await;
        }
        Command::Catalog => return catalog::list().await,
        Command::Resolve { digest, approval } => {
            return resolve::run(actor, digest, approval).await;
        }
        Command::Select { digest } => Command::Install {
            package: Box::new(catalog::find(digest).await?),
        },
        cmd => cmd,
    };
    let _save = if matches!(&cmd, Command::Remove { .. }) {
        Some(crate::SAVE.lock().await)
    } else {
        None
    };
    let _guard = UPDATE.lock().await;
    let mut tx = db().0.begin().await.map_err(|_| "Storage error")?;
    let (action, target) = match cmd {
        Command::Install { package } => {
            let target = format!("{} {}", package.name, package.version);
            replace(&mut tx, *package).await?;
            ("package.install", target)
        }
        Command::Rollback { name } => {
            let raw =
                query_scalar::<_, String>("SELECT manifest FROM previous_packages WHERE name=$1")
                    .bind(name)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|_| "No previous version")?;
            let p = decode(&raw)?;
            let target = format!("{} {}", p.name, p.version);
            replace(&mut tx, p).await?;
            ("package.rollback", target)
        }
        Command::Enable { name, enabled } => {
            if query("UPDATE packages SET enabled=$1 WHERE name=$2")
                .bind(i64::from(enabled))
                .bind(&name)
                .execute(&mut *tx)
                .await
                .map_err(|_| "Storage error")?
                .rows_affected()
                == 0
            {
                return Err("Package not found");
            }
            (
                if enabled {
                    "package.enable"
                } else {
                    "package.disable"
                },
                name,
            )
        }
        Command::Remove { name } => {
            if crate::site().uses_guest(&name) {
                return Err("Package is assigned to a document model or custom field");
            }
            for raw in query_scalar::<_, String>("SELECT manifest FROM packages WHERE name<>$1")
                .bind(&name)
                .fetch_all(&mut *tx)
                .await
                .map_err(|_| "Storage error")?
            {
                if decode(&raw)?.requires.contains_key(&name) {
                    return Err(
                        "Remove or replace dependent packages first, including disabled ones",
                    );
                }
            }
            if query("DELETE FROM packages WHERE name=$1")
                .bind(&name)
                .execute(&mut *tx)
                .await
                .map_err(|_| "Storage error")?
                .rows_affected()
                == 0
            {
                return Err("Package not found");
            }
            query("DELETE FROM previous_packages WHERE name=$1")
                .bind(&name)
                .execute(&mut *tx)
                .await
                .map_err(|_| "Storage error")?;
            query("DELETE FROM package_state WHERE name=$1")
                .bind(&name)
                .execute(&mut *tx)
                .await
                .map_err(|_| "Storage error")?;
            ("package.remove", name)
        }
        _ => unreachable!(),
    };
    let active = prepare(&mut tx).await?;
    crate::audit::record(&mut tx, actor, action, &target, 0)
        .await
        .map_err(|_| "Audit error")?;
    crate::replica::bump(&mut tx)
        .await
        .map_err(|_| "Cache clock error")?;
    tx.commit().await.map_err(|_| "Storage error")?;
    activate(active);
    Ok(json!(true))
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match update(cmd, &u.name).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => {
            crate::diagnostics::report("packages", 0, crate::site().version, e).await;
            (StatusCode::UNPROCESSABLE_ENTITY, e).into_response()
        }
    }
}
