//! Shutdown signals and log output, for any framework.

use tracing_subscriber::EnvFilter;

// === Shutdown

/// Completes on SIGINT or SIGTERM, the signal Docker and most orchestrators send on deploy.
///
/// Await it separately to stop background workers alongside the server.
pub async fn shutdown_signal() {
    tokio::select! {
        _ = interrupted() => {},
        _ = terminated() => {},
    }
    tracing::info!("Shutdown signal received");
}

// A handler that cannot be installed must never look like a signal, or the service would stop at once.
async fn interrupted() {
    if tokio::signal::ctrl_c().await.is_err() {
        std::future::pending::<()>().await;
    }
}

#[cfg(unix)]
async fn terminated() {
    match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
        Ok(mut signal) => {
            signal.recv().await;
        }
        Err(_) => std::future::pending::<()>().await,
    }
}

#[cfg(not(unix))]
async fn terminated() {
    std::future::pending::<()>().await;
}

// === Logging

/// Sends tracing output to stdout, as JSON for a log pipeline or as readable text.
///
/// `RUST_LOG` overrides `default_filter`, such as `my_app=info,tower_http=info`.
/// Does nothing when the app has already installed a subscriber.
pub fn init_tracing(default_filter: &str, json: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_filter));
    let builder = tracing_subscriber::fmt().with_env_filter(filter);
    let _ = if json { builder.json().try_init() } else { builder.try_init() };
}
