//! The practice queue.

mod common;

use common::{TestApp, add_card, add_review, add_user, add_words, at, test_app};
use open_cloze_server::auth::LOCAL_USER_ID;
use serde_json::{Value, json};
use sqlx::PgPool;

const NOW: &str = "2027-01-02T12:00:00Z";
const EARLIER: &str = "2026-12-01T12:00:00Z";

async fn items(app: &TestApp, path: &str) -> Vec<Value> {
    let (status, body) = app.get(path).await;
    assert_eq!(status, 200, "{body}");
    body["items"].as_array().unwrap().clone()
}

async fn queue(app: &TestApp) -> Vec<Value> {
    items(app, "/api/practice/queue").await
}

fn word_ids(items: &[Value]) -> Vec<&str> {
    items
        .iter()
        .map(|item| item["word_id"].as_str().unwrap())
        .collect()
}

#[sqlx::test]
async fn due_reviews_come_before_new_words(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    // Due exactly now counts. The later word is not due yet.
    add_card(&pool, LOCAL_USER_ID, "graph", EARLIER, NOW).await;
    add_card(
        &pool,
        LOCAL_USER_ID,
        "effect",
        EARLIER,
        "2027-01-01T00:00:00Z",
    )
    .await;
    add_card(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        EARLIER,
        "2027-01-02T12:00:01Z",
    )
    .await;

    let items = queue(&app).await;

    assert_eq!(word_ids(&items), ["effect", "graph", "obtain"]);
    let new: Vec<&Value> = items.iter().map(|item| &item["is_new"]).collect();
    assert_eq!(new, [false, false, true]);
}

#[sqlx::test]
async fn new_words_are_ordered_by_rank(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;

    let items = queue(&app).await;

    assert_eq!(word_ids(&items), ["subtle", "obtain", "effect", "graph"]);
    assert_eq!(
        items[0],
        json!({
            "word_id": "subtle",
            "sentence_id": "subtle-1001",
            "before": "Tom kept dropping ",
            "after": " hints.",
            "first_letter": "s",
            "ending": "e",
            "pos": "adj.",
            "definition": "not obvious; hard to notice",
            "is_new": true,
        })
    );
}

#[sqlx::test]
async fn queue_holds_at_most_20(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_words(&pool, 30).await;
    app.patch("/api/settings", json!({"new_per_day": 100}))
        .await;

    assert_eq!(queue(&app).await.len(), 20);

    // Due reviews take places from new words.
    add_card(&pool, LOCAL_USER_ID, "extra-30", EARLIER, NOW).await;
    let items = queue(&app).await;
    assert_eq!(items.len(), 20);
    assert_eq!(items[0]["word_id"], "extra-30");
}

#[sqlx::test]
async fn excluded_words_are_left_out(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_card(&pool, LOCAL_USER_ID, "subtle", EARLIER, NOW).await;

    let items = items(&app, "/api/practice/queue?exclude=subtle,obtain").await;

    assert_eq!(word_ids(&items), ["effect", "graph"]);
}

#[sqlx::test]
async fn excluded_new_words_use_up_the_daily_allowance(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;
    app.patch("/api/settings", json!({"new_per_day": 2})).await;

    let one = items(&app, "/api/practice/queue?exclude=subtle").await;
    assert_eq!(word_ids(&one), ["obtain"]);

    // The client is still holding both.
    let none = items(&app, "/api/practice/queue?exclude=subtle,obtain").await;
    assert_eq!(none, Vec::<Value>::new());
}

#[sqlx::test]
async fn the_least_recently_seen_sentence_is_used(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_card(&pool, LOCAL_USER_ID, "subtle", EARLIER, NOW).await;
    let sentence = async || queue(&app).await[0]["sentence_id"].clone();

    assert_eq!(sentence().await, "subtle-1001");
    add_review(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        "subtle-1001",
        "2026-12-01T00:00:00Z",
    )
    .await;
    assert_eq!(sentence().await, "subtle-1002");
    add_review(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        "subtle-1002",
        "2026-12-02T00:00:00Z",
    )
    .await;
    assert_eq!(sentence().await, "subtle-1003");
    add_review(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        "subtle-1003",
        "2026-12-03T00:00:00Z",
    )
    .await;
    assert_eq!(sentence().await, "subtle-1001");
    // The latest time a sentence was seen is what counts.
    add_review(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        "subtle-1001",
        "2026-12-04T00:00:00Z",
    )
    .await;
    assert_eq!(sentence().await, "subtle-1002");
}

