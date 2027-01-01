//! Who is asking. Local mode has one built-in user and no sign-in.

use std::convert::Infallible;

use axum::Json;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use sqlx::PgPool;
use uuid::Uuid;

use crate::dto::{AuthMode, Me};
use crate::error::ErrorBody;

pub const LOCAL_USER_ID: Uuid = Uuid::from_u128(1);

/// The id of the user who made the request.
pub struct CurrentUser(pub Uuid);

impl<S: Send + Sync> FromRequestParts<S> for CurrentUser {
    type Rejection = Infallible;

    async fn from_request_parts(_: &mut Parts, _: &S) -> Result<Self, Infallible> {
        Ok(Self(LOCAL_USER_ID))
    }
}

#[utoipa::path(get, path = "/api/me", responses(
    (status = 200, body = Me),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
pub(crate) async fn me() -> Json<Me> {
    // Only local mode exists, and its user has no email.
    Json(Me {
        mode: AuthMode::Local,
        email: None,
    })
}

/// Creates the local user and its settings, if they are missing.
pub async fn ensure_local_user(pool: &PgPool) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    for sql in [
        "INSERT INTO users (id) VALUES ($1) ON CONFLICT DO NOTHING",
        "INSERT INTO settings (user_id) VALUES ($1) ON CONFLICT DO NOTHING",
    ] {
        sqlx::query(sql)
            .bind(LOCAL_USER_ID)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}
