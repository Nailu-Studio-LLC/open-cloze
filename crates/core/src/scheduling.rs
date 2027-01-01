//! When to show a word again.

use fsrs::{FSRS, FSRSError, MemoryState};
use jiff::{SignedDuration, Timestamp, tz::TimeZone};

use crate::grading::Rating;

/// The chance of recalling a word that a review is scheduled for.
const DESIRED_RETENTION: f32 = 0.9;

pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// What FSRS knows about one learner's memory of one word.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Memory {
    pub stability: f32,
    pub stability_fast: f32,
    pub difficulty: f32,
}

/// The result of one review.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reviewed {
    pub memory: Memory,
    pub interval_days: f32,
}

/// FSRS-7 with its default parameters.
#[derive(Default)]
pub struct Scheduler {
    fsrs: FSRS,
}

impl Scheduler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Reviews a word. `prev` is `None` for a new word. `elapsed_days` is the
    /// time since the last review.
    pub fn review(
        &self,
        prev: Option<Memory>,
        elapsed_days: f32,
        rating: Rating,
    ) -> Result<Reviewed, FSRSError> {
        let state = prev.map(|memory| MemoryState {
            stability: memory.stability,
            stability_fast: memory.stability_fast,
            difficulty: memory.difficulty,
        });
        // A clock that moved backwards must not count as negative time.
        let next = self.fsrs.next_states_with_elapsed_days(
            state,
            DESIRED_RETENTION,
            elapsed_days.max(0.0),
        )?;
        let next = match rating {
            Rating::Again => next.again,
            Rating::Hard => next.hard,
            Rating::Good => next.good,
        };

        Ok(Reviewed {
            memory: Memory {
                stability: next.memory.stability,
                stability_fast: next.memory.stability_fast,
                difficulty: next.memory.difficulty,
            },
            interval_days: next.interval,
        })
    }
}

/// When a word reviewed at `now` is due again.
pub fn due_at(now: Timestamp, interval_days: f32, rating: Rating, tz: &TimeZone) -> Timestamp {
    // A failed word returns in the same session, whatever FSRS suggests.
    if rating == Rating::Again {
        return now;
    }

    let due = now + SignedDuration::from_secs_f64(f64::from(interval_days) * SECONDS_PER_DAY);
    if interval_days < 1.0 {
        due
    } else {
        // Practising in the morning is not blocked by last evening's practice.
        day_start(due, tz)
    }
}

/// The first instant of the local day that contains `now`. This is not always
/// midnight: daylight saving can skip it.
pub fn day_start(now: Timestamp, tz: &TimeZone) -> Timestamp {
    now.to_zoned_datetime(tz.clone())
        .start_of_day()
        .expect("only fails at the limits of the calendar")
        .timestamp()
}

#[cfg(test)]
mod tests {
    use super::*;
    use jiff::tz::TimeZoneDatabase;

    const FIVE_MINUTES: f32 = 5.0 / (24.0 * 60.0);

    fn review(prev: Option<Memory>, elapsed_days: f32, rating: Rating) -> Reviewed {
        Scheduler::new()
            .review(prev, elapsed_days, rating)
            .expect("review should succeed")
    }

    fn assert_interval(reviewed: Reviewed, expected: f32, tolerance: f32) {
        let interval = reviewed.interval_days;
        assert!(
            (interval - expected).abs() <= tolerance,
            "interval {interval}, expected {expected}"
        );
    }

    // These values were measured with fsrs 7.0.0 and guard its default parameters.
    #[test]
    fn schedules_a_new_word() {
        assert_interval(review(None, 0.0, Rating::Good), 4.7777, 0.001);
        assert_interval(review(None, 0.0, Rating::Hard), 0.5975, 0.001);
    }

    #[test]
    fn lengthens_the_interval_after_a_second_success() {
        let first = review(None, 0.0, Rating::Good);
        let second = review(Some(first.memory), 4.7777, Rating::Good);
        assert_interval(second, 26.17, 0.01);
    }

    #[test]
    fn keeps_the_interval_short_after_a_failure() {
        let first = review(None, 0.0, Rating::Again);
        let second = review(Some(first.memory), FIVE_MINUTES, Rating::Good);
        assert_interval(second, 0.0389, 0.001);
    }

    #[test]
    fn treats_negative_elapsed_time_as_zero() {
        let memory = Some(review(None, 0.0, Rating::Good).memory);
        assert_eq!(
            review(memory, -1.0, Rating::Good),
            review(memory, 0.0, Rating::Good)
        );
    }

    fn at(time: &str) -> Timestamp {
        time.parse().expect("valid timestamp")
    }

    fn zone(name: &str) -> TimeZone {
        TimeZone::get(name).expect("known time zone")
    }

    #[test]
    fn sets_due_times() {
        use Rating::*;

        // (now, interval, rating, zone, due)
        let cases = [
            // Local midnight, 7 January.
            (
                "2027-01-02T12:00:00Z",
                4.7777,
                Good,
                "Asia/Taipei",
                "2027-01-06T16:00:00Z",
            ),
            // Under a day: the exact time.
            (
                "2027-01-02T12:00:00Z",
                0.5,
                Hard,
                "Asia/Taipei",
                "2027-01-03T00:00:00Z",
            ),
            // A failed word is due now.
            (
                "2027-01-02T12:00:00Z",
                3.0,
                Again,
                "Asia/Taipei",
                "2027-01-02T12:00:00Z",
            ),
            // 30 April has no midnight in Cairo: the day starts at 01:00.
            (
                "2027-04-29T10:00:00Z",
                1.0,
                Good,
                "Africa/Cairo",
                "2027-04-29T22:00:00Z",
            ),
        ];

        for (now, interval, rating, tz, due) in cases {
            assert_eq!(
                due_at(at(now), interval, rating, &zone(tz)),
                at(due),
                "{interval} days from {now} in {tz}, rated {rating:?}"
            );
        }
    }

    #[test]
    fn finds_the_start_of_the_local_day() {
        assert_eq!(
            day_start(at("2027-01-02T17:00:00Z"), &zone("Asia/Taipei")),
            at("2027-01-02T16:00:00Z")
        );
    }

    // The server runs in a minimal container with no system time zone files.
    #[test]
    fn carries_its_own_time_zones() {
        assert!(TimeZoneDatabase::bundled().get("Asia/Taipei").is_ok());
    }
}
