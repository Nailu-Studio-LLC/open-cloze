//! The Host and Origin checks, and the audio files behind them.

mod common;

use std::fs;
use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::http::{Request, Response, header};
use tower::ServiceExt;

async fn send_to(
    vars: &[(&str, &str)],
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
) -> Response<Body> {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    open_cloze_server::app(common::offline_state(vars))
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

/// The status, and the error code if the guard refused the request.
async fn send(method: &str, uri: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let response = send_to(&[], method, uri, headers).await;
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), 10_000).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn refused(code: &str) -> (u16, String) {
    (403, format!(r#"{{"error":{{"code":"{code}"}}}}"#))
}

#[tokio::test]
async fn only_allowed_hosts_are_served() {
    for host in ["localhost", "localhost:5173", "127.0.0.1:8080", "LocalHost"] {
        let reply = send("GET", "/api/health", &[("host", host)]).await;
        assert_eq!(reply.0, 200, "{host}");
    }
    for host in [
        "evil.example",
        "evil.example:8080",
        "localhost.evil.example",
        "evil.example@localhost",
        "localhost/evil",
        "",
    ] {
        let reply = send("GET", "/api/health", &[("host", host)]).await;
        assert_eq!(reply, refused("bad_host"), "{host}");
    }
    assert_eq!(send("GET", "/api/health", &[]).await, refused("bad_host"));
}

#[tokio::test]
async fn every_route_checks_the_host() {
    for uri in ["/api/me", "/api/nope", "/audio/a.mp3", "/nope"] {
        let reply = send("GET", uri, &[("host", "evil.example")]).await;
        assert_eq!(reply, refused("bad_host"), "{uri}");
    }
}

#[tokio::test]
async fn allowed_hosts_can_be_changed() {
    let vars = [("ALLOWED_HOSTS", "words.test, [::1]")];
    for (host, status) in [
        ("words.test:80", 200),
        ("[::1]:8080", 200),
        ("localhost", 403),
    ] {
        let response = send_to(&vars, "GET", "/api/health", &[("host", host)]).await;
        assert_eq!(response.status().as_u16(), status, "{host}");
    }
}

#[tokio::test]
async fn a_change_needs_our_own_origin() {
    let host = ("host", "localhost:5173");
    for method in ["POST", "PATCH", "PUT", "DELETE"] {
        let reply = send(method, "/api/practice/more-new", &[host]).await;
        assert_eq!(reply, refused("bad_origin"), "{method}");
    }
    for origin in [
        "http://evil.example",
        "http://localhost",
        "http://localhost:8080",
        "localhost:5173",
        "null",
    ] {
        let headers = [host, ("origin", origin)];
        let reply = send("POST", "/api/practice/more-new", &headers).await;
        assert_eq!(reply, refused("bad_origin"), "{origin}");
    }
    let reply = send("POST", "/nope", &[host]).await;
    assert_eq!(reply, refused("bad_origin"));

    for origin in ["http://localhost:5173", "https://localhost:5173"] {
        let headers = [host, ("origin", origin)];
        let reply = send("POST", "/api/practice/more-new", &headers).await;
        // The stub handler.
        assert_eq!(reply.0, 500, "{origin}");
    }
}

#[tokio::test]
async fn reading_needs_no_origin() {
    for method in ["GET", "HEAD"] {
        let reply = send(method, "/api/health", &[("host", "localhost")]).await;
        assert_eq!(reply.0, 200, "{method}");
    }
}

#[tokio::test]
async fn audio_files_are_served_and_cached() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("audio");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("a.mp3"), "sound").unwrap();
    let vars = [("AUDIO_DIR", dir.to_str().unwrap())];
    let host = [("host", "localhost")];

    let response = send_to(&vars, "GET", "/audio/a.mp3", &host).await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "public, max-age=31536000, immutable"
    );
    assert_eq!(to_bytes(response.into_body(), 100).await.unwrap(), "sound");

    // A missing file may appear later, so the miss must not be cached.
    let response = send_to(&vars, "GET", "/audio/b.mp3", &host).await;
    assert_eq!(response.status(), 404);
    assert!(!response.headers().contains_key(header::CACHE_CONTROL));
}
