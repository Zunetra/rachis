//! Wire shapes of error, success and redirect responses, through the actix-web adapter.
#![cfg(feature = "actix")]

use actix_web::body::to_bytes;
use actix_web::http::{StatusCode, header};
use actix_web::test::TestRequest;
use actix_web::{HttpResponse, Responder, ResponseError};
use rachis_api::{ApiEnvelope, ApiError, ApiRedirect, ApiResponse, codes};
use serde_json::{Value, json};

async fn body_json(response: HttpResponse) -> Value {
    let bytes = to_bytes(response.into_body()).await.unwrap();
    return serde_json::from_slice(&bytes).unwrap();
}

fn respond(responder: impl Responder<Body = actix_web::body::BoxBody>) -> HttpResponse {
    return responder.respond_to(&TestRequest::default().to_http_request());
}

// === Errors

#[actix_web::test]
async fn errors_have_the_shared_shape() {
    let response = ApiError::invalid_credentials().error_response();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers().get(header::CONTENT_TYPE).unwrap(), "application/json");
    assert_eq!(
        body_json(response).await,
        json!({ "message": "Incorrect login details.", "success": false, "code": "INVALID_CREDENTIALS" })
    );
}

#[actix_web::test]
async fn internal_detail_never_reaches_the_client() {
    let response = ApiError::internal("connection refused to 10.0.0.5").error_response();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(body_json(response).await, json!({ "message": "Something went wrong.", "success": false }));
}

#[actix_web::test]
async fn retry_after_is_sent_when_known() {
    let limited = ApiError::too_many_requests(Some(900)).error_response();
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(limited.headers().get(header::RETRY_AFTER).unwrap(), "900");
    assert_eq!(body_json(limited).await["code"], codes::RATE_LIMITED);

    let unknown = ApiError::too_many_requests(None).error_response();
    assert!(unknown.headers().get(header::RETRY_AFTER).is_none());
}

#[actix_web::test]
async fn data_and_fields_are_carried() {
    let conflict = ApiError::conflict_with_data("Pick a role.", "ROLE_SELECTION_REQUIRED", json!(["teacher"]));
    assert_eq!(body_json(conflict.error_response()).await["data"], json!(["teacher"]));

    let invalid = ApiError::validation("Check the highlighted fields.", [("email", "Enter a valid email")]);
    let response = invalid.error_response();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body_json(response).await["fields"], json!({ "email": "Enter a valid email" }));
}

// === Success

#[actix_web::test]
async fn envelopes_and_responses_render() {
    let envelope = respond(ApiEnvelope::ok("States.", vec!["Lagos"]));
    assert_eq!(envelope.status(), StatusCode::OK);
    assert_eq!(body_json(envelope).await, json!({ "message": "States.", "data": ["Lagos"], "success": true }));

    let created = respond(ApiResponse::created("Student created.", json!({ "id": 7 })).location("/students/7"));
    assert_eq!(created.status(), StatusCode::CREATED);
    assert_eq!(created.headers().get(header::LOCATION).unwrap(), "/students/7");
    assert_eq!(created.headers().get(header::CONTENT_TYPE).unwrap(), "application/json");
    assert_eq!(body_json(created).await["data"]["id"], 7);
}

#[actix_web::test]
async fn no_content_has_an_empty_body() {
    let response = respond(ApiResponse::no_content());
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    assert!(to_bytes(response.into_body()).await.unwrap().is_empty());
}

#[actix_web::test]
async fn an_invalid_header_value_becomes_a_500() {
    let response = respond(ApiResponse::ok("x", ()).location("bad\nvalue"));
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

// === Redirects

#[actix_web::test]
async fn redirects_set_status_and_location() {
    let moved = respond(ApiRedirect::see_other("/a"));
    assert_eq!(moved.status(), StatusCode::SEE_OTHER);
    assert_eq!(moved.headers().get(header::LOCATION).unwrap(), "/a");

    let unchanged = respond(ApiRedirect::not_modified().header("etag", "\"v1\""));
    assert_eq!(unchanged.status(), StatusCode::NOT_MODIFIED);
    assert!(unchanged.headers().get(header::LOCATION).is_none());
    assert_eq!(unchanged.headers().get(header::ETAG).unwrap(), "\"v1\"");
}
