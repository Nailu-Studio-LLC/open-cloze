//! Requests the server cannot read or route still get the API's error shape.

mod common;

use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use tower::ServiceExt;

const ATTEMPT: &str = r#"{"review_id":"00000000-0000-0000-0000-000000000000",
    "word_id":"subtle","sentence_id":"subtle-1","answer":"subtle",
    "gave_up":false,"hint_used":false,"second_try":false}"#;

async fn send(method: &str, uri: &str, content_type: Option<&str>, body: &str) -> (u16, String) {
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "localhost")
        .header(header::ORIGIN, "http://localhost");
    if let Some(value) = content_type {
        request = request.header(header::CONTENT_TYPE, value);
    }
    let response = open_cloze_server::app(common::offline_state(&[]))
        .oneshot(request.body(Body::from(body.to_owned())).unwrap())
        .await
        .unwrap();
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 10_000).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn error(status: u16, code: &str) -> (u16, String) {
    (status, format!(r#"{{"error":{{"code":"{code}"}}}}"#))
}

#[tokio::test]
async fn a_readable_request_reaches_the_handler() {
    let json = Some("application/json");
    for (method, uri, body) in [
        ("POST", "/api/practice/attempts", ATTEMPT),
        ("PATCH", "/api/settings", r#"{"new_per_day":5}"#),
        ("GET", "/api/practice/queue?exclude=a,b", ""),
        ("GET", "/api/practice/queue", ""),
    ] {
        let reply = send(method, uri, json, body).await;
        assert_eq!(reply, error(500, "internal"), "{method} {uri}");
    }
}

#[tokio::test]
async fn an_unreadable_body_is_an_invalid_request() {
    let missing_field = ATTEMPT.replace(r#""gave_up":false,"#, "");
    let wrong_type = ATTEMPT.replace(r#""gave_up":false"#, r#""gave_up":"no""#);
    let json = Some("application/json");
    for (method, uri, content_type, body) in [
        ("POST", "/api/practice/attempts", json, "{"),
        ("POST", "/api/practice/attempts", json, &missing_field),
        ("POST", "/api/practice/attempts", json, &wrong_type),
        (
            "POST",
            "/api/practice/attempts",
            Some("text/plain"),
            ATTEMPT,
        ),
        ("POST", "/api/practice/attempts", None, ATTEMPT),
        ("PATCH", "/api/settings", json, "{"),
        ("PATCH", "/api/settings", json, r#"{"new_per_day":"ten"}"#),
        ("PATCH", "/api/settings", Some("text/plain"), "{}"),
    ] {
        let reply = send(method, uri, content_type, body).await;
        assert_eq!(
            reply,
            error(400, "invalid_request"),
            "{method} {uri} {content_type:?} {body}"
        );
    }
}

#[tokio::test]
async fn an_unreadable_query_is_an_invalid_request() {
    let reply = send("GET", "/api/practice/queue?exclude=a&exclude=b", None, "").await;
    assert_eq!(reply, error(400, "invalid_request"));
}

#[tokio::test]
async fn an_unknown_api_path_is_not_found() {
    for (method, uri) in [
        ("GET", "/api/nope"),
        ("POST", "/api/practice/nope"),
        ("GET", "/api/me/"),
    ] {
        let reply = send(method, uri, None, "").await;
        assert_eq!(reply, error(404, "not_found"), "{method} {uri}");
    }
}
