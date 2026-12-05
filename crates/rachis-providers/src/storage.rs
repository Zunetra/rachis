//! File storage transport.

use std::collections::HashMap;
use std::sync::Mutex;

// === StorageProvider

/// Stores files and hands out short-lived download links.
#[async_trait::async_trait]
pub trait StorageProvider: Send + Sync {
    /// Stores `bytes` under `key`.
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError>;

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
    /// The `Content-Disposition` header value, with quotes stripped from the filename.
    pub fn header_value(self, filename: &str) -> String {
        let kind = match self {
            ContentDisposition::Inline => "inline",
            ContentDisposition::Attachment => "attachment",
        };
        return format!("{}; filename=\"{}\"", kind, filename.replace('"', ""));
    }
}

/// The storage provider failed.
#[derive(Debug, thiserror::Error)]
#[error("storage provider failed: {0}")]
pub struct StorageError(pub String);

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
        tracing::info!(key, content_type, size = bytes.len(), "LogStorageProvider: no real upload performed");
        self.uploads.lock().map_err(|_| StorageError("lock poisoned".to_string()))?.insert(key.to_string(), bytes);
        return Ok(());
    }

    async fn presigned_url(
        &self,
        key: &str,
        disposition: ContentDisposition,
        _original_filename: &str,
    ) -> Result<String, StorageError> {
        let kind = match disposition {
            ContentDisposition::Inline => "preview",
            ContentDisposition::Attachment => "download",
        };
        return Ok(format!("https://storage.test/{}/{}", kind, key));
    }
}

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

    use super::{ContentDisposition, StorageError, StorageProvider};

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
            self.client
                .put_object()
                .bucket(&self.bucket)
                .key(key)
                .content_type(content_type)
                .body(ByteStream::from(bytes))
                .send()
                .await
                .map_err(|err| StorageError(err.to_string()))?;
            return Ok(());
        }

        async fn presigned_url(
            &self,
            key: &str,
            disposition: ContentDisposition,
            original_filename: &str,
        ) -> Result<String, StorageError> {
            let presigning =
                PresigningConfig::expires_in(PRESIGNED_URL_TTL).map_err(|err| StorageError(err.to_string()))?;
            let presigned = self
                .client
                .get_object()
                .bucket(&self.bucket)
                .key(key)
                .response_content_disposition(disposition.header_value(original_filename))
                .presigned(presigning)
                .await
                .map_err(|err| StorageError(err.to_string()))?;
            return Ok(presigned.uri().to_string());
        }
    }
}
