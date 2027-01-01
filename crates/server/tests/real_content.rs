//! The committed content in `content/data`.

mod common;

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use common::{at, test_app_with};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test]
async fn real_content_can_be_practised(pool: PgPool) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let answers: HashMap<String, String> = fs::read_to_string(dir.join("sentences.jsonl"))
        .unwrap()
        .lines()
        .map(|line| {
            let sentence: Value = serde_json::from_str(line).unwrap();
            let field = |name: &str| sentence[name].as_str().unwrap().to_string();
            (field("id"), field("answer"))
        })
        .collect();
    let app = test_app_with(pool, at("2027-01-02T12:00:00Z"), &dir).await;

    let (status, queue) = app.get("/api/practice/queue").await;
    assert_eq!(status, 200);
    let cards = queue["items"].as_array().unwrap();
    assert_eq!(cards.len(), 10);

    for (number, card) in (1..).zip(cards) {
        let (status, reply) = app
            .post(
                "/api/practice/attempts",
                json!({
                    "review_id": Uuid::from_u128(number),
                    "word_id": card["word_id"],
                    "sentence_id": card["sentence_id"],
                    "answer": answers[card["sentence_id"].as_str().unwrap()],
                    "gave_up": false,
                    "hint_used": false,
                    "second_try": false,
                }),
            )
            .await;
        assert_eq!((status, &reply["outcome"]), (200, &json!("correct")));
    }

    let (_, summary) = app.get("/api/practice/summary").await;
    assert_eq!(summary, json!({"reviews_due": 0, "new_left": 0}));
    let (_, queue) = app.get("/api/practice/queue").await;
    assert_eq!(queue, json!({"items": []}));
}
