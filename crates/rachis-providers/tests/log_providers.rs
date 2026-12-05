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

    let url = storage.presigned_url("docs/a.pdf", ContentDisposition::Attachment, "a.pdf").await.unwrap();
    assert_eq!(url, "https://storage.test/download/docs/a.pdf");
}

#[test]
fn content_disposition_strips_quotes_from_filenames() {
    assert_eq!(
        ContentDisposition::Inline.header_value("report \"final\".pdf"),
        "inline; filename=\"report final.pdf\""
    );
}

#[test]
fn traits_work_behind_arc_dyn() {
    let _: std::sync::Arc<dyn EmailProvider> = std::sync::Arc::new(LogEmailProvider);
    let _: std::sync::Arc<dyn StorageProvider> = std::sync::Arc::new(LogStorageProvider::default());
}
