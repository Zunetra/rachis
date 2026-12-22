//! Serving an axum router.

use std::future::Future;
use std::io;
use std::net::SocketAddr;

use axum::Router;
use tokio::net::TcpListener;

use crate::shutdown_signal;

/// Serves until SIGINT or SIGTERM, then lets running requests finish.
///
/// Also records each caller's address, which [`ClientIp`](crate::ClientIp) needs.
/// A connection that never ends, such as an event stream, delays the exit until it closes.
pub async fn serve(listener: TcpListener, router: Router) -> io::Result<()> {
    return serve_until(listener, router, shutdown_signal()).await;
}

/// [`serve`], stopping when `shutdown` completes instead of on a signal.
pub async fn serve_until<F>(listener: TcpListener, router: Router, shutdown: F) -> io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let service = router.into_make_service_with_connect_info::<SocketAddr>();
    return axum::serve(listener, service).with_graceful_shutdown(shutdown).await;
}
