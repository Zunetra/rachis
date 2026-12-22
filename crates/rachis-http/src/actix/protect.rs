use std::cell::RefCell;
use std::fmt;
use std::future::{Future, Ready, ready};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;

use actix_web::body::{BoxBody, MessageBody, to_bytes_limited};
use actix_web::dev::{Service, ServiceRequest, ServiceResponse, Transform, forward_ready};
use actix_web::http::header::{CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, ORIGIN};
use actix_web::http::{Method, StatusCode};
use actix_web::{Error, HttpResponse, ResponseError};
use tracing::Instrument;
use uuid::Uuid;

use super::cors::{add_cors_headers, preflight};
use super::payload::limit_payload;
use crate::config::SECURITY_HEADERS;
use crate::errors::{MAX_REWRITTEN_BODY_BYTES, rewrite, should_rewrite};
use crate::{HttpConfig, REQUEST_ID_HEADER};

// === Protect

/// The standard protections as one middleware. Make it the last `App::wrap`, so it runs outermost.
///
/// Request id, tracing span, CORS, JSON bodies for the errors actix produces itself, timeout and
/// body limit (a route named in [`RouteLimits`](crate::RouteLimits) gets its own), then
/// `Cache-Control: no-store`, `X-Content-Type-Options: nosniff` and `X-Frame-Options: DENY` on any
/// response that does not set them.
///
/// A timeout, or an `Err` from a middleware inside this one, leaves as an `Err` whose
/// `error_response` is the finished answer. Clients see no difference, but in tests use
/// `test::try_call_service`, because `test::call_service` panics on an `Err`.
pub fn protect(config: &HttpConfig) -> Protect {
    return Protect { config: Arc::new(config.clone()) };
}

/// Made by [`protect`].
#[derive(Debug, Clone)]
pub struct Protect {
    config: Arc<HttpConfig>,
}

impl<S, B> Transform<S, ServiceRequest> for Protect
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    B: MessageBody + 'static,
{
    type Response = ServiceResponse<BoxBody>;
    type Error = Error;
    type Transform = ProtectService<S>;
    type InitError = ();
    type Future = Ready<Result<Self::Transform, Self::InitError>>;

    fn new_transform(&self, service: S) -> Self::Future {
        return ready(Ok(ProtectService { service: Rc::new(service), config: self.config.clone() }));
    }
}

/// The running form of [`Protect`], built by actix.
#[derive(Debug)]
pub struct ProtectService<S> {
    service: Rc<S>,
    config: Arc<HttpConfig>,
}

impl<S, B> Service<ServiceRequest> for ProtectService<S>
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error> + 'static,
    B: MessageBody + 'static,
{
    type Response = ServiceResponse<BoxBody>;
    type Error = Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>>>>;

    forward_ready!(service);

    fn call(&self, mut request: ServiceRequest) -> Self::Future {
        let service = self.service.clone();
        let config = self.config.clone();
        let request_id = ensure_request_id(&mut request);
        let origin = request.headers().get(ORIGIN).cloned();
        let span = tracing::info_span!(
            "request",
            method = %request.method(),
            path = %request.path(),
            request_id = request_id.to_str().unwrap_or("-")
        );

        let answered = async move {
            return match answer(&*service, &config, request).await {
                Answer::WithRequest(mut response) => {
                    finish_headers(response.headers_mut(), &config, origin.as_ref(), request_id);
                    Ok(response)
                }
                Answer::Detached(mut response) => {
                    finish_headers(response.headers_mut(), &config, origin.as_ref(), request_id);
                    Err(Error::from(FinishedResponse::new(response)))
                }
            };
        };
        return Box::pin(answered.instrument(span));
    }
}

// === Answering

/*
 * actix needs the request back to send an ordinary response, but the inner service consumes it and
 * drops it on a timeout or a middleware error.
 * Keeping a clone is not an option, because actix's router panics when the request is shared.
 */
enum Answer {
    WithRequest(ServiceResponse<BoxBody>),
    Detached(HttpResponse<BoxBody>),
}

