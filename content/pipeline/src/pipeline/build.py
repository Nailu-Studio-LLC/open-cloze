"""Turns the reviewed sentences into the content files that the server loads."""

from collections.abc import Iterable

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
    their audio.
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
            _keep_audio(sentence, old.get(sentence["id"]))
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
    }


def _keep_audio(sentence: dict, old: dict | None) -> None:
    if old and all(old[part] == sentence[part] for part in ("before", "answer", "after")):
        sentence["voice"] = old["voice"]
        sentence["audio"] = old["audio"]
