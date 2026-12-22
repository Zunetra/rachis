//! Signed JWTs that carry each app's own claims.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jsonwebtoken::errors::ErrorKind;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

const MIN_SECRET_BYTES: usize = 32;
const LEEWAY_SECS: u64 = 5;
const RESERVED_CLAIMS: [&str; 5] = ["iat", "exp", "iss", "aud", "typ"];

// === Errors

/// Why a token could not be signed or accepted.
#[derive(Debug, thiserror::Error)]
pub enum JwtError {
    /// The signing secret is under 32 bytes.
    #[error("a JWT secret must be at least 32 bytes")]
    ShortSecret,
    /// The app's claims are not an object, or use a name rachis sets itself.
    #[error("unusable claims: {0}")]
    Claims(String),
    /// Signing failed.
    #[error("token signing failed: {0}")]
    Sign(String),
    /// The token is genuine but too old.
    #[error("the token has expired")]
    Expired,
    /// The token is malformed, altered, or meant for something else.
    #[error("the token is not valid: {0}")]
    Invalid(String),
}

/// A bad token is the caller's 401. Everything else is a 500.
#[cfg(feature = "api")]
impl From<JwtError> for rachis_api::ApiError {
    fn from(err: JwtError) -> Self {
        return match err {
            JwtError::Expired | JwtError::Invalid(_) => rachis_api::ApiError::unauthorized_with_code(
                "Your session is no longer valid. Please sign in again.",
                rachis_api::codes::INVALID_TOKEN,
            ),
            other => rachis_api::ApiError::internal(other),
        };
    }
}

// === JwtKeys

/// Signs and verifies HS256 tokens for one app.
///
/// The app brings its own claims type. `iat`, `exp`, `iss`, `aud` and `typ` are set and
/// checked here, so claims that use those names are refused.
#[derive(Clone)]
pub struct JwtKeys {
    signing: EncodingKey,
    verifying: Vec<DecodingKey>,
    issuer: String,
    audience: String,
}

/// A token that passed every check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedToken<C> {
    /// The app's own claims.
    pub claims: C,
    /// Unix seconds when the token was signed.
    pub issued_at: u64,
    /// Unix seconds when the token expires.
    pub expires_at: u64,
}

impl JwtKeys {
    /// Keys for tokens issued by `issuer` for `audience`. The secret must be at least 32 bytes.
    pub fn new(secret: &str, issuer: impl Into<String>, audience: impl Into<String>) -> Result<Self, JwtError> {
        check_secret(secret)?;
        return Ok(JwtKeys {
            signing: EncodingKey::from_secret(secret.as_bytes()),
            verifying: vec![DecodingKey::from_secret(secret.as_bytes())],
            issuer: issuer.into(),
            audience: audience.into(),
        });
    }

    /// Also accepts tokens signed with an older secret, but never signs with it.
    ///
    /// Keep it for as long as the longest-lived token, then remove it.
    pub fn with_previous_secret(mut self, secret: &str) -> Result<Self, JwtError> {
        check_secret(secret)?;
        self.verifying.push(DecodingKey::from_secret(secret.as_bytes()));
        return Ok(self);
    }

    /// Signs `claims` for `ttl`.
    ///
    /// `token_type` names what the token is for, such as `access` or `gate`, and
    /// [`verify`](JwtKeys::verify) must be given the same one.
    pub fn sign<C: Serialize>(&self, token_type: &str, claims: &C, ttl: Duration) -> Result<String, JwtError> {
        return self.sign_at(token_type, claims, ttl, unix_now());
    }

    fn sign_at<C: Serialize>(&self, token_type: &str, claims: &C, ttl: Duration, now: u64) -> Result<String, JwtError> {
        let value = serde_json::to_value(claims).map_err(|err| JwtError::Claims(err.to_string()))?;
        let Value::Object(mut payload) = value else {
            return Err(JwtError::Claims("claims must be a struct or a map".to_string()));
        };
        if let Some(name) = RESERVED_CLAIMS.iter().find(|name| payload.contains_key(**name)) {
            return Err(JwtError::Claims(format!("`{}` is set by rachis", name)));
        }
        payload.insert("iat".to_string(), now.into());
        payload.insert("exp".to_string(), now.saturating_add(ttl.as_secs()).into());
        payload.insert("iss".to_string(), self.issuer.clone().into());
        payload.insert("aud".to_string(), self.audience.clone().into());
        payload.insert("typ".to_string(), token_type.into());

        return encode(&Header::new(Algorithm::HS256), &payload, &self.signing)
            .map_err(|err| JwtError::Sign(err.to_string()));
    }

    /// Checks the signature, expiry, issuer, audience and type, then returns the claims.
    pub fn verify<C: DeserializeOwned>(&self, token_type: &str, token: &str) -> Result<VerifiedToken<C>, JwtError> {
        return self.verify_with(token_type, token, true);
    }

    /// [`verify`](JwtKeys::verify) without the expiry check, for looking up an offline session.
    ///
    /// The caller must have its own limit on how old a session may be, and compare it with `expires_at`.
    pub fn verify_ignoring_expiry<C: DeserializeOwned>(
        &self,
        token_type: &str,
        token: &str,
    ) -> Result<VerifiedToken<C>, JwtError> {
        return self.verify_with(token_type, token, false);
    }

    fn verify_with<C: DeserializeOwned>(
        &self,
        token_type: &str,
        token: &str,
        check_expiry: bool,
    ) -> Result<VerifiedToken<C>, JwtError> {
        let mut payload = self.decode_payload(token, check_expiry)?;
        if payload.get("typ").and_then(Value::as_str) != Some(token_type) {
            return Err(JwtError::Invalid("wrong token type".to_string()));
        }
        let issued_at = take_seconds(&mut payload, "iat")?;
        let expires_at = take_seconds(&mut payload, "exp")?;
        for name in RESERVED_CLAIMS {
            payload.remove(name);
        }
        let claims =
            serde_json::from_value(Value::Object(payload)).map_err(|err| JwtError::Invalid(err.to_string()))?;
        return Ok(VerifiedToken { claims, issued_at, expires_at });
    }

