//! The user, the daily summary, "more new" and settings.

mod common;

use common::{TestApp, add_card, add_user, add_words, at, test_app};
use open_cloze_server::auth::LOCAL_USER_ID;
use serde_json::{Value, json};
use sqlx::PgPool;

const NOW: &str = "2027-01-02T12:00:00Z";
const TOMORROW: &str = "2027-01-03T12:00:00Z";
const LATER: &str = "2027-02-01T00:00:00Z";

async fn summary(app: &TestApp) -> Value {
    let (status, body) = app.get("/api/practice/summary").await;
    assert_eq!(status, 200, "{body}");
    body
}

async fn new_left(app: &TestApp) -> i64 {
    summary(app).await["new_left"].as_i64().unwrap()
}

async fn more_new(app: &TestApp) -> i64 {
    let (status, body) = app.post("/api/practice/more-new", json!(null)).await;
    assert_eq!(status, 200, "{body}");
    body["new_left"].as_i64().unwrap()
}

/// Introduces `extra-1` to `extra-count` today.
async fn introduce(pool: &PgPool, count: i32) {
    for n in 1..=count {
        add_card(pool, LOCAL_USER_ID, &format!("extra-{n}"), NOW, LATER).await;
    }
}

#[sqlx::test]
async fn the_summary_counts_due_reviews_and_new_words(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_card(&pool, LOCAL_USER_ID, "subtle", "2026-12-01T00:00:00Z", NOW).await;
    add_card(
        &pool,
        LOCAL_USER_ID,
        "obtain",
        "2026-12-01T00:00:00Z",
        LATER,
    )
    .await;

    assert_eq!(
        summary(&app).await,
        json!({"reviews_due": 1, "new_left": 2})
    );
}

#[sqlx::test]
async fn more_new_adds_ten_for_today_only(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_words(&pool, 40).await;
    introduce(&pool, 10).await;
    assert_eq!(new_left(&app).await, 0);

    assert_eq!(more_new(&app).await, 10);
    assert_eq!(more_new(&app).await, 20);
    assert_eq!(new_left(&app).await, 20);

    app.set_now(at(TOMORROW));
    assert_eq!(new_left(&app).await, 10);
    // Yesterday's extra words are not carried over.
    assert_eq!(more_new(&app).await, 20);
}

#[sqlx::test]
async fn more_new_gives_ten_after_the_limit_is_lowered(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_words(&pool, 40).await;
    introduce(&pool, 7).await;
    app.patch("/api/settings", json!({"new_per_day": 2})).await;
    assert_eq!(new_left(&app).await, 0);

    assert_eq!(more_new(&app).await, 10);
    assert_eq!(more_new(&app).await, 20);
}

#[sqlx::test]
async fn new_left_never_exceeds_the_unseen_words(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;

    assert_eq!(new_left(&app).await, 4);
    assert_eq!(more_new(&app).await, 4);
}

#[sqlx::test]
async fn more_new_at_the_same_time_counts_twice(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_words(&pool, 40).await;

    tokio::join!(more_new(&app), more_new(&app));

    assert_eq!(new_left(&app).await, 30);
}

#[sqlx::test]
async fn bad_settings_are_refused_and_change_nothing(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;
    let defaults = json!({"new_per_day": 10, "time_zone": "UTC", "language": "en"});

    for patch in [
        json!({"new_per_day": -1}),
        json!({"new_per_day": 101}),
        json!({"time_zone": "Mars/Base"}),
        json!({"time_zone": "Etc/Unknown"}),
        json!({"language": "zz"}),
        // One bad field stops the whole change.
        json!({"new_per_day": 5, "language": "zz"}),
    ] {
        let reply = app.patch("/api/settings", patch.clone()).await;
        let error = json!({"error": {"code": "invalid_settings"}});
        assert_eq!(reply, (422, error), "{patch}");
        assert_eq!(app.get("/api/settings").await, (200, defaults.clone()));
    }
}

#[sqlx::test]
async fn the_limits_of_new_per_day_are_accepted(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;

    for limit in [0, 100] {
        let (status, body) = app
            .patch("/api/settings", json!({"new_per_day": limit}))
            .await;
        assert_eq!((status, &body["new_per_day"]), (200, &json!(limit)));
    }
}

#[sqlx::test]
async fn a_patch_changes_only_the_fields_it_has(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    let other = add_user(&pool).await;
    app.patch("/api/settings", json!({"new_per_day": 5})).await;
    let expected = json!({"new_per_day": 5, "time_zone": "Asia/Taipei", "language": "en"});

    let reply = app
        .patch("/api/settings", json!({"time_zone": "Asia/Taipei"}))
        .await;

    assert_eq!(reply, (200, expected.clone()));
    assert_eq!(app.patch("/api/settings", json!({})).await, reply);
    assert_eq!(app.get("/api/settings").await, (200, expected));
    let zone: String = sqlx::query_scalar("SELECT time_zone FROM settings WHERE user_id = $1")
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(zone, "UTC");
}

#[sqlx::test]
async fn me_is_the_local_user(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;

    let reply = app.get("/api/me").await;

    assert_eq!(reply, (200, json!({"mode": "local", "email": null})));
}
