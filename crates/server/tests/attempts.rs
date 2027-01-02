//! Grading and recording answers.

mod common;

use common::{TestApp, add_card, add_review, add_user, add_words, at, test_app};
use jiff::tz::TimeZone;
use jiff_sqlx::ToSqlx;
use open_cloze_core::grading::Rating;
use open_cloze_core::scheduling::{Scheduler, due_at};
use open_cloze_server::auth::LOCAL_USER_ID;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const NOW: &str = "2027-01-02T12:00:00Z";
const EARLIER: &str = "2026-12-01T12:00:00Z";

/// The app in Taipei, where it is 20:00 on 2 January.
async fn taipei(pool: &PgPool) -> TestApp {
    let app = test_app(pool.clone(), at(NOW)).await;
    let (status, _) = app
        .patch("/api/settings", json!({"time_zone": "Asia/Taipei"}))
        .await;
    assert_eq!(status, 200);
    app
}

/// A first try at `subtle` with the given review id, without a hint.
fn attempt(review: u128, answer: &str) -> Value {
    json!({
        "review_id": Uuid::from_u128(review),
        "word_id": "subtle",
        "sentence_id": "subtle-1001",
        "answer": answer,
        "gave_up": false,
        "hint_used": false,
        "second_try": false,
    })
}

/// `body` with one field replaced.
fn with(mut body: Value, field: &str, value: impl Into<Value>) -> Value {
    body[field] = value.into();
    body
}

async fn send(app: &TestApp, body: Value) -> (u16, Value) {
    app.post("/api/practice/attempts", body).await
}

/// Sends an attempt that must succeed.
async fn answer(app: &TestApp, body: Value) -> Value {
    let (status, reply) = send(app, body).await;
    assert_eq!(status, 200, "{reply}");
    reply
}

fn error(status: u16, code: &str) -> (u16, Value) {
    (status, json!({"error": {"code": code}}))
}

/// Sends two attempts that overlap. Neither can record its review until both
/// have had time to get as far as they can.
async fn send_together(
    app: &TestApp,
    pool: &PgPool,
    first: Value,
    second: Value,
) -> ((u16, Value), (u16, Value)) {
    let mut gate = pool.begin().await.unwrap();
    sqlx::query("LOCK TABLE reviews IN SHARE MODE")
        .execute(&mut *gate)
        .await
        .unwrap();
    let open = async {
        sqlx::query("SELECT pg_sleep(0.5)")
            .execute(&mut *gate)
            .await
            .unwrap();
        gate.commit().await.unwrap();
    };
    let (first, second, ()) = tokio::join!(send(app, first), send(app, second), open);
    (first, second)
}

#[derive(Debug, PartialEq, sqlx::FromRow)]
struct Review {
    word_id: String,
    sentence_id: String,
    rating: i16,
    hint_used: bool,
    elapsed_days: f32,
}

/// The local user's reviews, oldest first.
async fn reviews(pool: &PgPool) -> Vec<Review> {
    sqlx::query_as(
        "SELECT word_id, sentence_id, rating, hint_used, elapsed_days
         FROM reviews WHERE user_id = $1 ORDER BY reviewed_at",
    )
    .bind(LOCAL_USER_ID)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn ratings(pool: &PgPool) -> Vec<i16> {
    reviews(pool).await.iter().map(|r| r.rating).collect()
}

/// How many cards and reviews the local user has.
async fn stored(pool: &PgPool) -> (i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM cards WHERE user_id = $1),
             (SELECT count(*) FROM reviews WHERE user_id = $1)",
    )
    .bind(LOCAL_USER_ID)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test]
async fn correct_first_time(pool: PgPool) {
    let app = taipei(&pool).await;

    let reply = answer(&app, attempt(10, "subtle")).await;

    assert_eq!(
        reply,
        json!({
            "outcome": "correct",
            "answer": "subtle",
            "sentence": "Tom kept dropping subtle hints.",
            "audio_url": "/audio/00000000000003e9.mp3",
            "credit": {
                "author": "fixture",
                "url": "https://tatoeba.org/en/sentences/show/1001",
                "licence": "CC BY 2.0 FR",
            },
            // Local midnight, 7 January.
            "due_at": "2027-01-06T16:00:00Z",
            "repeat": null,
        })
    );
    assert_eq!(stored(&pool).await, (1, 1));
    assert_eq!(
        reviews(&pool).await,
        [Review {
            word_id: "subtle".into(),
            sentence_id: "subtle-1001".into(),
            rating: 3,
            hint_used: false,
            elapsed_days: 0.0,
        }]
    );
    let card_matches: bool = sqlx::query_scalar(
        "SELECT due_at = $2 AND last_reviewed_at = $3 AND introduced_at = $3
             AND stability > 0 AND stability_fast > 0 AND difficulty > 0
         FROM cards WHERE user_id = $1 AND word_id = 'subtle'",
    )
    .bind(LOCAL_USER_ID)
    .bind(at("2027-01-06T16:00:00Z").to_sqlx())
    .bind(at(NOW).to_sqlx())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(card_matches);
}

