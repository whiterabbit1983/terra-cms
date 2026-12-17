use crate::{PROFILE, core};
use anyhow::{Result, ensure};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{StatusCode, Uri},
    response::{IntoResponse, Response},
    routing::get,
};
use std::{collections::BTreeMap, env, fs, sync::Arc};
#[path = "static_http.rs"]
mod static_http;
type Pages = Arc<BTreeMap<String, static_http::Asset>>;
async fn page(State(pages): State<Pages>, uri: Uri, headers: axum::http::HeaderMap) -> Response {
    let Some(asset) = pages.get(uri.path()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    asset.respond(&headers)
}
#[cfg(target_os = "linux")]
fn inherited() -> Result<tokio::net::UnixListener> {
    use std::os::fd::FromRawFd;
    ensure!(
        env::var("LISTEN_PID")? == std::process::id().to_string()
            && env::var("LISTEN_FDS")? == "1"
            && env::var_os("TERRA_PORT").is_none(),
        "Expected one systemd listener"
    );
    // SAFETY: F_DUPFD_CLOEXEC takes two integer arguments after fd; a bad fd returns -1.
    // Duplicate rather than taking ownership of fd 3, which could belong to Tokio.
    let fd = unsafe { libc::fcntl(3, libc::F_DUPFD_CLOEXEC, 4) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    // SAFETY: fcntl returned a fresh descriptor owned by this scope.
    let listener = unsafe { std::os::unix::net::UnixListener::from_raw_fd(fd) };
    ensure!(
        listener.local_addr()?.as_pathname().is_some(),
        "Expected a filesystem Unix socket"
    );
    let mut accept: libc::c_int = 0;
    let mut len = std::mem::size_of_val(&accept) as libc::socklen_t;
    // SAFETY: both pointers are writable and len is exactly the size of accept.
    let result = unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            libc::SO_ACCEPTCONN,
            (&raw mut accept).cast(),
            &raw mut len,
        )
    };
    ensure!(result == 0 && accept == 1, "Expected a listening socket");
    listener.set_nonblocking(true)?;
    Ok(tokio::net::UnixListener::from_std(listener)?)
}
// Stop accepting before asking hyper to drain. Otherwise shutdown may close a
// just-accepted connection before its first request headers have been read.
#[cfg(unix)]
struct DrainListener {
    socket: tokio::net::UnixListener,
    term: tokio::signal::unix::Signal,
    drained: Option<tokio::sync::oneshot::Sender<()>>,
}
#[cfg(unix)]
impl axum::serve::Listener for DrainListener {
    type Io = tokio::net::UnixStream;
    type Addr = tokio::net::unix::SocketAddr;
    fn local_addr(&self) -> std::io::Result<Self::Addr> {
        self.socket.local_addr()
    }
    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        tokio::select! {
            biased;
            _=self.term.recv()=>{
                if let Some(tx)=self.drained.take(){let _=tx.send(());}
                std::future::pending().await
            }
            accepted=axum::serve::Listener::accept(&mut self.socket)=>accepted
        }
    }
}
#[cfg(unix)]
async fn serve_socket(socket: tokio::net::UnixListener, routes: Router) -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let (tx, rx) = tokio::sync::oneshot::channel();
    let listener = DrainListener {
        socket,
        term: signal(SignalKind::terminate())?,
        drained: Some(tx),
    };
    axum::serve(listener, routes)
        .with_graceful_shutdown(async move {
            let _ = rx.await;
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        })
        .await?;
    Ok(())
}
#[cfg(windows)]
#[path = "scm.rs"]
mod scm;
pub async fn run(assets: Option<&'static [u8]>) -> Result<()> {
    #[cfg(windows)]
    if env::var_os("TERRA_WINDOWS_SERVICE").is_some() {
        ensure!(
            assets.is_none()
                && env::args_os().count() == 1
                && env::var("TERRA_WINDOWS_SERVICE")? == "1",
            "Invalid service configuration"
        );
        return scm::dispatch();
    }
    serve(
        assets,
        #[cfg(windows)]
        None,
    )
    .await
}
async fn serve(
    assets: Option<&'static [u8]>,
    #[cfg(windows)] control: Option<&scm::Control>,
) -> Result<()> {
    ensure!(env::args_os().count() == 1, "Runtime accepts no commands");
    let key = data_encoding::HEXLOWER.decode(env::var("TERRA_VERIFY_KEY")?.as_bytes())?;
    #[cfg(target_os = "linux")]
    let binary = std::path::Path::new("/proc/self/exe");
    #[cfg(not(target_os = "linux"))]
    let binary = env::current_exe()?;
    ensure!(
        binary.metadata()?.len() <= core::MAX,
        "Oversized application"
    );
    #[cfg(not(target_os = "macos"))]
    let bytes = fs::read(binary)?;
    #[cfg(target_os = "macos")]
    let bytes = {
        let root = binary
            .ancestors()
            .nth(3)
            .ok_or_else(|| anyhow::anyhow!("Missing application bundle"))?;
        ensure!(
            binary == root.join("Contents/MacOS/terra"),
            "Invalid executable path"
        );
        core::macos::read(root)?
    };
    let checksum = core::hash(&bytes);
    let mut release = core::verify(&bytes, &key, &env::var("TERRA_SITE_ID")?)?;
    let mut raw = match (&release.embedded, assets) {
        (Some(blob), Some(raw)) => {
            ensure!(
                raw.len() == 15 + blob.sizes.iter().sum::<usize>()
                    && bytes[blob.offset..].starts_with(raw),
                "Native asset mismatch"
            );
            Some((&raw[15..], blob.sizes.iter()))
        }
        (None, None) => None,
        _ => anyhow::bail!("Native profile mismatch"),
    };
    drop(bytes);
    ensure!(release.profile == PROFILE, "Runtime profile mismatch");
    if let Some(expected) = env::var_os("TERRA_PROFILE") {
        ensure!(expected == PROFILE, "Service profile mismatch")
    }
    let mut pages = BTreeMap::new();
    let mut budget = 16 * 1024 * 1024;
    for (path, r) in std::mem::take(&mut release.resources) {
        let body = if let Some((rest, sizes)) = &mut raw {
            let (piece, tail) = rest.split_at(*sizes.next().unwrap());
            *rest = tail;
            Bytes::from_static(piece)
        } else {
            Bytes::from(data_encoding::BASE64.decode(r.body.as_bytes())?)
        };
        pages.insert(
            path,
            static_http::Asset::prepare(r.mime, body, &mut budget)?,
        );
    }
    let routes = Router::new()
        .route(
            "/healthz",
            get(move || async move { (StatusCode::NO_CONTENT, [("x-terra-release", checksum)]) }),
        )
        .fallback(get(page))
        .with_state(Arc::new(pages));
    let routes = crate::extend(routes, &mut release).await?;
    #[cfg(target_os = "linux")]
    if env::var("TERRA_SOCKET").as_deref() == Ok("systemd") {
        return serve_socket(inherited()?, routes).await;
    }
    ensure!(
        env::var_os("LISTEN_FDS").is_none(),
        "Unexpected socket activation"
    );
    #[cfg(unix)]
    if let Some(path) = env::var_os("TERRA_SOCKET") {
        use std::{os::unix::fs::PermissionsExt, path::Path};
        let path = Path::new(&path);
        ensure!(
            path.is_absolute() && env::var_os("TERRA_PORT").is_none(),
            "Expected only an absolute Unix socket"
        );
        let socket = tokio::net::UnixListener::bind(path)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o660))?;
        eprintln!(
            "Terra {PROFILE} {} {} unix:{}",
            release.site,
            release.sequence,
            path.display()
        );
        return serve_socket(socket, routes).await;
    }
    ensure!(
        env::var_os("TERRA_SOCKET").is_none(),
        "Unix socket unavailable"
    );
    let port = env::var("TERRA_PORT")
        .unwrap_or_else(|_| "8000".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    eprintln!(
        "Terra {PROFILE} {} {} http://{}",
        release.site,
        release.sequence,
        listener.local_addr()?
    );
    #[cfg(windows)]
    if let Some(control) = control {
        return control.serve(listener, routes).await;
    }
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
        axum::serve(listener, routes)
            .with_graceful_shutdown(async move {
                term.recv().await;
            })
            .await?;
    }
    #[cfg(not(unix))]
    axum::serve(listener, routes).await?;
    Ok(())
}
