//! What the server checks and creates before it serves.

use open_cloze_server::auth::ensure_local_user;
use open_cloze_server::check_database;
use sqlx::PgPool;

#[sqlx::test(migrations = false)]
async fn an_unmigrated_database_is_rejected(pool: PgPool) {
    let error = check_database(&pool).await.unwrap_err();
    assert!(format!("{error:#}").contains("migrate"), "{error:#}");
}

#[sqlx::test]
async fn a_migrated_database_is_accepted(pool: PgPool) {
    check_database(&pool).await.unwrap();
}

#[sqlx::test]
async fn a_missing_migration_is_rejected(pool: PgPool) {
    sqlx::query("DELETE FROM _sqlx_migrations")
        .execute(&pool)
        .await
        .unwrap();
    assert!(check_database(&pool).await.is_err());
}

#[sqlx::test]
async fn the_local_user_is_created_once_and_keeps_its_settings(pool: PgPool) {
    ensure_local_user(&pool).await.unwrap();
    sqlx::query("UPDATE settings SET new_per_day = 3")
        .execute(&pool)
        .await
        .unwrap();
    ensure_local_user(&pool).await.unwrap();

    let rows: Vec<(i32, String, String)> =
        sqlx::query_as("SELECT new_per_day, time_zone, language FROM settings")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows, [(3, "UTC".to_owned(), "en".to_owned())]);
}