#[sqlx::test]
async fn correct_after_hint(pool: PgPool) {
    let app = taipei(&pool).await;

    let reply = answer(&app, with(attempt(10, "subtle"), "hint_used", true)).await;

    assert_eq!(reply["outcome"], "correct");
    assert_eq!(reply["repeat"], Value::Null);
    assert_eq!(ratings(&pool).await, [2]);
    assert!(reviews(&pool).await[0].hint_used);
}

#[sqlx::test]
async fn giving_up(pool: PgPool) {
    let app = taipei(&pool).await;
    let body = with(attempt(10, ""), "answer", Value::Null);

    let reply = answer(&app, with(body, "gave_up", true)).await;

    assert_eq!(reply["outcome"], "wrong");
    assert_eq!(reply["answer"], "subtle");
    assert_eq!(reply["repeat"]["after"], 5);
    assert_eq!(reply["due_at"], NOW);
    assert_eq!(ratings(&pool).await, [1]);
}

#[sqlx::test]
async fn typo_then_retry(pool: PgPool) {
    let app = taipei(&pool).await;

    let first = answer(&app, attempt(10, "subtel")).await;
    assert_eq!(first, json!({"outcome": "near_miss", "reason": "typo"}));
    assert_eq!(stored(&pool).await, (0, 0));

    let second = with(attempt(10, "subtle"), "second_try", true);
    assert_eq!(answer(&app, second).await["outcome"], "correct");
    assert_eq!(ratings(&pool).await, [3]);

    let obtain = with(attempt(11, "obtian"), "word_id", "obtain");
    let obtain = with(obtain, "sentence_id", "obtain-1004");
    let first = answer(&app, obtain.clone()).await;
    assert_eq!(first["outcome"], "near_miss");
    let second = answer(&app, with(obtain, "second_try", true)).await;
    assert_eq!(second["outcome"], "wrong");
    assert_eq!(ratings(&pool).await, [3, 1]);
}

#[sqlx::test]
async fn another_form_is_a_near_miss(pool: PgPool) {
    let app = taipei(&pool).await;

    let reply = answer(&app, attempt(10, "subtler")).await;

    assert_eq!(
        reply,
        json!({"outcome": "near_miss", "reason": "other_form"})
    );
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test]
async fn an_alternative_is_a_near_miss_then_wrong_on_second_try(pool: PgPool) {
    let app = taipei(&pool).await;
    let obtain = |review: u128, word: &str| {
        let body = with(attempt(review, word), "word_id", "obtain");
        with(body, "sentence_id", "obtain-1004")
    };

    let first = answer(&app, obtain(10, "get")).await;
    assert_eq!(
        first,
        json!({"outcome": "near_miss", "reason": "alternative"})
    );
    assert_eq!(stored(&pool).await, (0, 0));

    // A hint before the first attempt still allows an alternative near miss.
    let hinted = answer(&app, with(obtain(10, "get"), "hint_used", true)).await;
    assert_eq!(
        hinted,
        json!({"outcome": "near_miss", "reason": "alternative"})
    );
    assert_eq!(stored(&pool).await, (0, 0));

    // An alternative on the second try grades as wrong (Again).
    let second_wrong = answer(&app, with(obtain(10, "get"), "second_try", true)).await;
    assert_eq!(second_wrong["outcome"], "wrong");
    assert_eq!(ratings(&pool).await, [1]);

    // After a near miss, answering the target word on second try without a hint is Good.
    app.set_now(at("2027-01-02T12:05:00Z"));
    let near = answer(&app, obtain(11, "acquire")).await;
    assert_eq!(
        near,
        json!({"outcome": "near_miss", "reason": "alternative"})
    );
    let second_good = answer(&app, with(obtain(11, "obtain"), "second_try", true)).await;
    assert_eq!(second_good["outcome"], "correct");
    assert_eq!(ratings(&pool).await, [1, 3]);
}

