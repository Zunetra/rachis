//! File storage transport.

use std::collections::HashMap;
use std::sync::Mutex;

// === StorageProvider

/// Stores files and hands out short-lived download links.
///
/// Keys are relative paths such as `cases/42/scan.jpg`. Every provider refuses the same
/// unsafe ones with [`StorageError::InvalidKey`], so a key that works in development works everywhere.
#[async_trait::async_trait]
pub trait StorageProvider: Send + Sync {
    /// Stores `bytes` under `key`, replacing any file already there.
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError>;

    /// Reads a stored file back.
    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError>;

    /// Removes a file. A missing file is a success, so a cleanup that failed halfway can run again.
    async fn delete(&self, key: &str) -> Result<(), StorageError>;

    /// A short-lived URL for `key`, shown in the browser or downloaded depending on `disposition`.
    async fn presigned_url(
        &self,
        key: &str,
        disposition: ContentDisposition,
        original_filename: &str,
    ) -> Result<String, StorageError>;
}

/// Whether a link previews the file or downloads it. Same bytes, different header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentDisposition {
    /// Shown in the browser.
    Inline,
    /// Saved as a file.
    Attachment,
}

impl ContentDisposition {
    /// The value's name in the header: `inline` or `attachment`.
    pub fn as_str(self) -> &'static str {
        return match self {
            ContentDisposition::Inline => "inline",
            ContentDisposition::Attachment => "attachment",
        };
    }

    /// The `Content-Disposition` header value, without the quotes, backslashes and control
    /// characters that could break out of the filename.
    ///
    /// Headers are ASCII, so a name such as `Ṣadé.pdf` is also sent in its encoded form.
    pub fn header_value(self, filename: &str) -> String {
        let clean: String = filename.chars().filter(|c| !matches!(c, '"' | '\\') && !c.is_control()).collect();
        if clean.is_ascii() {
            return format!("{}; filename=\"{}\"", self.as_str(), clean);
        }
        let fallback: String = clean.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
        return format!(
            "{}; filename=\"{}\"; filename*=UTF-8''{}",
            self.as_str(),
            fallback,
            percent_encode(&clean, false)
        );
    }
}

/// Why a storage call failed.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// Nothing is stored under this key.
    #[error("no stored file at {0}")]
    NotFound(String),
    /// The key is empty, absolute, contains `..` or uses a character that is unsafe on some disk.
    #[error("invalid storage key {0:?}")]
    InvalidKey(String),
    /// The provider itself failed.
    #[error("storage provider failed: {0}")]
    Provider(String),
}

// === Keys

// Backslashes and colons are refused because Windows reads them as separators and drives.
fn validate_key(key: &str) -> Result<(), StorageError> {
    let safe_characters = !key.chars().any(|c| matches!(c, '\\' | ':') || c.is_control());
    let safe_segments = key.split('/').all(|segment| !matches!(segment, "" | "." | ".."));
    if safe_characters && safe_segments {
        return Ok(());
    }
    return Err(StorageError::InvalidKey(key.to_string()));
}

fn percent_encode(text: &str, keep_slashes: bool) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        let unreserved = byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');
        if unreserved || (keep_slashes && byte == b'/') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{:02X}", byte));
        }
    }
    return encoded;
}

// === LogStorageProvider

/// Keeps uploads in memory and fabricates URLs that are not meant to be opened.
#[derive(Debug, Default)]
pub struct LogStorageProvider {
    uploads: Mutex<HashMap<String, Vec<u8>>>,
}

impl LogStorageProvider {
    /// The bytes stored under `key`, for assertions in tests.
    pub fn stored(&self, key: &str) -> Option<Vec<u8>> {
        return self.uploads.lock().ok().and_then(|uploads| uploads.get(key).cloned());
    }
}

