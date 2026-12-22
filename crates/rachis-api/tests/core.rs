//! The framework-free core: what every adapter receives from `render`.

use rachis_api::{ApiError, ApiRedirect, ApiResponse};
use serde_json::{Value, json};

fn body(err: ApiError) -> (u16, Value, Option<u64>) {
    let rendered = err.render();
    return (rendered.status, serde_json::to_value(&rendered.body).unwrap(), rendered.retry_after_secs);
}

#[test]
fn errors_render_to_status_body_and_retry_after() {
    assert_eq!(
        body(ApiError::invalid_credentials()),
        (401, json!({ "message": "Incorrect login details.", "success": false, "code": "INVALID_CREDENTIALS" }), None)
    );
    assert_eq!(body(ApiError::internal("db down")).1, json!({ "message": "Something went wrong.", "success": false }));
    assert_eq!(body(ApiError::too_many_requests(Some(60))).2, Some(60));
}

#[test]
fn every_status_round_trips_through_from_status_code() {
    let statuses = [
        400, 401, 402, 403, 404, 405, 406, 407, 408, 409, 410, 411, 412, 413, 414, 415, 416, 417, 421, 422, 423, 424,
        425, 426, 428, 429, 431, 451, 500, 501, 502, 503, 504, 505, 506, 507, 508, 510, 511,
    ];
    for code in statuses {
        assert_eq!(ApiError::from_status_code(code, "x", None).status_code(), code, "status {}", code);
    }
    assert_eq!(ApiError::from_status_code(418, "x", None).status_code(), 400);
    assert_eq!(ApiError::from_status_code(200, "x", None).status_code(), 500);
}

#[test]
fn success_renders_json_bytes_and_headers() {
    let rendered = ApiResponse::created("Created.", json!({ "id": 7 })).location("/things/7").render().unwrap();
    assert_eq!(rendered.status, 201);
    assert_eq!(rendered.headers, vec![("location".to_string(), "/things/7".to_string())]);
    let parsed: Value = serde_json::from_slice(&rendered.json_body.unwrap()).unwrap();
    assert_eq!(parsed, json!({ "message": "Created.", "data": { "id": 7 }, "success": true }));

    assert!(ApiResponse::no_content().render().unwrap().json_body.is_none());
}

#[test]
fn redirects_render_without_a_body() {
    let rendered = ApiRedirect::see_other("/done").render();
    assert_eq!(rendered.status, 303);
    assert!(rendered.json_body.is_none());
}

#[test]
fn forbidden_can_carry_data() {
    let err = ApiError::forbidden_with_data("Upgrade to add more.", "PLAN_LIMIT_REACHED", json!({ "limit": 3 }));
    let expected = json!({
        "message": "Upgrade to add more.",
        "success": false,
        "code": "PLAN_LIMIT_REACHED",
        "data": { "limit": 3 }
    });
    assert_eq!(body(err), (403, expected, None));
}

#[test]
fn public_message_hides_the_cause_of_a_500() {
    assert_eq!(ApiError::internal("db down").public_message(), "Something went wrong.");
    assert_eq!(ApiError::not_found("No such student.").public_message(), "No such student.");
}
