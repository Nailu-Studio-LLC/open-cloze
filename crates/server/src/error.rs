//! API errors: `{"error":{"code":"..."}}`, with a stable code and no prose.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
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
            Self::EmptyAnswer => StatusCode::BAD_REQUEST,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_code_has_its_status() {
        use ErrorCode::*;
        for (code, status) in [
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