    // Only a signature mismatch moves on to the next secret; any other failure is final.
    fn decode_payload(&self, token: &str, check_expiry: bool) -> Result<Map<String, Value>, JwtError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[&self.issuer]);
        validation.set_audience(&[&self.audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);
        validation.leeway = LEEWAY_SECS;
        validation.validate_exp = check_expiry;

        for key in &self.verifying {
            match decode::<Map<String, Value>>(token, key, &validation) {
                Ok(data) => return Ok(data.claims),
                Err(err) => match err.kind() {
                    ErrorKind::InvalidSignature => {}
                    ErrorKind::ExpiredSignature => return Err(JwtError::Expired),
                    _ => return Err(JwtError::Invalid(err.to_string())),
                },
            }
        }
        return Err(JwtError::Invalid("the signature does not match".to_string()));
    }
}

// === Helpers

fn check_secret(secret: &str) -> Result<(), JwtError> {
    if secret.len() < MIN_SECRET_BYTES {
        return Err(JwtError::ShortSecret);
    }
    return Ok(());
}

fn take_seconds(payload: &mut Map<String, Value>, name: &str) -> Result<u64, JwtError> {
    return payload
        .remove(name)
        .and_then(|value| value.as_u64())
        .ok_or_else(|| JwtError::Invalid(format!("`{}` is missing", name)));
}

fn unix_now() -> u64 {
    return SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Session {
        sub: String,
        station: Option<u32>,
    }

    const SECRET: &str = "a-signing-secret-of-at-least-32-bytes";
    const OTHER_SECRET: &str = "another-secret-that-is-also-32-bytes-long";
    const TTL: Duration = Duration::from_secs(900);

    fn keys(secret: &str) -> JwtKeys {
        return JwtKeys::new(secret, "ofin", "ofin-api").unwrap();
    }

    fn session() -> Session {
        return Session { sub: "officer-1".into(), station: Some(7) };
    }

    #[test]
    fn custom_claims_round_trip() {
        let token = keys(SECRET).sign("access", &session(), TTL).unwrap();
        let verified = keys(SECRET).verify::<Session>("access", &token).unwrap();
        assert_eq!(verified.claims, session());
        assert_eq!(verified.expires_at - verified.issued_at, 900);
    }

    #[test]
    fn an_expired_token_is_refused_unless_expiry_is_ignored() {
        let keys = keys(SECRET);
        let token = keys.sign_at("access", &session(), TTL, unix_now() - 3600).unwrap();
        assert!(matches!(keys.verify::<Session>("access", &token), Err(JwtError::Expired)));
        assert_eq!(keys.verify_ignoring_expiry::<Session>("access", &token).unwrap().claims, session());
        assert!(matches!(keys.verify_ignoring_expiry::<Session>("gate", &token), Err(JwtError::Invalid(_))));
    }

    #[test]
    fn another_type_issuer_audience_or_secret_is_refused() {
        let token = keys(SECRET).sign("access", &session(), TTL).unwrap();
        let refused = [
            keys(SECRET).verify::<Session>("gate", &token),
            keys(OTHER_SECRET).verify::<Session>("access", &token),
            JwtKeys::new(SECRET, "amanu", "ofin-api").unwrap().verify::<Session>("access", &token),
            JwtKeys::new(SECRET, "ofin", "other-api").unwrap().verify::<Session>("access", &token),
            keys(SECRET).verify::<Session>("access", &token[..token.len() - 4]),
            keys(SECRET).verify::<Session>("access", "junk"),
        ];
        for result in refused {
            assert!(matches!(result, Err(JwtError::Invalid(_))), "{:?}", result);
        }
    }

    #[test]
    fn a_previous_secret_verifies_but_never_signs() {
        let old_token = keys(OTHER_SECRET).sign("access", &session(), TTL).unwrap();
        let rotated = keys(SECRET).with_previous_secret(OTHER_SECRET).unwrap();
        assert!(rotated.verify::<Session>("access", &old_token).is_ok());

        let new_token = rotated.sign("access", &session(), TTL).unwrap();
        assert!(keys(SECRET).verify::<Session>("access", &new_token).is_ok());
        assert!(keys(OTHER_SECRET).verify::<Session>("access", &new_token).is_err());
    }

    #[test]
    fn short_secrets_and_reserved_claims_are_refused() {
        assert!(matches!(JwtKeys::new("short", "ofin", "ofin-api"), Err(JwtError::ShortSecret)));
        assert!(matches!(keys(SECRET).with_previous_secret("short"), Err(JwtError::ShortSecret)));

        let reserved = serde_json::json!({ "sub": "officer-1", "exp": 1 });
        assert!(matches!(keys(SECRET).sign("access", &reserved, TTL), Err(JwtError::Claims(_))));
        assert!(matches!(keys(SECRET).sign("access", &"text", TTL), Err(JwtError::Claims(_))));
    }

    #[cfg(feature = "api")]
    #[test]
    fn a_bad_token_is_a_401_and_a_bad_setup_is_a_500() {
        assert_eq!(rachis_api::ApiError::from(JwtError::Expired).status_code(), 401);
        assert_eq!(rachis_api::ApiError::from(JwtError::Invalid("x".into())).status_code(), 401);
        assert_eq!(rachis_api::ApiError::from(JwtError::ShortSecret).status_code(), 500);
    }
}
