"""Turns the reviewed sentences into the content files that the server loads."""

import json
from collections.abc import Iterable
from pathlib import Path

from pipeline.candidates import Candidate
from pipeline.words import Word

SOURCE = "tatoeba"
LICENCE = "CC BY 2.0 FR"


def build(
    words: list[Word],
    reviews: list[dict],
    candidates: dict[str, list[Candidate]],
    previous: Iterable[dict],
) -> tuple[list[dict], list[dict]]:
    """Returns the lines of `words.jsonl` and `sentences.jsonl`, in word list order.

    A review line has a `word_id`, the chosen `source_ids` in order, and a new
    `definition` or null. It may have a corrected `pos`. A word with no
    `source_ids` is left out. Sentences that are the same in `previous` keep
    their audio and alternatives.
    """
    review_of = {}
    for review in reviews:
        if review["word_id"] in review_of:
            raise ValueError(f"{review['word_id']}: reviewed twice")
        review_of[review["word_id"]] = review
    for word_id in review_of.keys() - {word.id for word in words}:
        raise ValueError(f"{word_id}: not in the word list")

    old = {sentence["id"]: sentence for sentence in previous}
    built_words, built_sentences = [], []
    for word in words:
        review = review_of.get(word.id)
        if review is None or not review["source_ids"]:
            continue

        definition = review["definition"]
        built_words.append(
            {
                "id": word.id,
                "word": word.word,
                "pos": review.get("pos", word.pos),
                "rank": word.rank,
                "forms": word.forms,
                "definitions": {
                    "en": {
                        "text": word.definition if definition is None else definition,
                        "modified": definition is not None,
                    }
                },
            }
        )

        by_source_id = {candidate.source_id: candidate for candidate in candidates[word.id]}
        for position, source_id in enumerate(review["source_ids"], start=1):
            if source_id not in by_source_id:
                raise ValueError(f"{word.id}: sentence {source_id} is not a candidate")
            sentence = _sentence(word.id, position, by_source_id[source_id])
            previous_sentence = old.get(sentence["id"])
            _keep_audio(sentence, previous_sentence)
            _keep_alternatives(sentence, previous_sentence)
            built_sentences.append(sentence)
    return built_words, built_sentences


def _sentence(word_id: str, position: int, candidate: Candidate) -> dict:
    return {
        "id": f"{word_id}-{candidate.source_id}",
        "word_id": word_id,
        "position": position,
        "before": candidate.before,
        "answer": candidate.answer,
        "after": candidate.after,
        "source": SOURCE,
        "source_id": candidate.source_id,
        "author": candidate.author,
        "licence": LICENCE,
        "voice": None,
        "audio": None,
        "alternatives": None,
    }


def _keep_audio(sentence: dict, old: dict | None) -> None:
    if old and _has_same_text(old, sentence):
        sentence["voice"] = old["voice"]
        sentence["audio"] = old["audio"]


def _keep_alternatives(sentence: dict, old: dict | None) -> None:
    if old and _has_same_text(old, sentence):
        sentence["alternatives"] = old.get("alternatives")


def _has_same_text(one: dict, other: dict) -> bool:
    return all(one[part] == other[part] for part in ("before", "answer", "after"))


def changed_text_warnings(previous: Iterable[dict], sentences: list[dict]) -> list[str]:
    """One warning for each sentence that was built before with another text."""
    old = {sentence["id"]: sentence for sentence in previous}
    return [
        f"{sentence['id']}: the text changed in the source, so review it again"
        for sentence in sentences
        if sentence["id"] in old and not _has_same_text(old[sentence["id"]], sentence)
    ]


def write_json_lines(path: Path, entries: Iterable[dict]) -> None:
    write_lines(path, (json.dumps(entry, ensure_ascii=False) for entry in entries))


def write_lines(path: Path, lines: Iterable[str]) -> None:
    """Writes the whole file or, if interrupted, leaves the old one."""
    part = path.with_name(path.name + ".part")
    part.write_text("".join(f"{line}\n" for line in lines), encoding="utf-8", newline="\n")
    part.replace(path)
