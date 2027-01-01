"""Finds sentences that could practise each word."""

from collections import defaultdict
from collections.abc import Iterable
from dataclasses import dataclass
from pathlib import Path

from pipeline.matching import find_tokens, forms_in
from pipeline.words import Word

MIN_WORDS = 5
MAX_WORDS = 16
IDEAL_WORDS = 9
PER_WORD = 10

CONTRACTIONS = ("n't", "'s", "'re", "'ve", "'ll", "'d", "'m")
IRREGULAR = {"ca": "can", "wo": "will", "sha": "shall"}


def _read_blocklist() -> frozenset[str]:
    text = Path(__file__).with_name("blocklist.txt").read_text(encoding="utf-8")
    return frozenset(line for line in text.splitlines() if line and not line.startswith("#"))


BLOCKLIST = _read_blocklist()


@dataclass
class Candidate:
    source_id: str
    author: str
    before: str
    answer: str
    after: str


def find_candidates(
    words: list[Word],
    sentences: Iterable[tuple[str, str, str]],
    native_authors: set[str],
    common_words: set[str],
    per_word: int | None = PER_WORD,
) -> dict[str, list[Candidate]]:
    """Returns the best candidates for each word id, best first.

    `sentences` holds (id, text, author) and is read once. If `per_word` is
    None, every candidate is returned.
    """
    words_by_form = defaultdict(list)
    for word in words:
        for form in word.forms:
            words_by_form[form].append(word.id)

    found = {word.id: [] for word in words}
    for source_id, text, author in sentences:
        if author in ("", "\\N"):
            continue
        matches = find_tokens(text)
        if not MIN_WORDS <= len(matches) <= MAX_WORDS:
            continue
        tokens = [match.group().lower() for match in matches]

        # Where each word occurs as a whole word, and how often any form of it appears.
        places = defaultdict(list)
        mentions = defaultdict(int)
        for match, token in zip(matches, tokens, strict=True):
            for form in forms_in(token, words_by_form):
                is_whole = token in (form, f"{form}'s")
                for word_id in words_by_form[form]:
                    mentions[word_id] += 1
                    if is_whole:
                        places[word_id].append((match.start(), match.start() + len(form)))

        targets = [word_id for word_id in places if mentions[word_id] == 1]
        if not targets or any(_is_blocked(token) for token in tokens):
            continue

        key = (
            author not in native_authors,
            sum(not _is_common(token, common_words) for token in tokens),
            abs(len(tokens) - IDEAL_WORDS),
            int(source_id),
        )
        for word_id in targets:
            [(start, end)] = places[word_id]
            candidate = Candidate(source_id, author, text[:start], text[start:end], text[end:])
            found[word_id].append((key, candidate))

    return {
        word_id: [candidate for _, candidate in sorted(ranked, key=lambda r: r[0])[:per_word]]
        for word_id, ranked in found.items()
    }


def _is_blocked(token: str) -> bool:
    parts = [token, *token.split("-")]
    return any(part in BLOCKLIST or part.removesuffix("'s") in BLOCKLIST for part in parts)


def _is_common(token: str, common_words: set[str]) -> bool:
    """Numbers count as common, and so do contractions and compounds of common words."""
    if token in common_words or token[0].isdigit():
        return True
    for ending in CONTRACTIONS:
        if token.endswith(ending):
            stem = token.removesuffix(ending)
            return IRREGULAR.get(stem, stem) in common_words
    return "-" in token and all(part in common_words for part in token.split("-"))
