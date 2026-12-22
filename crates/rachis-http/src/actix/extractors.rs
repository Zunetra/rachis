use std::future::{Ready, ready};

use actix_web::dev::Payload;
use actix_web::error::{JsonPayloadError, PathError, QueryPayloadError, UrlencodedError};
use actix_web::http::StatusCode;
use actix_web::web::{Data, FormConfig, JsonConfig, PathConfig, PayloadConfig, QueryConfig, ServiceConfig};
use actix_web::{Error, FromRequest, HttpRequest, ResponseError};
use rachis_api::ApiError;

use crate::errors::rewrite;
use crate::{CLIENT_TYPE_HEADER, ClientIp, ClientType, HttpConfig, ProxyTrust};

// === Extractor settings

/// Gives actix's own extractors the `ApiError` shape. Pass it to `App::configure`.
///
/// Their size limits rise to the largest any route allows, so [`protect`](fn@super::protect) decides per
/// route and these only cap a body that grows when it is decompressed.
pub fn extractors(config: &HttpConfig) -> impl FnOnce(&mut ServiceConfig) + use<> {
    let limit = config.largest_body_bytes();
    return move |service: &mut ServiceConfig| {
        service
            .app_data(PayloadConfig::new(limit))
            .app_data(JsonConfig::default().limit(limit).error_handler(json_rejection))
            .app_data(FormConfig::default().limit(limit).error_handler(form_rejection))
            .app_data(PathConfig::default().error_handler(path_rejection))
            .app_data(QueryConfig::default().error_handler(query_rejection));
    };
}

fn json_rejection(err: JsonPayloadError, _request: &HttpRequest) -> Error {
    let status = match &err {
        JsonPayloadError::ContentType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
        JsonPayloadError::Deserialize(cause) if cause.is_data() => StatusCode::UNPROCESSABLE_ENTITY,
        _ => err.status_code(),
    };
    return rejection(status, err.to_string());
}

fn form_rejection(err: UrlencodedError, _request: &HttpRequest) -> Error {
    let status = match &err {
        UrlencodedError::Parse(_) => StatusCode::UNPROCESSABLE_ENTITY,
        _ => err.status_code(),
    };
    return rejection(status, err.to_string());
}

fn path_rejection(err: PathError, _request: &HttpRequest) -> Error {
    return rejection(StatusCode::BAD_REQUEST, err.to_string());
}

fn query_rejection(err: QueryPayloadError, _request: &HttpRequest) -> Error {
    return rejection(StatusCode::BAD_REQUEST, err.to_string());
}

fn rejection(status: StatusCode, message: String) -> Error {
    return rewrite(status.as_u16(), status.canonical_reason(), Some(message)).into();
}

// === Extractors

/// Reads [`ProxyTrust`] from `app_data`, directly or inside `web::Data`. Without it no proxy is trusted.
impl FromRequest for ClientIp {
    type Error = ApiError;
    type Future = Ready<Result<Self, ApiError>>;

    fn from_request(request: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let trust = request
            .app_data::<ProxyTrust>()
            .or_else(|| request.app_data::<Data<ProxyTrust>>().map(|data| data.get_ref()))
            .copied()
            .unwrap_or_default();
        let forwarded = request.headers().get("x-forwarded-for").and_then(|value| value.to_str().ok());
        let peer = request.peer_addr().map(|address| address.ip());
        return ready(Ok(ClientIp::resolve(forwarded, peer, trust)));
    }
}

impl FromRequest for ClientType {
    type Error = ApiError;
    type Future = Ready<Result<Self, ApiError>>;

    fn from_request(request: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let value = request.headers().get(CLIENT_TYPE_HEADER).map(|value| value.to_str().unwrap_or(""));
        return ready(ClientType::from_header(value));
    }
}
