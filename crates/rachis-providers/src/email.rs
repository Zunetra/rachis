//! Email transport.

use crate::SendReceipt;

// === EmailProvider

/// Sends a plain-text email.
#[async_trait::async_trait]
pub trait EmailProvider: Send + Sync {
    /// Sends `body` to `to`.
    async fn send(&self, to: &str, subject: &str, body: &str) -> Result<SendReceipt, EmailError>;
}

/// The email could not be sent.
#[derive(Debug, thiserror::Error)]
#[error("email send failed: {0}")]
pub struct EmailError(pub String);

// === LogEmailProvider

/// Logs instead of sending. Never use in production: bodies often hold OTP codes.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogEmailProvider;

#[async_trait::async_trait]
impl EmailProvider for LogEmailProvider {
    async fn send(&self, to: &str, subject: &str, body: &str) -> Result<SendReceipt, EmailError> {
        tracing::info!(to, subject, body, "LogEmailProvider: email not sent, logged instead");
        return Ok(SendReceipt::default());
    }
}

// === MailtrapProvider

#[cfg(feature = "mailtrap")]
pub use mailtrap::MailtrapProvider;

#[cfg(feature = "mailtrap")]
mod mailtrap {
    use uuid::Uuid;

    use super::{EmailError, EmailProvider, SendReceipt};

    const SANDBOX_ENDPOINT: &str = "https://sandbox.api.mailtrap.io/api/send";
    const LIVE_ENDPOINT: &str = "https://send.api.mailtrap.io/api/send";

    /// Mailtrap over its HTTP API.
    ///
    /// With an inbox id it uses the sandbox, which captures mail and never delivers it;
    /// without one it delivers for real through a verified sending domain.
    #[derive(Debug, Clone)]
    pub struct MailtrapProvider {
        client: reqwest::Client,
        endpoint: String,
        token: String,
        from_email: String,
        from_name: String,
        category: Option<String>,
    }

    impl MailtrapProvider {
        /// `inbox_id` present means sandbox, absent means live delivery.
        ///
        /// It is required rather than defaulted because it decides whether mail reaches real people.
        pub fn new(token: String, from_email: String, from_name: String, inbox_id: Option<&str>) -> Self {
            let endpoint = match inbox_id {
                Some(id) => format!("{}/{}", SANDBOX_ENDPOINT, id),
                None => LIVE_ENDPOINT.to_string(),
            };
            return MailtrapProvider {
                client: reqwest::Client::new(),
                endpoint,
                token,
                from_email,
                from_name,
                category: None,
            };
        }

        /// Tags every message so the Mailtrap log can be filtered by sender.
        pub fn with_category(mut self, category: impl Into<String>) -> Self {
            self.category = Some(category.into());
            return self;
        }

        /// True when this instance captures rather than delivers. Worth logging at startup.
        pub fn is_sandbox(&self) -> bool {
            return self.endpoint.starts_with(SANDBOX_ENDPOINT);
        }

        // Mailtrap adds no Message-Id and its own spam check flags that; the domain is the sender's.
        fn message_id(&self) -> String {
            let domain = self.from_email.rsplit_once('@').map(|(_, domain)| domain).unwrap_or("localhost");
            return format!("<{}@{}>", Uuid::now_v7(), domain);
        }
    }

    #[async_trait::async_trait]
    impl EmailProvider for MailtrapProvider {
        async fn send(&self, to: &str, subject: &str, body: &str) -> Result<SendReceipt, EmailError> {
            let message_id = self.message_id();
            let mut payload = serde_json::json!({
                "from": { "email": self.from_email, "name": self.from_name },
                "to": [{ "email": to }],
                "subject": subject,
                "text": body,
                "headers": { "Message-Id": message_id },
            });
            if let Some(category) = &self.category {
                payload["category"] = serde_json::Value::String(category.clone());
            }

            let response = self
                .client
                .post(&self.endpoint)
                .bearer_auth(&self.token)
                .json(&payload)
                .send()
                .await
                .map_err(|err| EmailError(format!("Request to Mailtrap failed: {}", err)))?;

            // Mailtrap's rejection bodies say exactly what is wrong, so they are kept whole.
            let status = response.status();
            if !status.is_success() {
                let detail = response.text().await.unwrap_or_else(|_| "<no body>".to_string());
                return Err(EmailError(format!("Mailtrap returned HTTP {}: {}", status, detail)));
            }

            // Mailtrap has already accepted the message, so an unreadable answer only loses tracking.
            let answer = response.json::<serde_json::Value>().await.unwrap_or_default();
            let provider_id = first_message_id(&answer);

            // The body is never logged: it is usually an OTP or reset code.
            tracing::info!(message_id, to, subject, "Email sent through Mailtrap");
            return Ok(SendReceipt { provider_id });
        }
    }

    fn first_message_id(answer: &serde_json::Value) -> Option<String> {
        return answer.get("message_ids")?.get(0)?.as_str().map(str::to_string);
    }

    #[cfg(test)]
    mod tests {
        use super::{MailtrapProvider, first_message_id};

        fn provider(inbox_id: Option<&str>) -> MailtrapProvider {
            return MailtrapProvider::new("t".into(), "no-reply@example.com".into(), "Example".into(), inbox_id);
        }

        #[test]
        fn an_inbox_id_selects_the_sandbox() {
            let sandbox = provider(Some("1234567"));
            assert!(sandbox.is_sandbox());
            assert_eq!(sandbox.endpoint, "https://sandbox.api.mailtrap.io/api/send/1234567");
        }

        #[test]
        fn the_message_id_is_read_when_there_is_one() {
            let answer = serde_json::json!({ "success": true, "message_ids": ["0c7fd939"] });
            assert_eq!(first_message_id(&answer).as_deref(), Some("0c7fd939"));
            assert_eq!(first_message_id(&serde_json::Value::Null), None);
        }

        #[test]
        fn no_inbox_id_selects_live_delivery() {
            let live = provider(None);
            assert!(!live.is_sandbox());
            assert_eq!(live.endpoint, "https://send.api.mailtrap.io/api/send");
        }

        #[test]
        fn every_message_gets_a_unique_id_on_the_sender_domain() {
            let provider = provider(None);
            let first = provider.message_id();
            assert_ne!(first, provider.message_id());
            assert!(first.starts_with('<') && first.ends_with("@example.com>"), "{}", first);
        }
    }
}
