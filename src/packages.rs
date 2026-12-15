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
const EVENTS: [&str; 12] = [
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
    name: String,
    version: String,
    events: Vec<String>,
    #[serde(default)]
    priority: i32,
    wasm: String,
}

struct Guest {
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
        let bytes = STANDARD
            .decode(&manifest.wasm)
            .map_err(|_| "Invalid Base64")?;
        if bytes.len() > 1_000_000 {
            return Err("Module exceeds 1 MB");
        }
        manifest.wasm.clear();
        let module = Module::new(&ENGINE, bytes).map_err(|_| "Invalid module")?;
        if module.imports().next().is_some() {
            return Err("Imports are not supported");
        }
        let guest = Self { module, manifest };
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

pub fn snippet(name: &str, input: &str) -> Result<String> {
    let g = ACTIVE
        .read()
        .unwrap()
        .iter()
        .find(|g| g.manifest.name == name && g.manifest.events.iter().any(|e| e == "snippet"))
        .cloned()
        .ok_or("Missing extension")?;
    g.call("snippet", input)
}

pub fn validate(event: &str, body: String) -> Result<()> {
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

pub async fn load() -> Result<()> {
    let rows = sqlx::query_scalar::<_, String>(
        "SELECT manifest FROM packages WHERE enabled=1 ORDER BY name",
    )
    .fetch_all(&db().0)
    .await
    .map_err(|_| "Cannot load packages")?;
    let mut active = Vec::new();
    for raw in rows {
        active.push(Arc::new(Guest::compile(
            serde_json::from_str(&raw).map_err(|_| "Invalid manifest")?,
        )?));
    }
    active.sort_by_key(|g| g.manifest.priority);
    *ACTIVE.write().unwrap() = active;
    GENERATION.fetch_add(1, Ordering::Release);
    Ok(())
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Command {
    List,
    Install { package: Package },
    Enable { name: String, enabled: bool },
    Remove { name: String },
}

async fn update(cmd: Command, actor: &str) -> Result<serde_json::Value> {
    let _guard = UPDATE.lock().await;
    let pool = &db().0;
    let (action, target) = match &cmd {
        Command::List => ("", "".into()),
        Command::Install { package } => (
            "package.install",
            format!("{} {}", package.name, package.version),
        ),
        Command::Enable { name, enabled } => (
            if *enabled {
                "package.enable"
            } else {
                "package.disable"
            },
            name.clone(),
        ),
        Command::Remove { name } => ("package.remove", name.clone()),
    };
    let mut tx = pool.begin().await.map_err(|_| "Storage error")?;
    let pool = &mut *tx;
    let result=match cmd {
        Command::List=>{
            let rows=sqlx::query_as::<_,(String,i64)>("SELECT manifest,enabled FROM packages ORDER BY name").fetch_all(pool).await.map_err(|_|"Storage error")?;
            let mut list=Vec::new();
            for (raw,enabled) in rows{
                let p:Package=serde_json::from_str(&raw).map_err(|_|"Invalid manifest")?;
                list.push(json!({"name":p.name,"version":p.version,"priority":p.priority,"events":p.events,"enabled":enabled==1}));
            }
            return Ok(json!(list))
        }
        Command::Install{package}=>{
            let raw=serde_json::to_string(&package).unwrap();
            let guest=Guest::compile(package)?;
            let name=&guest.manifest.name;
            let count:i64=sqlx::query_scalar("SELECT COUNT(*) FROM packages WHERE name<>$1").bind(name).fetch_one(&mut *pool).await.map_err(|_|"Storage error")?;
            if count>=16{return Err("Maximum 16 packages")}
            sqlx::query("INSERT INTO packages(name,manifest,enabled) VALUES($1,$2,0) ON CONFLICT(name) DO UPDATE SET manifest=excluded.manifest,enabled=0").bind(name).bind(raw).execute(pool).await
        }
        Command::Enable{name,enabled}=>sqlx::query("UPDATE packages SET enabled=$1 WHERE name=$2").bind(i64::from(enabled)).bind(name).execute(pool).await,
        Command::Remove{name}=>sqlx::query("DELETE FROM packages WHERE name=$1").bind(name).execute(pool).await,
    }.map_err(|_|"Storage error")?;
    if result.rows_affected() == 0 {
        return Err("Package not found");
    }
    crate::audit::record(&mut tx, actor, action, &target, 0)
        .await
        .map_err(|_| "Audit error")?;
    tx.commit().await.map_err(|_| "Storage error")?;
    load().await?;
    Ok(json!(true))
}

pub async fn manage(s: Session, Json(cmd): Json<Command>) -> Response {
    let Some(u) = user(&s).await.filter(|v| v.admin()) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    match update(cmd, &u.name).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => (StatusCode::UNPROCESSABLE_ENTITY, e).into_response(),
    }
}
