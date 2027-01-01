//! HTTP API for open-cloze. Handlers are stubs that return `internal` for now.

pub mod dto;
pub mod error;

use axum::Router;
use axum::routing::any;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::dto::{
    AttemptRequest, AttemptResponse, Me, Queue, QueueParams, Settings, SettingsPatch, Summary,
};
use crate::error::{ApiError, ApiJson, ApiQuery, ErrorBody, ErrorCode};

#[derive(OpenApi)]
#[openapi(info(title = "open-cloze", license(name = "AGPL-3.0-only")))]
struct ApiDoc;

/// The routes and their documentation, declared together so they cannot drift.
fn api_router() -> OpenApiRouter {
    OpenApiRouter::with_openapi(ApiDoc::openapi())
        .routes(routes!(me))
        .routes(routes!(summary))
        .routes(routes!(queue))
        .routes(routes!(attempts))
        .routes(routes!(more_new))
        .routes(routes!(get_settings, patch_settings))
        .routes(routes!(healthz))
}

pub fn openapi() -> utoipa::openapi::OpenApi {
    api_router().into_openapi()
}

/// The HTTP routes.
pub fn router() -> Router {
    let (router, _) = api_router().split_for_parts();
    // Only `/api`: other unknown paths stay free for the web app's files.
    router.route("/api/{*path}", any(not_found))
}

async fn not_found() -> ApiError {
    ApiError(ErrorCode::NotFound)
}

const STUB: ApiError = ApiError(ErrorCode::Internal);

#[utoipa::path(get, path = "/api/me", responses(
    (status = 200, body = Me),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
async fn me() -> Result<axum::Json<Me>, ApiError> {
    Err(STUB)
}

#[utoipa::path(get, path = "/api/practice/summary", responses(
    (status = 200, body = Summary),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
async fn summary() -> Result<axum::Json<Summary>, ApiError> {
    Err(STUB)
}

#[utoipa::path(get, path = "/api/practice/queue",
    params(
        ("exclude" = Option<String>, Query,
         description = "Comma-separated word ids that the client already holds"),
    ),
    responses(
        (status = 200, body = Queue),
        (status = 400, description = "`invalid_request`", body = ErrorBody),
        (status = 403, description = "`bad_host`", body = ErrorBody),
        (status = 500, description = "`internal`", body = ErrorBody),
    ),
)]
async fn queue(ApiQuery(_): ApiQuery<QueueParams>) -> Result<axum::Json<Queue>, ApiError> {
    Err(STUB)
}

#[utoipa::path(post, path = "/api/practice/attempts",
    request_body = AttemptRequest,
    responses(
        (status = 200, body = AttemptResponse),
        (status = 400, description = "`invalid_request` or `empty_answer`", body = ErrorBody),
        (status = 403, description = "`bad_host` or `bad_origin`", body = ErrorBody),
        (status = 409, description = "`card_not_due`", body = ErrorBody),
        (status = 422, description = "`unknown_card`", body = ErrorBody),
        (status = 500, description = "`internal`", body = ErrorBody),
    ),
)]
async fn attempts(
    ApiJson(_): ApiJson<AttemptRequest>,
) -> Result<axum::Json<AttemptResponse>, ApiError> {
    Err(STUB)
}

/// Adds 10 new words to today.
#[utoipa::path(post, path = "/api/practice/more-new", responses(
    (status = 200, body = Summary),
    (status = 403, description = "`bad_host` or `bad_origin`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
async fn more_new() -> Result<axum::Json<Summary>, ApiError> {
    Err(STUB)
}

#[utoipa::path(get, path = "/api/settings", responses(
    (status = 200, body = Settings),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
async fn get_settings() -> Result<axum::Json<Settings>, ApiError> {
    Err(STUB)
}

#[utoipa::path(patch, path = "/api/settings",
    request_body = SettingsPatch,
    responses(
        (status = 200, body = Settings),
        (status = 400, description = "`invalid_request`", body = ErrorBody),
        (status = 403, description = "`bad_host` or `bad_origin`", body = ErrorBody),
        (status = 422, description = "`invalid_settings`", body = ErrorBody),
        (status = 500, description = "`internal`", body = ErrorBody),
    ),
)]
async fn patch_settings(
    ApiJson(_): ApiJson<SettingsPatch>,
) -> Result<axum::Json<Settings>, ApiError> {
    Err(STUB)
}

/// Says the server is up. Does not touch the database.
#[utoipa::path(get, path = "/healthz", responses(
    (status = 200),
    (status = 403, description = "`bad_host`", body = ErrorBody),
))]
async fn healthz() {}