#[sqlx::test]
async fn the_answer_is_the_form_in_the_sentence(pool: PgPool) {
    let app = taipei(&pool).await;
    let body = with(attempt(10, "obtaining"), "word_id", "obtain");

    let reply = answer(&app, with(body, "sentence_id", "obtain-1005")).await;

    assert_eq!(reply["outcome"], "correct");
    assert_eq!(reply["answer"], "Obtaining");
    assert_eq!(reply["sentence"], "Obtaining a visa took three weeks.");
}

#[sqlx::test]
async fn a_sentence_without_audio_has_no_audio_url(pool: PgPool) {
    let app = taipei(&pool).await;
    let body = with(attempt(10, "graph"), "word_id", "graph");

    let reply = answer(&app, with(body, "sentence_id", "graph-1007")).await;

    assert_eq!(reply["audio_url"], Value::Null);
}

#[sqlx::test]
async fn a_failed_word_comes_back_with_another_sentence(pool: PgPool) {
    let app = taipei(&pool).await;
    add_words(&pool, 25).await;
    for n in 1..=25 {
        let word = format!("extra-{n}");
        add_card(&pool, LOCAL_USER_ID, &word, EARLIER, EARLIER).await;
    }

    let reply = answer(&app, attempt(10, "wrong")).await;

    // More than 20 other cards are due first, so the queue does not have it.
    let (_, queue) = app.get("/api/practice/queue").await;
    let queue = queue["items"].as_array().unwrap();
    assert_eq!(queue.len(), 20);
    assert!(queue.iter().all(|item| item["word_id"] != "subtle"));
    assert_eq!(
        reply["repeat"],
        json!({
            "after": 5,
            "item": {
                "word_id": "subtle",
                "sentence_id": "subtle-1002",
                "before": "There is a ",
                "after": " difference between the two words.",
                "first_letter": "s",
                "ending": "e",
                "pos": "adj.",
                "definition": "not obvious; hard to notice",
                "is_new": false,
            },
        })
    );

    // Answering it is a normal review.
    app.set_now(at("2027-01-02T12:05:00Z"));
    let again = with(attempt(11, "wrong"), "sentence_id", "subtle-1002");
    let reply = answer(&app, again).await;
    assert_eq!(reply["repeat"]["item"]["sentence_id"], "subtle-1003");
    assert_eq!(ratings(&pool).await, [1, 1]);
}

#[sqlx::test]
async fn the_repeat_is_the_item_the_queue_would_give(pool: PgPool) {
    let app = taipei(&pool).await;
    // Of the other two sentences, the third was seen longest ago.
    let day = |day: u8| format!("2026-12-0{day}T00:00:00Z");
    for (sentence, when) in [
        ("subtle-1001", day(1)),
        ("subtle-1002", day(3)),
        ("subtle-1003", day(2)),
    ] {
        add_review(&pool, LOCAL_USER_ID, "subtle", sentence, &when).await;
    }
    add_card(&pool, LOCAL_USER_ID, "subtle", EARLIER, NOW).await;

    let reply = answer(&app, attempt(10, "wrong")).await;

    let item = &reply["repeat"]["item"];
    assert_eq!(item["sentence_id"], "subtle-1003");
    let (_, queue) = app.get("/api/practice/queue").await;
    assert_eq!(*item, queue["items"][0]);
}

#[sqlx::test]
async fn a_failed_word_with_one_sentence_gets_it_again(pool: PgPool) {
    let app = taipei(&pool).await;
    let body = with(attempt(10, "wrong"), "word_id", "graph");

    let reply = answer(&app, with(body, "sentence_id", "graph-1007")).await;

    assert_eq!(reply["repeat"]["after"], 5);
    assert_eq!(reply["repeat"]["item"]["sentence_id"], "graph-1007");
}

#[sqlx::test]
async fn a_failed_word_that_cannot_be_shown_has_no_repeat(pool: PgPool) {
    let app = taipei(&pool).await;
    for (review, word, sentence, sql) in [
        (
            10,
            "subtle",
            "subtle-1001",
            "UPDATE words SET retired_at = now() WHERE id = 'subtle'",
        ),
        (
            11,
            "obtain",
            "obtain-1004",
            "UPDATE sentences SET retired_at = now() WHERE word_id = 'obtain'",
        ),
        (
            12,
            "effect",
            "effect-1006",
            "DELETE FROM definitions WHERE word_id = 'effect'",
        ),
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
        let body = with(attempt(review, "wrong"), "word_id", word);

        let reply = answer(&app, with(body, "sentence_id", sentence)).await;

        assert_eq!(reply["outcome"], "wrong", "{word}");
        assert_eq!(reply["repeat"], Value::Null, "{word}");
    }
    assert_eq!(stored(&pool).await, (3, 3));
}

