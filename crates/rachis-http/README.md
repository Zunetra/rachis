# rachis-http

The protections every web backend needs, in one line, for actix-web and axum: request ids, logging, CORS, timeouts, body limits, security headers and JSON errors.

## Feature flags

Nothing is on by default.

| Feature | What it adds |
| --- | --- |
| `actix` | The `actix` module: `protect`, `extractors`, cookie helpers, and `ClientIp` and `ClientType` as handler arguments |
| `axum` | `apply`, cookie helpers, and the same two as extractors |
| `server` | `init_tracing` and `shutdown_signal`, plus `serve` and `serve_until` with `axum` |

```toml
# actix-web
rachis-http = { version = "0.3", features = ["actix", "server"] }

# axum
rachis-http = { version = "0.3", features = ["axum", "server"] }
```

## How it works

1. Describe your limits once in an `HttpConfig`.
2. Wrap the app: `protect` for actix-web, `apply` for axum.
3. Write handlers as usual. Whatever goes wrong before or around them comes back as JSON.

| You get | Detail |
| --- | --- |
| Request id | `X-Request-Id` on every answer. One sent by your proxy is kept |
| Log span | The method, path and request id on every log line |
| CORS | Only the exact origins you list. None unless you ask |
| Timeout | 408 `REQUEST_TIMEOUT` |
| Body limit | 413 `PAYLOAD_TOO_LARGE`, also for bodies that declare no length |
| JSON errors | Unknown routes, wrong methods and unreadable bodies, each with a `code` |
| Security headers | `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` and `X-Frame-Options: DENY`, unless a response sets its own |

## actix-web

```rust,no_run
use std::time::Duration;

use actix_web::{App, HttpServer, web};
use rachis_http::actix::{extractors, protect};
use rachis_http::{ClientIp, CorsConfig, HttpConfig, ProxyTrust, RouteLimits, init_tracing};

async fn show_address(ip: ClientIp) -> String {
    return ip.0;
}

async fn receive_scan(scan: web::Bytes) -> String {
    return scan.len().to_string();
}

fn configure_routes(service: &mut web::ServiceConfig) {
    service.service(web::resource("/address").route(web::get().to(show_address))).service(
        web::scope("/api/v1").service(web::resource("/scans").route(web::post().to(receive_scan))),
    );
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    init_tracing("info", false);

    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30))
        .cors(CorsConfig {
            allowed_origins: vec!["https://app.example.com".into()],
            extra_allowed_headers: vec!["x-step-up-token".into()],
        })
        .route_limits(RouteLimits::new("/api/v1/scans", 25 * 1024 * 1024, Duration::from_secs(120)));

    return HttpServer::new(move || {
        App::new()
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
```

- **Wrap with `protect` last,** so it runs outermost.
- **Always add `extractors`.** Without it, actix's own body limits apply and its errors are plain text.
- **Register each path once with `web::resource`.** actix's `.route(..)` shortcut answers a wrong method with 404 instead of 405.
- **Check logins in middleware.** actix reads a handler's arguments together, so a bad body can answer 400 before a login check answers 401.
- `HttpServer` already finishes running requests on SIGINT and SIGTERM.

### Testing with actix-web

Use `try_call_service`. A timeout, or an error from your own middleware, arrives as an `Err` whose `error_response` is the finished answer. `call_service` panics on it.

```rust
use std::time::Duration;

use actix_web::http::StatusCode;
use actix_web::{App, test};
use rachis_http::HttpConfig;
use rachis_http::actix::protect;

async fn status_of(path: &str) -> StatusCode {
    let config = HttpConfig::new(1024, Duration::from_secs(5));
    let app = test::init_service(App::new().wrap(protect(&config))).await;
    let request = test::TestRequest::with_uri(path).to_request();
    return match test::try_call_service(&app, request).await {
        Ok(response) => response.status(),
        Err(err) => err.error_response().status(),
    };
}
```

## axum

```rust,no_run
use std::time::Duration;

use axum::Router;
use axum::body::Bytes;
use axum::extract::FromRef;
use axum::routing::{get, post};
use rachis_http::{ClientIp, HttpConfig, ProxyTrust, RouteLimits, apply, init_tracing, serve};

#[derive(Clone)]
struct AppState {
    proxy_trust: ProxyTrust,
}

// `ClientIp` reads this from your state.
impl FromRef<AppState> for ProxyTrust {
    fn from_ref(state: &AppState) -> Self {
        return state.proxy_trust;
    }
}

async fn show_address(ClientIp(ip): ClientIp) -> String {
    return ip;
}

async fn receive_scan(scan: Bytes) -> String {
    return scan.len().to_string();
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    init_tracing("info", false);

    let routes = Router::new()
        .route("/address", get(show_address))
        .route("/api/v1/scans", post(receive_scan))
        .with_state(AppState { proxy_trust: ProxyTrust(false) });

    let config = HttpConfig::new(1024 * 1024, Duration::from_secs(30))
        .route_limits(RouteLimits::new("/api/v1/scans", 25 * 1024 * 1024, Duration::from_secs(120)));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    return serve(listener, apply(routes, &config)).await;
}
```

`serve` finishes running requests on SIGINT and SIGTERM. Use `serve_until` to stop on something else.

## Limits per route

`RouteLimits` replaces both defaults for one route. Use the full pattern as the router matches it, with every prefix, such as `/api/v1/cases/{id}/scans`. A pattern that matches no route has no effect, so test the large upload once.

The timeout includes the time spent receiving the body, so raise it for people on slow connections.

## Who is calling

| Type | What it tells you |
| --- | --- |
| `ClientIp` | The caller's address, mainly for rate limits |
| `ClientType` | `Web` or `App`, from `X-Client-Type`. Use it to choose cookies or tokens in the body, never to decide what someone may do |

**Set `ProxyTrust(true)` only when every request comes through a proxy that overwrites `X-Forwarded-For`.** Otherwise anyone can fake a new address for each request and avoid your rate limits.

## Cookies

Cookies are always `HttpOnly` with `Path=/`, and a value that would inject attributes is refused. `set_cookie`, `clear_cookie` and `read_cookie` work on each framework's `HeaderMap`: from `rachis_http::actix` for actix-web, and `rachis_http::cookies` for axum.

```rust
use rachis_http::cookies::{CookieOptions, build_set_cookie};

let header = build_set_cookie("session", "abc123", CookieOptions::session(3600, true)).unwrap();
assert_eq!(header, "session=abc123; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax; Secure");

assert!(build_set_cookie("session", "a; Domain=evil.test", CookieOptions::session(3600, true)).is_err());
```

## Logging

`init_tracing(default_filter, json)` writes to stdout. Pass `true` in production for JSON. The `RUST_LOG` environment variable overrides the filter.

Part of [rachis](https://github.com/Zunetra/rachis#readme). Licensed under [MIT](https://github.com/Zunetra/rachis/blob/main/LICENSE).
