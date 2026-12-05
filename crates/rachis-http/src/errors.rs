use rachis_api::{ApiError, codes};

// === Error body rewrite

// Plain-text bodies longer than this are replaced by the status's default message.
pub(crate) const MAX_REWRITTEN_BODY_BYTES: usize = 1024;

/// Whether a response from the framework itself needs the `ApiError` JSON shape:
/// any 4xx or 5xx that is not already JSON.
pub(crate) fn should_rewrite(status: u16, content_type: Option<&str>) -> bool {
    let is_error = (400..600).contains(&status);
    let is_json = content_type.is_some_and(|v| v.starts_with("application/json"));
    return is_error && !is_json;
}

/// The `ApiError` for a framework error, given its plain-text body and the status's reason phrase.
///
/// A 4xx body describes the caller's own request, so it is passed on; a 5xx body never is.
pub(crate) fn rewrite(status: u16, reason: Option<&str>, text: Option<String>) -> ApiError {
    let text = text.map(|text| text.trim().to_string()).filter(|text| !text.is_empty());
    let message = match text {
        Some(text) if (400..500).contains(&status) => text,
        _ => match reason {
            Some(reason) => format!("{}.", reason),
            None => "Request failed.".to_string(),
        },
    };
    return ApiError::from_status_code(status, message, default_code(status));
}

fn default_code(status: u16) -> Option<&'static str> {
    return match status {
        400 => Some(codes::BAD_REQUEST),
        404 => Some(codes::ROUTE_NOT_FOUND),
        405 => Some(codes::METHOD_NOT_ALLOWED),
        408 => Some(codes::REQUEST_TIMEOUT),
        413 => Some(codes::PAYLOAD_TOO_LARGE),
        415 => Some(codes::UNSUPPORTED_MEDIA_TYPE),
        422 => Some(codes::INVALID_BODY),
        _ => None,
    };
}

#[cfg(test)]
mod tests {
    use super::{rewrite, should_rewrite};

    #[test]
    fn only_non_json_errors_are_rewritten() {
        assert!(should_rewrite(404, None));
        assert!(should_rewrite(413, Some("text/plain; charset=utf-8")));
        assert!(!should_rewrite(404, Some("application/json")));
        assert!(!should_rewrite(200, None));
    }

    #[test]
    fn client_errors_keep_their_text_and_server_errors_do_not() {
        let client = rewrite(400, Some("Bad Request"), Some("missing field `email`".into())).render();
        assert_eq!(serde_json::to_value(&client.body).unwrap()["message"], "missing field `email`");

        let server = rewrite(502, Some("Bad Gateway"), Some("upstream 10.0.0.5 refused".into())).render();
        assert_eq!(serde_json::to_value(&server.body).unwrap()["message"], "Bad Gateway.");
    }
}
