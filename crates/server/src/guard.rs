//! Host and Origin checks, on every request.
//!
//! The Host check stops DNS rebinding: a web page cannot reach a local server
//! through its own domain name. The Origin check stops other sites from making
//! changes in the user's browser.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::header::{HOST, ORIGIN};
use axum::http::uri::Authority;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::config::Config;
use crate::error::{ApiError, ErrorCode};

pub async fn check(State(config): State<Arc<Config>>, request: Request, next: Next) -> Response {
    match refusal(&request, &config.allowed_hosts) {
        Some(code) => ApiError(code).into_response(),
        None => next.run(request).await,
    }
}

/// Why a request must not be served, if there is a reason.
fn refusal(request: &Request, allowed: &[String]) -> Option<ErrorCode> {
    let header = |name| request.headers().get(name)?.to_str().ok();

    let Some(host) = header(HOST).filter(|host| is_allowed(host, allowed)) else {
        return Some(ErrorCode::BadHost);
    };
    // Safe methods change nothing, and browsers often send them without Origin.
    let ours = || header(ORIGIN).is_some_and(|origin| is_same(origin, host));
    (!request.method().is_safe() && !ours()).then_some(ErrorCode::BadOrigin)
}

/// Compares the host name only: the port does not matter.
fn is_allowed(host: &str, allowed: &[String]) -> bool {
    // `user@name` parses as an authority, but is never a Host header.
    !host.contains('@')
        && host.parse::<Authority>().is_ok_and(|authority| {
            allowed
                .iter()
                .any(|name| name.eq_ignore_ascii_case(authority.host()))
        })
}

/// Whether `origin` names the same host and port as `host`. The scheme can
/// differ, because a proxy may add TLS.
fn is_same(origin: &str, host: &str) -> bool {
    let authority = origin
        .strip_prefix("http://")
        .or_else(|| origin.strip_prefix("https://"));
    authority.is_some_and(|authority| authority.eq_ignore_ascii_case(host))
}
