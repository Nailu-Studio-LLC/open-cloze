//! Helpers shared by the HTTP tests.

// Each test file compiles this module and uses only part of it.
#![allow(dead_code)]

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, header};
use jiff::Timestamp;
use jiff_sqlx::ToSqlx;
use open_cloze_server::auth::ensure_local_user;
use open_cloze_server::config::Config;
use open_cloze_server::content::load_content;
use open_cloze_server::{AppState, app};
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;
use uuid::Uuid;

/// The configuration for local mode, with `vars` added.
pub fn config(vars: &[(&str, &str)]) -> Config {
    Config::from_vars(|name| {
        let base = [
            ("AUTH_MODE", "local"),
            ("DATABASE_URL", "postgres://unused"),
        ];
        let mut all = vars.iter().chain(&base);
        all.find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_string())
    })
    .unwrap()
}

/// A state for requests that never get an answer from the database.
pub fn offline_state(vars: &[(&str, &str)]) -> AppState {
    let pool = PgPoolOptions::new()
        .acquire_timeout(Duration::from_millis(200))
        .connect_lazy("postgres://127.0.0.1:1/none")
        .unwrap();
    AppState::new(pool, config(vars), HashSet::new())
}

/// The server on a test database, with a clock that the test sets.
pub struct TestApp {
    router: Router,
    now: Arc<Mutex<Timestamp>>,
}

/// A server with the local user and the fixture content, at the time `now`.
pub async fn test_app(pool: PgPool, now: Timestamp) -> TestApp {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/content");
    test_app_with(pool, now, &fixtures).await
}

/// A server with the local user and the content in `dir`, at the time `now`.
pub async fn test_app_with(pool: PgPool, now: Timestamp, dir: &Path) -> TestApp {
    ensure_local_user(&pool).await.unwrap();
    load_content(&pool, dir).await.unwrap();

    let now = Arc::new(Mutex::new(now));
    let clock = now.clone();
    let mut state = AppState::new(pool, config(&[]), HashSet::new());
    state.clock = Arc::new(move || *clock.lock().unwrap());
    TestApp {
        router: app(state),
        now,
    }
}

impl TestApp {
    pub fn set_now(&self, now: Timestamp) {
        *self.now.lock().unwrap() = now;
    }

    pub async fn get(&self, path: &str) -> (u16, Value) {
        self.send("GET", path, None).await
    }

    pub async fn post(&self, path: &str, json: Value) -> (u16, Value) {
        self.send("POST", path, Some(json)).await
    }

    pub async fn patch(&self, path: &str, json: Value) -> (u16, Value) {
        self.send("PATCH", path, Some(json)).await
    }

    /// The status and the JSON body, sent as the web app on this host would.
    async fn send(&self, method: &str, path: &str, json: Option<Value>) -> (u16, Value) {
        let request = Request::builder()
            .method(method)
            .uri(path)
            .header(header::HOST, "localhost")
            .header(header::ORIGIN, "http://localhost")
            .header(header::CONTENT_TYPE, "application/json");
        let body = json.map_or_else(Body::empty, |json| Body::from(json.to_string()));
        let response = self
            .router
            .clone()
            .oneshot(request.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status().as_u16();
        let bytes = to_bytes(response.into_body(), 100_000).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }
}

pub fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

/// Adds another user, with default settings.
pub async fn add_user(pool: &PgPool) -> Uuid {
    let id = Uuid::from_u128(2);
    for sql in [
        "INSERT INTO users (id) VALUES ($1)",
        "INSERT INTO settings (user_id) VALUES ($1)",
    ] {
        sqlx::query(sql).bind(id).execute(pool).await.unwrap();
    }
    id
}

/// Adds `count` words named `extra-N`, ranked after the fixtures, each with one
/// sentence and a definition.
pub async fn add_words(pool: &PgPool, count: i32) {
    for sql in [
        "INSERT INTO words (id, word, pos, rank, forms)
         SELECT 'extra-' || n, 'extra', 'noun', 1000 + n, '{}' FROM generate_series(1, $1) n",
        "INSERT INTO definitions (word_id, language, text, modified)
         SELECT 'extra-' || n, 'en', 'more', false FROM generate_series(1, $1) n",
        "INSERT INTO sentences (id, word_id, position, before, answer, after,
             source, source_id, author, licence)
         SELECT 'extra-' || n || '-s', 'extra-' || n, 1, 'One ', 'extra', '.',
             'test', n::text, 'test', 'test' FROM generate_series(1, $1) n",
    ] {
        sqlx::query(sql).bind(count).execute(pool).await.unwrap();
    }
}

/// Adds a card that was introduced at `introduced` and is due at `due`.
pub async fn add_card(pool: &PgPool, user: Uuid, word: &str, introduced: &str, due: &str) {
    sqlx::query(
        "INSERT INTO cards (user_id, word_id, stability, stability_fast, difficulty,
             due_at, last_reviewed_at, introduced_at)
         VALUES ($1, $2, 1, 1, 5, $3, $4, $4)",
    )
    .bind(user)
    .bind(word)
    .bind(at(due).to_sqlx())
    .bind(at(introduced).to_sqlx())
    .execute(pool)
    .await
    .unwrap();
}

/// Adds a review of a sentence.
pub async fn add_review(pool: &PgPool, user: Uuid, word: &str, sentence: &str, when: &str) {
    sqlx::query(
        "INSERT INTO reviews (user_id, id, word_id, sentence_id, rating, hint_used,
             reviewed_at, elapsed_days, due_at)
         VALUES ($1, gen_random_uuid(), $2, $3, 3, false, $4, 0, $4)",
    )
    .bind(user)
    .bind(word)
    .bind(sentence)
    .bind(at(when).to_sqlx())
    .execute(pool)
    .await
    .unwrap();
}
