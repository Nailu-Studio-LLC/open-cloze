//! HTTP API for open-cloze. Handlers are stubs that return `internal` for now.

pub mod auth;
pub mod config;
pub mod content;
pub mod dto;
pub mod error;
mod guard;

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::{Context, bail};

use axum::Router;
use axum::extract::Request;
use axum::http::{HeaderValue, Response, header};
use axum::middleware::{self, Next};
use axum::routing::any;
use open_cloze_core::scheduling::Scheduler;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use utoipa::OpenApi;
use utoipa_axum::router::OpenApiRouter;
use utoipa_axum::routes;

use crate::config::Config;
use crate::dto::{
    AttemptRequest, AttemptResponse, Me, Queue, QueueParams, Settings, SettingsPatch, Summary,
};
use crate::error::{ApiError, ApiJson, ApiQuery, ErrorBody, ErrorCode};

#[derive(OpenApi)]
#[openapi(info(title = "open-cloze", license(name = "AGPL-3.0-only")))]
struct ApiDoc;

/// The routes and their documentation, declared together so they cannot drift.
fn api_router() -> OpenApiRouter<AppState> {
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

/// The API routes.
fn router() -> Router<AppState> {
    let (router, _) = api_router().split_for_parts();
    // Only `/api`: other unknown paths stay free for the web app's files.
    router.route("/api/{*path}", any(not_found))
}

/// What every request can use.
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub scheduler: Arc<Scheduler>,
    /// Lowercase English word forms, to tell a typo from another word.
    pub lexicon: Arc<HashSet<String>>,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn new(pool: PgPool, config: Config, lexicon: HashSet<String>) -> Self {
        Self {
            pool,
            scheduler: Arc::new(Scheduler::new()),
            lexicon: Arc::new(lexicon),
            config: Arc::new(config),
        }
    }
}

/// The whole server: the API and the audio files, behind the guard.
pub fn app(state: AppState) -> Router {
    // Audio files are named after their content, so they never change. A miss
    // is not cached: the file may be added later.
    let cache =
        SetResponseHeaderLayer::overriding(header::CACHE_CONTROL, |response: &Response<_>| {
            let found = response.status().is_success() || response.status().is_redirection();
            found.then(|| HeaderValue::from_static("public, max-age=31536000, immutable"))
        });
    let audio = tower::ServiceBuilder::new()
        .layer(cache)
        .service(ServeDir::new(&state.config.audio_dir));

    router()
        .nest_service("/audio", audio)
        // The last layer runs first, so refused requests are logged too.
        .layer(middleware::from_fn_with_state(
            state.config.clone(),
            guard::check,
        ))
        .layer(middleware::from_fn(log))
        .with_state(state)
}

/// Logs one line a request. Headers, bodies and query strings can hold private
/// data, so they are left out.
async fn log(request: Request, next: Next) -> axum::response::Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    tracing::info!(%method, path, status = response.status().as_u16(), "request");
    response
}

/// The schema changes, embedded in the binary.
pub static MIGRATOR: Migrator = sqlx::migrate!();

/// Checks that every migration has been applied. It does not apply any.
pub async fn check_database(pool: &PgPool) -> anyhow::Result<()> {
    const HINT: &str = "the database is not migrated: run `open-cloze-server migrate`";
    let table: bool = sqlx::query_scalar("SELECT to_regclass('_sqlx_migrations') IS NOT NULL")
        .fetch_one(pool)
        .await
        .context("cannot query the database")?;
    if !table {
        bail!(HINT);
    }
    let applied: Vec<(i64, Vec<u8>)> =
        sqlx::query_as("SELECT version, checksum FROM _sqlx_migrations WHERE success")
            .fetch_all(pool)
            .await
            .context("cannot read the applied migrations")?;
    for migration in MIGRATOR.iter() {
        let done = applied.iter().any(|(version, checksum)| {
            *version == migration.version && checksum[..] == migration.checksum[..]
        });
        if !done {
            bail!(HINT);
        }
    }
    Ok(())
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
