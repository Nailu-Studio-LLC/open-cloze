//! Grades an answer and records the review.

use axum::Json;
use axum::extract::State;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use jiff_sqlx::ToSqlx;
use open_cloze_core::grading::{Rating, Verdict, check, rate};
use open_cloze_core::scheduling::{Memory, SECONDS_PER_DAY, due_at};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use crate::AppState;
use crate::auth::CurrentUser;
use crate::dto::{AttemptRequest, AttemptResponse, Credit, NearMissReason, Repeat, Reveal};
use crate::error::{ApiError, ApiJson, ErrorBody, ErrorCode, internal};
use crate::queue::load_repeat;

/// A failed word returns after this many other cards.
const REPEAT_AFTER: u32 = 5;

#[utoipa::path(post, path = "/api/practice/attempts",
    request_body = AttemptRequest,
    responses(
        (status = 200, body = AttemptResponse),
        (status = 400, description = "`invalid_request` or `empty_answer`", body = ErrorBody),
        (status = 403, description = "`bad_host` or `bad_origin`", body = ErrorBody),
        (status = 409, description = "`card_not_due`", body = ErrorBody),
        (status = 422, description = "`unknown_card`", body = ErrorBody),
        (status = 500, description = "`internal`", body = ErrorBody),
    ),
)]
// The typed answer is private: it must never be logged or stored.
pub(crate) async fn attempts(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    ApiJson(attempt): ApiJson<AttemptRequest>,
) -> Result<Json<AttemptResponse>, ApiError> {
    let mut tx = state.pool.begin().await?;
    let sentence = Sentence::load(&mut tx, &attempt.word_id, &attempt.sentence_id)
        .await?
        .ok_or(ApiError(ErrorCode::UnknownCard))?;
    // `None` when the user gave up.
    let answer = match attempt.answer.as_deref() {
        _ if attempt.gave_up => None,
        Some(answer) if !answer.trim().is_empty() => Some(answer),
        _ => return Err(ApiError(ErrorCode::EmptyAnswer)),
    };

    // Attempts at one word take turns, until the transaction ends. A lock on
    // the card would not do: a new word has no card yet.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("{user}:{}", attempt.word_id))
        .execute(&mut *tx)
        .await?;

    if let Some(review) = Stored::load(&mut tx, user, attempt.review_id).await? {
        // The content is that of the review, whatever this request says.
        let sentence = Sentence::load(&mut tx, &review.word_id, &review.sentence_id)
            .await?
            .ok_or_else(|| internal("a review has no sentence"))?;
        let repeat = review.repeat(&mut tx, user).await?;
        return Ok(Json(sentence.reveal(&review, repeat)));
    }

    // Read after the lock, so that times follow the order of the reviews. Cut
    // to microseconds, which is all the database keeps.
    let now = Timestamp::from_microsecond((state.clock)().as_microsecond())?;
    let card = Card::load(&mut tx, user, &attempt.word_id).await?;
    if card
        .as_ref()
        .is_some_and(|card| card.due_at.to_jiff() > now)
    {
        return Err(ApiError(ErrorCode::CardNotDue));
    }

    let verdict = answer.map_or(Verdict::Wrong, |answer| {
        check(
            answer,
            &sentence.answer,
            &sentence.forms,
            &sentence.alternatives,
            &state.lexicon,
        )
    });
    let near_miss = match verdict {
        Verdict::OtherForm => Some(NearMissReason::OtherForm),
        Verdict::Typo => Some(NearMissReason::Typo),
        Verdict::Alternative => Some(NearMissReason::Alternative),
        Verdict::Correct | Verdict::Wrong => None,
    };
    if !attempt.second_try
        && let Some(reason) = near_miss
    {
        return Ok(Json(AttemptResponse::NearMiss { reason }));
    }
    let rating = rate(verdict == Verdict::Correct, attempt.hint_used);

    let elapsed_days = card.as_ref().map_or(0.0, |card| {
        let seconds = now
            .duration_since(card.last_reviewed_at.to_jiff())
            .as_secs_f64();
        // The clock can move backwards between two servers.
        (seconds / SECONDS_PER_DAY).max(0.0) as f32
    });
    let memory = card.map(|card| Memory {
        stability: card.stability,
        stability_fast: card.stability_fast,
        difficulty: card.difficulty,
    });
    let reviewed = state
        .scheduler
        .review(memory, elapsed_days, rating)
        .map_err(internal)?;
    let time_zone: String = sqlx::query_scalar("SELECT time_zone FROM settings WHERE user_id = $1")
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    let due = due_at(
        now,
        reviewed.interval_days,
        rating,
        &TimeZone::get(&time_zone)?,
    );

    // `introduced_at` is left out of the update: it is the first review's.
    sqlx::query(
        "INSERT INTO cards (user_id, word_id, stability, stability_fast, difficulty,
             due_at, last_reviewed_at, introduced_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
         ON CONFLICT (user_id, word_id) DO UPDATE SET stability = excluded.stability,
             stability_fast = excluded.stability_fast, difficulty = excluded.difficulty,
             due_at = excluded.due_at, last_reviewed_at = excluded.last_reviewed_at",
    )
    .bind(user)
    .bind(&attempt.word_id)
    .bind(reviewed.memory.stability)
    .bind(reviewed.memory.stability_fast)
    .bind(reviewed.memory.difficulty)
    .bind(due.to_sqlx())
    .bind(now.to_sqlx())
    .execute(&mut *tx)
    .await?;
    // The reply is built from the row as stored, like that of a retry.
    let review: Stored = sqlx::query_as(
        "INSERT INTO reviews (user_id, id, word_id, sentence_id, rating, hint_used,
             reviewed_at, elapsed_days, due_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         RETURNING word_id, sentence_id, rating, reviewed_at, due_at",
    )
    .bind(user)
    .bind(attempt.review_id)
    .bind(&attempt.word_id)
    .bind(&attempt.sentence_id)
    .bind(stored_rating(rating))
    .bind(attempt.hint_used)
    .bind(now.to_sqlx())
    .bind(elapsed_days)
    .bind(due.to_sqlx())
    .fetch_one(&mut *tx)
    .await?;
    let repeat = review.repeat(&mut tx, user).await?;
    tx.commit().await?;

    Ok(Json(sentence.reveal(&review, repeat)))
}

