use serde::Serialize;

use crate::ApiError;

// === ApiEnvelope

/// The wire shape of every success body: `{ message, data, success }`.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ApiEnvelope<T> {
    /// Human-readable summary of what happened.
    pub message: String,
    /// The payload.
    pub data: T,
    /// Always `true`.
    pub success: bool,
}

impl<T> ApiEnvelope<T> {
    /// A success envelope. On its own it renders as 200; use [`ApiResponse`] for any other 2xx.
    pub fn ok(message: impl Into<String>, data: T) -> Self {
        return ApiEnvelope { message: message.into(), data, success: true };
    }
}

// === ApiResponse

/// A 2xx response: status, extra headers and an [`ApiEnvelope`] body.
///
/// 204 and 205 carry no body. 207, 208 and 226 have no constructor because they do
/// not fit a JSON API; [`ApiResponse::with_status`] covers them if ever needed.
#[derive(Debug)]
pub struct ApiResponse<T> {
    status: u16,
    envelope: Option<ApiEnvelope<T>>,
    headers: Vec<(String, String)>,
}

impl<T> ApiResponse<T> {
    /// 200.
    pub fn ok(message: impl Into<String>, data: T) -> Self {
        return ApiResponse::with_status(200, message, data);
    }

    /// 201. Chain [`ApiResponse::location`] to point at the new resource.
    pub fn created(message: impl Into<String>, data: T) -> Self {
        return ApiResponse::with_status(201, message, data);
    }

    /// 202, for work queued to finish later.
    pub fn accepted(message: impl Into<String>, data: T) -> Self {
        return ApiResponse::with_status(202, message, data);
    }

    /// 203.
    pub fn non_authoritative(message: impl Into<String>, data: T) -> Self {
        return ApiResponse::with_status(203, message, data);
    }

    /// 206. Add the `Content-Range` header with [`ApiResponse::header`].
    pub fn partial_content(message: impl Into<String>, data: T) -> Self {
        return ApiResponse::with_status(206, message, data);
    }

    /// Any 2xx status with a body.
    pub fn with_status(status: u16, message: impl Into<String>, data: T) -> Self {
        debug_assert!((200..300).contains(&status), "ApiResponse is for 2xx statuses only");
        return ApiResponse { status, envelope: Some(ApiEnvelope::ok(message, data)), headers: Vec::new() };
    }

    /// Adds a response header. An invalid name or value turns the response into a 500.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        return self;
    }

    /// Sets `Location`, usually on a 201.
    pub fn location(self, uri: impl Into<String>) -> Self {
        return self.header("location", uri);
    }

    /// The status code this response renders with.
    pub fn status_code(&self) -> u16 {
        return self.status;
    }
}

impl ApiResponse<()> {
    /// 204, no body.
    pub fn no_content() -> Self {
        return ApiResponse { status: 204, envelope: None, headers: Vec::new() };
    }

    /// 205, no body; tells the client to reset the form it submitted.
    pub fn reset_content() -> Self {
        return ApiResponse { status: 205, envelope: None, headers: Vec::new() };
    }
}

impl<T: Serialize> ApiResponse<T> {
    /// The status, headers and JSON body bytes, with no framework involved.
    ///
    /// Fails only when `T` cannot be serialized, which becomes a 500.
    pub fn render(self) -> Result<RenderedResponse, ApiError> {
        let body = match self.envelope {
            Some(envelope) => Some(serde_json::to_vec(&envelope).map_err(ApiError::internal)?),
            None => None,
        };
        return Ok(RenderedResponse { status: self.status, headers: self.headers, json_body: body });
    }
}

// === RenderedResponse

/// A success or redirect reduced to plain parts, ready for any framework to send.
#[derive(Debug)]
pub struct RenderedResponse {
    /// The HTTP status code.
    pub status: u16,
    /// Extra headers, unvalidated; the adapter rejects invalid ones with a 500.
    pub headers: Vec<(String, String)>,
    /// JSON body bytes, or `None` for an empty body.
    pub json_body: Option<Vec<u8>>,
}
