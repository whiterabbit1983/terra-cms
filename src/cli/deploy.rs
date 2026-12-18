use super::*;
use std::path::Path;
pub(super) fn bundle(a: &V) -> Result<V> {
    let root = Path::new(string(a, "directory")?);
    let desc = scan::load(&root.join("terra.yaml"))?;
    ensure!(
        desc["local"] == true,
        "Bundle only local starters; use plan/apply for remote checkouts"
    );
    let site = starter::load(root)?;
    for policy in source::POLICIES {
        ensure!(
            !root.join(policy).try_exists()?,
            "A classic seed cannot carry {policy}; use build --profile operator"
        );
    }
    let raw = project::dump(&json!({"format":"terra-seed-v1","site":site}));
    let out = Path::new(string(a, "output")?);
    project::write(out, &raw)?;
    Ok(json!({"file":out,"sha256":assets::sha(raw.as_bytes()),"pages":site.pages.len()}))
}
pub(super) fn verify(a: &V) -> Result<crate::Site> {
    let raw = scan::read(Path::new(string(a, "file")?))?;
    ensure!(
        a["sha256"] == assets::sha(raw.as_bytes()),
        "Digest mismatch"
    );
    let mut data: V = serde_json::from_str(&raw)?;
    ensure!(data["format"] == "terra-seed-v1", "Unknown seed format");
    starter::validated(data["site"].take())
}
pub(super) fn install(a: &V) -> Result<V> {
    let site = verify(a)?;
    let dest = std::path::absolute(string(a, "destination")?)?;
    let stage = backup::stage(&dest)?;
    let origin = a["origin"].as_str().unwrap_or("http://127.0.0.1:8000");
    ensure!(
        crate::installation::origin(origin, false),
        "Expected loopback HTTP or HTTPS origin"
    );
    let binary = env::current_exe()?.canonicalize()?;
    let run = |args: &[&str]| -> Result<()> {
        let cmd = std::process::Command::new(&binary)
            .env_clear()
            .current_dir(stage.path())
            .args(args)
            .output()?;
        ensure!(cmd.status.success(), "Initialization failed: {}", args[0]);
        Ok(())
    };
    run(&["init", origin])?;
    std::fs::write(
        stage.path().join("storage/site.json"),
        serde_json::to_vec_pretty(&site)?,
    )?;
    run(&["schema", "apply"])?;
    run(&["schema", "check"])?;
    backup::publish(stage, &dest)?;
    Ok(
        json!({"directory":dest,"origin":origin,"pages":site.pages.len(),"owner_key":"storage/admin.key"}),
    )
}
