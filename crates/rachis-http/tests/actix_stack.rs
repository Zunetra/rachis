//! The middleware, extractors and cookie helpers, driven through a real actix-web app.
//! The cases match `stack.rs`, so both frameworks behave the same.
#![cfg(feature = "actix")]

use std::time::Duration;

use actix_web::body::to_bytes;
use actix_web::http::header::{self, HeaderMap};
use actix_web::http::{Method, StatusCode};
use actix_web::middleware::from_fn;
use actix_web::test::{self, TestRequest};
use actix_web::web::{self, Bytes, ServiceConfig};
use actix_web::{App, Error, HttpRequest, HttpResponse, dev};
use rachis_api::ApiError;
use rachis_http::actix::{clear_cookie, extractors, protect, read_cookie, set_cookie};
use rachis_http::cookies::CookieOptions;
use rachis_http::{ClientIp, ClientType, CorsConfig, HttpConfig, ProxyTrust, RouteLimits};
use serde_json::Value;

// === App

fn config() -> HttpConfig {
    return HttpConfig::new(16, Duration::from_millis(50))
        .cors(CorsConfig { allowed_origins: vec!["https://app.test".into()], extra_allowed_headers: vec![] })
        .route_limits(RouteLimits::new("/api/uploads/{id}", 4 * 1024 * 1024, Duration::from_secs(5)));
}

async fn say_ok() -> &'static str {
    return "ok";
}

async fn echo(body: String) -> String {
    return body;
}

async fn echo_json(body: web::Json<Value>) -> web::Json<Value> {
    return body;
}

async fn answer_late() -> &'static str {
    tokio::time::sleep(Duration::from_millis(200)).await;
    return "late";
}

async fn measure_upload(body: Bytes) -> String {
    tokio::time::sleep(Duration::from_millis(200)).await;
    return body.len().to_string();
}

async fn show_ip(ip: ClientIp) -> String {
    return ip.0;
}

async fn show_client(client: ClientType) -> String {
    return format!("{:?}", client);
}

async fn show_request_id(request: HttpRequest) -> String {
    return request.headers().get("x-request-id").and_then(|id| id.to_str().ok()).unwrap_or("none").to_string();
}

async fn refuse_everyone(
    _request: dev::ServiceRequest,
    _next: actix_web::middleware::Next<actix_web::body::BoxBody>,
) -> Result<dev::ServiceResponse<actix_web::body::BoxBody>, Error> {
    return Err(ApiError::unauthorized_with_code("Sign in first.", "AUTH_REQUIRED").into());
}

fn routes(service: &mut ServiceConfig) {
    service
        .service(web::resource("/ok").route(web::get().to(say_ok)))
        .service(web::resource("/echo").route(web::post().to(echo)))
        .service(web::resource("/json").route(web::post().to(echo_json)))
        .service(web::resource("/number/{id}").route(web::get().to(|id: web::Path<u32>| async move { id.to_string() })))
        .service(web::resource("/slow").route(web::get().to(answer_late)))
        .service(web::resource("/ignores-body").route(web::post().to(say_ok)))
        .service(web::resource("/ip").route(web::get().to(show_ip)))
        .service(web::resource("/client").route(web::get().to(show_client)))
        .service(web::resource("/request-id").route(web::get().to(show_request_id)))
        .service(web::resource("/private").wrap(from_fn(refuse_everyone)).route(web::get().to(say_ok)))
        .service(web::scope("/api").service(web::resource("/uploads/{id}").route(web::post().to(measure_upload))));
}

struct Answer {
    status: StatusCode,
    headers: HeaderMap,
    body: Bytes,
}

impl Answer {
    fn json(&self) -> Value {
        return serde_json::from_slice(&self.body).unwrap();
    }

    fn header(&self, name: &str) -> Option<&str> {
        return self.headers.get(name).and_then(|value| value.to_str().ok());
    }
}

async fn send_trusting(trust: bool, request: TestRequest) -> Answer {
    let config = config();
    let app = test::init_service(
        App::new().app_data(ProxyTrust(trust)).configure(extractors(&config)).configure(routes).wrap(protect(&config)),
    )
    .await;
    let response: HttpResponse = match test::try_call_service(&app, request.to_request()).await {
        Ok(response) => response.into(),
        Err(err) => err.error_response(),
    };
    let (status, headers) = (response.status(), response.headers().clone());
    return Answer { status, headers, body: to_bytes(response.into_body()).await.unwrap() };
}

