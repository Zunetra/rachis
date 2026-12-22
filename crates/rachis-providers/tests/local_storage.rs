//! Local disk storage against a real folder.
#![cfg(feature = "local")]

use std::path::PathBuf;

use rachis_providers::{ContentDisposition, LocalStorageProvider, StorageError, StorageProvider};
use uuid::Uuid;

fn storage() -> (LocalStorageProvider, PathBuf) {
    let root = std::env::temp_dir().join(format!("rachis-storage-{}", Uuid::now_v7()));
    let storage =
        LocalStorageProvider::new(&root, "http://localhost:8080/files/", "a-link-secret-of-at-least-32-bytes").unwrap();
    return (storage, root);
}

#[tokio::test]
async fn files_are_saved_replaced_read_and_deleted() {
    let (storage, root) = storage();
    storage.put("cases/1/scan.jpg", b"first".to_vec(), "image/jpeg").await.unwrap();
    storage.put("cases/1/scan.jpg", b"second".to_vec(), "image/jpeg").await.unwrap();
    assert_eq!(storage.get("cases/1/scan.jpg").await.unwrap(), b"second");

    let left: Vec<_> = std::fs::read_dir(root.join("cases/1")).unwrap().collect();
    assert_eq!(left.len(), 1, "temporary files must not be left behind");

    storage.delete("cases/1/scan.jpg").await.unwrap();
    storage.delete("cases/1/scan.jpg").await.unwrap();
    assert!(matches!(storage.get("cases/1/scan.jpg").await, Err(StorageError::NotFound(_))));
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn keys_cannot_leave_the_folder() {
    let (storage, root) = storage();
    for key in ["", "/etc/passwd", "../outside", "a/../../outside", "a//b", "a/./b", "a\\b", "C:/x", "a\0b"] {
        let saved = storage.put(key, b"x".to_vec(), "text/plain").await;
        assert!(matches!(saved, Err(StorageError::InvalidKey(_))), "put accepted {:?}", key);
        assert!(matches!(storage.get(key).await, Err(StorageError::InvalidKey(_))), "get accepted {:?}", key);
        assert!(matches!(storage.delete(key).await, Err(StorageError::InvalidKey(_))), "delete accepted {:?}", key);
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn links_are_encoded_and_signed() {
    let (storage, root) = storage();
    let url = storage.presigned_url("a b/c.pdf", ContentDisposition::Inline, "my file&1.pdf").await.unwrap();
    assert!(url.starts_with("http://localhost:8080/files/a%20b/c.pdf?expires="), "{}", url);
    assert!(url.contains("&disposition=inline&filename=my%20file%261.pdf&signature="), "{}", url);
    std::fs::remove_dir_all(root).unwrap();
}
