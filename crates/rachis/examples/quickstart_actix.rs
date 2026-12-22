//! The same kind of service on actix-web. Run with:
//! `cargo run -p rachis --example quickstart_actix --features actix,crypto,ratelimit,server`, then `curl -i localhost:3000/health`.

use std::sync::Arc;
use std::time::Duration;

use actix_web::web::{self, Data, Json, ServiceConfig};
use actix_web::{App, HttpServer};
use rachis::api::{ApiEnvelope, ApiError, ApiResponse};
use rachis::http::actix::{extractors, protect};
use rachis::http::{ClientIp, HttpConfig, ProxyTrust, RouteLimits};
use rachis::ratelimit::{Limit, MemoryRateLimiter, RateLimiter, enforce};
use serde::Deserialize;

#[derive(Clone)]
struct AppState {
    limiter: Arc<dyn RateLimiter>,
}

#[derive(Deserialize)]
struct LoginRequest {
    email: String,
    password: String,
}

async fn report_health() -> ApiEnvelope<()> {
    return ApiEnvelope::ok("Healthy.", ());
}

async fn log_in(state: Data<AppState>, ip: ClientIp, body: Json<LoginRequest>) -> Result<ApiEnvelope<()>, ApiError> {
    enforce(state.limiter.as_ref(), &[Limit::new(format!("login:ip:{}", ip.0), 10, Duration::from_secs(900))]).await?;

    // No account store in this example, so every attempt costs one hash and fails the same way.
    rachis::crypto::burn_verification_time(&body.password).await;
    let _ = &body.email;
    return Err(ApiError::invalid_credentials());
}

async fn receive_scan(body: web::Bytes) -> ApiResponse<usize> {
    return ApiResponse::accepted("Scan received.", body.len());
}

// One `resource` per path, so a wrong method answers 405 instead of 404.
fn configure_routes(service: &mut ServiceConfig) {
    service
        .service(web::resource("/health").route(web::get().to(report_health)))
        .service(web::resource("/login").route(web::post().to(log_in)))
        .service(web::scope("/api/v1").service(web::resource("/scans").route(web::post().to(receive_scan))));
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    rachis::http::init_tracing("info", false);

    // Built once out here: actix runs the closure below for every worker, and the limiter must be shared.
    let state = AppState { limiter: Arc::new(MemoryRateLimiter::default()) };
    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30)).route_limits(RouteLimits::new(
        "/api/v1/scans",
        25 * 1024 * 1024,
        Duration::from_secs(120),
    ));

    return HttpServer::new(move || {
        App::new()
            .app_data(Data::new(state.clone()))
            .app_data(ProxyTrust(false))
            .configure(extractors(&config))
            .configure(configure_routes)
            .wrap(protect(&config))
    })
    .shutdown_timeout(30)
    .bind(("127.0.0.1", 3000))?
    .run()
    .await;
}
