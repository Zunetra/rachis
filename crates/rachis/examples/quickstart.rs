//! A small axum service using every rachis crate. Run with:
//! `cargo run -p rachis --example quickstart --features axum,full,jwt,local,server,webhook`, then `curl -i localhost:3000/login -d '{}'`.

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::Bytes;
use axum::extract::{FromRef, Path, Query, State};
use axum::http::{HeaderMap, header};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use rachis::api::{ApiEnvelope, ApiError, ApiResponse};
use rachis::crypto::{JwtKeys, verify_webhook};
use rachis::http::{ClientIp, HttpConfig, ProxyTrust, RouteLimits};
use rachis::providers::{
    ContentDisposition, EmailProvider, LinkQuery, LocalStorageProvider, LogEmailProvider, StorageError, StorageProvider,
};
use rachis::ratelimit::{Limit, MemoryRateLimiter, RateLimiter, enforce};
use serde::{Deserialize, Serialize};

// Example values only. A real service reads its secrets from the environment.
const JWT_SECRET: &str = "example-jwt-secret-do-not-use-in-production";
const LINK_SECRET: &str = "example-link-secret-do-not-use-in-production";
const WEBHOOK_SECRET: &str = "whsec_example";

#[derive(Clone)]
struct AppState {
    limiter: Arc<dyn RateLimiter>,
    email: Arc<dyn EmailProvider>,
    proxy_trust: ProxyTrust,
    jwt: JwtKeys,
    files: LocalStorageProvider,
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

// === Sessions

#[derive(Serialize, Deserialize)]
struct SessionClaims {
    sub: String,
}

async fn start_guest_session(State(state): State<AppState>) -> Result<ApiEnvelope<String>, ApiError> {
    let claims = SessionClaims { sub: "guest".to_string() };
    let token = state.jwt.sign("access", &claims, Duration::from_secs(900))?;
    return Ok(ApiEnvelope::ok("Session started.", token));
}

async fn show_session(State(state): State<AppState>, headers: HeaderMap) -> Result<ApiEnvelope<String>, ApiError> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(|| ApiError::unauthorized("Sign in first."))?;
    let session = state.jwt.verify::<SessionClaims>("access", token)?;
    return Ok(ApiEnvelope::ok("Signed in.", session.claims.sub));
}

// === Files

async fn upload_file(State(state): State<AppState>, body: Bytes) -> Result<ApiResponse<String>, ApiError> {
    let key = format!("uploads/{}.txt", rachis::crypto::random_hex(8));
    state.files.put(&key, body.to_vec(), "text/plain").await.map_err(ApiError::internal)?;
    let link =
        state.files.presigned_url(&key, ContentDisposition::Inline, "note.txt").await.map_err(ApiError::internal)?;
    return Ok(ApiResponse::created("File saved.", link));
}

async fn download_file(
    State(state): State<AppState>,
    Path(key): Path<String>,
    Query(link): Query<LinkQuery>,
) -> Result<impl IntoResponse, ApiError> {
    let disposition = state.files.verify_link(&key, &link).map_err(|err| ApiError::forbidden(err.to_string()))?;
    let bytes = state.files.get(&key).await.map_err(|err| match err {
        StorageError::NotFound(_) => ApiError::not_found("That file no longer exists."),
        other => ApiError::internal(other),
    })?;
    return Ok(([(header::CONTENT_DISPOSITION, disposition.header_value(&link.filename))], bytes));
}

// === Webhooks

// The body stays raw: the signature covers its exact bytes.
async fn receive_webhook(headers: HeaderMap, body: Bytes) -> Result<ApiEnvelope<()>, ApiError> {
    let signature = headers.get("x-webhook-signature").and_then(|value| value.to_str().ok()).unwrap_or_default();
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or_default();
    verify_webhook(&[WEBHOOK_SECRET], signature, &body, now, Duration::from_secs(300))
        .map_err(|err| ApiError::unauthorized(err.to_string()))?;
    return Ok(ApiEnvelope::ok("Received.", ()));
}

// === Startup

#[tokio::main]
async fn main() {
    rachis::http::init_tracing("info", false);

    let state = AppState {
        limiter: Arc::new(MemoryRateLimiter::default()),
        email: Arc::new(LogEmailProvider),
        proxy_trust: ProxyTrust(false),
        jwt: JwtKeys::new(JWT_SECRET, "quickstart", "quickstart-api").unwrap(),
        files: LocalStorageProvider::new(
            std::env::temp_dir().join("rachis-quickstart"),
            "http://localhost:3000/files",
            LINK_SECRET,
        )
        .unwrap(),
    };

    let routes = Router::new()
        .route("/health", get(|| async { ApiEnvelope::ok("Healthy.", ()) }))
        .route("/login", post(log_in))
        .route("/invites", post(invite))
        .route("/session", post(start_guest_session).get(show_session))
        .route("/files", post(upload_file))
        .route("/files/{*key}", get(download_file))
        .route("/webhooks", post(receive_webhook))
        .with_state(state);
    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30)).route_limits(RouteLimits::new(
        "/files",
        25 * 1024 * 1024,
        Duration::from_secs(120),
    ));
    let app = rachis::http::apply(routes, &config);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();
    rachis::http::serve(listener, app).await.unwrap();
}
