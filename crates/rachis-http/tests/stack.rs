//! The middleware stack, extractors and cookie helpers, driven through a real axum router.
#![cfg(feature = "axum")]

use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use rachis_http::cookies::{CookieOptions, clear_cookie, read_cookie, set_cookie};
use rachis_http::{ClientIp, ClientType, CorsConfig, HttpConfig, ProxyTrust, RouteLimits, apply};
use serde_json::Value;
use tower::ServiceExt;

fn config() -> HttpConfig {
    return HttpConfig::new(16, Duration::from_millis(50))
        .cors(CorsConfig { allowed_origins: vec!["https://app.test".into()], extra_allowed_headers: vec![] })
        .route_limits(RouteLimits::new("/api/uploads/{id}", 4 * 1024 * 1024, Duration::from_secs(5)));
}

fn app(trust: bool) -> Router {
    let routes = Router::new()
        .route("/ok", get(|| async { "ok" }))
        .route("/echo", post(|body: String| async move { body }))
        .route("/json", post(|axum::Json(v): axum::Json<Value>| async move { axum::Json(v) }))
        .route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(200)).await;
                "late"
            }),
        )
        .nest(
            "/api",
            Router::new().route(
                "/uploads/{id}",
                post(|body: String| async move {
                    tokio::time::sleep(Duration::from_millis(200)).await;
                    body.len().to_string()
                }),
            ),
        )
        .route("/ignores-body", post(|| async { "ok" }))
        .route("/ip", get(|ClientIp(ip): ClientIp| async move { ip }))
        .route("/client", get(|client: ClientType| async move { format!("{:?}", client) }))
        .with_state(ProxyTrust(trust));
    return apply(routes, &config());
}

async fn send(app: Router, request: Request<Body>) -> Response {
    return app.oneshot(request).await.unwrap();
}

async fn json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    return serde_json::from_slice(&bytes).unwrap();
}

fn get_req(uri: &str) -> Request<Body> {
    return Request::get(uri).body(Body::empty()).unwrap();
}

// === Stack

#[tokio::test]
async fn security_headers_and_request_id_are_set() {
    let response = send(app(false), get_req("/ok")).await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::X_FRAME_OPTIONS], "DENY");
    assert!(headers.contains_key("x-request-id"));
}

