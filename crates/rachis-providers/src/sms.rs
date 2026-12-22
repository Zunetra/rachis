//! SMS transport.

use crate::SendReceipt;

// === NotificationProvider

/// Sends an SMS.
#[async_trait::async_trait]
pub trait NotificationProvider: Send + Sync {
    /// Sends `message` to `to_phone`.
    async fn send_sms(&self, to_phone: &str, message: &str) -> Result<SendReceipt, NotificationError>;
}

/// The SMS could not be sent.
#[derive(Debug, thiserror::Error)]
#[error("notification provider failed: {0}")]
pub struct NotificationError(pub String);

// === LogNotificationProvider

/// Logs instead of sending. Never use in production: messages often hold OTP codes.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogNotificationProvider;

#[async_trait::async_trait]
impl NotificationProvider for LogNotificationProvider {
    async fn send_sms(&self, to_phone: &str, message: &str) -> Result<SendReceipt, NotificationError> {
        tracing::info!(to_phone, message, "LogNotificationProvider: SMS not sent, logged instead");
        return Ok(SendReceipt::default());
    }
}

// === TermiiProvider

#[cfg(feature = "termii")]
pub use termii::TermiiProvider;

#[cfg(feature = "termii")]
mod termii {
    use super::{NotificationError, NotificationProvider, SendReceipt};

    const SEND_ENDPOINT: &str = "https://api.ng.termii.com/api/sms/send";

    #[derive(serde::Deserialize)]
    struct TermiiResponse {
        message_id: Option<String>,
        message: Option<String>,
    }

    /// Termii, for Nigerian numbers.
    #[derive(Debug, Clone)]
    pub struct TermiiProvider {
        api_key: String,
        sender_id: String,
        channel: String,
        client: reqwest::Client,
    }

    impl TermiiProvider {
        /// `channel` is usually `dnd`: `generic` silently skips numbers on Nigeria's DND list.
        pub fn new(api_key: String, sender_id: String, channel: String) -> Self {
            return TermiiProvider { api_key, sender_id, channel, client: reqwest::Client::new() };
        }
    }

    #[async_trait::async_trait]
    impl NotificationProvider for TermiiProvider {
        async fn send_sms(&self, to_phone: &str, message: &str) -> Result<SendReceipt, NotificationError> {
            let response = self
                .client
                .post(SEND_ENDPOINT)
                .json(&serde_json::json!({
                    "to": to_international(to_phone),
                    "from": self.sender_id,
                    "sms": message,
                    "type": "plain",
                    "channel": self.channel,
                    "api_key": self.api_key,
                }))
                .send()
                .await
                .map_err(|err| NotificationError(format!("Request to Termii failed: {}", err)))?;

            let status = response.status();
            if !status.is_success() {
                let detail = response.text().await.unwrap_or_else(|_| "<no body>".to_string());
                return Err(NotificationError(format!("Termii returned HTTP {}: {}", status, detail)));
            }

            let parsed: TermiiResponse = response
                .json()
                .await
                .map_err(|err| NotificationError(format!("Could not decode Termii's response: {}", err)))?;
            if parsed.message_id.is_none() {
                return Err(NotificationError(
                    parsed.message.unwrap_or_else(|| "Termii did not return a message_id".to_string()),
                ));
            }
            return Ok(SendReceipt { provider_id: parsed.message_id });
        }
    }

    /// Termii only accepts `234...` with no `+`, so local Nigerian formats are converted.
    ///
    /// Anything not recognisably Nigerian passes through: a clear rejection beats a wrong recipient.
    pub(super) fn to_international(phone: &str) -> String {
        let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();

        if digits.starts_with("234") {
            return digits;
        }
        // 11 digits starting 0, the local way of writing it.
        if digits.len() == 11 && digits.starts_with('0') {
            return format!("234{}", &digits[1..]);
        }
        // 10 digits, the same number without the trunk 0.
        if digits.len() == 10 && digits.starts_with(['7', '8', '9']) {
            return format!("234{}", digits);
        }
        return phone.to_string();
    }

    #[cfg(test)]
    mod tests {
        use super::to_international;

        #[test]
        fn every_local_nigerian_format_becomes_dialable() {
            for input in ["08012345678", "8012345678", "2348012345678", "+2348012345678"] {
                assert_eq!(to_international(input), "2348012345678", "input {:?}", input);
            }
        }

        #[test]
        fn punctuation_is_ignored() {
            assert_eq!(to_international("+234 801 234 5678"), "2348012345678");
            assert_eq!(to_international("0801-234-5678"), "2348012345678");
        }

        #[test]
        fn an_unrecognisable_number_is_left_alone() {
            assert_eq!(to_international("+1 415 555 0100"), "+1 415 555 0100");
            assert_eq!(to_international("not a number"), "not a number");
        }
    }
}
