//! axum adapter: `IntoResponse` for every rachis response type.
//!
//! Only translation lives here; what a response contains is decided by the
//! framework-free `render` methods.

use axum::Json;
use axum::http::header::{CONTENT_TYPE, HeaderName, RETRY_AFTER};
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

use crate::{ApiEnvelope, ApiError, ApiRedirect, ApiResponse, RenderedResponse};

// === Status helpers

impl ApiError {
    /// [`ApiError::status_code`] as an axum `StatusCode`.
    pub fn status(&self) -> StatusCode {
        return to_status(self.status_code());
    }

    /// [`ApiError::from_status_code`] taking an axum `StatusCode`.
    pub fn from_status(status: StatusCode, message: impl Into<String>, code: Option<&'static str>) -> Self {
        return ApiError::from_status_code(status.as_u16(), message, code);
    }
}

// === IntoResponse

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let rendered = self.render();
        let mut response = (to_status(rendered.status), Json(rendered.body)).into_response();
        if let Some(seconds) = rendered.retry_after_secs
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(RETRY_AFTER, value);
        }
        return response;
    }
}

impl<T: Serialize> IntoResponse for ApiEnvelope<T> {
    fn into_response(self) -> Response {
        return Json(self).into_response();
    }
}

impl<T: Serialize> IntoResponse for ApiResponse<T> {
    fn into_response(self) -> Response {
        return match self.render() {
            Ok(rendered) => into_axum(rendered),
            Err(err) => err.into_response(),
        };
    }
}

impl IntoResponse for ApiRedirect {
    fn into_response(self) -> Response {
        return into_axum(self.render());
    }
}

// === Helpers

/// Sends a [`RenderedResponse`]; an invalid header name or value becomes a 500.
pub fn into_axum(rendered: RenderedResponse) -> Response {
    let mut response = match rendered.json_body {
        Some(bytes) => (to_status(rendered.status), [(CONTENT_TYPE, "application/json")], bytes).into_response(),
        None => to_status(rendered.status).into_response(),
    };
    for (name, value) in rendered.headers {
        let parsed = HeaderName::from_bytes(name.as_bytes()).ok().zip(HeaderValue::from_str(&value).ok());
        let Some((name, value)) = parsed else {
            return ApiError::internal(format!("invalid response header {:?}", name)).into_response();
        };
        response.headers_mut().insert(name, value);
    }
    return response;
}

fn to_status(code: u16) -> StatusCode {
    return StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
}
