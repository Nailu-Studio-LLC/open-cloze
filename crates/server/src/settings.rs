//! The user's settings.

use axum::Json;
use axum::extract::State;
use jiff::tz::TimeZone;

use crate::AppState;
use crate::auth::CurrentUser;
use crate::dto::{Settings, SettingsPatch};
use crate::error::{ApiError, ApiJson, ErrorBody, ErrorCode};

/// Languages that the web app has UI text for.
const LANGUAGES: &[&str] = &["en"];

#[utoipa::path(get, path = "/api/settings", responses(
    (status = 200, body = Settings),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
pub(crate) async fn get_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Settings>, ApiError> {
    let (new_per_day, time_zone, language) =
        sqlx::query_as("SELECT new_per_day, time_zone, language FROM settings WHERE user_id = $1")
            .bind(user)
            .fetch_one(&state.pool)
            .await?;
    Ok(Json(Settings {
        new_per_day,
        time_zone,
        language,
    }))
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
pub(crate) async fn patch_settings(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    ApiJson(patch): ApiJson<SettingsPatch>,
) -> Result<Json<Settings>, ApiError> {
    if !is_valid(&patch) {
        return Err(ApiError(ErrorCode::InvalidSettings));
    }
    let (new_per_day, time_zone, language) = sqlx::query_as(
        "UPDATE settings SET new_per_day = COALESCE($2, new_per_day),
             time_zone = COALESCE($3, time_zone), language = COALESCE($4, language)
         WHERE user_id = $1
         RETURNING new_per_day, time_zone, language",
    )
    .bind(user)
    .bind(patch.new_per_day)
    .bind(patch.time_zone)
    .bind(patch.language)
    .fetch_one(&state.pool)
    .await?;
    Ok(Json(Settings {
        new_per_day,
        time_zone,
        language,
    }))
}

/// Whether every field that is present can be saved.
fn is_valid(patch: &SettingsPatch) -> bool {
    let limit = patch.new_per_day.is_none_or(|n| (0..=100).contains(&n));
    // `Etc/Unknown` is a name that jiff accepts, but it is not a time zone.
    let zone = patch
        .time_zone
        .as_deref()
        .is_none_or(|name| TimeZone::get(name).is_ok_and(|zone| !zone.is_unknown()));
    let language = patch
        .language
        .as_deref()
        .is_none_or(|language| LANGUAGES.contains(&language));
    limit && zone && language
}
