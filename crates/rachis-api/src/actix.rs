//! actix-web adapter: `ResponseError` and `Responder` for every rachis response type.
//!
//! Only translation lives here; what a response contains is decided by the
//! framework-free `render` methods.

use actix_web::body::BoxBody;
use actix_web::http::StatusCode;
use actix_web::http::header::{HeaderName, HeaderValue, RETRY_AFTER};
use actix_web::{HttpRequest, HttpResponse, Responder, ResponseError};
use serde::Serialize;

use crate::{ApiEnvelope, ApiError, ApiRedirect, ApiResponse, RenderedResponse};

// === Errors

impl ResponseError for ApiError {
    fn status_code(&self) -> StatusCode {
        return to_status(ApiError::status_code(self));
    }

    // actix only lends the error, and rendering consumes it. Rendering logs, so it happens once per response.
    fn error_response(&self) -> HttpResponse<BoxBody> {
        let rendered = self.clone().render();
        let mut response = HttpResponse::build(to_status(rendered.status)).json(rendered.body);
        if let Some(seconds) = rendered.retry_after_secs
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(RETRY_AFTER, value);
        }
        return response;
    }
}

// === Responders

impl<T: Serialize> Responder for ApiEnvelope<T> {
    type Body = BoxBody;

    fn respond_to(self, _request: &HttpRequest) -> HttpResponse<BoxBody> {
        return HttpResponse::Ok().json(self);
    }
}

impl<T: Serialize> Responder for ApiResponse<T> {
    type Body = BoxBody;

    fn respond_to(self, _request: &HttpRequest) -> HttpResponse<BoxBody> {
        return match self.render() {
            Ok(rendered) => into_actix(rendered),
            Err(err) => err.error_response(),
        };
    }
}

impl Responder for ApiRedirect {
    type Body = BoxBody;

    fn respond_to(self, _request: &HttpRequest) -> HttpResponse<BoxBody> {
        return into_actix(self.render());
    }
}

// === Helpers

/// Sends a [`RenderedResponse`]; an invalid header name or value becomes a 500.
pub fn into_actix(rendered: RenderedResponse) -> HttpResponse {
    let mut builder = HttpResponse::build(to_status(rendered.status));
    let mut response = match rendered.json_body {
        Some(bytes) => builder.content_type("application/json").body(bytes),
        None => builder.finish(),
    };
    for (name, value) in rendered.headers {
        let parsed = HeaderName::from_bytes(name.as_bytes()).ok().zip(HeaderValue::from_str(&value).ok());
        let Some((name, value)) = parsed else {
            return ApiError::internal(format!("invalid response header {:?}", name)).error_response();
        };
        response.headers_mut().insert(name, value);
    }
    return response;
}

fn to_status(code: u16) -> StatusCode {
    return StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
}
