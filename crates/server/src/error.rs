//! API errors: `{"error":{"code":"..."}}`, with a stable code and no prose.
//!
//! Handlers read input with [`ApiJson`] and [`ApiQuery`], never axum's `Json`
//! and `Query`, so that unreadable requests get the same shape.

use axum::Json;
use axum::extract::{FromRequest, FromRequestParts, Query, Request};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    InvalidRequest,
    EmptyAnswer,
    BadOrigin,
    BadHost,
    NotFound,
    CardNotDue,
    UnknownCard,
    InvalidSettings,
    Internal,
}

impl ErrorCode {
    pub fn status(self) -> StatusCode {
        match self {
            Self::InvalidRequest | Self::EmptyAnswer => StatusCode::BAD_REQUEST,
            Self::BadOrigin | Self::BadHost => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::CardNotDue => StatusCode::CONFLICT,
            Self::UnknownCard | Self::InvalidSettings => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorDetail {
    pub code: ErrorCode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiError(pub ErrorCode);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorBody {
            error: ErrorDetail { code: self.0 },
        };
        (self.0.status(), Json(body)).into_response()
    }
}

/// A failure that is not the client's fault. It is logged, and the reply says
/// only `internal`.
pub(crate) fn internal(error: impl std::fmt::Display) -> ApiError {
    tracing::error!(%error, "request failed");
    ApiError(ErrorCode::Internal)
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        internal(error)
    }
}

impl From<jiff::Error> for ApiError {
    fn from(error: jiff::Error) -> Self {
        internal(error)
    }
}

const INVALID_REQUEST: ApiError = ApiError(ErrorCode::InvalidRequest);

/// A JSON body.
pub struct ApiJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, ApiError> {
        match Json::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(_) => Err(INVALID_REQUEST),
        }
    }
}

/// A query string.
pub struct ApiQuery<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for ApiQuery<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        match Query::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(_) => Err(INVALID_REQUEST),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_code_has_its_status() {
        use ErrorCode::*;
        for (code, status) in [
            (InvalidRequest, 400),
            (EmptyAnswer, 400),
            (BadOrigin, 403),
            (BadHost, 403),
            (NotFound, 404),
            (CardNotDue, 409),
            (UnknownCard, 422),
            (InvalidSettings, 422),
            (Internal, 500),
        ] {
            assert_eq!(ApiError(code).into_response().status(), status, "{code:?}");
        }
    }

    #[test]
    fn the_body_holds_only_the_code() {
        let body = ErrorBody {
            error: ErrorDetail {
                code: ErrorCode::CardNotDue,
            },
        };
        assert_eq!(
            serde_json::to_string(&body).unwrap(),
            r#"{"error":{"code":"card_not_due"}}"#
        );
    }
}
