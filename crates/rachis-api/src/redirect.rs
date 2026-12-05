use crate::success::RenderedResponse;

// === ApiRedirect

/// A 3xx response. Redirects carry no body, only a `Location` header.
///
/// 305 and 306 are left out: one is deprecated, the other unused.
#[derive(Debug)]
pub struct ApiRedirect {
    status: u16,
    headers: Vec<(String, String)>,
}

impl ApiRedirect {
    /// 300.
    pub fn multiple_choices(location: impl Into<String>) -> Self {
        return ApiRedirect::to(300, location);
    }

    /// 301. Clients may switch a POST to GET; prefer [`ApiRedirect::permanent`].
    pub fn moved_permanently(location: impl Into<String>) -> Self {
        return ApiRedirect::to(301, location);
    }

    /// 302. Clients may switch a POST to GET; prefer [`ApiRedirect::temporary`].
    pub fn found(location: impl Into<String>) -> Self {
        return ApiRedirect::to(302, location);
    }

    /// 303, always followed with GET. The usual answer after a form POST.
    pub fn see_other(location: impl Into<String>) -> Self {
        return ApiRedirect::to(303, location);
    }

    /// 304, no `Location`. Add `ETag` or `Last-Modified` with [`ApiRedirect::header`].
    pub fn not_modified() -> Self {
        return ApiRedirect { status: 304, headers: Vec::new() };
    }

    /// 307, method and body kept.
    pub fn temporary(location: impl Into<String>) -> Self {
        return ApiRedirect::to(307, location);
    }

    /// 308, method and body kept.
    pub fn permanent(location: impl Into<String>) -> Self {
        return ApiRedirect::to(308, location);
    }

    /// Adds a response header. An invalid name or value turns the response into a 500.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        return self;
    }

    /// The status code this redirect renders with.
    pub fn status_code(&self) -> u16 {
        return self.status;
    }

    /// The status and headers, with no body and no framework involved.
    pub fn render(self) -> RenderedResponse {
        return RenderedResponse { status: self.status, headers: self.headers, json_body: None };
    }

    fn to(status: u16, location: impl Into<String>) -> Self {
        return ApiRedirect { status, headers: vec![("location".to_string(), location.into())] };
    }
}
