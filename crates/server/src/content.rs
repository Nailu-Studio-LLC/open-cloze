//! Loads the content files into Postgres.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, bail};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use sqlx::PgPool;

/// What one load did.
#[derive(Debug)]
pub struct LoadReport {
    /// Words in the files.
    pub words: usize,
    /// Sentences in the files.
    pub sentences: usize,
    /// Words and sentences that this load retired.
    pub retired: u64,
}

/// One line of `words.jsonl`.
#[derive(Deserialize)]
struct Word {
    id: String,
    word: String,
    pos: String,
    rank: i32,
    forms: Vec<String>,
    /// By language code.
    definitions: BTreeMap<String, Definition>,
}

#[derive(Deserialize)]
struct Definition {
    text: String,
    modified: bool,
}

/// One line of `sentences.jsonl`.
#[derive(Deserialize)]
struct Sentence {
    id: String,
    word_id: String,
    position: i32,
    before: String,
    answer: String,
    after: String,
    source: String,
    source_id: String,
    author: String,
    licence: String,
    audio: Option<String>,
    #[serde(default)]
    alternatives: Option<Vec<String>>,
}

/// Makes the database match `words.jsonl` and `sentences.jsonl` in `dir`.
/// Entries that are no longer there are retired, not deleted. Nothing changes
/// if any line is wrong or a file is empty.
pub async fn load_content(pool: &PgPool, dir: &Path) -> anyhow::Result<LoadReport> {
    let words: Vec<Word> = read_lines(&dir.join("words.jsonl"), |word: &Word| &word.id)?;
    let word_ids: Vec<&str> = words.iter().map(|word| word.id.as_str()).collect();
    let known: HashSet<&str> = word_ids.iter().copied().collect();

    let path = dir.join("sentences.jsonl");
    let sentences: Vec<Sentence> = read_lines(&path, |sentence: &Sentence| &sentence.id)?;
    // Blank lines are not allowed, so the index gives the line number.
    for (index, sentence) in sentences.iter().enumerate() {
        if !known.contains(sentence.word_id.as_str()) {
            bail!(
                "{} line {}: unknown word `{}`",
                path.display(),
                index + 1,
                sentence.word_id
            );
        }
    }
    let sentence_ids: Vec<&str> = sentences.iter().map(|s| s.id.as_str()).collect();

    let mut tx = pool.begin().await?;

    for word in &words {
        sqlx::query(
            "INSERT INTO words (id, word, pos, rank, forms) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (id) DO UPDATE SET word = excluded.word, pos = excluded.pos,
                 rank = excluded.rank, forms = excluded.forms, retired_at = NULL",
        )
        .bind(&word.id)
        .bind(&word.word)
        .bind(&word.pos)
        .bind(word.rank)
        .bind(&word.forms)
        .execute(&mut *tx)
        .await?;
    }

    // Nothing refers to a definition, so they are simply replaced.
    sqlx::query("DELETE FROM definitions WHERE word_id = ANY($1)")
        .bind(&word_ids)
        .execute(&mut *tx)
        .await?;
    for word in &words {
        for (language, definition) in &word.definitions {
            sqlx::query(
                "INSERT INTO definitions (word_id, language, text, modified)
                 VALUES ($1, $2, $3, $4)",
            )
            .bind(&word.id)
            .bind(language)
            .bind(&definition.text)
            .bind(definition.modified)
            .execute(&mut *tx)
            .await?;
        }
    }

    for sentence in &sentences {
        sqlx::query(
            "INSERT INTO sentences (id, word_id, position, before, answer, after,
                 source, source_id, author, licence, audio, alternatives)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
             ON CONFLICT (id) DO UPDATE SET word_id = excluded.word_id,
                 position = excluded.position, before = excluded.before,
                 answer = excluded.answer, after = excluded.after,
                 source = excluded.source, source_id = excluded.source_id,
                 author = excluded.author, licence = excluded.licence,
                 audio = excluded.audio, alternatives = excluded.alternatives,
                 retired_at = NULL",
        )
        .bind(&sentence.id)
        .bind(&sentence.word_id)
        .bind(sentence.position)
        .bind(&sentence.before)
        .bind(&sentence.answer)
        .bind(&sentence.after)
        .bind(&sentence.source)
        .bind(&sentence.source_id)
        .bind(&sentence.author)
        .bind(&sentence.licence)
        .bind(&sentence.audio)
        .bind(sentence.alternatives.as_deref().unwrap_or(&[]))
        .execute(&mut *tx)
        .await?;
    }

    let mut retired = 0;
    for (sql, ids) in [
        (
            "UPDATE words SET retired_at = now() WHERE retired_at IS NULL AND id <> ALL($1)",
            &word_ids,
        ),
        (
            "UPDATE sentences SET retired_at = now() WHERE retired_at IS NULL AND id <> ALL($1)",
            &sentence_ids,
        ),
    ] {
        let result = sqlx::query(sql).bind(ids).execute(&mut *tx).await?;
        retired += result.rows_affected();
    }

    tx.commit().await?;
    Ok(LoadReport {
        words: words.len(),
        sentences: sentences.len(),
        retired,
    })
}

/// Reads `lexicon.txt` in `dir`: one English word form a line.
pub fn load_lexicon(dir: &Path) -> anyhow::Result<HashSet<String>> {
    let text = read(&dir.join("lexicon.txt"))?;
    Ok(text
        .lines()
        .map(|line| line.trim().to_lowercase())
        .filter(|word| !word.is_empty())
        .collect())
}

fn read(path: &Path) -> anyhow::Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

/// Reads a JSON Lines file in which every `id` is different. An empty file is an
/// error: loading it would retire everything.
fn read_lines<T: DeserializeOwned>(path: &Path, id: fn(&T) -> &String) -> anyhow::Result<Vec<T>> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    for (index, line) in read(path)?.lines().enumerate() {
        let place = || format!("{} line {}", path.display(), index + 1);
        let entry: T = serde_json::from_str(line).with_context(place)?;
        if !seen.insert(id(&entry).clone()) {
            bail!("{}: duplicate id `{}`", place(), id(&entry));
        }
        entries.push(entry);
    }
    if entries.is_empty() {
        bail!("{} is empty", path.display());
    }
    Ok(entries)
}