#[sqlx::test]
async fn a_failed_review_sent_again_gets_the_same_repeat(pool: PgPool) {
    let app = taipei(&pool).await;
    let first = answer(&app, attempt(10, "wrong")).await;
    assert_eq!(first["repeat"]["item"]["sentence_id"], "subtle-1002");
    assert_eq!(answer(&app, attempt(10, "wrong")).await, first);

    // Even after the repeat was answered, and the word is no longer due.
    app.set_now(at("2027-01-02T12:05:00Z"));
    let again = with(attempt(11, "subtle"), "sentence_id", "subtle-1002");
    assert_eq!(answer(&app, again).await["outcome"], "correct");
    assert_eq!(answer(&app, attempt(10, "wrong")).await, first);
    assert_eq!(stored(&pool).await, (1, 2));
}

#[sqlx::test]
async fn failed_word_can_be_answered_again_in_the_same_session(pool: PgPool) {
    let app = taipei(&pool).await;
    answer(&app, attempt(10, "wrong")).await;

    app.set_now(at("2027-01-02T12:05:00Z"));
    let reply = answer(&app, attempt(11, "subtle")).await;

    assert_eq!(reply["outcome"], "correct");
    let reviews = reviews(&pool).await;
    assert_eq!(reviews.len(), 2);
    assert_eq!((reviews[0].rating, reviews[1].rating), (1, 3));
    assert!((reviews[1].elapsed_days - 0.00347).abs() < 0.00001);
    // The first review introduced the word, and that does not change.
    let times_kept: bool = sqlx::query_scalar(
        "SELECT introduced_at = $2 AND last_reviewed_at = $3 FROM cards WHERE user_id = $1",
    )
    .bind(LOCAL_USER_ID)
    .bind(at(NOW).to_sqlx())
    .bind(at("2027-01-02T12:05:00Z").to_sqlx())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(times_kept);

    // The saved memory is that of both reviews, in order.
    let scheduler = Scheduler::new();
    let first = scheduler.review(None, 0.0, Rating::Again).unwrap();
    let second = scheduler
        .review(Some(first.memory), reviews[1].elapsed_days, Rating::Good)
        .unwrap();
    let card: (f32, f32, f32, jiff_sqlx::Timestamp) = sqlx::query_as(
        "SELECT stability, stability_fast, difficulty, due_at FROM cards WHERE user_id = $1",
    )
    .bind(LOCAL_USER_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (card.0, card.1, card.2),
        (
            second.memory.stability,
            second.memory.stability_fast,
            second.memory.difficulty,
        )
    );
    let due = due_at(
        at("2027-01-02T12:05:00Z"),
        second.interval_days,
        Rating::Good,
        &TimeZone::get("Asia/Taipei").unwrap(),
    );
    // The database keeps microseconds.
    assert_eq!(card.3.to_jiff().as_microsecond(), due.as_microsecond());
}

#[sqlx::test]
async fn a_clock_that_moved_back_counts_as_no_time(pool: PgPool) {
    let app = taipei(&pool).await;
    answer(&app, attempt(10, "wrong")).await;
    // As if the first answer came from a server whose clock is ahead.
    sqlx::query("UPDATE cards SET last_reviewed_at = $1, due_at = $2")
        .bind(at("2027-01-02T13:00:00Z").to_sqlx())
        .bind(at(NOW).to_sqlx())
        .execute(&pool)
        .await
        .unwrap();

    answer(&app, attempt(11, "subtle")).await;

    let elapsed: Vec<f32> = sqlx::query_scalar("SELECT elapsed_days FROM reviews ORDER BY rating")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(elapsed, [0.0, 0.0]);
}

#[sqlx::test]
async fn same_review_sent_twice_counts_once(pool: PgPool) {
    let app = taipei(&pool).await;

    let first = answer(&app, attempt(10, "subtle")).await;
    // The card is no longer due. A different body changes nothing either.
    assert_eq!(answer(&app, attempt(10, "subtle")).await, first);
    assert_eq!(answer(&app, attempt(10, "wrong")).await, first);

    assert_eq!(stored(&pool).await, (1, 1));
}

// A real clock is finer than the database, and the reply must not depend on that.
#[sqlx::test]
async fn a_retry_gets_the_same_due_time(pool: PgPool) {
    let app = taipei(&pool).await;
    app.set_now(at("2027-01-02T12:00:00.123456789Z"));

    let failed = answer(&app, attempt(10, "wrong")).await;
    assert_eq!(answer(&app, attempt(10, "wrong")).await, failed);

    // A failed word is due at once, even at the very same moment.
    let hinted = with(attempt(11, "subtle"), "hint_used", true);
    let passed = answer(&app, hinted.clone()).await;
    assert_eq!(answer(&app, hinted).await, passed);
}

