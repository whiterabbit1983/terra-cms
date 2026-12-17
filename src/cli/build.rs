use super::*;
use crate::sealed::{self, Release, Resource};
use data_encoding::{BASE64, HEXLOWER};
use ring::signature::{Ed25519KeyPair, KeyPair};
use std::{fs, io::Write, path::Path};
fn keygen(a: &V) -> Result<V> {
    let der = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new())
        .map_err(|_| anyhow::anyhow!("Key generation failed"))?;
    let pair = Ed25519KeyPair::from_pkcs8(der.as_ref()).unwrap();
    let key = string(a, "key")?;
    crate::installation::private_file(key, der.as_ref())?;
    Ok(json!({"verify_key":HEXLOWER.encode(pair.public_key().as_ref())}))
}
async fn fetch(url: &str, a: &V) -> Result<Vec<u8>> {
    use std::time::Duration;
    let url = reqwest::Url::parse(url)?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Expected an HTTPS artifact address without credentials, query or fragment"
    );
    let mut builder = reqwest::Client::builder()
        .https_only(true)
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(90));
    if let Some(ca) = a["ca"].as_str() {
        let path = Path::new(ca);
        ensure!(
            path.is_file() && !path.is_symlink() && path.metadata()?.len() <= 64_000,
            "Expected a local CA PEM"
        );
        builder = builder.add_root_certificate(reqwest::Certificate::from_pem(&fs::read(path)?)?);
    }
    let mut response = builder
        .build()?
        .get(url)
        .send()
        .await
        .map_err(|_| anyhow::anyhow!("HTTPS artifact request failed"))?;
    ensure!(
        response.status() == reqwest::StatusCode::OK,
        "Expected HTTP 200 without redirects"
    );
    ensure!(
        response.content_length().is_none_or(|n| n <= sealed::MAX),
        "Artifact over limit"
    );
    let mut bytes = Vec::new();
    while let Some(block) = response.chunk().await? {
        ensure!(
            bytes.len() + block.len() <= sealed::MAX as usize,
            "Artifact over limit"
        );
        bytes.extend_from_slice(&block);
    }
    Ok(bytes)
}
pub(super) async fn inspect(a: &V) -> Result<(Vec<u8>, Release)> {
    let source = string(a, "app")?;
    let bytes = if source.contains("://") {
        fetch(source, a).await?
    } else {
        ensure!(a.get("ca").is_none(), "CA option requires HTTPS");
        let path = Path::new(source);
        ensure!(
            path.is_file() && !path.is_symlink() && path.metadata()?.len() <= sealed::MAX,
            "Invalid application"
        );
        fs::read(path)?
    };
    let key = HEXLOWER.decode(string(a, "verify_key")?.as_bytes())?;
    let data = sealed::verify(&bytes, &key, string(a, "site")?)?;
    Ok((bytes, data))
}
pub(super) fn report(bytes: &[u8], r: &Release) -> V {
    json!({"site":r.site,"sequence":r.sequence,"profile":r.profile,"platform":if bytes.starts_with(b"MZ"){"windows-pe"}else{"linux-elf"},"native":r.embedded.is_some(),"runtime_sha256":r.runtime,"state_schema":r.state_schema,"sha256":sealed::hash(bytes),"bytes":bytes.len(),"routes":r.resources.keys().collect::<Vec<_>>()})
}
// PE32+ only. Signing an Authenticode image with an appended overlay would
// invalidate its OS signature, so reject pre-signed inputs rather than strip it.
fn pe_machine(raw: &[u8]) -> Option<u16> {
    if !raw.starts_with(b"MZ") {
        return None;
    }
    let start = u32::from_le_bytes(raw.get(60..64)?.try_into().ok()?) as usize;
    let header = raw.get(start..)?;
    if start < 64 || !header.starts_with(b"PE\0\0") {
        return None;
    }
    let word = |i: usize| Some(u16::from_le_bytes(header.get(i..i + 2)?.try_into().ok()?));
    let sections = usize::from(word(6)?);
    let len = usize::from(word(20)?);
    let flags = word(22)?;
    if !(1..=96).contains(&sections) || len < 152 || word(24)? != 0x20b || flags & 0x2002 != 2 {
        return None;
    }
    let table = header.get(24 + len..24 + len + 40 * sections)?;
    if header.get(168..176)? != [0; 8] {
        return None;
    }
    for section in table.as_chunks::<40>().0 {
        let size = u32::from_le_bytes(section[16..20].try_into().ok()?);
        let offset = u32::from_le_bytes(section[20..24].try_into().ok()?);
        if u64::from(offset) + u64::from(size) > raw.len() as u64 {
            return None;
        }
    }
    word(4)
}
pub(super) fn host_image(raw: &[u8]) -> bool {
    if cfg!(windows) {
        return matches!(
            (std::env::consts::ARCH, pe_machine(raw)),
            ("x86_64", Some(0x8664)) | ("aarch64", Some(0xaa64))
        );
    }
    if !cfg!(target_os = "linux") || !raw.starts_with(b"\x7fELF") || raw.len() < 64 {
        return false;
    }
    use std::io::Read;
    let mut host = [0u8; 20];
    std::fs::File::open("/proc/self/exe")
        .and_then(|mut f| f.read_exact(&mut host))
        .is_ok()
        && raw[4..7] == host[4..7]
        && raw[18..20] == host[18..20]
}
#[cfg(test)]
#[test]
fn pe_header_bounds_and_signatures() {
    let mut image = vec![0u8; 512];
    image[..2].copy_from_slice(b"MZ");
    image[60] = 64;
    let header = &mut image[64..];
    header[..4].copy_from_slice(b"PE\0\0");
    header[4..6].copy_from_slice(&0x8664_u16.to_le_bytes());
    header[6] = 1;
    header[20] = 240;
    header[22] = 2;
    header[24..26].copy_from_slice(&0x20b_u16.to_le_bytes());
    assert_eq!(pe_machine(&image), Some(0x8664));
    assert_eq!(pe_machine(&image[..300]), None);
    image[64 + 168] = 1;
    assert_eq!(pe_machine(&image), None);
    image[64 + 168] = 0;
    image[64 + 23] = 0x20;
    assert_eq!(pe_machine(&image), None);
    image[60..64].fill(0xff);
    assert_eq!(pe_machine(&image), None);
}
#[cfg(feature = "bundle-runtime")]
fn prefix(profile: &str) -> Result<Vec<u8>> {
    let bytes: &[u8] = if profile == "strict" {
        include_bytes!(env!("TERRA_STRICT_BIN"))
    } else {
        include_bytes!(env!("TERRA_OPERATOR_BIN"))
    };
    Ok(bytes.to_vec())
}
#[cfg(not(feature = "bundle-runtime"))]
fn prefix(profile: &str) -> Result<Vec<u8>> {
    // Developer builds use siblings from the trusted Cargo target directory, never PATH or project files.
    let path = env::current_exe()?
        .with_file_name(format!("terra-{profile}{}", std::env::consts::EXE_SUFFIX));
    ensure!(
        path.is_file() && !path.is_symlink(),
        "Missing runtime; build all Cargo binaries"
    );
    Ok(fs::read(path)?)
}
struct Restore(std::path::PathBuf);
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = env::set_current_dir(&self.0);
    }
}
pub(super) fn members(root: &Path) -> Result<bool> {
    let path = root.join("accounts.json");
    ensure!(!path.is_symlink(), "Unsafe account policy path");
    if !path.try_exists()? {
        return Ok(false);
    }
    ensure!(
        scan::load(&path)? == json!({"registration":"invite"}),
        "Only explicit invitation registration is supported"
    );
    Ok(true)
}
pub(super) fn inventory(root: &Path) -> Result<Option<sealed::Inventory>> {
    let path = root.join("inventory.json");
    ensure!(!path.is_symlink(), "Unsafe inventory path");
    if !path.try_exists()? {
        return Ok(None);
    }
    let data: sealed::Inventory = serde_json::from_str(&scan::read(&path)?)?;
    data.validate()?;
    Ok(Some(data))
}
async fn compile(root: &Path, release: &mut Release) -> Result<()> {
    ensure!(
        scan::load(&root.join("terra.yaml"))?["local"] == true,
        "Build a local project only"
    );
    let initial = starter::load(root)?;
    for (name, form) in &initial.webforms {
        if !form.enabled {
            continue;
        }
        ensure!(
            release.profile == "operator" && form.supported(),
            "Form {name} requires Operator, explicit handlers [] or [trim], no attachment, conditional fields or retention policy"
        );
        release
            .forms
            .insert(name.clone(), serde_json::to_value(form)?);
    }
    let mut resources = BTreeMap::new();
    let mut budget = 0;
    let mut add = |path: String, mime: &str, data: &[u8]| -> Result<()> {
        budget += data.len() + path.len() + 128;
        ensure!(budget <= 88_000_000, "Release budget exceeded");
        ensure!(
            resources
                .insert(
                    path,
                    Resource {
                        mime: mime.into(),
                        body: BASE64.encode(data)
                    }
                )
                .is_none(),
            "Route collision"
        );
        Ok(())
    };
    let mut assets = static_files::load(root)?;
    if release.inventory.is_some() {
        static_files::shop(&mut assets)?;
    }
    for (path, (mime, bytes)) in assets {
        add(path, mime, &bytes)?
    }
    let scratch = tempfile::tempdir()?;
    let _restore = Restore(env::current_dir()?);
    env::set_current_dir(scratch.path())?;
    let site = initial.public_view(None);
    site.check_sealed()?;
    for page in &site.pages {
        let Some(path) = site.sealed_path(page)? else {
            continue;
        };
        let mut query = crate::site::lists::PublicQuery::default();
        query.sealed = true;
        query.comments = format!(
            r#"<section data-terra-discussion="{}"></section><script defer src="/assets/terra-discussion.js"></script>"#,
            page.id
        );
        let output = site
            .output_query(page, false, &query)
            .await
            .map_err(anyhow::Error::msg)?;
        let crate::site::Output::Html {
            body,
            cacheable: true,
        } = output
        else {
            bail!("Nonstatic page {}", page.id)
        };
        for fragment in body.split("data-terra-model=\"").skip(1) {
            let name = fragment.split('"').next().unwrap_or_default();
            ensure!(
                release
                    .features
                    .models
                    .get(name)
                    .is_some_and(|m| !m.view.is_empty()),
                "Missing public model: {name}"
            );
        }
        ensure!(
            !body.contains("data-terra-gallery") || release.features.gallery,
            "Gallery requires runtime.json gallery and member accounts"
        );
        if body.contains(&query.comments) {
            release.discussions.insert(page.id);
        }
        add(path, page.format.mime(), body.as_bytes())?;
    }
    if release.features.models.values().any(|m| !m.view.is_empty()) {
        add(
            "/assets/terra-records.js".into(),
            "text/javascript; charset=utf-8",
            include_bytes!("../../resources/js/public/records.js"),
        )?;
    }
    if release.features.gallery {
        add(
            "/assets/terra-gallery.js".into(),
            "text/javascript; charset=utf-8",
            include_bytes!("../../resources/js/public/gallery.js"),
        )?;
    }
    if !release.discussions.is_empty() {
        add(
            "/assets/terra-discussion.js".into(),
            "text/javascript; charset=utf-8",
            include_bytes!("../../resources/js/public/discussion.js"),
        )?;
    }
    release.resources = resources;
    Ok(())
}
pub(super) async fn run(n: &str, a: &V) -> Result<V> {
    if n == "release.keygen" {
        return keygen(a);
    }
    if n == "release.verify" {
        let (bytes, data) = inspect(a).await?;
        return Ok(report(&bytes, &data));
    }
    ensure!(
        cfg!(any(target_os = "linux", windows)),
        "Only Linux ELF and Windows PE releases are supported"
    );
    let dest = Path::new(string(a, "output")?);
    if cfg!(windows) {
        ensure!(
            dest.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("exe")),
            "Windows output must end in .exe"
        );
    }
    let root = Path::new(string(a, "directory")?).canonicalize()?;
    let profile = string(a, "profile")?;
    ensure!(
        matches!(profile, "strict" | "operator"),
        "Invalid production profile"
    );
    let key = Path::new(string(a, "key")?);
    ensure!(
        !key.is_symlink()
            && key.is_file()
            && key.metadata()?.len() < 4096
            && !key.canonicalize()?.starts_with(&root),
        "Keep private signing keys outside the project"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        ensure!(
            key.metadata()?.permissions().mode() & 0o077 == 0,
            "Private key permissions"
        );
    }
    let pair = Ed25519KeyPair::from_pkcs8(&fs::read(key)?)
        .map_err(|_| anyhow::anyhow!("Invalid Ed25519 key"))?;
    ensure!(
        (a["native"] == true) == a.get("runtime_source").is_some(),
        "Use --native with --runtime-source TRUSTED_CHECKOUT"
    );
    let settings = root.join("runtime.json");
    ensure!(!settings.is_symlink(), "Unsafe runtime settings");
    let mut data = Release {
        features: if settings.try_exists()? {
            serde_json::from_str(&scan::read(&settings)?)?
        } else {
            Default::default()
        },
        discussions: Default::default(),
        format: 1,
        profile: profile.into(),
        site: string(a, "site")?.into(),
        sequence: a["sequence"].as_u64().context("Positive sequence")?,
        embedded: None,
        runtime: String::new(),
        state_schema: if profile == "operator" {
            pg_state::schema::contract(sealed::hash)
        } else {
            Vec::new()
        },
        resources: BTreeMap::new(),
        forms: BTreeMap::new(),
        inventory: inventory(&root)?,
        members: members(&root)?,
    };
    compile(&root, &mut data).await?;
    data.validate()?;
    let mut bytes = if a["native"] == true {
        native_site::compile(Path::new(string(a, "runtime_source")?), &root, &mut data)?
    } else {
        prefix(profile)?
    };
    ensure!(
        host_image(&bytes) && !bytes.ends_with(sealed::MAGIC),
        "Expected an unsigned runtime for this OS and CPU"
    );
    data.runtime = sealed::hash(&bytes);
    let payload = serde_json::to_vec(&data)?;
    bytes.extend(&payload);
    bytes.extend(pair.sign(&payload).as_ref());
    bytes.extend((payload.len() as u64).to_le_bytes());
    bytes.extend(sealed::MAGIC);
    sealed::verify(&bytes, pair.public_key().as_ref(), &data.site)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dest.parent().unwrap())?;
    tmp.write_all(&bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(0o750))?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(dest)?;
    Ok(report(&bytes, &data))
}
