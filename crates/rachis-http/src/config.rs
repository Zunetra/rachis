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

/// Settings for the middleware stack. Build it with [`HttpConfig::new`].
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct HttpConfig {
    /// Largest accepted request body, unless a route has its own limit.
    pub max_body_bytes: usize,
    /// How long a request may run before it is answered with 408, unless a route has its own limit.
    pub request_timeout: Duration,
    /// `None` sends no CORS headers at all.
    pub cors: Option<CorsConfig>,
    /// Routes that need more or less than the defaults, such as uploads.
    pub route_limits: Vec<RouteLimits>,
}

impl HttpConfig {
    /// The default limits for every route, with no CORS headers.
    pub fn new(max_body_bytes: usize, request_timeout: Duration) -> Self {
        return HttpConfig { max_body_bytes, request_timeout, cors: None, route_limits: Vec::new() };
    }

    /// Answers cross-origin requests as `cors` allows.
    pub fn cors(mut self, cors: CorsConfig) -> Self {
        self.cors = Some(cors);
        return self;
    }

    /// Gives one route its own limits. The first entry for a path wins.
    pub fn route_limits(mut self, limits: RouteLimits) -> Self {
        self.route_limits.push(limits);
        return self;
    }

    /// The largest body any route accepts.
    #[cfg(feature = "actix")]
    pub(crate) fn largest_body_bytes(&self) -> usize {
        return self.route_limits.iter().map(|limits| limits.max_body_bytes).fold(self.max_body_bytes, usize::max);
    }

    /// The body limit and timeout for a matched route pattern, or the defaults when none matched.
    pub(crate) fn limits_for(&self, matched_path: Option<&str>) -> (usize, Duration) {
        let route = matched_path.and_then(|path| self.route_limits.iter().find(|limits| limits.path == path));
        return match route {
            Some(limits) => (limits.max_body_bytes, limits.request_timeout),
            None => (self.max_body_bytes, self.request_timeout),
        };
    }
}

/// Limits for one route, replacing both defaults in [`HttpConfig`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteLimits {
    /// The full route pattern as the router matches it, such as `/api/v1/cases/{id}/scans`.
    ///
    /// Include any prefix the route is nested under. A pattern that matches no route has no effect.
    pub path: String,
    /// Largest accepted request body.
    pub max_body_bytes: usize,
    /// How long a request may run, including the time spent receiving its body.
    pub request_timeout: Duration,
}

impl RouteLimits {
    /// Limits for the route pattern `path`.
    pub fn new(path: impl Into<String>, max_body_bytes: usize, request_timeout: Duration) -> Self {
        return RouteLimits { path: path.into(), max_body_bytes, request_timeout };
    }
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
