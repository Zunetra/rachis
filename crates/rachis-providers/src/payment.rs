//! Payment transport.

// === PaymentProvider

/// Starts checkouts and verifies the provider's webhooks.
#[async_trait::async_trait]
pub trait PaymentProvider: Send + Sync {
    /// Creates a checkout for `amount_minor` (kobo, cents) and returns where to send the payer.
    async fn initiate(
        &self,
        reference: &str,
        amount_minor: i64,
        currency: &str,
        email: &str,
    ) -> Result<PaymentInit, PaymentError>;

    /// Whether `signature`, the raw signature header, matches the exact unparsed `body`.
    fn verify_webhook_signature(&self, body: &[u8], signature: &str) -> bool;
}

/// A started checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentInit {
    /// Where to send the payer.
    pub authorization_url: String,
    /// The provider's handle for this checkout.
    pub access_code: String,
    /// The reference the checkout was created with.
    pub reference: String,
}

/// The payment provider failed.
#[derive(Debug, thiserror::Error)]
#[error("payment provider failed: {0}")]
pub struct PaymentError(pub String);

// === LogPaymentProvider

/// Fabricates a checkout URL instead of calling out, and accepts every webhook signature.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogPaymentProvider;

#[async_trait::async_trait]
impl PaymentProvider for LogPaymentProvider {
    async fn initiate(
        &self,
        reference: &str,
        amount_minor: i64,
        currency: &str,
        email: &str,
    ) -> Result<PaymentInit, PaymentError> {
        tracing::info!(reference, amount_minor, currency, email, "LogPaymentProvider: no real checkout created");
        return Ok(PaymentInit {
            authorization_url: format!("https://payment.test/pay/{}", reference),
            access_code: "log-only".to_string(),
            reference: reference.to_string(),
        });
    }

    fn verify_webhook_signature(&self, _body: &[u8], _signature: &str) -> bool {
        return true;
    }
}

// === PaystackProvider

#[cfg(feature = "paystack")]
pub use paystack::PaystackProvider;

#[cfg(feature = "paystack")]
mod paystack {
    use hmac::{Hmac, Mac};
    use sha2::Sha512;

    use super::{PaymentError, PaymentInit, PaymentProvider};

    const INITIALIZE_ENDPOINT: &str = "https://api.paystack.co/transaction/initialize";

    #[derive(serde::Deserialize)]
    struct InitializeResponse {
        status: bool,
        message: String,
        data: Option<InitializeData>,
    }

    #[derive(serde::Deserialize)]
    struct InitializeData {
        authorization_url: String,
        access_code: String,
        reference: String,
    }

    /// Paystack. Webhooks arrive with the signature in `x-paystack-signature`.
    #[derive(Debug, Clone)]
    pub struct PaystackProvider {
        secret_key: String,
        client: reqwest::Client,
    }

    impl PaystackProvider {
        /// The secret key both calls the API and signs webhooks; there is no separate webhook secret.
        pub fn new(secret_key: String) -> Self {
            return PaystackProvider { secret_key, client: reqwest::Client::new() };
        }
    }

    #[async_trait::async_trait]
    impl PaymentProvider for PaystackProvider {
        async fn initiate(
            &self,
            reference: &str,
            amount_minor: i64,
            currency: &str,
            email: &str,
        ) -> Result<PaymentInit, PaymentError> {
            let response = self
                .client
                .post(INITIALIZE_ENDPOINT)
                .bearer_auth(&self.secret_key)
                .json(&serde_json::json!({
                    "email": email,
                    "amount": amount_minor,
                    "currency": currency,
                    "reference": reference,
                }))
                .send()
                .await
                .map_err(|err| PaymentError(format!("request failed: {}", err)))?;

            if !response.status().is_success() {
                return Err(PaymentError(format!("paystack returned HTTP {}", response.status())));
            }

            let parsed: InitializeResponse =
                response.json().await.map_err(|err| PaymentError(format!("could not decode response: {}", err)))?;
            if !parsed.status {
                return Err(PaymentError(parsed.message));
            }
            let data = parsed.data.ok_or_else(|| PaymentError("paystack response had no data".to_string()))?;

            return Ok(PaymentInit {
                authorization_url: data.authorization_url,
                access_code: data.access_code,
                reference: data.reference,
            });
        }

        // HMAC-SHA512 of the raw body; `verify_slice` compares in constant time.
        fn verify_webhook_signature(&self, body: &[u8], signature: &str) -> bool {
            let Some(signature_bytes) = decode_hex(signature) else {
                return false;
            };
            let Ok(mut mac) = Hmac::<Sha512>::new_from_slice(self.secret_key.as_bytes()) else {
                return false;
            };
            mac.update(body);
            return mac.verify_slice(&signature_bytes).is_ok();
        }
    }

    fn decode_hex(input: &str) -> Option<Vec<u8>> {
        if !input.len().is_multiple_of(2) {
            return None;
        }
        let mut out = Vec::with_capacity(input.len() / 2);
        for chunk in input.as_bytes().chunks(2) {
            let hi = (chunk[0] as char).to_digit(16)?;
            let lo = (chunk[1] as char).to_digit(16)?;
            out.push(((hi << 4) | lo) as u8);
        }
        return Some(out);
    }

    #[cfg(test)]
    mod tests {
        use hmac::{Hmac, Mac};
        use sha2::Sha512;

        use super::super::PaymentProvider;
        use super::PaystackProvider;

        fn sign(secret: &str, body: &[u8]) -> String {
            let mut mac = Hmac::<Sha512>::new_from_slice(secret.as_bytes()).unwrap();
            mac.update(body);
            return mac.finalize().into_bytes().iter().map(|b| format!("{:02x}", b)).collect();
        }

        #[test]
        fn a_correct_signature_verifies() {
            let provider = PaystackProvider::new("sk_test_x".into());
            let body = br#"{"event":"charge.success"}"#;
            assert!(provider.verify_webhook_signature(body, &sign("sk_test_x", body)));
        }

        #[test]
        fn a_wrong_key_tampered_body_or_junk_signature_fails() {
            let provider = PaystackProvider::new("sk_test_x".into());
            let body = br#"{"event":"charge.success"}"#;
            assert!(!provider.verify_webhook_signature(body, &sign("sk_other", body)));
            assert!(!provider.verify_webhook_signature(br#"{"event":"forged"}"#, &sign("sk_test_x", body)));
            assert!(!provider.verify_webhook_signature(body, "zz"));
            assert!(!provider.verify_webhook_signature(body, "abc"));
        }
    }
}
