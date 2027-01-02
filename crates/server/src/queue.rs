//! What to practise now: the summary, the queue and "more new".

use axum::Json;
use axum::extract::State;
use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use jiff_sqlx::ToSqlx;
use open_cloze_core::hint::ending;
use open_cloze_core::scheduling::day_start;
use sqlx::{FromRow, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use crate::AppState;
use crate::auth::CurrentUser;
use crate::dto::{PracticeItem, Queue, QueueParams, Summary};
use crate::error::{ApiError, ApiQuery, ErrorBody};

/// The most cards in one reply.
const QUEUE_SIZE: i64 = 20;

/// How many new words "more new" adds.
const MORE_NEW: i64 = 10;

/// Words that can be shown, in the language `$2`: not retired, with a
/// definition and at least one sentence that is not retired.
macro_rules! shown_words {
    () => {
        "WITH shown AS (
             SELECT w.id, w.word, w.pos, w.rank, d.text AS definition
             FROM words w
             JOIN definitions d ON d.word_id = w.id AND d.language = $2
             WHERE w.retired_at IS NULL AND EXISTS (
                 SELECT FROM sentences s WHERE s.word_id = w.id AND s.retired_at IS NULL
             )
         )"
    };
}

/// The items for the words in `picked`, each with the sentence that was seen
/// least recently. `$seen` can limit which reviews `r` count as seen.
macro_rules! items_from_picked {
    ($seen:literal) => {
        concat!(
            " SELECT p.id AS word_id, s.id AS sentence_id, s.before, s.after,
                 p.word, s.answer, p.pos, p.definition, p.is_new
             FROM picked p
             CROSS JOIN LATERAL (
                 SELECT id, before, answer, after FROM sentences
                 WHERE word_id = p.id AND retired_at IS NULL
                 -- Never seen first, then the one seen longest ago.
                 ORDER BY (
                     SELECT max(r.reviewed_at) FROM reviews r
                     WHERE r.user_id = $1 AND r.word_id = p.id
                         AND r.sentence_id = sentences.id ",
            $seen,
            "
                 ) NULLS FIRST, position, id
                 LIMIT 1
             ) s"
        )
    };
}

#[utoipa::path(get, path = "/api/practice/summary", responses(
    (status = 200, body = Summary),
    (status = 403, description = "`bad_host`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
pub(crate) async fn summary(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Summary>, ApiError> {
    let now = (state.clock)();
    let mut tx = snapshot(&state).await?;
    let today = Today::load(&mut tx, user, now, false).await?;
    let counts = Counts::load(&mut tx, user, &today, &[]).await?;
    tx.commit().await?;
    Ok(Json(counts.summary(&today)))
}

#[utoipa::path(get, path = "/api/practice/queue",
    params(
        ("exclude" = Option<String>, Query,
         description = "Comma-separated word ids that the client already holds"),
    ),
    responses(
        (status = 200, body = Queue),
        (status = 400, description = "`invalid_request`", body = ErrorBody),
        (status = 403, description = "`bad_host`", body = ErrorBody),
        (status = 500, description = "`internal`", body = ErrorBody),
    ),
)]
pub(crate) async fn queue(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
    ApiQuery(params): ApiQuery<QueueParams>,
) -> Result<Json<Queue>, ApiError> {
    // Postgres refuses text with a NUL, and no word id has one.
    let exclude: Vec<&str> = params
        .exclude
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .filter(|id| !id.is_empty() && !id.contains('\0'))
        .collect();

    let now = (state.clock)();
    let mut tx = snapshot(&state).await?;
    let today = Today::load(&mut tx, user, now, false).await?;
    let counts = Counts::load(&mut tx, user, &today, &exclude).await?;
    // The client still holds the excluded new words, so they count as taken.
    let new_limit = (counts.summary(&today).new_left - counts.held).max(0);
    let items = load_items(&mut tx, user, &today, &exclude, new_limit).await?;
    tx.commit().await?;
    Ok(Json(Queue { items }))
}

