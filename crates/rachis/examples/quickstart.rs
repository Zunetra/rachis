//! A small axum service using every rachis crate. Run with:
//! `cargo run -p rachis --example quickstart --features full`, then `curl -i localhost:3000/login -d '{}'`.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::{FromRef, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use rachis::api::{ApiEnvelope, ApiError, ApiResponse};
use rachis::http::{ClientIp, HttpConfig, ProxyTrust};
use rachis::providers::{EmailProvider, LogEmailProvider};
use rachis::ratelimit::{Limit, MemoryRateLimiter, RateLimiter, enforce};
use serde::Deserialize;

#[derive(Clone)]
struct AppState {
    limiter: Arc<dyn RateLimiter>,
    email: Arc<dyn EmailProvider>,
    proxy_trust: ProxyTrust,
}

impl FromRef<AppState> for ProxyTrust {
    fn from_ref(state: &AppState) -> Self {
        return state.proxy_trust;
    }
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

async fn log_in(
    State(state): State<AppState>,
    ClientIp(ip): ClientIp,
    Json(body): Json<LoginRequest>,
) -> Result<ApiEnvelope<&'static str>, ApiError> {
    enforce(state.limiter.as_ref(), &[Limit::new(format!("login:ip:{}", ip), 10, Duration::from_secs(900))]).await?;

    // No account store in this example, so every attempt costs one hash and fails the same way.
    rachis::crypto::burn_verification_time(&body.password).await;
    let _ = body.email;
    return Err(ApiError::invalid_credentials());
}

async fn invite(State(state): State<AppState>) -> Result<ApiResponse<String>, ApiError> {
    let token = rachis::crypto::opaque_token();
    state.email.send("someone@example.com", "You're invited", &token).await.map_err(ApiError::internal)?;
    return Ok(ApiResponse::created("Invite sent.", rachis::crypto::hash_token(&token)).location("/invites/1"));
}

#[tokio::main]
async fn main() {
    let state = AppState {
        limiter: Arc::new(MemoryRateLimiter::default()),
        email: Arc::new(LogEmailProvider),
        proxy_trust: ProxyTrust(false),
    };

    let routes = Router::new()
        .route("/health", get(|| async { ApiEnvelope::ok("Healthy.", ()) }))
        .route("/login", post(log_in))
        .route("/invites", post(invite))
        .with_state(state);
    let config = HttpConfig { max_body_bytes: 1024 * 1024, request_timeout: Duration::from_secs(30), cors: None };
    let app = rachis::http::apply(routes, &config);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap();
}
