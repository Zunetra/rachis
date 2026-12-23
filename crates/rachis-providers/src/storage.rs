//! File storage transport.

use std::collections::HashMap;
use std::sync::Mutex;

// === StorageProvider

/// The `Cache-Control` value for public files, which browsers may keep for a year without asking again.
///
/// Save a changed file under a new key, because a copy that is already cached is never refreshed.
pub const PUBLIC_CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

/// Stores files and hands out short-lived download links, or lasting ones for public files.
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

    /// Stores `bytes` where anyone with the address can read them, at [`public_url`](StorageProvider::public_url).
    ///
    /// Public files are kept apart from private ones: `get`, `delete` and `presigned_url` never see them.
    /// The default refuses with [`StorageError::PublicFilesOff`].
    async fn put_public(&self, _key: &str, _bytes: Vec<u8>, _content_type: &str) -> Result<(), StorageError> {
        return Err(StorageError::PublicFilesOff);
    }

    /// Removes a public file. A missing file is a success. Copies already cached stay until they expire.
    async fn delete_public(&self, _key: &str) -> Result<(), StorageError> {
        return Err(StorageError::PublicFilesOff);
    }

    /// The lasting address of a public file. It does not check that the file exists.
    fn public_url(&self, _key: &str) -> Result<String, StorageError> {
        return Err(StorageError::PublicFilesOff);
    }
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
#[non_exhaustive]
pub enum StorageError {
    /// Nothing is stored under this key.
    #[error("no stored file at {0}")]
    NotFound(String),
    /// The key is empty, absolute, contains `..` or uses a character that is unsafe on some disk.
    #[error("invalid storage key {0:?}")]
    InvalidKey(String),
    /// This provider was set up without a place for public files.
    #[error("public files are not set up")]
    PublicFilesOff,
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

fn join_public_url(base_url: &str, key: &str) -> Result<String, StorageError> {
    validate_key(key)?;
    return Ok(format!("{}/{}", base_url.trim_end_matches('/'), percent_encode(key, true)));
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
    public_uploads: Mutex<HashMap<String, Vec<u8>>>,
}

impl LogStorageProvider {
    /// The bytes stored under `key`, for assertions in tests.
    pub fn stored(&self, key: &str) -> Option<Vec<u8>> {
        return self.uploads.lock().ok().and_then(|uploads| uploads.get(key).cloned());
    }

    /// The public bytes stored under `key`, for assertions in tests.
    pub fn stored_public(&self, key: &str) -> Option<Vec<u8>> {
        return self.public_uploads.lock().ok().and_then(|uploads| uploads.get(key).cloned());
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

    async fn put_public(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        tracing::info!(key, content_type, size = bytes.len(), "LogStorageProvider: no real public upload performed");
        self.public_uploads.lock().map_err(|_| lock_poisoned())?.insert(key.to_string(), bytes);
        return Ok(());
    }

    async fn delete_public(&self, key: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        self.public_uploads.lock().map_err(|_| lock_poisoned())?.remove(key);
        return Ok(());
    }

    fn public_url(&self, key: &str) -> Result<String, StorageError> {
        return join_public_url("https://storage.test/public", key);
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

    use super::{
        ContentDisposition, PUBLIC_CACHE_CONTROL, StorageError, StorageProvider, join_public_url, validate_key,
    };

    const PRESIGNED_URL_TTL: Duration = Duration::from_secs(300);

    /// Cloudflare R2 through its S3-compatible API. Links last five minutes.
    #[derive(Debug, Clone)]
    pub struct R2Provider {
        client: Client,
        bucket: String,
        public: Option<PublicBucket>,
    }

    #[derive(Debug, Clone)]
    struct PublicBucket {
        name: String,
        base_url: String,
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
            return R2Provider { client: Client::from_conf(config), bucket, public: None };
        }

        /// Turns on public files, kept in their own bucket and served from `base_url`.
        ///
        /// R2 makes a whole bucket public, never one file, so the private bucket is refused here.
        /// `base_url` is the domain connected to the public bucket, such as `https://files.example.com`.
        /// Use your own domain, because Cloudflare does not cache its `r2.dev` addresses.
        pub fn with_public_bucket(
            mut self,
            bucket: impl Into<String>,
            base_url: impl Into<String>,
        ) -> Result<Self, StorageError> {
            let name = bucket.into();
            if name == self.bucket {
                return Err(StorageError::Provider("public files need a bucket of their own".to_string()));
            }
            self.public = Some(PublicBucket { name, base_url: base_url.into() });
            return Ok(self);
        }

        fn public_bucket(&self) -> Result<&PublicBucket, StorageError> {
            return self.public.as_ref().ok_or(StorageError::PublicFilesOff);
        }

        // S3 answers success for a missing key, so nothing extra is needed for it.
        async fn delete_from(&self, bucket: &str, key: &str) -> Result<(), StorageError> {
            validate_key(key)?;
            self.client
                .delete_object()
                .bucket(bucket)
                .key(key)
                .send()
                .await
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(());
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

        async fn delete(&self, key: &str) -> Result<(), StorageError> {
            return self.delete_from(&self.bucket, key).await;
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

        async fn put_public(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), StorageError> {
            let public = self.public_bucket()?;
            validate_key(key)?;
            self.client
                .put_object()
                .bucket(&public.name)
                .key(key)
                .content_type(content_type)
                .cache_control(PUBLIC_CACHE_CONTROL)
                .body(ByteStream::from(bytes))
                .send()
                .await
                .map_err(|err| StorageError::Provider(err.to_string()))?;
            return Ok(());
        }

        async fn delete_public(&self, key: &str) -> Result<(), StorageError> {
            return self.delete_from(&self.public_bucket()?.name, key).await;
        }

        fn public_url(&self, key: &str) -> Result<String, StorageError> {
            return join_public_url(&self.public_bucket()?.base_url, key);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn provider() -> R2Provider {
            return R2Provider::new("account", "private".into(), "key".into(), "secret".into());
        }

        #[test]
        fn the_private_bucket_can_never_be_the_public_one() {
            assert!(provider().with_public_bucket("private", "https://files.example.com").is_err());
        }

        #[test]
        fn public_addresses_need_a_public_bucket() {
            assert!(matches!(provider().public_url("a.jpg"), Err(StorageError::PublicFilesOff)));
            let files = provider().with_public_bucket("public", "https://files.example.com/").unwrap();
            assert_eq!(files.public_url("shoes/red 1.jpg").unwrap(), "https://files.example.com/shoes/red%201.jpg");
            assert!(matches!(files.public_url("../a.jpg"), Err(StorageError::InvalidKey(_))));
        }
    }
}