#[sqlx::test]
async fn retired_words_and_words_with_only_retired_sentences_are_skipped(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    add_card(&pool, LOCAL_USER_ID, "subtle", EARLIER, NOW).await;
    add_card(&pool, LOCAL_USER_ID, "effect", EARLIER, NOW).await;
    for sql in [
        "UPDATE words SET retired_at = now() WHERE id IN ('subtle', 'obtain')",
        "UPDATE sentences SET retired_at = now() WHERE word_id = 'effect'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }

    assert_eq!(word_ids(&queue(&app).await), ["graph"]);
    let (_, summary) = app.get("/api/practice/summary").await;
    assert_eq!(summary, json!({"reviews_due": 0, "new_left": 1}));
}

#[sqlx::test]
async fn new_words_stop_at_the_daily_limit(pool: PgPool) {
    // 20:00 on 2 January in Taipei.
    let app = test_app(pool.clone(), at(NOW)).await;
    app.patch(
        "/api/settings",
        json!({"new_per_day": 2, "time_zone": "Asia/Taipei"}),
    )
    .await;
    // One at local midnight, one during the day.
    let later = "2027-02-01T00:00:00Z";
    add_card(
        &pool,
        LOCAL_USER_ID,
        "subtle",
        "2027-01-01T16:00:00Z",
        later,
    )
    .await;
    add_card(
        &pool,
        LOCAL_USER_ID,
        "obtain",
        "2027-01-02T03:00:00Z",
        later,
    )
    .await;

    app.set_now(at("2027-01-02T15:59:59Z"));
    assert!(queue(&app).await.is_empty());

    app.set_now(at("2027-01-02T16:00:00Z"));
    assert_eq!(word_ids(&queue(&app).await), ["effect", "graph"]);
}

#[sqlx::test]
async fn no_item_reveals_the_answer(pool: PgPool) {
    let app = test_app(pool, at(NOW)).await;

    let mut item = queue(&app).await.remove(0);

    assert_eq!(item["first_letter"], "s");
    let item = item.as_object_mut().unwrap();
    // Ids are built from the word. Nothing else may show it.
    assert_eq!(item.remove("word_id"), Some(json!("subtle")));
    item.remove("sentence_id");
    assert!(!json!(item).to_string().to_lowercase().contains("subtle"));
}

#[sqlx::test]
async fn users_see_only_their_own_progress(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    let other = add_user(&pool).await;
    // The other user has the first word due, introduced today, and has seen its
    // first sentence. Their settings would show the local user nothing.
    add_card(&pool, other, "subtle", NOW, NOW).await;
    add_review(&pool, other, "subtle", "subtle-1001", NOW).await;
    sqlx::query("UPDATE settings SET new_per_day = 0, language = 'zz' WHERE user_id = $1")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    // As many as there are words, so that one counted wrongly shows.
    app.patch("/api/settings", json!({"new_per_day": 4})).await;

    let items = queue(&app).await;
    let (_, summary) = app.get("/api/practice/summary").await;
    let (_, more) = app.post("/api/practice/more-new", json!({})).await;

    assert_eq!(word_ids(&items), ["subtle", "obtain", "effect", "graph"]);
    assert_eq!(items[0]["is_new"], true);
    assert_eq!(items[0]["sentence_id"], "subtle-1001");
    assert_eq!(summary, json!({"reviews_due": 0, "new_left": 4}));
    assert_eq!(more, json!({"reviews_due": 0, "new_left": 4}));
    let extra: i32 = sqlx::query_scalar("SELECT extra_new FROM settings WHERE user_id = $1")
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(extra, 0);
}
