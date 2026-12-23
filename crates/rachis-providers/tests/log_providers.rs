//! The development providers, which every app uses before real credentials exist.

use rachis_providers::*;

#[tokio::test]
async fn log_providers_succeed_without_calling_out() {
    LogEmailProvider.send("a@example.com", "Hi", "Code 123456").await.unwrap();
    LogNotificationProvider.send_sms("08012345678", "Code 123456").await.unwrap();

    let init = LogPaymentProvider.initiate("ref-1", 500_000, "NGN", "a@example.com").await.unwrap();
    assert_eq!(init.reference, "ref-1");
    assert!(LogPaymentProvider.verify_webhook_signature(b"{}", "anything"));
}

#[tokio::test]
async fn log_storage_keeps_bytes_and_fabricates_urls() {
    let storage = LogStorageProvider::default();
    storage.put("docs/a.pdf", b"%PDF".to_vec(), "application/pdf").await.unwrap();
    assert_eq!(storage.stored("docs/a.pdf").as_deref(), Some(&b"%PDF"[..]));

    assert_eq!(storage.get("docs/a.pdf").await.unwrap(), b"%PDF");
    assert!(matches!(storage.put("../a.pdf", vec![], "application/pdf").await, Err(StorageError::InvalidKey(_))));

    let url = storage.presigned_url("docs/a.pdf", ContentDisposition::Attachment, "a.pdf").await.unwrap();
    assert_eq!(url, "https://storage.test/download/docs/a.pdf");

    storage.delete("docs/a.pdf").await.unwrap();
    storage.delete("docs/a.pdf").await.unwrap();
    assert!(matches!(storage.get("docs/a.pdf").await, Err(StorageError::NotFound(_))));
}

#[tokio::test]
async fn log_storage_keeps_public_files_apart() {
    let storage = LogStorageProvider::default();
    storage.put_public("a.jpg", b"photo".to_vec(), "image/jpeg").await.unwrap();
    assert_eq!(storage.public_url("a.jpg").unwrap(), "https://storage.test/public/a.jpg");
    assert_eq!(storage.stored_public("a.jpg").as_deref(), Some(&b"photo"[..]));
    assert!(matches!(storage.get("a.jpg").await, Err(StorageError::NotFound(_))));

    storage.delete_public("a.jpg").await.unwrap();
    assert_eq!(storage.stored_public("a.jpg"), None);
}

struct PrivateOnly;

#[async_trait::async_trait]
impl StorageProvider for PrivateOnly {
    async fn put(&self, _key: &str, _bytes: Vec<u8>, _content_type: &str) -> Result<(), StorageError> {
        return Ok(());
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        return Err(StorageError::NotFound(key.to_string()));
    }

    async fn delete(&self, _key: &str) -> Result<(), StorageError> {
        return Ok(());
    }

    async fn presigned_url(&self, key: &str, _: ContentDisposition, _: &str) -> Result<String, StorageError> {
        return Ok(key.to_string());
    }
}

#[tokio::test]
async fn a_provider_without_public_files_refuses_them() {
    assert!(matches!(PrivateOnly.put_public("a", vec![], "text/plain").await, Err(StorageError::PublicFilesOff)));
    assert!(matches!(PrivateOnly.public_url("a"), Err(StorageError::PublicFilesOff)));
}

#[test]
fn content_disposition_makes_filenames_safe() {
    assert_eq!(
        ContentDisposition::Inline.header_value("report \"final\".pdf"),
        "inline; filename=\"report final.pdf\""
    );
    assert_eq!(ContentDisposition::Inline.header_value("a\r\nX: 1\\.pdf"), "inline; filename=\"aX: 1.pdf\"");
    assert_eq!(
        ContentDisposition::Attachment.header_value("Ṣadé.pdf"),
        "attachment; filename=\"_ad_.pdf\"; filename*=UTF-8''%E1%B9%A2ad%C3%A9.pdf"
    );
}

#[test]
fn traits_work_behind_arc_dyn() {
    let _: std::sync::Arc<dyn EmailProvider> = std::sync::Arc::new(LogEmailProvider);
    let _: std::sync::Arc<dyn StorageProvider> = std::sync::Arc::new(LogStorageProvider::default());
}
