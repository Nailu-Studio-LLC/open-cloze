//! What the hint shows of an answer.

/// The end of `answer`: the last letter that it shares with the start of its
/// base `word`, and everything after it. So `obtain` gives `n`, and `obtained`
/// gives `ned`: the ending alone would only show the tense.
///
/// With the first letter, it always leaves at least one letter out.
pub fn ending(word: &str, answer: &str) -> String {
    let letters: Vec<char> = answer.chars().collect();
    let shared = word
        .chars()
        .zip(&letters)
        .take_while(|(a, b)| a.to_lowercase().eq(b.to_lowercase()))
        .count();
    let start = if shared == 0 {
        // An irregular form, such as `went` for `go`.
        letters.len().saturating_sub(1)
    } else {
        shared - 1
    };
    // The first letter is shown too, and one more has to stay hidden.
    letters.iter().skip(start.max(2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_last_letter_and_any_inflection() {
        for (word, answer, expected) in [
            ("obtain", "obtain", "n"),
            ("obtain", "Obtain", "n"),
            ("obtain", "obtained", "ned"),
            ("denote", "denoted", "ed"),
            ("denote", "denoting", "ting"),
            ("aspect", "aspects", "ts"),
            ("authority", "authorities", "ties"),
            ("stimulus", "stimuli", "li"),
            ("go", "went", "t"),
            // Short words keep a letter hidden.
            ("ion", "ion", "n"),
            ("ion", "ions", "ns"),
            ("run", "ran", "n"),
            ("go", "goes", "es"),
            ("ox", "ox", ""),
            ("", "", ""),
        ] {
            assert_eq!(ending(word, answer), expected, "{word} -> {answer}");
        }
    }
}