async fn answer<S, B>(service: &S, config: &HttpConfig, mut request: ServiceRequest) -> Answer
where
    S: Service<ServiceRequest, Response = ServiceResponse<B>, Error = Error>,
    B: MessageBody + 'static,
{
    if let Some(cors) = &config.cors
        && request.method() == Method::OPTIONS
    {
        return Answer::WithRequest(request.into_response(preflight(cors)));
    }

    let matched_pattern = request.match_pattern();
    let (max_body_bytes, request_timeout) = config.limits_for(matched_pattern.as_deref());

    // Checks the declared length first, then counts what actually arrives, because a chunked body declares none.
    let declared =
        request.headers().get(CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|length| length > max_body_bytes as u64) {
        let refusal = framework_error(StatusCode::PAYLOAD_TOO_LARGE, Some("length limit exceeded".to_string()));
        return Answer::WithRequest(request.into_response(refusal));
    }
    let (_, payload) = request.parts_mut();
    *payload = limit_payload(payload.take(), max_body_bytes);

    return match tokio::time::timeout(request_timeout, service.call(request)).await {
        Ok(Ok(response)) => {
            let (request, response) = response.into_parts();
            let response = rewrite_error_body(response.map_into_boxed_body()).await;
            Answer::WithRequest(ServiceResponse::new(request, response))
        }
        Ok(Err(err)) => Answer::Detached(rewrite_error_body(err.error_response()).await),
        Err(_) => Answer::Detached(framework_error(StatusCode::REQUEST_TIMEOUT, None)),
    };
}

fn framework_error(status: StatusCode, text: Option<String>) -> HttpResponse<BoxBody> {
    return rewrite(status.as_u16(), status.canonical_reason(), text).error_response();
}

// Gives actix's own plain-text and empty errors the ApiError shape, keeping status and headers.
async fn rewrite_error_body(response: HttpResponse<BoxBody>) -> HttpResponse<BoxBody> {
    let status = response.status();
    let content_type = response.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok());
    if !should_rewrite(status.as_u16(), content_type) {
        return response;
    }

    let (head, body) = response.into_parts();
    let text = match to_bytes_limited(body, MAX_REWRITTEN_BODY_BYTES).await {
        Ok(Ok(bytes)) => String::from_utf8(bytes.to_vec()).ok(),
        _ => None,
    };

    let mut rewritten = framework_error(status, text);
    let present: Vec<HeaderName> = rewritten.headers().keys().cloned().collect();
    for (name, value) in head.headers().iter() {
        if name != CONTENT_TYPE && name != CONTENT_LENGTH && !present.contains(name) {
            rewritten.headers_mut().append(name.clone(), value.clone());
        }
    }
    return rewritten;
}

// === Headers

// Kept when the caller or a proxy already sent one, and put on the request so handlers can read it.
fn ensure_request_id(request: &mut ServiceRequest) -> HeaderValue {
    if let Some(existing) = request.headers().get(REQUEST_ID_HEADER) {
        return existing.clone();
    }
    let generated =
        HeaderValue::from_str(&Uuid::now_v7().to_string()).unwrap_or_else(|_| HeaderValue::from_static("-"));
    request.headers_mut().insert(HeaderName::from_static(REQUEST_ID_HEADER), generated.clone());
    return generated;
}

fn finish_headers(headers: &mut HeaderMap, config: &HttpConfig, origin: Option<&HeaderValue>, request_id: HeaderValue) {
    for (name, value) in SECURITY_HEADERS {
        if !headers.contains_key(name) {
            headers.insert(HeaderName::from_static(name), HeaderValue::from_static(value));
        }
    }
    if let Some(cors) = &config.cors {
        add_cors_headers(headers, cors, origin);
    }
    if !headers.contains_key(REQUEST_ID_HEADER) {
        headers.insert(HeaderName::from_static(REQUEST_ID_HEADER), request_id);
    }
}

// === FinishedResponse

/// A complete answer travelling as an error. It can be sent once, which is all actix does.
struct FinishedResponse {
    status: StatusCode,
    response: RefCell<Option<HttpResponse<BoxBody>>>,
}

impl FinishedResponse {
    fn new(response: HttpResponse<BoxBody>) -> Self {
        return FinishedResponse { status: response.status(), response: RefCell::new(Some(response)) };
    }
}

impl fmt::Debug for FinishedResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        return write!(formatter, "FinishedResponse({})", self.status);
    }
}

impl fmt::Display for FinishedResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        return write!(formatter, "request ended with {}", self.status);
    }
}

impl ResponseError for FinishedResponse {
    fn status_code(&self) -> StatusCode {
        return self.status;
    }

    fn error_response(&self) -> HttpResponse<BoxBody> {
        return self.response.borrow_mut().take().unwrap_or_else(|| framework_error(self.status, None));
    }
}
