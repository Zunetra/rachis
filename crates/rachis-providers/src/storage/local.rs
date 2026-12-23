//! Files on this machine's own disk, for apps that must work offline.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rachis_crypto::{hmac_sha256_hex, verify_hmac_sha256};
use uuid::Uuid;

use super::{ContentDisposition, StorageError, StorageProvider, join_public_url, percent_encode, validate_key};

const LINK_TTL: Duration = Duration::from_secs(300);
const MIN_LINK_SECRET_BYTES: usize = 32;

// === LocalStorageProvider

/// Stores files under one folder. Links last five minutes.
///
/// Links point at a route in the app itself, which must call
/// [`verify_link`](LocalStorageProvider::verify_link) before it serves the file.
/// The content type is not kept, so the app stores it with its own record of the file.
#[derive(Clone)]
pub struct LocalStorageProvider {
    root: PathBuf,
    link_base_url: String,
    link_secret: String,
    public: Option<PublicFolder>,
}

#[derive(Clone)]
struct PublicFolder {
    root: PathBuf,
    base_url: String,
}

impl LocalStorageProvider {
    /// Stores files under `root`, creating it when missing.
    ///
    /// `link_base_url` is the app's download route, such as `http://localhost:8080/files`.
    /// `link_secret` signs links and must be at least 32 bytes.
    pub fn new(
        root: impl AsRef<Path>,
        link_base_url: impl Into<String>,
        link_secret: impl Into<String>,
    ) -> Result<Self, StorageError> {
        let link_secret = link_secret.into();
        if link_secret.len() < MIN_LINK_SECRET_BYTES {
            return Err(StorageError::Provider(format!(
                "the link secret must be at least {} bytes",
                MIN_LINK_SECRET_BYTES
            )));
        }
        fs::create_dir_all(root.as_ref()).map_err(provider_error)?;
        let root = root.as_ref().canonicalize().map_err(provider_error)?;
        let link_base_url = link_base_url.into().trim_end_matches('/').to_string();
        return Ok(LocalStorageProvider { root, link_base_url, link_secret, public: None });
    }

    /// Turns on public files, kept in their own folder and served from `base_url`.
    ///
    /// The app serves `root` at `base_url` itself, with [`get_public`](LocalStorageProvider::get_public) or a static
    /// file route, and should send [`PUBLIC_CACHE_CONTROL`](super::PUBLIC_CACHE_CONTROL).
    /// Neither folder may be inside the other, or private files could be served by mistake.
    pub fn with_public_folder(
        mut self,
        root: impl AsRef<Path>,
        base_url: impl Into<String>,
    ) -> Result<Self, StorageError> {
        fs::create_dir_all(root.as_ref()).map_err(provider_error)?;
        let root = root.as_ref().canonicalize().map_err(provider_error)?;
        if root.starts_with(&self.root) || self.root.starts_with(&root) {
            return Err(StorageError::Provider("public files need a folder of their own".to_string()));
        }
        self.public = Some(PublicFolder { root, base_url: base_url.into() });
        return Ok(self);
    }

    /// Reads a public file back, for the route that serves them.
    pub async fn get_public(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        validate_key(key)?;
        return read_file(self.public_folder()?.root.join(key), key).await;
    }

    fn public_folder(&self) -> Result<&PublicFolder, StorageError> {
        return self.public.as_ref().ok_or(StorageError::PublicFilesOff);
    }

    /// Checks a link made by `presigned_url` and returns how the file should be shown.
    ///
    /// `key` is the decoded path after the base URL. Serve the file only when this succeeds.
    pub fn verify_link(&self, key: &str, query: &LinkQuery) -> Result<ContentDisposition, LinkError> {
        return self.verify_link_at(key, query, unix_now());
    }

    fn verify_link_at(&self, key: &str, query: &LinkQuery, now: u64) -> Result<ContentDisposition, LinkError> {
        validate_key(key).map_err(|_| LinkError::Invalid)?;
        let disposition = match query.disposition.as_str() {
            "inline" => ContentDisposition::Inline,
            "attachment" => ContentDisposition::Attachment,
            _ => return Err(LinkError::Invalid),
        };
        let message = link_message(key, query.expires, disposition, &query.filename);
        if !verify_hmac_sha256(&self.link_secret, message.as_bytes(), &query.signature) {
            return Err(LinkError::Invalid);
        }
        if now >= query.expires {
            return Err(LinkError::Expired);
        }
        return Ok(disposition);
    }

    fn link_query(&self, key: &str, disposition: ContentDisposition, filename: &str, expires: u64) -> LinkQuery {
        let message = link_message(key, expires, disposition, filename);
        return LinkQuery {
            expires,
            disposition: disposition.as_str().to_string(),
            filename: filename.to_string(),
            signature: hmac_sha256_hex(&self.link_secret, message.as_bytes()),
        };
    }

    fn path_for(&self, key: &str) -> Result<PathBuf, StorageError> {
        validate_key(key)?;
        return Ok(self.root.join(key));
    }
}

#[async_trait::async_trait]
impl StorageProvider for LocalStorageProvider {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> Result<(), StorageError> {
        let target = self.path_for(key)?;
        let root = self.root.clone();
        return run_blocking(move || write_file(&root, &target, &bytes).map_err(provider_error)).await;
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        return read_file(self.path_for(key)?, key).await;
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        return remove_file(self.path_for(key)?).await;
    }

