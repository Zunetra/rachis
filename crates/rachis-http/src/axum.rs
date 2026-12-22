//! axum adapter: the middleware stack and the extractors.
//!
//! Only wiring lives here; the rules come from the framework-free modules.

use std::collections::HashSet;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRef, FromRequestParts, MatchedPath, Request, State};
use axum::http::header::{self, CONTENT_LENGTH, HeaderName, USER_AGENT};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::{Next, from_fn_with_state, map_response};
use axum::response::{IntoResponse, Response};
use http_body_util::Limited;
use rachis_api::ApiError;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::config::{CORS_BASE_HEADERS, CORS_MAX_AGE, CORS_METHODS, SECURITY_HEADERS};
use crate::errors::{MAX_REWRITTEN_BODY_BYTES, rewrite, should_rewrite};
use crate::{CLIENT_TYPE_HEADER, ClientIp, ClientType, CorsConfig, HttpConfig, ProxyTrust, REQUEST_ID_HEADER};

// === Stack

/// Applies the standard middleware stack to a router.
///
/// Outermost first: request id, tracing span, CORS, error body rewrite, timeout and
/// body limit (a route named in [`RouteLimits`](crate::RouteLimits) gets its own), then `Cache-Control: no-store`, `X-Content-Type-Options: nosniff`
/// and `X-Frame-Options: DENY` on any response that does not set them.
pub fn apply<S>(router: Router<S>, config: &HttpConfig) -> Router<S>
where
    S: Clone + Send + Sync + 'static,
{
    let request_id = HeaderName::from_static(REQUEST_ID_HEADER);

    let mut router = router;
    for (name, value) in SECURITY_HEADERS {
        router = router.layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static(name),
            HeaderValue::from_static(value),
        ));
    }
    let mut router = router
        // axum's own 2 MB default would otherwise cap a route whose limit is higher.
        .layer(DefaultBodyLimit::disable())
        .layer(from_fn_with_state(Arc::new(config.clone()), enforce_limits))
        .layer(map_response(rewrite_error_body));

    if let Some(cors) = &config.cors {
        router = router.layer(cors_layer(cors));
    }

    return router
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(TraceLayer::new_for_http().make_span_with(|request: &axum::http::Request<_>| {
            let request_id = request.headers().get(REQUEST_ID_HEADER).and_then(|v| v.to_str().ok()).unwrap_or("-");
            tracing::info_span!("request", method = %request.method(), path = %request.uri().path(), request_id)
        }))
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid));
}

// Checks the declared length first, then counts what actually arrives, because a chunked body declares none.
async fn enforce_limits(State(config): State<Arc<HttpConfig>>, request: Request, next: Next) -> Response {
    let matched_path = request.extensions().get::<MatchedPath>().map(MatchedPath::as_str);
    let (max_body_bytes, request_timeout) = config.limits_for(matched_path);

    let declared =
        request.headers().get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|length| length > max_body_bytes as u64) {
        return (StatusCode::PAYLOAD_TOO_LARGE, "length limit exceeded").into_response();
    }

    let request = request.map(|body| Body::new(Limited::new(body, max_body_bytes)));
    return match tokio::time::timeout(request_timeout, next.run(request)).await {
        Ok(response) => response,
        Err(_) => StatusCode::REQUEST_TIMEOUT.into_response(),
    };
}

fn cors_layer(cors: &CorsConfig) -> CorsLayer {
    let origins: Vec<HeaderValue> =
        cors.allowed_origins.iter().filter_map(|origin| HeaderValue::from_str(origin).ok()).collect();
    let headers: Vec<HeaderName> = CORS_BASE_HEADERS
        .iter()
        .copied()
        .chain(cors.extra_allowed_headers.iter().map(String::as_str))
        .filter_map(|name| HeaderName::from_bytes(name.as_bytes()).ok())
        .collect();
    let methods: Vec<Method> = CORS_METHODS.iter().filter_map(|m| Method::from_bytes(m.as_bytes()).ok()).collect();

    return CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods(methods)
        .allow_headers(headers)
        .max_age(CORS_MAX_AGE);
}

// Gives axum's and tower-http's own plain-text errors the ApiError shape, keeping status and headers.
async fn rewrite_error_body(response: Response) -> Response {
    let status = response.status();
    let content_type = response.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    if !should_rewrite(status.as_u16(), content_type) {
        return response;
    }

    let (parts, body) = response.into_parts();
    let text =
        to_bytes(body, MAX_REWRITTEN_BODY_BYTES).await.ok().and_then(|bytes| String::from_utf8(bytes.to_vec()).ok());

    let mut rewritten = rewrite(status.as_u16(), status.canonical_reason(), text).into_response();
    let present: HashSet<HeaderName> = rewritten.headers().keys().cloned().collect();
    for (name, value) in parts.headers.iter() {
        if name != header::CONTENT_TYPE && name != header::CONTENT_LENGTH && !present.contains(name) {
            rewritten.headers_mut().append(name.clone(), value.clone());
        }
    }
    return rewritten;
}

// === Extractors

impl<S> FromRequestParts<S> for ClientIp
where
    ProxyTrust: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let forwarded = parts.headers.get("x-forwarded-for").and_then(|v| v.to_str().ok());
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|ConnectInfo(addr)| addr.ip());
        return Ok(ClientIp::resolve(forwarded, peer, ProxyTrust::from_ref(state)));
    }
}

impl<S: Send + Sync> FromRequestParts<S> for ClientType {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        return ClientType::from_header(parts.headers.get(CLIENT_TYPE_HEADER).map(|v| v.to_str().unwrap_or("")));
    }
}

// === Headers

/// The `User-Agent`, cut to 255 characters so it fits a typical column.
pub fn user_agent(headers: &HeaderMap) -> Option<String> {
    return headers.get(USER_AGENT).and_then(|v| v.to_str().ok()).map(crate::truncate_user_agent);
}