#[async_trait::async_trait]
impl StorageProvider for LogStorageProvider {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        tracing::info!(key, content_type, size = bytes.len(), "LogStorageProvider: no real upload performed");
        self.uploads.lock().map_err(|_| lock_poisoned())?.insert(key.to_string(), bytes);
        return Ok(());
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        validate_key(key)?;
        let uploads = self.uploads.lock().map_err(|_| lock_poisoned())?;
        return uploads.get(key).cloned().ok_or_else(|| StorageError::NotFound(key.to_string()));
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        self.uploads.lock().map_err(|_| lock_poisoned())?.remove(key);
        return Ok(());
    }

    async fn presigned_url(
        &self,
        key: &str,
        disposition: ContentDisposition,
        _original_filename: &str,
    ) -> Result<String, StorageError> {
        validate_key(key)?;
        let kind = match disposition {
            ContentDisposition::Inline => "preview",
            ContentDisposition::Attachment => "download",
        };
        return Ok(format!("https://storage.test/{}/{}", kind, key));
    }
}

fn lock_poisoned() -> StorageError {
    return StorageError::Provider("lock poisoned".to_string());
}

// === LocalStorageProvider

#[cfg(feature = "local")]
mod local;
#[cfg(feature = "local")]
pub use local::{LinkError, LinkQuery, LocalStorageProvider};

// === R2Provider

#[cfg(feature = "r2")]
pub use r2::R2Provider;

#[cfg(feature = "r2")]
mod r2 {
    use std::time::Duration;

    use aws_sdk_s3::Client;
    use aws_sdk_s3::config::{BehaviorVersion, Credentials, Region};
    use aws_sdk_s3::presigning::PresigningConfig;
    use aws_sdk_s3::primitives::ByteStream;

    use super::{ContentDisposition, StorageError, StorageProvider, validate_key};

    const PRESIGNED_URL_TTL: Duration = Duration::from_secs(300);

    /// Cloudflare R2 through its S3-compatible API. Links last five minutes.
    #[derive(Debug, Clone)]
    pub struct R2Provider {
        client: Client,
        bucket: String,
    }

    impl R2Provider {
        /// Points at `https://{account_id}.r2.cloudflarestorage.com`; no AWS account involved.
        pub fn new(account_id: &str, bucket: String, access_key_id: String, secret_access_key: String) -> Self {
            let credentials = Credentials::new(access_key_id, secret_access_key, None, None, "r2");
            let config = aws_sdk_s3::Config::builder()
                .behavior_version(BehaviorVersion::latest())
                .region(Region::new("auto"))
                .endpoint_url(format!("https://{}.r2.cloudflarestorage.com", account_id))
                .credentials_provider(credentials)
                .build();
            return R2Provider { client: Client::from_conf(config), bucket };
        }
    }

    #[async_trait::async_trait]
    impl StorageProvider for R2Provider {
        async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError> {
            validate_key(key)?;
            self.client
                .put_object()
                .bucket(&self.bucket)
                .key(key)
                .content_type(content_type)
                .body(ByteStream::from(bytes))
                .send()
                .await
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(());
        }

        async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
            validate_key(key)?;
            let object = self.client.get_object().bucket(&self.bucket).key(key).send().await.map_err(|err| {
                if err.as_service_error().is_some_and(|service| service.is_no_such_key()) {
                    return StorageError::NotFound(key.to_string());
                }
                return StorageError::Provider(err.to_string());
            })?;
            let bytes = object.body.collect().await.map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(bytes.into_bytes().to_vec());
        }

        // S3 answers success for a missing key, so nothing extra is needed for it.
        async fn delete(&self, key: &str) -> Result<(), StorageError> {
            validate_key(key)?;
            self.client
                .delete_object()
                .bucket(&self.bucket)
                .key(key)
                .send()
                .await
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(());
        }

        async fn presigned_url(
            &self,
            key: &str,
            disposition: ContentDisposition,
            original_filename: &str,
        ) -> Result<String, StorageError> {
            validate_key(key)?;
            let presigning = PresigningConfig::expires_in(PRESIGNED_URL_TTL)
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            let presigned = self
                .client
                .get_object()
                .bucket(&self.bucket)
                .key(key)
                .response_content_disposition(disposition.header_value(original_filename))
                .presigned(presigning)
                .await
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(presigned.uri().to_string());
        }
    }
}
