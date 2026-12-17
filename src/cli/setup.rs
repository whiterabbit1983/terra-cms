use super::*;
use project::{dump, mkdir, write};
use std::path::Path;
pub(super) fn run(a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    scan::scan(root)?;
    let name = string(a, "client")?;
    let binary = env::current_exe()?.canonicalize()?;
    let mut args = vec!["mcp", "serve"];
    if a["drafts"] == true {
        args.extend(["--allow", "draft.create,draft.edit"])
    }
    let workspace = root.canonicalize()?;
    args.extend(["--project", workspace.to_str().context("UTF-8 path")?]);
    let config = json!({"mcpServers":{"terra":{"command":binary,"args":args}}});
    let (file, body, import) = match name {
        "claude" => (".mcp.json", dump(&config), false),
        "cursor" => (".cursor/mcp.json", dump(&config), false),
        "codex" => (
            ".codex/config.toml",
            format!(
                "[mcp_servers.terra]\ncommand = {}\nargs = {}\nenv_vars = [\"TERRA_URL\",\"TERRA_TOKEN\",\"TERRA_TOKEN_ORIGIN\"]\n",
                serde_json::to_string(&binary)?,
                serde_json::to_string(&args)?
            ),
            false,
        ),
        "cline" => (".terra/cline-mcp.json", dump(&config), true),
        "pi" => (".terra/pi-mcp.json", dump(&config), true),
        "mcp" => (".terra/mcp.json", dump(&config), true),
        _ => bail!("Choose claude, cursor, codex, cline, pi or mcp"),
    };
    let dest = root.join(file);
    mkdir(dest.parent().unwrap())?;
    write(&dest, &body)?;
    Ok(
        json!({"path":dest,"import_required":import,"credentials":"Inject TERRA_URL and TERRA_TOKEN into the MCP process, not project files."}),
    )
}
