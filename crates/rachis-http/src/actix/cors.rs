use actix_web::HttpResponse;
use actix_web::http::header::{
    ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_METHODS, ACCESS_CONTROL_ALLOW_ORIGIN, ACCESS_CONTROL_MAX_AGE,
    HeaderMap, HeaderName, HeaderValue, VARY,
};

use crate::CorsConfig;
use crate::config::{CORS_BASE_HEADERS, CORS_MAX_AGE, CORS_METHODS};

const VARY_ON: &str = "origin, access-control-request-method, access-control-request-headers";

// === Rules

/// The answer to an `OPTIONS` request. [`add_cors_headers`] still has to add the origin.
pub(super) fn preflight(cors: &CorsConfig) -> HttpResponse {
    let allowed_headers: Vec<&str> = CORS_BASE_HEADERS
        .iter()
        .copied()
        .chain(cors.extra_allowed_headers.iter().map(String::as_str))
        .filter(|name| HeaderName::from_bytes(name.as_bytes()).is_ok())
        .collect();

    return HttpResponse::Ok()
        .insert_header((ACCESS_CONTROL_ALLOW_METHODS, CORS_METHODS.join(",")))
        .insert_header((ACCESS_CONTROL_ALLOW_HEADERS, allowed_headers.join(",")))
        .insert_header((ACCESS_CONTROL_MAX_AGE, CORS_MAX_AGE.as_secs().to_string()))
        .finish();
}

/// Names the caller's origin when it is on the list, on preflight and ordinary answers alike.
pub(super) fn add_cors_headers(headers: &mut HeaderMap, cors: &CorsConfig, origin: Option<&HeaderValue>) {
    headers.append(VARY, HeaderValue::from_static(VARY_ON));
    let Some(origin) = origin else {
        return;
    };
    if cors.allowed_origins.iter().any(|allowed| allowed.as_bytes() == origin.as_bytes()) {
        headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
    }
}