/// Adds 10 new words to today.
#[utoipa::path(post, path = "/api/practice/more-new", responses(
    (status = 200, body = Summary),
    (status = 403, description = "`bad_host` or `bad_origin`", body = ErrorBody),
    (status = 500, description = "`internal`", body = ErrorBody),
))]
pub(crate) async fn more_new(
    State(state): State<AppState>,
    CurrentUser(user): CurrentUser,
) -> Result<Json<Summary>, ApiError> {
    let now = (state.clock)();
    let mut tx = state.pool.begin().await?;
    // The lock makes two calls at the same time add 20, not 10.
    let mut today = Today::load(&mut tx, user, now, true).await?;
    let counts = Counts::load(&mut tx, user, &today, &[]).await?;
    // Start from what is used up, so that all 10 are available even if the
    // daily limit was lowered below it.
    today.extra_new = today.extra_new.max(counts.introduced - today.new_per_day) + MORE_NEW;
    sqlx::query("UPDATE settings SET extra_new = $2, extra_new_day = $3 WHERE user_id = $1")
        .bind(user)
        .bind(i32::try_from(today.extra_new).unwrap_or(i32::MAX))
        .bind(today.date.to_sqlx())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(counts.summary(&today)))
}

/// A transaction whose queries all see the database at the same moment.
async fn snapshot(state: &AppState) -> sqlx::Result<Transaction<'static, Postgres>> {
    state
        .pool
        .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .await
}

/// The user's settings, applied to their local day.
struct Today {
    now: Timestamp,
    start: Timestamp,
    date: Date,
    language: String,
    new_per_day: i64,
    /// New words added to this day with "more new".
    extra_new: i64,
}

impl Today {
    /// With `lock`, other changes to the settings wait for this transaction.
    async fn load(
        db: &mut PgConnection,
        user: Uuid,
        now: Timestamp,
        lock: bool,
    ) -> Result<Self, ApiError> {
        #[derive(FromRow)]
        struct Row {
            new_per_day: i32,
            time_zone: String,
            language: String,
            extra_new: i32,
            extra_new_day: Option<jiff_sqlx::Date>,
        }

        const SELECT: &str = "SELECT new_per_day, time_zone, language, extra_new, extra_new_day
             FROM settings WHERE user_id = $1";
        const SELECT_LOCKED: &str =
            "SELECT new_per_day, time_zone, language, extra_new, extra_new_day
             FROM settings WHERE user_id = $1 FOR UPDATE";

        let row: Row = sqlx::query_as(if lock { SELECT_LOCKED } else { SELECT })
            .bind(user)
            .fetch_one(db)
            .await?;
        let zone = TimeZone::get(&row.time_zone)?;
        let date = now.to_zoned_datetime(zone.clone()).date();
        let is_today = row.extra_new_day.is_some_and(|day| day.to_jiff() == date);
        Ok(Self {
            now,
            start: day_start(now, &zone),
            date,
            language: row.language,
            new_per_day: row.new_per_day.into(),
            extra_new: if is_today { row.extra_new.into() } else { 0 },
        })
    }
}

#[derive(FromRow)]
struct Counts {
    reviews_due: i64,
    /// Words the user has never answered.
    unseen: i64,
    /// Unseen words that the client holds.
    held: i64,
    /// Words answered for the first time today.
    introduced: i64,
}

