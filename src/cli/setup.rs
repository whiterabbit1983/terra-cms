//! Project adapters. Never edit a global client config or persist credentials.
use super::*;
use project::{dump, mkdir, write};
use std::path::Path;
const PROJECT: &[(&str, &str)] = &[
    ("claude", ".mcp.json"),
    ("cursor", ".cursor/mcp.json"),
    ("codex", ".codex/config.toml"),
    ("vscode", ".vscode/mcp.json"),
    ("gemini", ".gemini/settings.json"),
    ("opencode", "opencode.json"),
    ("roo", ".roo/mcp.json"),
    ("kilo", ".kilocode/mcp.json"),
    ("kiro", ".kiro/settings/mcp.json"),
    ("amazon-q", ".amazonq/mcp.json"),
    ("qwen", ".qwen/settings.json"),
];
// Import targets, not claims of native auto-discovery.
const IMPORT: &[&str] = &[
    "cline",
    "pi",
    "mcp",
    "windsurf",
    "claude-desktop",
    "zed",
    "jetbrains",
    "goose",
    "continue",
    "augment",
    "trae",
    "warp",
    "lm-studio",
    "cherry-studio",
    "chatbox",
    "jan",
    "boltai",
    "sourcegraph",
    "copilot-cli",
];
fn path(name: &str) -> Option<&'static str> {
    PROJECT.iter().find(|row| row.0 == name).map(|row| row.1)
}
pub(super) fn list() -> V {
    json!({"project":PROJECT.iter().copied().collect::<BTreeMap<_,_>>(),"import":IMPORT})
}
pub(super) fn select(s: &str) -> Result<Vec<&str>> {
    if s.trim().is_empty() {
        return Ok(vec![]);
    }
    let mut selected = vec![];
    for item in s.split(',').map(str::trim) {
        let id = match item {
            "claude-code" => "claude",
            "copilot" | "github-copilot" => "vscode",
            "gemini-cli" => "gemini",
            "roo-code" => "roo",
            "kilo-code" => "kilo",
            "qwen-code" => "qwen",
            other => other,
        };
        ensure!(
            path(id).is_some() || IMPORT.contains(&id),
            "Unknown agent; see terra agent list"
        );
        if !selected.contains(&id) {
            selected.push(id)
        }
    }
    Ok(selected)
}
pub(super) fn generate(root: &Path, clients: &[&str], drafts: bool) -> Result<V> {
    let workspace = root.canonicalize()?;
    let (data, _, _, _) = scan::scan(&workspace)?;
    let local = data["project"]["local"] == true;
    ensure!(!local || !drafts, "Local starters do not have a writer");
    let binary = env::current_exe()?.canonicalize()?;
    let mut args = vec!["mcp", "serve"];
    if local {
        args.push("--local")
    }
    if drafts {
        args.extend(["--allow", "draft.create,draft.edit"])
    }
    args.extend(["--project", workspace.to_str().context("UTF-8 path")?]);
    let executable = binary.to_str().context("UTF-8 executable path")?;
    let spec = json!({"command":binary,"args":args});
    let mut files = vec![];
    for &name in clients {
        let rel = path(name)
            .map(str::to_owned)
            .unwrap_or_else(|| format!(".terra/{name}-mcp.json"));
        let body = match name {
            "codex" => format!(
                "[mcp_servers.terra]\ncommand = {}\nargs = {}\n{}",
                serde_json::to_string(&binary)?,
                serde_json::to_string(&args)?,
                if local {
                    ""
                } else {
                    "env_vars = [\"TERRA_URL\",\"TERRA_TOKEN\",\"TERRA_TOKEN_ORIGIN\"]\n"
                }
            ),
            "vscode" => {
                dump(&json!({"servers":{"terra":{"type":"stdio","command":binary,"args":args}}}))
            }
            "opencode" => dump(
                &json!({"mcp":{"terra":{"type":"local","command":std::iter::once(executable).chain(args.iter().copied()).collect::<Vec<_>>(),"enabled":true}}}),
            ),
            "zed" => dump(&json!({"context_servers":{"terra":spec}})),
            "continue" => {
                dump(&json!({"mcpServers":[{"name":"terra","command":binary,"args":args}]}))
            }
            "goose" => dump(
                &json!({"extensions":{"terra":{"type":"stdio","name":"terra","cmd":binary,"args":args,"enabled":true}}}),
            ),
            _ => dump(&json!({"mcpServers":{"terra":spec}})),
        };
        let dest = root.join(rel);
        ensure!(
            !dest.is_symlink() && !dest.try_exists()? && !dest.parent().unwrap().is_symlink(),
            "Refusing to overwrite {}",
            dest.display()
        );
        files.push((name, dest, body));
    }
    let mut out = vec![];
    for (name, dest, body) in files {
        mkdir(dest.parent().unwrap())?;
        write(&dest, &body)?;
        out.push(json!({"client":name,"path":dest,"import_required":path(name).is_none(),"local_only":local}))
    }
    Ok(json!(out))
}
pub(super) fn run(a: &V) -> Result<V> {
    let clients = select(string(a, "client")?)?;
    ensure!(!clients.is_empty(), "Choose a client");
    let mut result = generate(
        Path::new(string(a, "directory")?),
        &clients,
        a["drafts"] == true,
    )?;
    if clients.len() == 1 {
        Ok(result[0].take())
    } else {
        Ok(result)
    }
}