    async fn presigned_url(
        &self,
        key: &str,
        disposition: ContentDisposition,
        original_filename: &str,
    ) -> Result<String, StorageError> {
        validate_key(key)?;
        let query = self.link_query(key, disposition, original_filename, unix_now() + LINK_TTL.as_secs());
        return Ok(format!(
            "{}/{}?expires={}&disposition={}&filename={}&signature={}",
            self.link_base_url,
            percent_encode(key, true),
            query.expires,
            query.disposition,
            percent_encode(&query.filename, false),
            query.signature
        ));
    }

    async fn put_public(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        let root = self.public_folder()?.root.clone();
        let target = root.join(key);
        return run_blocking(move || write_file(&root, &target, &bytes).map_err(provider_error)).await;
    }

    async fn delete_public(&self, key: &str) -> Result<(), StorageError> {
        validate_key(key)?;
        return remove_file(self.public_folder()?.root.join(key)).await;
    }

    fn public_url(&self, key: &str) -> Result<String, StorageError> {
        return join_public_url(&self.public_folder()?.base_url, key);
    }
}

// === Links

/// The query string of a link, ready for a framework's query extractor.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LinkQuery {
    /// Unix seconds after which the link stops working.
    pub expires: u64,
    /// `inline` or `attachment`.
    pub disposition: String,
    /// The name to show the person downloading the file.
    pub filename: String,
    /// Covers the key and every other field.
    pub signature: String,
}

/// Why a link was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkError {
    /// The signature is right but the link is too old.
    #[error("the link has expired")]
    Expired,
    /// The link was altered or never issued.
    #[error("the link is not valid")]
    Invalid,
}

// The filename goes last: it is the only part that may contain a newline, so no two links share a message.
fn link_message(key: &str, expires: u64, disposition: ContentDisposition, filename: &str) -> String {
    return format!("{}\n{}\n{}\n{}", key, expires, disposition.as_str(), filename);
}

fn unix_now() -> u64 {
    return SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs()).unwrap_or_default();
}

// === Disk

async fn run_blocking<T, F>(work: F) -> Result<T, StorageError>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, StorageError> + Send + 'static,
{
    return tokio::task::spawn_blocking(work)
        .await
        .map_err(|err| StorageError::Provider(format!("storage task failed: {}", err)))?;
}

async fn read_file(target: PathBuf, key: &str) -> Result<Vec<u8>, StorageError> {
    let key = key.to_string();
    return run_blocking(move || {
        fs::read(target).map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => StorageError::NotFound(key),
            _ => provider_error(err),
        })
    })
    .await;
}

async fn remove_file(target: PathBuf) -> Result<(), StorageError> {
    return run_blocking(move || match fs::remove_file(target) {
        Err(err) if err.kind() != io::ErrorKind::NotFound => Err(provider_error(err)),
        _ => Ok(()),
    })
    .await;
}

// Written beside the target, synced, then renamed, so a power cut never leaves half a file under a real key.
fn write_file(root: &Path, target: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = target.parent().unwrap_or(root);
    fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(".{}.tmp", Uuid::now_v7()));
    let written = write_then_rename(&temporary, target, bytes);
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written?;
    return sync_folders(root, parent);
}

fn write_then_rename(temporary: &Path, target: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    return fs::rename(temporary, target);
}

// On Unix a rename or a new folder only survives a power cut once the folder holding it is synced too.
#[cfg(unix)]
fn sync_folders(root: &Path, parent: &Path) -> io::Result<()> {
    for folder in parent.ancestors() {
        File::open(folder)?.sync_all()?;
        if folder == root {
            break;
        }
    }
    return Ok(());
}

#[cfg(not(unix))]
fn sync_folders(_root: &Path, _parent: &Path) -> io::Result<()> {
    return Ok(());
}

fn provider_error(err: io::Error) -> StorageError {
    return StorageError::Provider(err.to_string());
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_700_000_000;

    fn storage() -> LocalStorageProvider {
        let root = std::env::temp_dir().join(format!("rachis-links-{}", Uuid::now_v7()));
        return LocalStorageProvider::new(root, "http://localhost/files/", "a-link-secret-of-at-least-32-bytes")
            .unwrap();
    }

    #[test]
    fn a_fresh_link_verifies_and_an_old_one_expires() {
        let storage = storage();
        let query = storage.link_query("a/b.pdf", ContentDisposition::Attachment, "b.pdf", NOW + 300);
        assert_eq!(storage.verify_link_at("a/b.pdf", &query, NOW), Ok(ContentDisposition::Attachment));
        assert_eq!(storage.verify_link_at("a/b.pdf", &query, NOW + 300), Err(LinkError::Expired));
    }

    #[test]
    fn any_altered_part_breaks_the_link() {
        let storage = storage();
        let query = storage.link_query("a/b.pdf", ContentDisposition::Attachment, "b.pdf", NOW + 300);
        assert_eq!(storage.verify_link_at("a/c.pdf", &query, NOW), Err(LinkError::Invalid));

        let altered = [
            LinkQuery { expires: NOW + 9000, ..query.clone() },
            LinkQuery { disposition: "inline".into(), ..query.clone() },
            LinkQuery { filename: "evil.exe".into(), ..query.clone() },
            LinkQuery { signature: "00".repeat(32), ..query.clone() },
        ];
        for query in altered {
            assert_eq!(storage.verify_link_at("a/b.pdf", &query, NOW), Err(LinkError::Invalid));
        }
    }

    #[test]
    fn a_short_secret_is_refused() {
        assert!(LocalStorageProvider::new(std::env::temp_dir(), "http://localhost/files", "short").is_err());
    }
}
