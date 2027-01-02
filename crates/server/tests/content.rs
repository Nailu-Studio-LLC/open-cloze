//! Loading the content files into Postgres.

use std::fs;
use std::path::{Path, PathBuf};

use open_cloze_server::auth::{LOCAL_USER_ID, ensure_local_user};
use open_cloze_server::content::{load_content, load_lexicon};
use sqlx::PgPool;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/content")
}

/// A copy of the fixtures, with each file's text passed through `edit`.
fn edited(name: &str, edit: impl Fn(&str, String) -> String) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    fs::create_dir_all(&dir).unwrap();
    for file in ["words.jsonl", "sentences.jsonl", "lexicon.txt"] {
        let text = fs::read_to_string(fixtures().join(file)).unwrap();
        fs::write(dir.join(file), edit(file, text)).unwrap();
    }
    dir
}

fn without_graph(name: &str) -> PathBuf {
    edited(name, |_, text| {
        text.lines()
            .filter(|line| !line.contains("graph"))
            .map(|line| format!("{line}\n"))
            .collect()
    })
}

/// Every content row as text, to see whether anything changed.
async fn snapshot(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT w::text FROM words w
         UNION ALL SELECT d::text FROM definitions d
         UNION ALL SELECT s::text FROM sentences s
         ORDER BY 1",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn count(pool: &PgPool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

#[sqlx::test]
async fn loading_twice_changes_nothing(pool: PgPool) {
    let first = load_content(&pool, &fixtures()).await.unwrap();
    assert_eq!((first.words, first.sentences, first.retired), (4, 7, 0));
    let before = snapshot(&pool).await;
    assert_eq!(before.len(), 4 + 4 + 7);

    let second = load_content(&pool, &fixtures()).await.unwrap();
    assert_eq!(second.retired, 0);
    assert_eq!(snapshot(&pool).await, before);
}

#[sqlx::test]
async fn missing_entries_are_retired_not_deleted(pool: PgPool) {
    load_content(&pool, &fixtures()).await.unwrap();
    ensure_local_user(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO cards (user_id, word_id, stability, stability_fast, difficulty,
                            due_at, last_reviewed_at, introduced_at)
         VALUES ($1, 'graph', 1, 1, 5, now(), now(), now())",
    )
    .bind(LOCAL_USER_ID)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO reviews (user_id, id, word_id, sentence_id, rating, hint_used,
                              reviewed_at, elapsed_days, due_at)
         VALUES ($1, $1, 'graph', 'graph-1007', 3, false, now(), 0, now())",
    )
    .bind(LOCAL_USER_ID)
    .execute(&pool)
    .await
    .unwrap();

    let dir = without_graph("retired");
    let report = load_content(&pool, &dir).await.unwrap();
    // The word and its sentence.
    assert_eq!((report.words, report.retired), (3, 2));
    let retired = "SELECT count(*) FROM words WHERE retired_at IS NOT NULL AND id = 'graph'";
    assert_eq!(count(&pool, retired).await, 1);
    let retired = "SELECT count(*) FROM sentences WHERE retired_at IS NOT NULL";
    assert_eq!(count(&pool, retired).await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM cards").await, 1);
    assert_eq!(count(&pool, "SELECT count(*) FROM reviews").await, 1);

    // The retirement date does not move on the next load.
    let before = snapshot(&pool).await;
    assert_eq!(load_content(&pool, &dir).await.unwrap().retired, 0);
    assert_eq!(snapshot(&pool).await, before);
}

#[sqlx::test]
async fn returning_entries_are_restored(pool: PgPool) {
    load_content(&pool, &fixtures()).await.unwrap();
    load_content(&pool, &without_graph("restored"))
        .await
        .unwrap();
    load_content(&pool, &fixtures()).await.unwrap();

    let words = "SELECT count(*) FROM words WHERE retired_at IS NULL";
    assert_eq!(count(&pool, words).await, 4);
    let sentences = "SELECT count(*) FROM sentences WHERE retired_at IS NULL";
    assert_eq!(count(&pool, sentences).await, 7);
}

#[sqlx::test]
async fn changed_entries_are_updated(pool: PgPool) {
    load_content(&pool, &fixtures()).await.unwrap();
    let dir = edited("updated", |_, text| {
        text.replace("hard to notice", "not easy to see")
            .replace(r#""rank":212"#, r#""rank":7"#)
            .replace(" hints.", " clues.")
    });
    load_content(&pool, &dir).await.unwrap();

    let sql = "SELECT count(*) FROM words w
               JOIN definitions d ON d.word_id = w.id
               JOIN sentences s ON s.word_id = w.id
               WHERE w.rank = 7 AND d.text LIKE '%not easy to see' AND s.after = ' clues.'";
    assert_eq!(count(&pool, sql).await, 1);
}

#[sqlx::test]
async fn alternatives_are_loaded_and_updated(pool: PgPool) {
    load_content(&pool, &fixtures()).await.unwrap();
    let load = async |id: &str| {
        sqlx::query_scalar::<_, Vec<String>>("SELECT alternatives FROM sentences WHERE id = $1")
            .bind(id)
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    assert_eq!(load("obtain-1004").await, ["get", "acquire"]);
    assert!(load("subtle-1001").await.is_empty());
    assert!(load("obtain-1005").await.is_empty());
    assert!(load("graph-1007").await.is_empty());

    let dir = edited("cleared-alternatives", |file, text| match file {
        "sentences.jsonl" => text.replace(
            r#""alternatives":["get","acquire"]"#,
            r#""alternatives":[]"#,
        ),
        _ => text,
    });
    load_content(&pool, &dir).await.unwrap();
    assert!(load("obtain-1004").await.is_empty());
}

#[sqlx::test]
async fn unknown_fields_are_ignored(pool: PgPool) {
    let dir = edited("unknown-field", |file, text| match file {
        "lexicon.txt" => text,
        _ => text.replace(r#"{"id":"#, r#"{"later":[1],"id":"#),
    });
    assert_eq!(load_content(&pool, &dir).await.unwrap().words, 4);
}

/// Loads the fixtures, then a broken copy of them, and returns the error.
async fn rejected(pool: &PgPool, name: &str, file: &str, edit: fn(String) -> String) -> String {
    load_content(pool, &fixtures()).await.unwrap();
    let before = snapshot(pool).await;
    // A change that would show if part of the load were kept.
    let dir = edited(name, |current, text| {
        let text = text.replace("hard to notice", "not easy to see");
        if current == file { edit(text) } else { text }
    });
    let error = load_content(pool, &dir).await.err().unwrap();
    assert_eq!(snapshot(pool).await, before);
    format!("{error:#}")
}

#[sqlx::test]
async fn a_bad_line_changes_nothing(pool: PgPool) {
    let error = rejected(&pool, "bad-line", "sentences.jsonl", |text| {
        text + "{\"id\":\n"
    })
    .await;
    assert!(error.contains("sentences.jsonl line 8"), "{error}");
}

#[sqlx::test]
async fn an_empty_file_changes_nothing(pool: PgPool) {
    for file in ["words.jsonl", "sentences.jsonl"] {
        let error = rejected(&pool, "empty-file", file, |_| String::new()).await;
        assert!(error.ends_with(&format!("{file} is empty")), "{error}");
    }
}

#[sqlx::test]
async fn a_sentence_without_its_word_is_an_error(pool: PgPool) {
    let error = rejected(&pool, "no-word", "sentences.jsonl", |text| {
        text.replace(r#""word_id":"obtain""#, r#""word_id":"nope""#)
    })
    .await;
    assert!(error.contains("sentences.jsonl line 4"), "{error}");
    assert!(error.contains("nope"), "{error}");
}

#[sqlx::test]
async fn a_duplicate_word_id_is_an_error(pool: PgPool) {
    let error = rejected(&pool, "duplicate-word", "words.jsonl", |text| {
        let first = text.lines().next().unwrap().to_owned();
        text + &first + "\n"
    })
    .await;
    assert!(error.contains("words.jsonl line 5"), "{error}");
}

#[sqlx::test]
async fn a_duplicate_sentence_id_is_an_error(pool: PgPool) {
    let error = rejected(&pool, "duplicate-sentence", "sentences.jsonl", |text| {
        let first = text.lines().next().unwrap().to_owned();
        text + &first + "\n"
    })
    .await;
    assert!(error.contains("sentences.jsonl line 8"), "{error}");
}

#[test]
fn the_lexicon_is_lowercase_and_has_no_blank_entries() {
    let dir = edited("lexicon", |file, text| match file {
        "lexicon.txt" => "Affect \n\n effect\n".to_owned(),
        _ => text,
    });
    let lexicon = load_lexicon(&dir).unwrap();
    assert_eq!(lexicon.len(), 2);
    assert!(lexicon.contains("affect") && lexicon.contains("effect"));
}