#[sqlx::test]
async fn same_review_sent_at_the_same_moment_counts_once(pool: PgPool) {
    let app = taipei(&pool).await;

    let body = attempt(10, "subtle");
    let (first, second) = send_together(&app, &pool, body.clone(), body).await;

    assert_eq!(first.0, 200, "{}", first.1);
    assert_eq!(first, second);
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test]
async fn second_tab_is_rejected(pool: PgPool) {
    let app = taipei(&pool).await;
    answer(&app, attempt(10, "subtle")).await;

    let reply = send(&app, attempt(11, "subtle")).await;

    assert_eq!(reply, error(409, "card_not_due"));
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test]
async fn only_one_of_two_tabs_answering_at_once_counts(pool: PgPool) {
    let app = taipei(&pool).await;

    let (first, second) =
        send_together(&app, &pool, attempt(10, "subtle"), attempt(11, "subtle")).await;

    let (won, lost) = if first.0 == 200 {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(won.0, 200, "{}", won.1);
    assert_eq!(lost, error(409, "card_not_due"));
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test]
async fn retired_sentence_still_saves(pool: PgPool) {
    let app = taipei(&pool).await;
    let (_, queue) = app.get("/api/practice/queue").await;
    assert_eq!(queue["items"][0]["sentence_id"], "subtle-1001");
    for sql in [
        "UPDATE words SET retired_at = now() WHERE id = 'subtle'",
        "UPDATE sentences SET retired_at = now() WHERE word_id = 'subtle'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }

    assert_eq!(
        answer(&app, attempt(10, "subtle")).await["outcome"],
        "correct"
    );
    assert_eq!(stored(&pool).await, (1, 1));
}

#[sqlx::test]
async fn mismatched_ids(pool: PgPool) {
    let app = taipei(&pool).await;

    for (field, id) in [
        ("sentence_id", "obtain-1004"),
        ("sentence_id", "subtle-9999"),
        ("word_id", "nope"),
        ("sentence_id", "subtle\0"),
        ("word_id", "subtle\0"),
    ] {
        let reply = send(&app, with(attempt(10, "subtle"), field, id)).await;
        assert_eq!(reply, error(422, "unknown_card"), "{field} {id:?}");
    }
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test]
async fn blank_answer(pool: PgPool) {
    let app = taipei(&pool).await;

    for value in [json!("  "), json!(""), Value::Null] {
        let reply = send(&app, with(attempt(10, ""), "answer", value)).await;
        assert_eq!(reply, error(400, "empty_answer"));
    }
    assert_eq!(stored(&pool).await, (0, 0));
}

#[sqlx::test]
async fn another_users_progress_is_left_alone(pool: PgPool) {
    let app = test_app(pool.clone(), at(NOW)).await;
    let other = add_user(&pool).await;
    // The other user's settings are updated first, so that a query that forgot
    // the user would read them.
    sqlx::query("UPDATE settings SET time_zone = 'America/New_York' WHERE user_id = $1")
        .bind(other)
        .execute(&pool)
        .await
        .unwrap();
    app.patch("/api/settings", json!({"time_zone": "Asia/Taipei"}))
        .await;
    // Their card is not due, and their review has the id that is sent below.
    add_card(&pool, other, "subtle", NOW, "2027-02-01T00:00:00Z").await;
    add_review(&pool, other, "subtle", "subtle-1001", NOW).await;
    let id: Uuid = sqlx::query_scalar("SELECT id FROM reviews WHERE user_id = $1")
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap();
    let snapshot = async || {
        sqlx::query_scalar::<_, String>(
            "SELECT concat(
                 (SELECT array_agg(c)::text FROM cards c WHERE user_id = $1),
                 (SELECT array_agg(r)::text FROM reviews r WHERE user_id = $1))",
        )
        .bind(other)
        .fetch_one(&pool)
        .await
        .unwrap()
    };
    let before = snapshot().await;

    let body = with(attempt(0, "subtle"), "review_id", id.to_string());
    let reply = answer(&app, body).await;

    assert_eq!(reply["outcome"], "correct");
    assert_eq!(reply["due_at"], "2027-01-06T16:00:00Z");
    assert_eq!(stored(&pool).await, (1, 1));
    assert_eq!(snapshot().await, before);
}
