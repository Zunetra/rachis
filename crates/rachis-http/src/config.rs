use std::time::Duration;

// === Config

/// The request id header every response carries.
pub const REQUEST_ID_HEADER: &str = "x-request-id";

/// Headers set on every response that does not set them itself.
pub(crate) const SECURITY_HEADERS: [(&str, &str); 3] =
    [("cache-control", "no-store"), ("x-content-type-options", "nosniff"), ("x-frame-options", "DENY")];

/// Methods CORS allows.
pub(crate) const CORS_METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];

/// Request headers CORS always allows, before any app-specific ones.
pub(crate) const CORS_BASE_HEADERS: [&str; 3] = ["authorization", "content-type", crate::CLIENT_TYPE_HEADER];

/// How long browsers may cache a preflight answer.
pub(crate) const CORS_MAX_AGE: Duration = Duration::from_secs(600);

/// Settings for the middleware stack.
#[derive(Debug, Clone)]
pub struct HttpConfig {
    /// Largest accepted request body.
    pub max_body_bytes: usize,
    /// How long a request may run before it is answered with 408.
    pub request_timeout: Duration,
    /// `None` sends no CORS headers at all.
    pub cors: Option<CorsConfig>,
}

/// Cross-origin settings for [`HttpConfig`].
#[derive(Debug, Clone, Default)]
pub struct CorsConfig {
    /// Exact origins allowed, such as `https://app.example.com`. Invalid entries are skipped.
    pub allowed_origins: Vec<String>,
    /// App-specific headers on top of `Authorization`, `Content-Type` and `X-Client-Type`.
    /// Invalid names are skipped.
    pub extra_allowed_headers: Vec<String>,
}
