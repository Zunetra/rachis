//! Graceful shutdown over a real connection.
#![cfg(all(feature = "axum", feature = "server"))]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::routing::get;
use rachis_http::serve_until;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, oneshot};

#[tokio::test]
async fn a_running_request_finishes_after_shutdown_starts() {
    let started = Arc::new(Notify::new());
    let signal_started = started.clone();
    let router = Router::new().route(
        "/slow",
        get(move || async move {
            signal_started.notify_one();
            tokio::time::sleep(Duration::from_millis(200)).await;
            "finished"
        }),
    );

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(serve_until(listener, router, async move {
        let _ = stopped.await;
    }));

    let mut client = TcpStream::connect(address).await.unwrap();
    client.write_all(b"GET /slow HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n").await.unwrap();
    started.notified().await;
    stop.send(()).unwrap();

    let mut response = String::new();
    client.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{}", response);
    assert!(response.ends_with("finished"), "{}", response);
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap().unwrap();
}
