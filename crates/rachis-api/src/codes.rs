//! Stable error codes set by rachis itself. Apps define their own alongside these.

/// Every login failure, whichever field was wrong.
pub const INVALID_CREDENTIALS: &str = "INVALID_CREDENTIALS";
/// A session or other signed token is expired, altered or not for this use.
pub const INVALID_TOKEN: &str = "INVALID_TOKEN";
/// A rate limit was exceeded.
pub const RATE_LIMITED: &str = "RATE_LIMITED";
/// One or more form fields failed validation; see `fields`.
pub const VALIDATION_FAILED: &str = "VALIDATION_FAILED";

/// No route matches the path.
pub const ROUTE_NOT_FOUND: &str = "ROUTE_NOT_FOUND";
/// The route exists but not for this method.
pub const METHOD_NOT_ALLOWED: &str = "METHOD_NOT_ALLOWED";
/// The request body was over the size limit.
pub const PAYLOAD_TOO_LARGE: &str = "PAYLOAD_TOO_LARGE";
/// The request took longer than the timeout.
pub const REQUEST_TIMEOUT: &str = "REQUEST_TIMEOUT";
/// The body's content type is not one the route accepts.
pub const UNSUPPORTED_MEDIA_TYPE: &str = "UNSUPPORTED_MEDIA_TYPE";
/// The body could not be parsed into what the route expects.
pub const INVALID_BODY: &str = "INVALID_BODY";
/// A request the framework rejected before it reached a handler.
pub const BAD_REQUEST: &str = "BAD_REQUEST";
/// `X-Client-Type` was something other than `web` or `app`.
pub const INVALID_CLIENT_TYPE: &str = "INVALID_CLIENT_TYPE";

/// A page limit was zero or over the maximum.
pub const INVALID_PAGE_LIMIT: &str = "INVALID_PAGE_LIMIT";
/// A page cursor was not one this endpoint issued.
pub const INVALID_CURSOR: &str = "INVALID_CURSOR";

/// A record with the same unique value already exists.
pub const ALREADY_EXISTS: &str = "ALREADY_EXISTS";
/// A related record is missing, or this one is still in use.
pub const REFERENCE_CONFLICT: &str = "REFERENCE_CONFLICT";
/// The record cannot exist alongside another one, such as an overlapping booking.
pub const RECORD_CONFLICT: &str = "RECORD_CONFLICT";
/// The database refused a value.
pub const INVALID_VALUE: &str = "INVALID_VALUE";
/// The database was too busy. Nothing was changed, so the request can be sent again.
pub const TRY_AGAIN: &str = "TRY_AGAIN";

/// The `Idempotency-Key` header is missing or unusable.
pub const IDEMPOTENCY_KEY_REQUIRED: &str = "IDEMPOTENCY_KEY_REQUIRED";
/// The `Idempotency-Key` was already used for a different request.
pub const IDEMPOTENCY_CONFLICT: &str = "IDEMPOTENCY_CONFLICT";