#[tokio::test]
async fn unknown_route_gets_the_json_error_shape() {
    let response = send(app(false), get_req("/nope")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let body = json(response).await;
    assert_eq!(body["success"], false);
    assert_eq!(body["code"], "ROUTE_NOT_FOUND");
}

#[tokio::test]
async fn wrong_method_keeps_allow_and_gets_json() {
    let response = send(app(false), Request::delete("/ok").body(Body::empty()).unwrap()).await;
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert!(response.headers().contains_key(header::ALLOW));
    assert_eq!(json(response).await["code"], "METHOD_NOT_ALLOWED");
}

#[tokio::test]
async fn oversized_body_is_a_json_413() {
    let request = Request::post("/echo").body(Body::from("x".repeat(64))).unwrap();
    let response = send(app(false), request).await;
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(json(response).await["code"], "PAYLOAD_TOO_LARGE");
}

#[tokio::test]
async fn a_declared_length_over_the_limit_is_refused_before_the_handler() {
    let request =
        Request::post("/ignores-body").header(header::CONTENT_LENGTH, "64").body(Body::from("x".repeat(64))).unwrap();
    let response = send(app(false), request).await;
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(json(response).await["code"], "PAYLOAD_TOO_LARGE");
}

// 3 MB also proves that axum's own 2 MB default is out of the way.
#[tokio::test]
async fn a_nested_route_can_raise_both_limits() {
    let request = Request::post("/api/uploads/7").body(Body::from("x".repeat(3 * 1024 * 1024))).unwrap();
    let response = send(app(false), request).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(to_bytes(response.into_body(), 64).await.unwrap(), "3145728");
}

#[tokio::test]
async fn a_raised_route_still_has_a_limit() {
    let request = Request::post("/api/uploads/7").body(Body::from("x".repeat(5 * 1024 * 1024))).unwrap();
    assert_eq!(send(app(false), request).await.status(), StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn slow_handler_is_a_json_408() {
    let response = send(app(false), get_req("/slow")).await;
    assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
    assert_eq!(json(response).await["code"], "REQUEST_TIMEOUT");
}

#[tokio::test]
async fn extractor_rejection_passes_its_reason_on() {
    let request =
        Request::post("/json").header(header::CONTENT_TYPE, "application/json").body(Body::from("{")).unwrap();
    let response = send(app(false), request).await;
    assert!(response.status().is_client_error());
    let body = json(response).await;
    assert_eq!(body["success"], false);
    assert!(body["message"].as_str().unwrap().to_lowercase().contains("json"));
}

#[tokio::test]
async fn cors_allows_only_listed_origins() {
    let preflight = |origin: &str| {
        Request::options("/ok")
            .header(header::ORIGIN, origin)
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
            .body(Body::empty())
            .unwrap()
    };
    let allowed = send(app(false), preflight("https://app.test")).await;
    assert_eq!(allowed.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "https://app.test");
    let refused = send(app(false), preflight("https://evil.test")).await;
    assert!(refused.headers().get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_none());
}

// === Extractors

#[tokio::test]
async fn forwarded_for_is_ignored_unless_trusted() {
    let request =
        || Request::get("/ip").header("x-forwarded-for", "203.0.113.9, 10.0.0.1").body(Body::empty()).unwrap();

    let untrusted = send(app(false), request()).await;
    assert_eq!(to_bytes(untrusted.into_body(), 64).await.unwrap(), "unknown");

    let trusted = send(app(true), request()).await;
    assert_eq!(to_bytes(trusted.into_body(), 64).await.unwrap(), "203.0.113.9");
}

#[tokio::test]
async fn client_type_defaults_to_web_and_rejects_junk() {
    let missing = send(app(false), get_req("/client")).await;
    assert_eq!(to_bytes(missing.into_body(), 64).await.unwrap(), "Web");

    let app_client =
        send(app(false), Request::get("/client").header("x-client-type", "app").body(Body::empty()).unwrap()).await;
    assert_eq!(to_bytes(app_client.into_body(), 64).await.unwrap(), "App");

    let junk =
        send(app(false), Request::get("/client").header("x-client-type", "tv").body(Body::empty()).unwrap()).await;
    assert_eq!(junk.status(), StatusCode::BAD_REQUEST);
    assert_eq!(json(junk).await["code"], "INVALID_CLIENT_TYPE");
}

// === Cookies

#[test]
fn cookies_round_trip() {
    let mut response_headers = HeaderMap::new();
    set_cookie(&mut response_headers, "session", "abc123", CookieOptions::session(3600, true)).unwrap();
    let written = response_headers[header::SET_COOKIE].to_str().unwrap();
    assert_eq!(written, "session=abc123; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax; Secure");

    let mut request_headers = HeaderMap::new();
    request_headers.insert(header::COOKIE, "theme=dark; session=abc123".parse().unwrap());
    assert_eq!(read_cookie(&request_headers, "session").as_deref(), Some("abc123"));
    assert_eq!(read_cookie(&request_headers, "missing"), None);
}

#[test]
fn cookie_values_cannot_inject_attributes() {
    let mut headers = HeaderMap::new();
    assert!(set_cookie(&mut headers, "session", "abc; Domain=evil.test", CookieOptions::session(60, true)).is_err());
    assert!(headers.is_empty());
}

#[test]
fn clearing_sends_max_age_zero() {
    let mut headers = HeaderMap::new();
    clear_cookie(&mut headers, "session", false).unwrap();
    assert!(headers[header::SET_COOKIE].to_str().unwrap().contains("Max-Age=0"));
}