async fn send(request: TestRequest) -> Answer {
    return send_trusting(false, request).await;
}

// === Headers

#[actix_web::test]
async fn security_headers_and_request_id_are_set() {
    let answer = send(TestRequest::with_uri("/ok")).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.header("cache-control"), Some("no-store"));
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(answer.header("x-frame-options"), Some("DENY"));
    assert!(answer.header("x-request-id").is_some());
}

#[actix_web::test]
async fn the_handler_and_the_caller_see_one_request_id() {
    let generated = send(TestRequest::with_uri("/request-id")).await;
    assert_eq!(generated.header("x-request-id").unwrap().as_bytes(), &generated.body[..]);

    let kept = send(TestRequest::with_uri("/request-id").insert_header(("x-request-id", "from-proxy"))).await;
    assert_eq!(kept.header("x-request-id"), Some("from-proxy"));
    assert_eq!(&kept.body[..], b"from-proxy");
}

// === Framework errors

#[actix_web::test]
async fn unknown_route_gets_the_json_error_shape() {
    let answer = send(TestRequest::with_uri("/nope")).await;
    assert_eq!(answer.status, StatusCode::NOT_FOUND);
    assert_eq!(answer.json()["success"], false);
    assert_eq!(answer.json()["code"], "ROUTE_NOT_FOUND");
}

