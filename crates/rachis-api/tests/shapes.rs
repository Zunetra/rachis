//! Wire shapes of every error, success and redirect response, through the axum adapter.
#![cfg(feature = "axum")]

use axum::body::to_bytes;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use rachis_api::{ApiEnvelope, ApiError, ApiRedirect, ApiResponse, codes};
use serde_json::{Value, json};

async fn body_json(response: Response) -> Value {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    return serde_json::from_slice(&bytes).unwrap();
}

// === Errors

#[tokio::test]
async fn invalid_credentials_is_a_401_with_one_fixed_message() {
    let response = ApiError::invalid_credentials().into_response();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        body_json(response).await,
        json!({ "message": "Incorrect login details.", "success": false, "code": "INVALID_CREDENTIALS" })
    );
}

#[tokio::test]
async fn internal_detail_never_reaches_the_client() {
    let response = ApiError::internal("connection refused to 10.0.0.5").into_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body_json(response).await, json!({ "message": "Something went wrong.", "success": false }));
}

#[tokio::test]
async fn empty_optional_fields_are_left_out() {
    let body = body_json(ApiError::not_found("School not found").into_response()).await;
    assert_eq!(body, json!({ "message": "School not found", "success": false }));
}

#[tokio::test]
async fn rate_limit_sets_retry_after() {
    let response = ApiError::too_many_requests(Some(900)).into_response();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[header::RETRY_AFTER], "900");
    assert_eq!(body_json(response).await["code"], codes::RATE_LIMITED);
}

#[tokio::test]
async fn service_unavailable_sets_retry_after_when_known() {
    let response = ApiError::service_unavailable("Down for maintenance.", Some(30)).into_response();
    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(response.headers()[header::RETRY_AFTER], "30");
}

#[tokio::test]
async fn validation_returns_a_message_per_field() {
    let response =
        ApiError::validation("Check the highlighted fields.", [("email", "Enter a valid email")]).into_response();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body_json(response).await,
        json!({
            "message": "Check the highlighted fields.",
            "success": false,
            "code": "VALIDATION_FAILED",
            "fields": { "email": "Enter a valid email" }
        })
    );
}

#[tokio::test]
async fn conflict_with_data_carries_the_data() {
    let response =
        ApiError::conflict_with_data("Pick a role.", "ROLE_SELECTION_REQUIRED", json!(["teacher"])).into_response();
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(body_json(response).await["data"], json!(["teacher"]));
}

#[test]
fn every_status_round_trips_through_from_status() {
    let statuses = [
        400, 401, 402, 403, 404, 405, 406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 421, 422, 423, 424,
        425, 426, 428, 429, 431, 451, 500, 501, 502, 503, 504, 505, 506, 507, 508, 510, 511,
    ];
    for code in statuses {
        let status = StatusCode::from_u16(code).unwrap();
        assert_eq!(ApiError::from_status(status, "x", None).status(), status, "status {}", code);
    }
}

#[test]
fn unknown_statuses_fall_back_to_400_and_500() {
    let teapot = StatusCode::from_u16(418).unwrap();
    assert_eq!(ApiError::from_status(teapot, "x", None).status(), StatusCode::BAD_REQUEST);
    assert_eq!(ApiError::from_status(StatusCode::OK, "x", None).status(), StatusCode::INTERNAL_SERVER_ERROR);
}

// === Success

#[tokio::test]
async fn envelope_alone_renders_as_200() {
    let response = ApiEnvelope::ok("States.", vec!["Lagos"]).into_response();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await, json!({ "message": "States.", "data": ["Lagos"], "success": true }));
}

#[tokio::test]
async fn created_sets_status_and_location() {
    let response =
        ApiResponse::created("Student created.", json!({ "id": 7 })).location("/api/v1/students/7").into_response();
    assert_eq!(response.status(), StatusCode::CREATED);
    assert_eq!(response.headers()[header::LOCATION], "/api/v1/students/7");
    assert_eq!(body_json(response).await["data"]["id"], 7);
}

#[tokio::test]
async fn no_content_has_an_empty_body() {
    let response = ApiResponse::no_content().into_response();
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(to_bytes(response.into_body(), usize::MAX).await.unwrap().is_empty());
}

#[test]
fn an_invalid_header_value_becomes_a_500() {
    let response = ApiResponse::ok("x", ()).location("bad\nvalue").into_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

// === Redirects

#[test]
fn redirects_set_status_and_location() {
    let cases = [
        (ApiRedirect::see_other("/a"), StatusCode::SEE_OTHER),
        (ApiRedirect::temporary("/a"), StatusCode::TEMPORARY_REDIRECT),
        (ApiRedirect::permanent("/a"), StatusCode::PERMANENT_REDIRECT),
    ];
    for (redirect, status) in cases {
        let response = redirect.into_response();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::LOCATION], "/a");
    }
}

#[test]
fn not_modified_has_no_location() {
    let response = ApiRedirect::not_modified().header("etag", "\"v1\"").into_response();
    assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
    assert!(response.headers().get(header::LOCATION).is_none());
    assert_eq!(response.headers()[header::ETAG], "\"v1\"");
}
