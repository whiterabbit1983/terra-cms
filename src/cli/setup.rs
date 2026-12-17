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
    let config = json!({"mcpServers":{"terra":{"command":binary,"args":args}}});
    let (file, body, import) = match name {
        "claude" => (".mcp.json", dump(&config), false),
        "cursor" => (".cursor/mcp.json", dump(&config), false),
        _ => bail!("Unsupported client"),
    };
    let dest = root.join(file);
    mkdir(dest.parent().unwrap())?;
    write(&dest, &body)?;
    Ok(
        json!({"path":dest,"import_required":import,"credentials":"Inject TERRA_URL and TERRA_TOKEN into the MCP process, not project files."}),
    )
}
