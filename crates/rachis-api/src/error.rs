use std::collections::BTreeMap;
use std::fmt::Display;

use serde::Serialize;

use crate::codes;

// === Messages

/// The one message every failed login returns, whichever field was wrong.
pub const INVALID_CREDENTIALS_MESSAGE: &str = "Incorrect login details.";

/// What a client sees for any 500. The real cause only reaches the logs.
pub const INTERNAL_ERROR_MESSAGE: &str = "Something went wrong.";

/// What a client sees for a 429.
pub const RATE_LIMITED_MESSAGE: &str = "Too many requests. Please wait and try again.";

// === ApiError

/// Every error a handler can return, one variant per 4xx and 5xx status.
///
/// All of them render as `{ message, success: false, code?, data?, fields? }`.
/// `code` is the stable, machine-readable part: clients branch on it, never on `message`.
/// 418 is left out because it is not a real status.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
// Variant fields are the same `message` and `code` throughout, documented above.
#[allow(missing_docs)]
pub enum ApiError {
    // 4xx
    /// 400.
    #[error("{message}")]
    BadRequest { message: String, code: Option<&'static str> },
    /// 401.
    #[error("{message}")]
    Unauthorized { message: String, code: Option<&'static str> },
    /// 402.
    #[error("{message}")]
    PaymentRequired { message: String, code: Option<&'static str> },
    /// 403.
    #[error("{message}")]
    Forbidden { message: String, code: Option<&'static str> },
    /// 403 with structured `data`, such as the limit that was reached.
    #[error("{message}")]
    ForbiddenWithData { message: String, code: &'static str, data: serde_json::Value },
    /// 404.
    #[error("{message}")]
    NotFound { message: String, code: Option<&'static str> },
    /// 405.
    #[error("{message}")]
    MethodNotAllowed { message: String, code: Option<&'static str> },
    /// 406.
    #[error("{message}")]
    NotAcceptable { message: String, code: Option<&'static str> },
    /// 407.
    #[error("{message}")]
    ProxyAuthenticationRequired { message: String, code: Option<&'static str> },
    /// 408.
    #[error("{message}")]
    RequestTimeout { message: String, code: Option<&'static str> },
    /// 409.
    #[error("{message}")]
    Conflict { message: String, code: Option<&'static str> },
    /// 409 with structured `data`, such as a list to pick from.
    #[error("{message}")]
    ConflictWithData { message: String, code: &'static str, data: serde_json::Value },
    /// 410.
    #[error("{message}")]
    Gone { message: String, code: Option<&'static str> },
    /// 411.
    #[error("{message}")]
    LengthRequired { message: String, code: Option<&'static str> },
    /// 412.
    #[error("{message}")]
    PreconditionFailed { message: String, code: Option<&'static str> },
    /// 413.
    #[error("{message}")]
    PayloadTooLarge { message: String, code: Option<&'static str> },
    /// 414.
    #[error("{message}")]
    UriTooLong { message: String, code: Option<&'static str> },
    /// 415.
    #[error("{message}")]
    UnsupportedMediaType { message: String, code: Option<&'static str> },
    /// 416.
    #[error("{message}")]
    RangeNotSatisfiable { message: String, code: Option<&'static str> },
    /// 417.
    #[error("{message}")]
    ExpectationFailed { message: String, code: Option<&'static str> },
    /// 421.
    #[error("{message}")]
    MisdirectedRequest { message: String, code: Option<&'static str> },
    /// 422 for a request that is well formed but cannot be processed.
    #[error("{message}")]
    UnprocessableEntity { message: String, code: Option<&'static str> },
    /// 422 with a message per form field, code `VALIDATION_FAILED`.
    #[error("{message}")]
    Validation { message: String, fields: BTreeMap<String, String> },
    /// 423.
    #[error("{message}")]
    Locked { message: String, code: Option<&'static str> },
    /// 424.
    #[error("{message}")]
    FailedDependency { message: String, code: Option<&'static str> },
    /// 425.
    #[error("{message}")]
    TooEarly { message: String, code: Option<&'static str> },
    /// 426.
    #[error("{message}")]
    UpgradeRequired { message: String, code: Option<&'static str> },
    /// 428.
    #[error("{message}")]
    PreconditionRequired { message: String, code: Option<&'static str> },
    /// 429, code `RATE_LIMITED`, with `Retry-After` when the wait is known.
    #[error("Too many requests. Please wait and try again.")]
    TooManyRequests { retry_after_secs: Option<u64> },
    /// 431.
    #[error("{message}")]
    RequestHeaderFieldsTooLarge { message: String, code: Option<&'static str> },
    /// 451.
    #[error("{message}")]
    UnavailableForLegalReasons { message: String, code: Option<&'static str> },

    // 5xx
    /// 500. The detail is logged and never sent; the client sees [`INTERNAL_ERROR_MESSAGE`].
    #[error("Internal error: {0}")]
    Internal(String),
    /// 501.
    #[error("{message}")]
    NotImplemented { message: String, code: Option<&'static str> },
    /// 502, for an upstream service that answered badly.
    #[error("{message}")]
    BadGateway { message: String, code: Option<&'static str> },
    /// 503, with `Retry-After` when the wait is known.
    #[error("{message}")]
    ServiceUnavailable { message: String, code: Option<&'static str>, retry_after_secs: Option<u64> },
    /// 504, for an upstream service that did not answer in time.
    #[error("{message}")]
    GatewayTimeout { message: String, code: Option<&'static str> },
    /// 505.
    #[error("{message}")]
    HttpVersionNotSupported { message: String, code: Option<&'static str> },
    /// 506.
    #[error("{message}")]
    VariantAlsoNegotiates { message: String, code: Option<&'static str> },
    /// 507.
    #[error("{message}")]
    InsufficientStorage { message: String, code: Option<&'static str> },
    /// 508.
    #[error("{message}")]
    LoopDetected { message: String, code: Option<&'static str> },
    /// 510.
    #[error("{message}")]
    NotExtended { message: String, code: Option<&'static str> },
    /// 511.
    #[error("{message}")]
    NetworkAuthenticationRequired { message: String, code: Option<&'static str> },
}

// One plain and one `_with_code` constructor per `{ message, code }` variant.
macro_rules! constructors {
    ($($variant:ident => $plain:ident, $with_code:ident;)*) => {
        impl ApiError {
            $(
                #[doc = concat!("[`ApiError::", stringify!($variant), "`] without a code.")]
                pub fn $plain(message: impl Into<String>) -> Self {
                    return ApiError::$variant { message: message.into(), code: None };
                }

                #[doc = concat!("[`ApiError::", stringify!($variant), "`] with a stable code.")]
                pub fn $with_code(message: impl Into<String>, code: &'static str) -> Self {
                    return ApiError::$variant { message: message.into(), code: Some(code) };
                }
            )*
        }
    };
}

constructors! {
    BadRequest => bad_request, bad_request_with_code;
    Unauthorized => unauthorized, unauthorized_with_code;
    PaymentRequired => payment_required, payment_required_with_code;
    Forbidden => forbidden, forbidden_with_code;
    NotFound => not_found, not_found_with_code;
    MethodNotAllowed => method_not_allowed, method_not_allowed_with_code;
    NotAcceptable => not_acceptable, not_acceptable_with_code;
    ProxyAuthenticationRequired => proxy_authentication_required, proxy_authentication_required_with_code;
    RequestTimeout => request_timeout, request_timeout_with_code;
    Conflict => conflict, conflict_with_code;
    Gone => gone, gone_with_code;
    LengthRequired => length_required, length_required_with_code;
    PreconditionFailed => precondition_failed, precondition_failed_with_code;
    PayloadTooLarge => payload_too_large, payload_too_large_with_code;
    UriTooLong => uri_too_long, uri_too_long_with_code;
    UnsupportedMediaType => unsupported_media_type, unsupported_media_type_with_code;
    RangeNotSatisfiable => range_not_satisfiable, range_not_satisfiable_with_code;
    ExpectationFailed => expectation_failed, expectation_failed_with_code;
    MisdirectedRequest => misdirected_request, misdirected_request_with_code;
    UnprocessableEntity => unprocessable_entity, unprocessable_entity_with_code;
    Locked => locked, locked_with_code;
    FailedDependency => failed_dependency, failed_dependency_with_code;
    TooEarly => too_early, too_early_with_code;
    UpgradeRequired => upgrade_required, upgrade_required_with_code;
    PreconditionRequired => precondition_required, precondition_required_with_code;
    RequestHeaderFieldsTooLarge => request_header_fields_too_large, request_header_fields_too_large_with_code;
    UnavailableForLegalReasons => unavailable_for_legal_reasons, unavailable_for_legal_reasons_with_code;
    NotImplemented => not_implemented, not_implemented_with_code;
    BadGateway => bad_gateway, bad_gateway_with_code;
    GatewayTimeout => gateway_timeout, gateway_timeout_with_code;
    HttpVersionNotSupported => http_version_not_supported, http_version_not_supported_with_code;
    VariantAlsoNegotiates => variant_also_negotiates, variant_also_negotiates_with_code;
    InsufficientStorage => insufficient_storage, insufficient_storage_with_code;
    LoopDetected => loop_detected, loop_detected_with_code;
    NotExtended => not_extended, not_extended_with_code;
    NetworkAuthenticationRequired => network_authentication_required, network_authentication_required_with_code;
}

impl ApiError {
    /// 401 `INVALID_CREDENTIALS`, identical for an unknown account and a wrong password.
    ///
    /// Use it for every login failure so the response never reveals which accounts exist.
    pub fn invalid_credentials() -> Self {
        return ApiError::Unauthorized {
            message: INVALID_CREDENTIALS_MESSAGE.to_string(),
            code: Some(codes::INVALID_CREDENTIALS),
        };
    }

    /// 403 carrying structured `data`.
    pub fn forbidden_with_data(message: impl Into<String>, code: &'static str, data: serde_json::Value) -> Self {
        return ApiError::ForbiddenWithData { message: message.into(), code, data };
    }

    /// 409 carrying structured `data`.
    pub fn conflict_with_data(message: impl Into<String>, code: &'static str, data: serde_json::Value) -> Self {
        return ApiError::ConflictWithData { message: message.into(), code, data };
    }

    /// 422 `VALIDATION_FAILED` with one message per field.
    pub fn validation<K, V>(message: impl Into<String>, fields: impl IntoIterator<Item = (K, V)>) -> Self
    where
        K: Into<String>,
        V: Into<String>,
    {
        let fields = fields.into_iter().map(|(key, value)| (key.into(), value.into())).collect();
        return ApiError::Validation { message: message.into(), fields };
    }

    /// 429 `RATE_LIMITED`.
    pub fn too_many_requests(retry_after_secs: Option<u64>) -> Self {
        return ApiError::TooManyRequests { retry_after_secs };
    }

    /// 503 with an optional `Retry-After`.
    pub fn service_unavailable(message: impl Into<String>, retry_after_secs: Option<u64>) -> Self {
        return ApiError::ServiceUnavailable { message: message.into(), code: None, retry_after_secs };
    }

    /// 500 from any displayable error, for use as `.map_err(ApiError::internal)`.
    pub fn internal(err: impl Display) -> Self {
        return ApiError::Internal(err.to_string());
    }

    /// The variant for a status code; unknown 4xx become 400 and anything else 500.
    pub fn from_status_code(status: u16, message: impl Into<String>, code: Option<&'static str>) -> Self {
        let message = message.into();
        return match status {
            400 => ApiError::BadRequest { message, code },
            401 => ApiError::Unauthorized { message, code },
            402 => ApiError::PaymentRequired { message, code },
            403 => ApiError::Forbidden { message, code },
            404 => ApiError::NotFound { message, code },
            405 => ApiError::MethodNotAllowed { message, code },
            406 => ApiError::NotAcceptable { message, code },
            407 => ApiError::ProxyAuthenticationRequired { message, code },
            408 => ApiError::RequestTimeout { message, code },
            409 => ApiError::Conflict { message, code },
            410 => ApiError::Gone { message, code },
            411 => ApiError::LengthRequired { message, code },
            412 => ApiError::PreconditionFailed { message, code },
            413 => ApiError::PayloadTooLarge { message, code },
            414 => ApiError::UriTooLong { message, code },
            415 => ApiError::UnsupportedMediaType { message, code },
            416 => ApiError::RangeNotSatisfiable { message, code },
            417 => ApiError::ExpectationFailed { message, code },
            421 => ApiError::MisdirectedRequest { message, code },
            422 => ApiError::UnprocessableEntity { message, code },
            423 => ApiError::Locked { message, code },
            424 => ApiError::FailedDependency { message, code },
            425 => ApiError::TooEarly { message, code },
            426 => ApiError::UpgradeRequired { message, code },
            428 => ApiError::PreconditionRequired { message, code },
            429 => ApiError::TooManyRequests { retry_after_secs: None },
            431 => ApiError::RequestHeaderFieldsTooLarge { message, code },
            451 => ApiError::UnavailableForLegalReasons { message, code },
            501 => ApiError::NotImplemented { message, code },
            502 => ApiError::BadGateway { message, code },
            503 => ApiError::ServiceUnavailable { message, code, retry_after_secs: None },
            504 => ApiError::GatewayTimeout { message, code },
            505 => ApiError::HttpVersionNotSupported { message, code },
            506 => ApiError::VariantAlsoNegotiates { message, code },
            507 => ApiError::InsufficientStorage { message, code },
            508 => ApiError::LoopDetected { message, code },
            510 => ApiError::NotExtended { message, code },
            511 => ApiError::NetworkAuthenticationRequired { message, code },
            _ if (400..500).contains(&status) => ApiError::BadRequest { message, code },
            _ => ApiError::Internal(message),
        };
    }

    /// The message a client sees, for showing an error outside a response, such as in a bulk import report.
    ///
    /// Use this instead of `to_string`, which includes the hidden detail of a 500.
    pub fn public_message(&self) -> String {
        return match self {
            ApiError::Internal(_) => INTERNAL_ERROR_MESSAGE.to_string(),
            other => other.to_string(),
        };
    }

    /// The HTTP status this error renders with.
    pub fn status_code(&self) -> u16 {
        return match self {
            ApiError::BadRequest { .. } => 400,
            ApiError::Unauthorized { .. } => 401,
            ApiError::PaymentRequired { .. } => 402,
            ApiError::Forbidden { .. } | ApiError::ForbiddenWithData { .. } => 403,
            ApiError::NotFound { .. } => 404,
            ApiError::MethodNotAllowed { .. } => 405,
            ApiError::NotAcceptable { .. } => 406,
            ApiError::ProxyAuthenticationRequired { .. } => 407,
            ApiError::RequestTimeout { .. } => 408,
            ApiError::Conflict { .. } | ApiError::ConflictWithData { .. } => 409,
            ApiError::Gone { .. } => 410,
            ApiError::LengthRequired { .. } => 411,
            ApiError::PreconditionFailed { .. } => 412,
            ApiError::PayloadTooLarge { .. } => 413,
            ApiError::UriTooLong { .. } => 414,
            ApiError::UnsupportedMediaType { .. } => 415,
            ApiError::RangeNotSatisfiable { .. } => 416,
            ApiError::ExpectationFailed { .. } => 417,
            ApiError::MisdirectedRequest { .. } => 421,
            ApiError::UnprocessableEntity { .. } | ApiError::Validation { .. } => 422,
            ApiError::Locked { .. } => 423,
            ApiError::FailedDependency { .. } => 424,
            ApiError::TooEarly { .. } => 425,
            ApiError::UpgradeRequired { .. } => 426,
            ApiError::PreconditionRequired { .. } => 428,
            ApiError::TooManyRequests { .. } => 429,
            ApiError::RequestHeaderFieldsTooLarge { .. } => 431,
            ApiError::UnavailableForLegalReasons { .. } => 451,
            ApiError::Internal(_) => 500,
            ApiError::NotImplemented { .. } => 501,
            ApiError::BadGateway { .. } => 502,
            ApiError::ServiceUnavailable { .. } => 503,
            ApiError::GatewayTimeout { .. } => 504,
            ApiError::HttpVersionNotSupported { .. } => 505,
            ApiError::VariantAlsoNegotiates { .. } => 506,
            ApiError::InsufficientStorage { .. } => 507,
            ApiError::LoopDetected { .. } => 508,
            ApiError::NotExtended { .. } => 510,
            ApiError::NetworkAuthenticationRequired { .. } => 511,
        };
    }

    /// The status, body and `Retry-After` this error renders as, with no framework involved.
    ///
    /// Logs as a side effect: a 500's hidden detail at error level, other 5xx at warn.
    /// Framework adapters call this and only translate the result.
    pub fn render(self) -> RenderedError {
        let status = self.status_code();

        let mut retry_after: Option<u64> = None;
        let mut data: Option<serde_json::Value> = None;
        let mut fields: Option<BTreeMap<String, String>> = None;

        let (message, code): (String, Option<&'static str>) = match self {
            ApiError::Internal(detail) => {
                tracing::error!(error = %detail, "Internal error");
                (INTERNAL_ERROR_MESSAGE.to_string(), None)
            }
            ApiError::TooManyRequests { retry_after_secs } => {
                retry_after = retry_after_secs;
                (RATE_LIMITED_MESSAGE.to_string(), Some(codes::RATE_LIMITED))
            }
            ApiError::ServiceUnavailable { message, code, retry_after_secs } => {
                retry_after = retry_after_secs;
                (message, code)
            }
            ApiError::ForbiddenWithData { message, code, data: payload }
            | ApiError::ConflictWithData { message, code, data: payload } => {
                data = Some(payload);
                (message, Some(code))
            }
            ApiError::Validation { message, fields: invalid } => {
                fields = Some(invalid);
                (message, Some(codes::VALIDATION_FAILED))
            }
            ApiError::BadRequest { message, code }
            | ApiError::Unauthorized { message, code }
            | ApiError::PaymentRequired { message, code }
            | ApiError::Forbidden { message, code }
            | ApiError::NotFound { message, code }
            | ApiError::MethodNotAllowed { message, code }
            | ApiError::NotAcceptable { message, code }
            | ApiError::ProxyAuthenticationRequired { message, code }
            | ApiError::RequestTimeout { message, code }
            | ApiError::Conflict { message, code }
            | ApiError::Gone { message, code }
            | ApiError::LengthRequired { message, code }
            | ApiError::PreconditionFailed { message, code }
            | ApiError::PayloadTooLarge { message, code }
            | ApiError::UriTooLong { message, code }
            | ApiError::UnsupportedMediaType { message, code }
            | ApiError::RangeNotSatisfiable { message, code }
            | ApiError::ExpectationFailed { message, code }
            | ApiError::MisdirectedRequest { message, code }
            | ApiError::UnprocessableEntity { message, code }
            | ApiError::Locked { message, code }
            | ApiError::FailedDependency { message, code }
            | ApiError::TooEarly { message, code }
            | ApiError::UpgradeRequired { message, code }
            | ApiError::PreconditionRequired { message, code }
            | ApiError::RequestHeaderFieldsTooLarge { message, code }
            | ApiError::UnavailableForLegalReasons { message, code }
            | ApiError::NotImplemented { message, code }
            | ApiError::BadGateway { message, code }
            | ApiError::GatewayTimeout { message, code }
            | ApiError::HttpVersionNotSupported { message, code }
            | ApiError::VariantAlsoNegotiates { message, code }
            | ApiError::InsufficientStorage { message, code }
            | ApiError::LoopDetected { message, code }
            | ApiError::NotExtended { message, code }
            | ApiError::NetworkAuthenticationRequired { message, code } => (message, code),
        };

        if status > 500 {
            tracing::warn!(status, message = %message, "Server error response");
        }

        let body = ErrorBody { message, success: false, code, data, fields };
        return RenderedError { status, body, retry_after_secs: retry_after };
    }
}

// === ErrorBody

/// The wire shape of every error response.
///
/// Public so OpenAPI can document it; handlers build errors through [`ApiError`].
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ErrorBody {
    message: String,
    success: bool,
    /// Stable identifier such as `INSUFFICIENT_ROLE`. Branch on this, never on `message`.
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'static str>,
    /// Structured detail on the few errors that carry it.
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<serde_json::Value>,
    /// One message per invalid form field, on `VALIDATION_FAILED` only.
    #[serde(skip_serializing_if = "Option::is_none")]
    fields: Option<BTreeMap<String, String>>,
}

// === RenderedError

/// An [`ApiError`] reduced to plain parts, ready for any framework to send.
#[derive(Debug)]
pub struct RenderedError {
    /// The HTTP status code.
    pub status: u16,
    /// The JSON body.
    pub body: ErrorBody,
    /// Value for the `Retry-After` header, when there is one.
    pub retry_after_secs: Option<u64>,
}

// === Conversions

#[cfg(feature = "argon2")]
impl From<argon2::password_hash::Error> for ApiError {
    fn from(err: argon2::password_hash::Error) -> Self {
        return ApiError::Internal(format!("Password hashing failure: {}", err));
    }
}

#[cfg(feature = "jwt")]
impl From<jsonwebtoken::errors::Error> for ApiError {
    fn from(err: jsonwebtoken::errors::Error) -> Self {
        return ApiError::Internal(format!("Token signing failure: {}", err));
    }
}