impl Counts {
    async fn load(
        db: &mut PgConnection,
        user: Uuid,
        today: &Today,
        exclude: &[&str],
    ) -> sqlx::Result<Self> {
        sqlx::query_as(concat!(
            shown_words!(),
            ", unseen AS (
                 SELECT id FROM shown WHERE NOT EXISTS (
                     SELECT FROM cards c WHERE c.user_id = $1 AND c.word_id = shown.id
                 )
             )
             SELECT
                 (SELECT count(*) FROM cards c JOIN shown ON shown.id = c.word_id
                  WHERE c.user_id = $1 AND c.due_at <= $3) AS reviews_due,
                 (SELECT count(*) FROM unseen) AS unseen,
                 (SELECT count(*) FROM unseen WHERE id = ANY($4)) AS held,
                 (SELECT count(*) FROM cards
                  WHERE user_id = $1 AND introduced_at >= $5) AS introduced"
        ))
        .bind(user)
        .bind(&today.language)
        .bind(today.now.to_sqlx())
        .bind(exclude)
        .bind(today.start.to_sqlx())
        .fetch_one(db)
        .await
    }

    fn summary(&self, today: &Today) -> Summary {
        let allowed = today.new_per_day + today.extra_new - self.introduced;
        Summary {
            reviews_due: self.reviews_due,
            new_left: allowed.clamp(0, self.unseen),
        }
    }
}

#[derive(FromRow)]
struct ItemRow {
    word_id: String,
    sentence_id: String,
    before: String,
    after: String,
    word: String,
    /// Must not leave the server: only the hint is made from it.
    answer: String,
    pos: String,
    definition: String,
    is_new: bool,
}

impl From<ItemRow> for PracticeItem {
    fn from(row: ItemRow) -> Self {
        Self {
            word_id: row.word_id,
            sentence_id: row.sentence_id,
            before: row.before,
            after: row.after,
            first_letter: row.answer.chars().take(1).collect(),
            ending: ending(&row.word, &row.answer),
            pos: row.pos,
            definition: row.definition,
            is_new: row.is_new,
        }
    }
}

/// The next item for a word that was reviewed at `reviewed_at`. Later reviews
/// do not count, so a retried request gets the same sentence. `None` if the
/// word can no longer be shown.
pub(crate) async fn load_repeat(
    db: &mut PgConnection,
    user: Uuid,
    word: &str,
    reviewed_at: jiff_sqlx::Timestamp,
) -> sqlx::Result<Option<PracticeItem>> {
    let language: String = sqlx::query_scalar("SELECT language FROM settings WHERE user_id = $1")
        .bind(user)
        .fetch_one(&mut *db)
        .await?;
    let row: Option<ItemRow> = sqlx::query_as(concat!(
        shown_words!(),
        // A word that has been reviewed is not new.
        ", picked AS (SELECT shown.*, false AS is_new FROM shown WHERE id = $3)",
        items_from_picked!("AND r.reviewed_at <= $4"),
    ))
    .bind(user)
    .bind(language)
    .bind(word)
    .bind(reviewed_at)
    .fetch_optional(db)
    .await?;
    Ok(row.map(PracticeItem::from))
}

/// Due reviews, oldest first, then up to `new_limit` new words by rank.
async fn load_items(
    db: &mut PgConnection,
    user: Uuid,
    today: &Today,
    exclude: &[&str],
    new_limit: i64,
) -> sqlx::Result<Vec<PracticeItem>> {
    let rows: Vec<ItemRow> = sqlx::query_as(concat!(
        shown_words!(),
        ", picked AS (
             (SELECT shown.*, c.due_at, false AS is_new
              FROM cards c JOIN shown ON shown.id = c.word_id
              WHERE c.user_id = $1 AND c.due_at <= $3 AND shown.id <> ALL($4)
              ORDER BY c.due_at, shown.id
              LIMIT $6)
             UNION ALL
             (SELECT shown.*, NULL, true
              FROM shown
              WHERE shown.id <> ALL($4) AND NOT EXISTS (
                  SELECT FROM cards c WHERE c.user_id = $1 AND c.word_id = shown.id
              )
              ORDER BY shown.rank, shown.id
              LIMIT $5)
         )",
        items_from_picked!(""),
        " ORDER BY p.is_new, p.due_at, p.rank, p.id
         LIMIT $6"
    ))
    .bind(user)
    .bind(&today.language)
    .bind(today.now.to_sqlx())
    .bind(exclude)
    .bind(new_limit)
    .bind(QUEUE_SIZE)
    .fetch_all(db)
    .await?;

    Ok(rows.into_iter().map(PracticeItem::from).collect())
}
