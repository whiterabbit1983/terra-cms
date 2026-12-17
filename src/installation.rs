//! Offline installation and checks. Neither command starts the application or opens a DB.
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    env, fs,
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    process::ExitCode,
    time::Duration,
};

pub(crate) fn origin(url: &str, production: bool) -> bool {
    reqwest::Url::parse(url).is_ok_and(|u| {
        u.host().is_some()
            && u.username().is_empty()
            && u.password().is_none()
            && u.path() == "/"
            && u.query().is_none()
            && u.fragment().is_none()
            && (u.scheme() == "https"
                || (!production
                    && u.scheme() == "http"
                    && matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))))
            && u.origin().ascii_serialization() == url.trim_end_matches('/')
    })
}

pub(crate) fn private_file(path: &str, bytes: &[u8]) -> io::Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn init(url: &str) -> io::Result<()> {
    let production = url.starts_with("https://");
    if !origin(url, production)
        || Path::new(".env").try_exists()?
        || Path::new("storage").try_exists()?
    {
        return Err(io::Error::other(
            "Use a fresh directory and a canonical HTTPS origin or loopback HTTP URL",
        ));
    }
    let mut storage = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        storage.mode(0o700);
    }
    storage.create("storage")?;
    let mode = if production { "production" } else { "local" };
    let key = STANDARD.encode(rand::random::<[u8; 32]>());
    let config = format!(
        "APP_NAME=Terra\nAPP_ENV={mode}\nAPP_URL={url}\nAPP_DEBUG=false\nAPP_KEY=base64:{key}\nSESSION_DRIVER=memory\n"
    );
    private_file(".env", config.as_bytes())?;
    private_file(
        "storage/admin.key",
        format!(
            "{:032x}{:032x}\n",
            rand::random::<u128>(),
            rand::random::<u128>()
        )
        .as_bytes(),
    )?;
    private_file("storage/site.json", include_bytes!("../demo.json"))?;
    println!(
        "Created .env and storage. Owner login: storage/admin.key. Run schema plan and schema apply before serving."
    );
    Ok(())
}

fn check(production: bool) -> io::Result<()> {
    let mut ok = true;
    let mut require = |valid: bool, name: &str| {
        if !valid {
            eprintln!("Invalid or missing: {name}");
            ok = false;
        }
    };
    let value = |key| env::var(key).unwrap_or_default();
    require(origin(&value("APP_URL"), production), "APP_URL");
    require(value("APP_DEBUG") == "false", "APP_DEBUG=false");
    require(value("SESSION_DRIVER") == "memory", "SESSION_DRIVER=memory");
    require(
        value("APP_KEY")
            .strip_prefix("base64:")
            .and_then(|v| STANDARD.decode(v).ok())
            .is_some_and(|b| b.len() == 32),
        "APP_KEY",
    );
    if production {
        require(value("APP_ENV") == "production", "APP_ENV=production");
        require(
            value("TERRA_SCHEMA_MODE") == "check",
            "TERRA_SCHEMA_MODE=check",
        );
        require(
            env::var_os("SESSION_SECURE_COOKIE").is_none()
                || value("SESSION_SECURE_COOKIE") == "true",
            "SESSION_SECURE_COOKIE",
        );
    }
    if env::var_os("TERRA_DATABASE_URL").is_some() {
        let db = value("TERRA_DATABASE_URL");
        require(
            db.starts_with("sqlite://") && db.len() > 9
                || reqwest::Url::parse(&db).is_ok_and(|u| {
                    matches!(u.scheme(), "postgres" | "postgresql")
                        && u.host().is_some()
                        && u.path().len() > 1
                }),
            "TERRA_DATABASE_URL",
        );
    }
    require(env::var_os("TERRA_PUBLIC_REPLICA").is_none(), "writer only");
    require(
        fs::read_to_string("storage/admin.key").is_ok_and(|k| k.trim().len() >= 24),
        "storage/admin.key",
    );
    for path in ["storage/admin.key", ".env"] {
        let info = fs::symlink_metadata(path)?;
        require(info.is_file(), path);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            require(info.permissions().mode() & 0o077 == 0, path);
        }
    }
    for (name, max) in [
        ("TERRA_MEDIA_KEEP", 10000),
        ("TERRA_AUDIT_DAYS", 36500),
        ("TERRA_APPLICANT_DAYS", 36500),
    ] {
        if env::var_os(name).is_some() {
            require(
                value(name)
                    .parse::<u32>()
                    .is_ok_and(|n| (1..=max).contains(&n)),
                name,
            );
        }
    }
    if env::var_os("TERRA_MFA_KEY").is_some() || env::var_os("TERRA_MFA_ROLES").is_some() {
        require(crate::mfa::enabled(), "TERRA_MFA_KEY");
    }
    if env::var_os("TERRA_METRICS_TOKEN").is_some() {
        require(
            crate::dashboard::metrics_token().is_some(),
            "TERRA_METRICS_TOKEN",
        );
    }
    if !ok {
        return Err(io::Error::other("Configuration check failed"));
    }
    println!("Writer configuration OK; database and external services not checked");
    Ok(())
}

fn probe() -> io::Result<()> {
    let timeout = Duration::from_secs(4);
    let mut stream = TcpStream::connect_timeout(&([127, 0, 0, 1], 8000).into(), timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    // Production validates Host against APP_URL. Never connect to the external origin.
    let url = env::var("APP_URL").unwrap_or_default();
    let host = url
        .split_once("://")
        .filter(|_| origin(&url, false))
        .map_or("localhost", |(_, authority)| {
            authority.trim_end_matches('/')
        });
    write!(
        stream,
        "GET /account/ready HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )?;
    let mut header = [0; 13];
    stream.read_exact(&mut header)?;
    if &header != b"HTTP/1.1 204 " {
        return Err(io::Error::other("Not ready"));
    }
    Ok(())
}

pub fn command() -> Option<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    let result = match args.first()?.as_str() {
        "init" if args.len() <= 2 => {
            init(args.get(1).map_or("http://127.0.0.1:8000", String::as_str))
        }
        "doctor" if args.len() == 1 || args.len() == 2 && args[1] == "--production" => {
            check(args.len() == 2)
        }
        "probe" if args.len() == 1 => probe(),
        "init" | "doctor" | "probe" => Err(io::Error::other(
            "Usage: init [origin] | doctor [--production] | probe",
        )),
        "--version" => {
            println!("terra-cms {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => return None,
    };
    Some(match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    })
}
