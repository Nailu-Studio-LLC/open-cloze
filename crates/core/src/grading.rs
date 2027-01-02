//! Compare a typed answer with the expected word.

use std::collections::HashSet;

/// Shorter words get no typo allowance: one edit changes too much of them.
const MIN_TYPO_LENGTH: usize = 5;

/// How an answer compares with the expected word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Correct,
    OtherForm,
    Alternative,
    Typo,
    Wrong,
}

/// The scheduling rating for a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rating {
    Again,
    Hard,
    Good,
}

/// Judges one answer. `forms`, `alternatives` and `lexicon` must be normalised lowercase.
pub fn check(
    answer: &str,
    expected: &str,
    forms: &[String],
    alternatives: &[String],
    lexicon: &HashSet<String>,
) -> Verdict {
    let answer = normalise(answer);
    let expected = normalise(expected);

    if answer == expected {
        Verdict::Correct
    } else if forms.contains(&answer) {
        Verdict::OtherForm
    } else if alternatives.contains(&answer) {
        Verdict::Alternative
    } else if lexicon.contains(&answer) {
        // Another real word is not a slip of the fingers.
        Verdict::Wrong
    } else if expected.chars().count() >= MIN_TYPO_LENGTH
        && strsim::osa_distance(&answer, &expected) == 1
    {
        Verdict::Typo
    } else {
        Verdict::Wrong
    }
}

/// Rates a finished review.
pub fn rate(correct: bool, hint_used: bool) -> Rating {
    match (correct, hint_used) {
        (false, _) => Rating::Again,
        (true, true) => Rating::Hard,
        (true, false) => Rating::Good,
    }
}

/// Removes differences that come from the keyboard, not from the learner.
fn normalise(word: &str) -> String {
    word.trim()
        .to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '`'], "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_answers() {
        use Verdict::*;

        let lexicon: HashSet<String> = [
            "affect", "effect", "subtle", "drop", "dropped", "obtain", "got", "acquired",
        ]
        .map(String::from)
        .into();
        // (answer, expected, forms, alternatives, verdict)
        type Case<'a> = (&'a str, &'a str, &'a [&'a str], &'a [&'a str], Verdict);
        let cases: &[Case<'_>] = &[
            ("subtle", "subtle", &["subtle"], &[], Correct),
            ("  Subtle ", "subtle", &["subtle"], &[], Correct),
            ("subtle", "Subtle", &["subtle"], &[], Correct),
            ("don\u{2019}t", "don't", &["don't"], &[], Correct),
            ("don\u{2018}t", "don't", &["don't"], &[], Correct),
            ("don`t", "don't", &["don't"], &[], Correct),
            ("drop", "dropped", &["drop", "dropped"], &[], OtherForm),
            ("subtel", "subtle", &["subtle"], &[], Typo), // swap
            ("subtl", "subtle", &["subtle"], &[], Typo),  // deletion
            ("subttle", "subtle", &["subtle"], &[], Typo), // insertion
            ("subtla", "subtle", &["subtle"], &[], Typo), // substitution
            ("affect", "effect", &["effect", "effects"], &[], Wrong), // a different real word
            ("sutbel", "subtle", &["subtle"], &[], Wrong), // two edits
            ("grap", "graph", &["graph"], &[], Typo),     // expected has 5 letters
            ("aci", "acid", &["acid"], &[], Wrong),       // expected has 4
            ("naive", "naïve", &["naïve"], &[], Typo),    // one edit in characters
            ("caf", "café", &["café"], &[], Wrong),       // 4 characters, 5 bytes
            ("", "subtle", &["subtle"], &[], Wrong),
            // Alternatives: matched before lexicon, after expected and forms.
            (
                "got",
                "obtained",
                &["obtain", "obtained"],
                &["got", "secured"],
                Alternative,
            ),
            (
                "obtained",
                "obtained",
                &["obtain", "obtained"],
                &["obtained", "got"],
                Correct,
            ),
            (
                "obtain",
                "obtained",
                &["obtain", "obtained"],
                &["obtain", "got"],
                OtherForm,
            ),
            (
                "  DON\u{2019}T ",
                "cannot",
                &["cannot"],
                &["don't"],
                Alternative,
            ),
            (
                "aquired",
                "obtained",
                &["obtain", "obtained"],
                &["acquired"],
                Wrong,
            ),
        ];

        for &(answer, expected, forms, alternatives, verdict) in cases {
            let forms: Vec<String> = forms.iter().map(|form| form.to_string()).collect();
            let alternatives: Vec<String> =
                alternatives.iter().map(|alt| alt.to_string()).collect();
            assert_eq!(
                check(answer, expected, &forms, &alternatives, &lexicon),
                verdict,
                "answer {answer:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn rates_answers() {
        assert_eq!(rate(true, false), Rating::Good);
        assert_eq!(rate(true, true), Rating::Hard);
        assert_eq!(rate(false, false), Rating::Again);
        assert_eq!(rate(false, true), Rating::Again);
    }
}
