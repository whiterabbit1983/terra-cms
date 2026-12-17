//! Fixed paths and names only: never accept a service executable, account or plist from the project.
use super::*;

#[cfg(not(any(windows, target_os = "macos")))]
pub(super) async fn run(_: &Options, _: &V) -> Result<V> {
    bail!("Use release.service on Windows or macOS; Linux uses the systemd units")
}

#[cfg(any(windows, target_os = "macos", test))]
mod platform {
    use super::*;

    pub(super) struct Spec {
        pub name: String,
        pub user: String,
        pub app: String,
        pub vars: BTreeMap<String, String>,
    }

    pub(super) fn spec(a: &V, windows: bool) -> Result<Spec> {
        let site = string(a, "site")?;
        let profile = string(a, "profile")?;
        let port = a["port"]
            .as_u64()
            .filter(|v| (1024..=65535).contains(v))
            .context("Expected port 1024–65535")?;
        ensure!(
            (1..=20).contains(&site.len())
                && site
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()),
            "Use a short lowercase alphanumeric site name"
        );
        let digest =
            |s: &str| s.len() == 64 && data_encoding::HEXLOWER.decode(s.as_bytes()).is_ok();
        let pin = string(a, "verify_key")?;
        ensure!(
            digest(pin) && matches!(profile, "strict" | "operator"),
            "Invalid trust policy"
        );
        let (name, user, app, db) = if windows {
            (
                format!("Terra-{site}"),
                format!(r"NT SERVICE\Terra-{site}"),
                format!(r"C:\ProgramData\Terra\terra-{site}\app.exe"),
                format!("sqlite:///C:/ProgramData/Terra/terra-{site}/state/inbox.sqlite?mode=rwc"),
            )
        } else {
            (
                format!("org.terra.site.{site}"),
                format!("_terra_{site}"),
                format!("/Library/Terra/{site}/site.app"),
                format!("sqlite:///Library/Terra/{site}/state/inbox.sqlite?mode=rwc"),
            )
        };
        let mut vars = BTreeMap::from([
            ("TERRA_VERIFY_KEY".to_owned(), pin.to_owned()),
            ("TERRA_SITE_ID".to_owned(), site.to_owned()),
            ("TERRA_PORT".to_owned(), port.to_string()),
            ("TERRA_PROFILE".to_owned(), profile.to_owned()),
        ]);
        if windows {
            vars.insert("TERRA_WINDOWS_SERVICE".to_owned(), "1".into());
        }
        if profile == "operator" {
            let hash = string(a, "owner_sha256")?;
            ensure!(digest(hash), "Expected the digest from release credential");
            vars.insert(
                "TERRA_OFFICE_USERS".to_owned(),
                json!([{"name":"operator","role":"owner","sha256":hash}]).to_string(),
            );
            vars.insert("TERRA_STATE_URL".to_owned(), db);
        } else {
            ensure!(
                a.get("owner_sha256").is_none(),
                "Strict has no office credentials"
            );
        }
        Ok(Spec {
            name,
            user,
            app,
            vars,
        })
    }
    #[cfg(any(target_os = "macos", test))]
    fn plist(s: &Spec) -> String {
        // All interpolated values are closed constants, validated identifiers, numbers and hex.
        let vars = s
            .vars
            .iter()
            .map(|(k, v)| format!("<key>{k}</key><string>{v}</string>"))
            .collect::<String>();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>Label</key><string>{}</string>
<key>UserName</key><string>{}</string>
<key>ProgramArguments</key><array><string>{}/Contents/MacOS/terra</string></array>
<key>EnvironmentVariables</key><dict>{vars}</dict>
<key>Umask</key><integer>63</integer>
<key>KeepAlive</key><true/>
<key>ThrottleInterval</key><integer>15</integer>
</dict></plist>
"#,
            s.name, s.user, s.app
        )
    }
    #[cfg(target_os = "macos")]
    pub(super) fn apply(s: &Spec, remove: bool) -> Result<()> {
        use std::{fs, io::Write, os::unix::fs::MetadataExt, path::Path, process::Command};
        let path = Path::new("/Library/LaunchDaemons").join(format!("{}.plist", s.name));
        for component in Path::new(&s.app).ancestors().chain(path.parent()) {
            let m = component.symlink_metadata()?;
            ensure!(
                m.is_dir() && m.uid() == 0 && m.mode() & 0o022 == 0,
                "Expected a protected root-owned application path"
            );
        }
        let bundle = Path::new(&s.app);
        for leaf in [
            "Contents",
            "Contents/MacOS",
            "Contents/Resources",
            "Contents/MacOS/terra",
            "Contents/Resources/site.terra",
            "Contents/Info.plist",
        ] {
            let m = bundle.join(leaf).symlink_metadata()?;
            ensure!(
                !m.is_symlink() && m.uid() == 0 && m.mode() & 0o022 == 0,
                "Protect the entire service bundle"
            );
        }
        let bytes = plist(s);
        if remove {
            ensure!(
                !path.is_symlink() && fs::read(&path)? == bytes.as_bytes(),
                "Service configuration mismatch"
            );
            ensure!(
                Command::new("/bin/launchctl")
                    .args(["bootout", "system"])
                    .arg(&path)
                    .status()?
                    .success(),
                "Could not unload launch daemon"
            );
            fs::remove_file(path)?;
        } else {
            let user = Command::new("/usr/bin/id")
                .arg("-u")
                .arg(&s.user)
                .output()?;
            let uid = std::str::from_utf8(&user.stdout)?.trim().parse::<u32>()?;
            ensure!(
                user.status.success() && uid != 0,
                "Expected a dedicated service account"
            );
            if s.vars.contains_key("TERRA_STATE_URL") {
                let state = bundle.parent().unwrap().join("state").symlink_metadata()?;
                ensure!(
                    state.is_dir() && state.uid() == uid && state.mode() & 0o777 == 0o700,
                    "Provide a private service state directory"
                );
            }
            let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            file.write_all(bytes.as_bytes())?;
            file.as_file().sync_all()?;
            file.persist_noclobber(&path)?;
            if !Command::new("/bin/launchctl")
                .args(["bootstrap", "system"])
                .arg(&path)
                .status()?
                .success()
            {
                fs::remove_file(path)?;
                bail!("Could not load launch daemon");
            }
        }
        Ok(())
    }
    #[cfg(windows)]
    pub(super) fn apply(s: &Spec, remove: bool) -> Result<()> {
        use std::{os::windows::fs::MetadataExt, path::Path};
        use windows_service::{
            service::*,
            service_manager::{ServiceManager, ServiceManagerAccess},
        };
        use winreg::{RegKey, enums::*};
        let app = Path::new(&s.app);
        for part in app.ancestors() {
            ensure!(
                part.symlink_metadata()?.file_attributes() & 0x400 == 0,
                "Service path contains a reparse point"
            );
        }
        if !remove && s.vars.contains_key("TERRA_STATE_URL") {
            let state = app.parent().unwrap().join("state").symlink_metadata()?;
            ensure!(
                state.is_dir() && state.file_attributes() & 0x400 == 0,
                "Expected a private state directory"
            );
        }
        let scm = ServiceManager::local_computer(
            None::<&str>,
            ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE,
        )?;
        let root = RegKey::predef(HKEY_LOCAL_MACHINE);
        let path = format!(r"SYSTEM\CurrentControlSet\Services\{}", s.name);
        let vars = s
            .vars
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>();
        if remove {
            let existing = scm.open_service(
                &s.name,
                ServiceAccess::QUERY_STATUS | ServiceAccess::QUERY_CONFIG | ServiceAccess::DELETE,
            )?;
            let config = existing.query_config()?;
            let saved: Vec<String> = root.open_subkey(&path)?.get_value("Environment")?;
            ensure!(
                existing.query_status()?.current_state == ServiceState::Stopped
                    && config.executable_path == std::path::Path::new(&s.app)
                    && config.account_name.as_deref() == Some(std::ffi::OsStr::new(&s.user))
                    && saved == vars,
                "Stop the service and check the installed configuration"
            );
            existing.delete()?;
        } else {
            let info = ServiceInfo {
                name: s.name.clone().into(),
                display_name: s.name.clone().into(),
                service_type: ServiceType::OWN_PROCESS,
                start_type: ServiceStartType::OnDemand,
                error_control: ServiceErrorControl::Normal,
                executable_path: s.app.clone().into(),
                launch_arguments: vec![],
                dependencies: vec![],
                account_name: Some(s.user.clone().into()),
                account_password: None,
            };
            let service =
                scm.create_service(&info, ServiceAccess::DELETE | ServiceAccess::QUERY_CONFIG)?;
            if let Err(e) = root
                .open_subkey_with_flags(&path, KEY_SET_VALUE)
                .and_then(|k| k.set_value("Environment", &vars))
            {
                service.delete()?;
                return Err(e.into());
            }
        }
        Ok(())
    }

    #[test]
    fn plans_are_site_scoped_and_closed() {
        let mut a = json!({"site":"test1","profile":"operator","port":8081,"verify_key":"a".repeat(64),"owner_sha256":"b".repeat(64)});
        let win = spec(&a, true).unwrap();
        assert_eq!(win.user, r"NT SERVICE\Terra-test1");
        assert_eq!(win.vars["TERRA_WINDOWS_SERVICE"], "1");
        let mac = spec(&a, false).unwrap();
        assert!(plist(&mac).contains("/Library/Terra/test1/site.app/Contents/MacOS/terra"));
        assert!(plist(&mac).contains("<string>_terra_test1</string>"));
        a["site"] = json!("../another");
        assert!(spec(&a, false).is_err());
        a["site"] = json!("ok");
        a["owner_sha256"] = json!("<string>");
        assert!(spec(&a, false).is_err());
        a["profile"] = json!("strict");
        assert!(spec(&a, true).is_err());
        a.as_object_mut().unwrap().remove("owner_sha256");
        assert!(!spec(&a, true).unwrap().vars.contains_key("TERRA_STATE_URL"));
    }
}
#[cfg(any(windows, target_os = "macos"))]
pub(super) async fn run(opts: &Options, a: &V) -> Result<V> {
    let s = platform::spec(a, cfg!(windows))?;
    let action = string(a, "action")?;
    ensure!(
        opts.remote.is_none() && matches!(action, "plan" | "install" | "remove"),
        "Expected a local service action"
    );
    let (bytes, release) =
        build::inspect(&json!({"app":s.app,"site":a["site"],"verify_key":a["verify_key"]})).await?;
    ensure!(
        build::host_image(&bytes) && release.profile == a["profile"],
        "Service platform or profile mismatch"
    );
    let digest = crate::sealed::hash(&bytes);
    if action != "plan" {
        ensure!(
            opts.confirm && a["sha256"] == digest,
            "Approve the exact service binary"
        );
        platform::apply(&s, action == "remove")?;
    }
    Ok(
        json!({"action":action,"name":s.name,"user":s.user,"app":s.app,"site":release.site,"profile":release.profile,"port":a["port"],"sha256":digest}),
    )
}