#[actix_web::test]
async fn wrong_method_keeps_allow_and_gets_json() {
    let answer = send(TestRequest::with_uri("/ok").method(Method::DELETE)).await;
    assert_eq!(answer.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(answer.header("allow"), Some("GET"));
    assert_eq!(answer.json()["code"], "METHOD_NOT_ALLOWED");
}

#[actix_web::test]
async fn slow_handler_is_a_json_408_with_every_header() {
    let answer = send(TestRequest::with_uri("/slow").insert_header((header::ORIGIN, "https://app.test"))).await;
    assert_eq!(answer.status, StatusCode::REQUEST_TIMEOUT);
    assert_eq!(answer.json()["code"], "REQUEST_TIMEOUT");
    assert_eq!(answer.header("cache-control"), Some("no-store"));
    assert_eq!(answer.header("access-control-allow-origin"), Some("https://app.test"));
    assert!(answer.header("x-request-id").is_some());
}

#[actix_web::test]
async fn an_inner_middleware_error_keeps_its_code_and_gets_every_header() {
    let answer = send(TestRequest::with_uri("/private")).await;
    assert_eq!(answer.status, StatusCode::UNAUTHORIZED);
    assert_eq!(answer.json()["code"], "AUTH_REQUIRED");
    assert_eq!(answer.header("cache-control"), Some("no-store"));
    assert!(answer.header("x-request-id").is_some());
}

#[actix_web::test]
async fn extractor_rejections_are_json_with_codes() {
    let json = || TestRequest::with_uri("/json").method(Method::POST);

    let malformed = send(json().insert_header(header::ContentType::json()).set_payload("{")).await;
    assert_eq!(malformed.status, StatusCode::BAD_REQUEST);
    assert_eq!(malformed.json()["code"], "BAD_REQUEST");
    assert!(malformed.json()["message"].as_str().unwrap().to_lowercase().contains("json"));

    let untyped = send(json().set_payload("{}")).await;
    assert_eq!(untyped.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(untyped.json()["code"], "UNSUPPORTED_MEDIA_TYPE");

    let bad_path = send(TestRequest::with_uri("/number/seven")).await;
    assert_eq!(bad_path.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_path.json()["code"], "BAD_REQUEST");
}

// === Body limits

#[actix_web::test]
async fn an_oversized_body_without_a_length_is_a_json_413() {
    let answer = send(TestRequest::with_uri("/echo").method(Method::POST).set_payload("x".repeat(64))).await;
    assert_eq!(answer.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(answer.json()["code"], "PAYLOAD_TOO_LARGE");

    let json = TestRequest::with_uri("/json").method(Method::POST).insert_header(header::ContentType::json());
    let answer = send(json.set_payload(format!("\"{}\"", "x".repeat(64)))).await;
    assert_eq!(answer.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(answer.json()["code"], "PAYLOAD_TOO_LARGE");
}

#[actix_web::test]
async fn a_declared_length_over_the_limit_is_refused_before_the_handler() {
    let request = TestRequest::with_uri("/ignores-body")
        .method(Method::POST)
        .insert_header((header::CONTENT_LENGTH, "64"))
        .set_payload("x".repeat(64));
    let answer = send(request).await;
    assert_eq!(answer.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(answer.json()["code"], "PAYLOAD_TOO_LARGE");
}

#[actix_web::test]
async fn a_body_at_the_limit_passes() {
    let answer = send(TestRequest::with_uri("/echo").method(Method::POST).set_payload("x".repeat(16))).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.body.len(), 16);
}

// 3 MB also proves that actix's own 256 KB default is out of the way.
#[actix_web::test]
async fn a_scoped_route_can_raise_both_limits_and_still_has_one() {
    let upload = |megabytes: usize| {
        TestRequest::with_uri("/api/uploads/7").method(Method::POST).set_payload("x".repeat(megabytes * 1024 * 1024))
    };
    let raised = send(upload(3)).await;
    assert_eq!(raised.status, StatusCode::OK);
    assert_eq!(&raised.body[..], b"3145728");
    assert_eq!(send(upload(5)).await.status, StatusCode::PAYLOAD_TOO_LARGE);
}

// === CORS

#[actix_web::test]
async fn cors_allows_only_listed_origins() {
    let preflight = |origin: &'static str| {
        TestRequest::with_uri("/ok")
            .method(Method::OPTIONS)
            .insert_header((header::ORIGIN, origin))
            .insert_header((header::ACCESS_CONTROL_REQUEST_METHOD, "GET"))
    };
    let allowed = send(preflight("https://app.test")).await;
    assert_eq!(allowed.status, StatusCode::OK);
    assert_eq!(allowed.header("access-control-allow-origin"), Some("https://app.test"));
    assert_eq!(allowed.header("access-control-allow-methods"), Some("GET,POST,PUT,PATCH,DELETE"));
    assert_eq!(allowed.header("access-control-allow-headers"), Some("authorization,content-type,x-client-type"));
    assert_eq!(allowed.header("access-control-max-age"), Some("600"));

    let refused = send(preflight("https://evil.test")).await;
    assert_eq!(refused.header("access-control-allow-origin"), None);

    let ordinary = send(TestRequest::with_uri("/ok").insert_header((header::ORIGIN, "https://app.test"))).await;
    assert_eq!(&ordinary.body[..], b"ok");
    assert_eq!(ordinary.header("access-control-allow-origin"), Some("https://app.test"));
}

// === Extractors

#[actix_web::test]
async fn forwarded_for_is_ignored_unless_trusted() {
    let request = || {
        TestRequest::with_uri("/ip")
            .peer_addr("10.0.0.1:4000".parse().unwrap())
            .insert_header(("x-forwarded-for", "203.0.113.9, 10.0.0.1"))
    };
    assert_eq!(&send_trusting(false, request()).await.body[..], b"10.0.0.1");
    assert_eq!(&send_trusting(true, request()).await.body[..], b"203.0.113.9");
}

#[actix_web::test]
async fn client_type_defaults_to_web_and_rejects_junk() {
    assert_eq!(&send(TestRequest::with_uri("/client")).await.body[..], b"Web");

    let app = send(TestRequest::with_uri("/client").insert_header(("x-client-type", "app"))).await;
    assert_eq!(&app.body[..], b"App");

    let junk = send(TestRequest::with_uri("/client").insert_header(("x-client-type", "tv"))).await;
    assert_eq!(junk.status, StatusCode::BAD_REQUEST);
    assert_eq!(junk.json()["code"], "INVALID_CLIENT_TYPE");
}

// === Cookies

#[actix_web::test]
async fn cookies_are_written_read_and_cleared() {
    let mut headers = HeaderMap::new();
    set_cookie(&mut headers, "session", "abc123", CookieOptions::session(3600, true)).unwrap();
    assert_eq!(
        headers.get(header::SET_COOKIE).unwrap(),
        "session=abc123; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax; Secure"
    );

    clear_cookie(&mut headers, "session", false).unwrap();
    assert_eq!(headers.get_all(header::SET_COOKIE).count(), 2);
    assert!(set_cookie(&mut headers, "session", "a; Domain=evil.test", CookieOptions::session(60, true)).is_err());

    let request = TestRequest::default().insert_header((header::COOKIE, "theme=dark; session=abc123"));
    let request = request.to_http_request();
    assert_eq!(read_cookie(request.headers(), "session").as_deref(), Some("abc123"));
    assert_eq!(read_cookie(request.headers(), "missing"), None);
}