/// The number that `reviews.rating` holds.
fn stored_rating(rating: Rating) -> i16 {
    match rating {
        Rating::Again => 1,
        Rating::Hard => 2,
        Rating::Good => 3,
    }
}

/// A sentence and its word. Retired ones count: a user can still hold them.
#[derive(FromRow)]
struct Sentence {
    before: String,
    answer: String,
    after: String,
    source: String,
    source_id: String,
    author: String,
    licence: String,
    audio: Option<String>,
    alternatives: Vec<String>,
    forms: Vec<String>,
}

impl Sentence {
    /// `None` if there is no such sentence of this word.
    async fn load(db: &mut PgConnection, word: &str, id: &str) -> sqlx::Result<Option<Self>> {
        // Postgres refuses text with a NUL, and no id has one.
        if word.contains('\0') || id.contains('\0') {
            return Ok(None);
        }
        sqlx::query_as(
            "SELECT s.before, s.answer, s.after, s.source, s.source_id, s.author,
                 s.licence, s.audio, s.alternatives, w.forms
             FROM sentences s JOIN words w ON w.id = s.word_id
             WHERE s.id = $1 AND s.word_id = $2",
        )
        .bind(id)
        .bind(word)
        .fetch_optional(db)
        .await
    }

    /// The reply for a recorded review of this sentence.
    fn reveal(self, review: &Stored, repeat: Option<Repeat>) -> AttemptResponse {
        let url = match self.source.as_str() {
            "tatoeba" => format!("https://tatoeba.org/en/sentences/show/{}", self.source_id),
            _ => String::new(),
        };
        let reveal = Reveal {
            sentence: format!("{}{}{}", self.before, self.answer, self.after),
            answer: self.answer,
            audio_url: self.audio.map(|file| format!("/audio/{file}")),
            credit: Credit {
                author: self.author,
                url,
                licence: self.licence,
            },
            due_at: review.due_at.to_jiff().to_string(),
            repeat,
        };
        if review.failed() {
            AttemptResponse::Wrong(reveal)
        } else {
            AttemptResponse::Correct(reveal)
        }
    }
}

/// What the reply needs from a recorded review.
#[derive(FromRow)]
struct Stored {
    word_id: String,
    sentence_id: String,
    rating: i16,
    reviewed_at: jiff_sqlx::Timestamp,
    due_at: jiff_sqlx::Timestamp,
}

impl Stored {
    async fn load(db: &mut PgConnection, user: Uuid, id: Uuid) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT word_id, sentence_id, rating, reviewed_at, due_at
             FROM reviews WHERE user_id = $1 AND id = $2",
        )
        .bind(user)
        .bind(id)
        .fetch_optional(db)
        .await
    }

    fn failed(&self) -> bool {
        self.rating == stored_rating(Rating::Again)
    }

    /// How the word comes back, if it failed and can still be shown.
    async fn repeat(&self, db: &mut PgConnection, user: Uuid) -> sqlx::Result<Option<Repeat>> {
        if !self.failed() {
            return Ok(None);
        }
        let item = load_repeat(db, user, &self.word_id, self.reviewed_at).await?;
        Ok(item.map(|item| Repeat {
            after: REPEAT_AFTER,
            item,
        }))
    }
}

/// What the user remembers of a word, and when it is due.
#[derive(FromRow)]
struct Card {
    stability: f32,
    stability_fast: f32,
    difficulty: f32,
    due_at: jiff_sqlx::Timestamp,
    last_reviewed_at: jiff_sqlx::Timestamp,
}

impl Card {
    async fn load(db: &mut PgConnection, user: Uuid, word: &str) -> sqlx::Result<Option<Self>> {
        sqlx::query_as(
            "SELECT stability, stability_fast, difficulty, due_at, last_reviewed_at
             FROM cards WHERE user_id = $1 AND word_id = $2",
        )
        .bind(user)
        .bind(word)
        .fetch_optional(db)
        .await
    }
}
