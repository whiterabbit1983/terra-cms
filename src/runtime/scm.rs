//! Windows service dispatcher. A console launch never falls back from an SCM failure.
use anyhow::{Result, ensure};
use std::{env, ffi::OsString, time::Duration};
use tokio::sync::watch;
use windows_service::{
    define_windows_service,
    service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    },
    service_control_handler::{self, ServiceControlHandlerResult as Outcome, ServiceStatusHandle},
    service_dispatcher,
};

define_windows_service!(entry, service);
pub(super) fn dispatch() -> Result<()> {
    let site = env::var("TERRA_SITE_ID")?;
    ensure!(crate::core::identifier(&site), "Invalid service site");
    service_dispatcher::start(format!("Terra-{site}"), entry)?;
    Ok(())
}
pub(super) struct Control {
    handle: ServiceStatusHandle,
    stop: watch::Receiver<bool>,
}
impl Control {
    fn report(&self, state: ServiceState, code: u32) -> Result<()> {
        let pending = matches!(
            state,
            ServiceState::StartPending | ServiceState::StopPending
        );
        self.handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: u32::from(pending),
            wait_hint: if pending {
                Duration::from_secs(30)
            } else {
                Duration::ZERO
            },
            process_id: None,
        })?;
        Ok(())
    }
    pub(super) async fn serve(
        &self,
        listener: tokio::net::TcpListener,
        routes: axum::Router,
    ) -> Result<()> {
        self.report(ServiceState::Running, 0)?;
        let mut stop = self.stop.clone();
        let server = axum::serve(listener, routes).with_graceful_shutdown(async move {
            let _ = stop.changed().await;
        });
        let mut closing = self.stop.clone();
        let task = std::future::IntoFuture::into_future(server);
        tokio::pin!(task);
        tokio::select! {
            result=&mut task=>result?,
            _=closing.changed()=>{
                self.report(ServiceState::StopPending,0)?;
                tokio::time::timeout(Duration::from_secs(20),task).await??;
            }
        }
        Ok(())
    }
}
fn service(args: Vec<OsString>) {
    let Some(name) = args.first() else { return };
    let (signal, stop) = watch::channel(false);
    let Ok(handle) = service_control_handler::register(name, move |event| match event {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = signal.send(true);
            Outcome::NoError
        }
        ServiceControl::Interrogate => Outcome::NoError,
        _ => Outcome::NotImplemented,
    }) else {
        return;
    };
    let control = Control { handle, stop };
    let result = (|| -> Result<()> {
        control.report(ServiceState::StartPending, 0)?;
        ensure!(args.len() == 1, "Service arguments not allowed");
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?
            .block_on(super::serve(None, Some(&control)))
    })();
    let _ = control.report(ServiceState::Stopped, if result.is_ok() { 0 } else { 1066 });
}
