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
async fn public_files_have_a_lasting_address_and_stay_apart_from_private_ones() {
    let (storage, root) = storage();
    let public_root = std::env::temp_dir().join(format!("rachis-public-{}", Uuid::now_v7()));
    let storage = storage.with_public_folder(&public_root, "http://localhost:8080/public/").unwrap();

    storage.put_public("shoes/red 1.jpg", b"photo".to_vec(), "image/jpeg").await.unwrap();
    assert_eq!(storage.public_url("shoes/red 1.jpg").unwrap(), "http://localhost:8080/public/shoes/red%201.jpg");
    assert_eq!(storage.get_public("shoes/red 1.jpg").await.unwrap(), b"photo");
    assert!(matches!(storage.get("shoes/red 1.jpg").await, Err(StorageError::NotFound(_))));

    storage.put("cases/scan.jpg", b"private".to_vec(), "image/jpeg").await.unwrap();
    assert!(matches!(storage.get_public("cases/scan.jpg").await, Err(StorageError::NotFound(_))));
    assert!(matches!(storage.get_public("../cases/scan.jpg").await, Err(StorageError::InvalidKey(_))));

    storage.delete_public("shoes/red 1.jpg").await.unwrap();
    storage.delete_public("shoes/red 1.jpg").await.unwrap();
    assert!(matches!(storage.get_public("shoes/red 1.jpg").await, Err(StorageError::NotFound(_))));
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(public_root).unwrap();
}

#[tokio::test]
async fn public_files_are_off_until_they_have_a_folder_of_their_own() {
    let (storage, root) = storage();
    let saved = storage.put_public("a.jpg", b"x".to_vec(), "image/jpeg").await;
    assert!(matches!(saved, Err(StorageError::PublicFilesOff)));
    assert!(matches!(storage.public_url("a.jpg"), Err(StorageError::PublicFilesOff)));

    for shared in [root.clone(), root.join("public"), std::env::temp_dir()] {
        assert!(storage.clone().with_public_folder(&shared, "http://localhost/public").is_err(), "{:?}", shared);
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
