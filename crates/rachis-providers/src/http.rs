use std::time::Duration;

use reqwest::header::{HeaderMap, RETRY_AFTER};

use crate::ProviderError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const LONGEST_RETRY_AFTER_SECS: u64 = 24 * 60 * 60;

pub(crate) fn provider_client() -> reqwest::Client {
    return reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()
        .expect("the TLS backend should start");
}

// A timeout while connecting is both kinds of error, so the connection is checked first: nothing was sent yet.
pub(crate) fn request_failed(provider: &str, err: reqwest::Error) -> ProviderError {
    let detail = format!("request to {} failed: {}", provider, err);
    if err.is_connect() {
        return ProviderError::temporary(detail);
    }
    if err.is_builder() {
        return ProviderError::Rejected(detail);
    }
    return ProviderError::Unknown(detail);
}

pub(crate) async fn refused_response(provider: &str, response: reqwest::Response) -> ProviderError {
    let status = response.status().as_u16();
    let retry_after = retry_after(response.headers());
    let body = response.text().await.unwrap_or_else(|_| "<no body>".to_string());
    return error_for_status(status, retry_after, format!("{} returned HTTP {}: {}", provider, status, body));
}

// A 500, 502 or 504 can arrive after the work was done, so only a 429 or 503 is safe to repeat.
fn error_for_status(status: u16, retry_after: Option<Duration>, detail: String) -> ProviderError {
    return match status {
        401..=403 => ProviderError::Credentials(detail),
        429 | 503 => ProviderError::Temporary { detail, retry_after },
        408 => ProviderError::Unknown(detail),
        400..=499 => ProviderError::Rejected(detail),
        _ => ProviderError::Unknown(detail),
    };
}

fn retry_after(headers: &HeaderMap) -> Option<Duration> {
    let seconds: u64 = headers.get(RETRY_AFTER)?.to_str().ok()?.trim().parse().ok()?;
    return Some(Duration::from_secs(seconds.min(LONGEST_RETRY_AFTER_SECS)));
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    fn kind(status: u16) -> &'static str {
        return match error_for_status(status, None, String::new()) {
            ProviderError::Rejected(_) => "rejected",
            ProviderError::Temporary { .. } => "temporary",
            ProviderError::Credentials(_) => "credentials",
            ProviderError::Unknown(_) => "unknown",
        };
    }

    async fn failure_from(address: String) -> ProviderError {
        let client = reqwest::Client::builder().no_proxy().timeout(Duration::from_millis(200)).build().unwrap();
        let err = client.post(format!("http://{}", address)).send().await.unwrap_err();
        return request_failed("Test", err);
    }

    #[test]
    fn each_status_says_what_to_do_next() {
        for (status, expected) in [
            (400, "rejected"),
            (404, "rejected"),
            (422, "rejected"),
            (401, "credentials"),
            (402, "credentials"),
            (403, "credentials"),
            (429, "temporary"),
            (503, "temporary"),
            (408, "unknown"),
            (500, "unknown"),
            (502, "unknown"),
            (504, "unknown"),
        ] {
            assert_eq!(kind(status), expected, "status {}", status);
        }
    }

    #[test]
    fn the_wait_is_read_in_seconds_and_capped() {
        let wait = |value: &str| {
            let mut headers = HeaderMap::new();
            headers.insert(RETRY_AFTER, value.parse().unwrap());
            retry_after(&headers)
        };
        assert_eq!(wait("120"), Some(Duration::from_secs(120)));
        assert_eq!(wait("99999999999"), Some(Duration::from_secs(LONGEST_RETRY_AFTER_SECS)));
        assert_eq!(wait("Wed, 21 Oct 2026 07:28:00 GMT"), None);
        assert_eq!(retry_after(&HeaderMap::new()), None);
    }

    #[tokio::test]
    async fn a_provider_that_never_answers_leaves_the_outcome_unknown() {
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let failure = failure_from(silent.local_addr().unwrap().to_string()).await;
        assert!(matches!(failure, ProviderError::Unknown(_)), "{:?}", failure);
    }

    #[tokio::test]
    async fn a_provider_that_cannot_be_reached_is_temporary() {
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
        let failure = failure_from(closed).await;
        assert!(matches!(failure, ProviderError::Temporary { .. }), "{:?}", failure);
    }
}
