//! Native commands run before loading site environment or storage.
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value as V, json};
use std::{collections::BTreeMap, env, io::Read, process::ExitCode, sync::LazyLock};
mod archive;
mod assets;
mod backup;
mod blocks;
mod brief;
mod build;
mod collections;
mod components;
mod deploy;
mod dev;
mod editor;
mod history;
mod http;
mod install;
mod manager;
mod manual;
mod mcp;
mod native_site;
mod pages;
mod pg_state;
mod plans;
mod project;
mod rebase;
mod releases;
#[cfg(target_os = "linux")]
mod rollout;
mod scan;
mod service;
mod setup;
mod sign;
mod slots;
mod source;
mod starter;
mod static_files;
mod tables;
mod tree;
mod watch;
mod wizard;
static OPS: LazyLock<BTreeMap<String, V>> = LazyLock::new(|| {
    serde_json::from_str::<Vec<V>>(include_str!("cli/commands.json"))
        .unwrap()
        .into_iter()
        .map(|v| (v["name"].as_str().unwrap().to_owned(), v))
        .collect()
});
fn schema(op: &V) -> V {
    json!({"name":op["name"],"description":op["description"],"effect":op["effect"],"inputSchema":op["inputSchema"]})
}
fn discovery(n: &str, a: &V) -> Result<Option<V>> {
    Ok(Some(match n {
        "commands" => json!(OPS.keys().collect::<Vec<_>>()),
        "schema" => schema(OPS.get(string(a, "name")?).context("Unknown command")?),
        "capabilities" => {
            json!({"protocol":1,"commands":OPS.values().map(schema).collect::<Vec<_>>()})
        }
        "help" => {
            let t = string(a, "topic")?;
            if let Some(op) = OPS.get(t) {
                schema(op)
            } else {
                json!(OPS.keys().filter(|n| n.starts_with(t)).collect::<Vec<_>>())
            }
        }
        _ => return Ok(None),
    }))
}
fn string<'a>(a: &'a V, k: &str) -> Result<&'a str> {
    a[k].as_str()
        .with_context(|| format!("Expected string: {k}"))
}
fn validate(op: &V, a: &mut V) -> Result<()> {
    let sc = &op["inputSchema"];
    let props = &sc["properties"];
    for (k, v) in a.as_object().context("Expected object")? {
        ensure!(
            match props[k]["type"].as_str() {
                Some("integer") => v.is_i64() || v.is_u64(),
                Some("string") => v.is_string(),
                Some("array") => v.is_array(),
                Some("boolean") => v.is_boolean(),
                Some("object") => v.is_object(),
                _ => false,
            },
            "Invalid argument: {k}"
        );
    }
    for k in sc["required"].as_array().unwrap() {
        let k = k.as_str().unwrap();
        ensure!(a.get(k).is_some(), "Required: {k}");
    }
    for (k, s) in props.as_object().unwrap() {
        if a.get(k).is_none() && !s["default"].is_null() {
            a[k] = s["default"].clone()
        }
    }
    Ok(())
}
#[derive(Default)]
struct Options {
    remote: Option<String>,
    confirm: bool,
}
fn take(args: &mut Vec<String>, flag: &str) -> Result<Option<String>> {
    if let Some(i) = args.iter().position(|v| v == flag) {
        ensure!(i + 1 < args.len(), "Value required");
        args.remove(i);
        return Ok(Some(args.remove(i)));
    }
    Ok(None)
}
fn flag(args: &mut Vec<String>, key: &str) -> bool {
    if let Some(i) = args.iter().position(|x| x == key) {
        args.remove(i);
        true
    } else {
        false
    }
}
async fn parse(mut args: Vec<String>) -> Result<V> {
    let opts = Options {
        remote: take(&mut args, "--remote")?,
        confirm: flag(&mut args, "--confirm"),
    };
    let mut a = if let Some(mut raw) = take(&mut args, "--input")? {
        if raw == "-" {
            raw.clear();
            std::io::stdin().take(64000001).read_to_string(&mut raw)?;
        }
        serde_json::from_str(&raw)?
    } else {
        json!({})
    };
    ensure!(a.is_object(), "Expected object");
    let mut args = args.into_iter().peekable();
    let mut n = args.next().unwrap_or_default();
    if matches!(n.as_str(), "" | "-h" | "--help") {
        n = "commands".into()
    }
    if !OPS.contains_key(&n)
        && let Some(sub) = args.next()
    {
        n.push('.');
        n.push_str(&sub)
    }
    let op = OPS.get(&n).context("Unknown command")?;
    let sc = &op["inputSchema"];
    while let Some(x) = args.next() {
        let (key, raw) = if let Some(key) = x.strip_prefix("--") {
            let key = key.replace('-', "_");
            let raw = if sc["properties"][&key]["type"] == "boolean"
                && args.peek().is_none_or(|v| v.starts_with("--"))
            {
                "true".into()
            } else {
                args.next().context("Missing argument")?
            };
            (key, raw)
        } else {
            (
                sc["required"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(V::as_str)
                    .find(|k| a.get(*k).is_none())
                    .context("Unexpected argument")?
                    .to_owned(),
                x,
            )
        };
        ensure!(a.get(&key).is_none(), "Duplicate argument");
        a[&key] = if sc["properties"][&key]["type"] == "string" {
            V::String(raw)
        } else {
            serde_json::from_str(&raw)?
        };
    }
    if n == "mcp.serve" {
        validate(op, &mut a)?;
        return mcp::serve(&opts, &a).await;
    }
    execute(&opts, &n, a).await
}
async fn execute(opts: &Options, n: &str, mut a: V) -> Result<V> {
    let op = OPS.get(n).context("Unknown command")?;
    validate(op, &mut a)?;
    if let Some(x) = discovery(n, &a)? {
        return Ok(x);
    }

    if matches!(n, "build" | "release.keygen" | "release.verify") {
        return build::run(n, &a).await;
    }
    if n == "release.credential" {
        let token = data_encoding::HEXLOWER.encode(&rand::random::<[u8; 32]>());
        crate::installation::private_file(string(&a, "output")?, token.as_bytes())?;
        return Ok(json!({"sha256":crate::sealed::hash(token.as_bytes())}));
    }
    #[cfg(target_os = "linux")]
    if n == "release.scheduled" {
        return releases::scheduled::run(opts, &a).await;
    }
    if matches!(n, "release.snapshot" | "release.restore") {
        return releases::snapshot(opts, &a, n == "release.restore").await;
    }
    if n == "release.service" {
        return service::run(opts, &a).await;
    }
    if n.starts_with("release.") {
        return releases::run(opts, n, &a).await;
    }
    if n.starts_with("remote.") {
        return http::remote(n, &a);
    }
    ensure!(
        opts.confirm || op["effect"] != "sensitive",
        "CONFIRM_REQUIRED: review operation"
    );
    if matches!(n, "project.info" | "status" | "diff") {
        return scan::inspect(n, &a);
    }
    if n.starts_with("docs.") || n.starts_with("examples.") {
        return manual::run(n, &a);
    }
    if n == "agent.init" || n.starts_with("checkpoint.") {
        return brief::run(opts, n, &a).await;
    }
    if n == "plan" || n == "apply" || n == "push" || n == "rebase" {
        let dir = std::path::Path::new(string(&a, "directory")?);
        ensure!(
            scan::load(&dir.join("terra.yaml"))?["local"] != true,
            "LOCAL_PROJECT: use validate, dev or deploy bundle; remote plans require pull"
        );
    }
    if n.starts_with("backup.") || n.starts_with("upgrade.") {
        ensure!(
            opts.confirm && opts.remote.is_none(),
            "CONFIRM_REQUIRED: offline maintenance"
        );
        if n == "backup.scheduled" {
            return backup::scheduled(a).await;
        }
        if n == "backup.create" {
            return backup::create(&a).await;
        }
        if n == "backup.restore" {
            return backup::restore(
                std::path::Path::new(string(&a, "bundle")?),
                std::path::Path::new(string(&a, "destination")?),
                false,
            )
            .await;
        }
        if n == "backup.rehearse" {
            return backup::rehearse(&a).await;
        }
        if n == "backup.verify" {
            return backup::verify(std::path::Path::new(string(&a, "bundle")?)).await;
        }
    }
    if n.starts_with("upgrade.") {
        return slots::run(n, &a).await;
    }
    if n == "install" {
        return install::run(&a);
    }
    if matches!(n, "new" | "validate") {
        return starter::run(opts, n, &a).await;
    }
    if n == "wizard" {
        return wizard::run(opts, &a).await;
    }
    if n == "starter.list" {
        return Ok(json!([
            "blank",
            "demo",
            "studio",
            "club",
            "walks",
            "business",
            "blog",
            "catalog",
            "portfolio"
        ]));
    }
    if n == "dev" {
        return dev::serve(&a).await;
    }
    if n == "watch" {
        return watch::watch(
            std::path::Path::new(string(&a, "directory")?).canonicalize()?,
            watch::interval(&a)?,
            false,
        )
        .await;
    }
    if n == "agent.list" {
        return Ok(setup::list());
    }
    if n == "agent.setup" {
        return setup::run(&a);
    }
    if n == "starter.component" {
        return components::write(&a);
    }
    if n == "starter.components" {
        return Ok(components::list());
    }
    if n == "deploy.bundle" {
        return deploy::bundle(&a);
    }
    if n == "deploy.verify" {
        let site = deploy::verify(&a)?;
        return Ok(json!({"valid":true,"pages":site.pages.len()}));
    }
    if n == "deploy.install" {
        return deploy::install(&a);
    }
    if n == "archive.sqlite" {
        return archive::run(&a).await;
    }
    if n == "catalog.sign" {
        return sign::run(&a);
    }
    if n == "import.tables" {
        return tables::run(&a);
    }
    let mut api = http::Api::login(opts, n).await?;
    if matches!(n, "doctor" | "whoami") {
        return Ok(api.user);
    }
    if let Some(route) = op["route"].as_str() {
        if op["action"].is_string() {
            a["action"] = op["action"].clone()
        }
        return api.post(route, a).await;
    }
    if op["collection"].is_string() {
        return collections::run(&mut api, op, n, &a).await;
    }
    if n.starts_with("page.")
        || matches!(
            n,
            "draft.create"
                | "draft.edit"
                | "bulk.batch"
                | "translation.link"
                | "schedule.window"
                | "seo.update"
        )
    {
        return pages::run(&mut api, n, a, opts.confirm).await;
    }
    if matches!(
        n.split('.').next(),
        Some(
            "agent"
                | "review"
                | "schedule"
                | "policy"
                | "element"
                | "theme"
                | "section"
                | "index"
                | "links"
                | "search"
                | "site"
        )
    ) {
        return manager::run(&mut api, n, a).await;
    }
    if n.starts_with("tree.") || n.starts_with("bulk.") || n.starts_with("trash.") {
        return tree::run(&mut api, n, a).await;
    }
    if n.starts_with("block.") || n == "tv.assign" {
        return blocks::run(&mut api, n, a).await;
    }
    if n.starts_with("media.") || matches!(n, "files.upload" | "files.list" | "download.upload") {
        return assets::run(&mut api, n, a).await;
    }
    if n.starts_with("revision.") || matches!(n, "seo.audit" | "changes.list") {
        return history::run(&mut api, n, &a).await;
    }
    if n == "pull" {
        let site = api.get("site", json!({})).await?;
        return project::checkout(
            &api,
            std::path::Path::new(string(&a, "directory")?),
            site,
            BTreeMap::new(),
        );
    }
    if matches!(n, "plan" | "apply" | "push") {
        return plans::run(&mut api, n, &a, opts.confirm).await;
    }
    if n == "rebase" {
        return rebase::run(&mut api, &a).await;
    }
    bail!("Unknown operation: {n}")
}
fn failure(e: anyhow::Error) -> V {
    let message = e.to_string();
    let code = message
        .split(':')
        .next()
        .filter(|s| !s.is_empty() && s.chars().all(|c| c == '_' || c.is_ascii_uppercase()))
        .unwrap_or("INVALID_INPUT");
    json!({"code":code,"message":message,"retryable":false})
}
pub fn dispatch() -> Option<ExitCode> {
    let mut args: Vec<_> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("init" | "probe" | "--version" | "serve") => return None,
        Some("archive") if args.get(1).is_none_or(|v| v != "sqlite") => return None,
        Some("schema")
            if matches!(
                args.get(1).map(String::as_str),
                Some("plan" | "check" | "apply")
            ) && args.len() == 2 =>
        {
            return None;
        }
        Some("doctor") if args.len() == 1 || args.get(1).is_some_and(|x| x == "--production") => {
            return None;
        }
        _ => {}
    }
    let stdio = args
        .iter()
        .any(|a| matches!(a.as_str(), "mcp" | "mcp.serve"));
    let machine = flag(&mut args, "--json");
    let result = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(parse(args));
    if stdio && matches!(result, Ok(V::Null)) {
        return Some(ExitCode::SUCCESS);
    }
    let (ok, out) = match result {
        Ok(data) => (true, json!({"ok":true,"data":data,"meta":{"format":1}})),
        Err(e) => (false, json!({"ok":false,"error":failure(e)})),
    };
    if machine {
        println!("{out}")
    } else {
        println!("{out:#}")
    }
    Some(if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(2)
    })
}
