//! Request and response types. They are the API contract.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Serialize, ToSchema)]
pub struct Me {
    pub mode: AuthMode,
    /// `null` in local mode.
    #[schema(required = true)]
    pub email: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    Local,
    Google,
}

#[derive(Serialize, ToSchema)]
pub struct Summary {
    pub reviews_due: i64,
    pub new_left: i64,
}

/// One card to answer. It must never contain the answer or the full sentence.
#[derive(Serialize, ToSchema)]
pub struct PracticeItem {
    pub word_id: String,
    pub sentence_id: String,
    /// Sentence text before the blank. Can be empty.
    pub before: String,
    /// Sentence text after the blank. Can be empty.
    pub after: String,
    /// For the hint, with `ending`.
    pub first_letter: String,
    /// The last letter of the base word and any inflection, such as `ned` for
    /// "obtained". Empty if that would show the whole answer.
    pub ending: String,
    pub pos: String,
    pub definition: String,
    pub is_new: bool,
}

#[derive(Deserialize)]
pub struct QueueParams {
    /// Comma-separated word ids that the client already holds.
    pub exclude: Option<String>,
}

#[derive(Serialize, ToSchema)]
pub struct Queue {
    #[schema(max_items = 20)]
    pub items: Vec<PracticeItem>,
}

#[derive(Deserialize, ToSchema)]
pub struct AttemptRequest {
    /// Made by the client. Sending the same id twice counts once.
    pub review_id: Uuid,
    pub word_id: String,
    pub sentence_id: String,
    /// The typed answer. Left out or `null` when giving up.
    pub answer: Option<String>,
    pub gave_up: bool,
    pub hint_used: bool,
    /// `true` for the retry after a near miss.
    pub second_try: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum AttemptResponse {
    /// Nothing is recorded. The user gets one more try.
    NearMiss {
        reason: NearMissReason,
    },
    Correct(Reveal),
    Wrong(Reveal),
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NearMissReason {
    OtherForm,
    Typo,
    Alternative,
}

#[derive(Serialize, ToSchema)]
pub struct Reveal {
    pub answer: String,
    pub sentence: String,
    #[schema(required = true)]
    pub audio_url: Option<String>,
    pub credit: Credit,
    /// RFC 3339, UTC.
    pub due_at: String,
    #[schema(required = true)]
    pub repeat: Option<Repeat>,
}

/// How a failed word comes back in the same session. It is `null` when the
/// word did not fail, or failed but can no longer be shown.
#[derive(Serialize, ToSchema)]
pub struct Repeat {
    /// Show `item` after this many other cards.
    pub after: u32,
    /// The word with another sentence, or the same one if it has no other.
    pub item: PracticeItem,
}

#[derive(Serialize, ToSchema)]
pub struct Credit {
    pub author: String,
    pub url: String,
    pub licence: String,
}

#[derive(Serialize, ToSchema)]
pub struct Settings {
    #[schema(minimum = 0, maximum = 100)]
    pub new_per_day: i32,
    pub time_zone: String,
    pub language: String,
}

/// Only the fields that are present are changed.
#[derive(Deserialize, ToSchema)]
pub struct SettingsPatch {
    #[schema(minimum = 0, maximum = 100)]
    pub new_per_day: Option<i32>,
    pub time_zone: Option<String>,
    pub language: Option<String>,
}
