"""Checks the committed content files. It needs no source data."""

import json
from pathlib import Path

from pipeline.candidates import MAX_WORDS, MIN_WORDS
from pipeline.matching import contains_form, find_tokens, plain
from pipeline.words import normalise

MAX_SENTENCES = 3


def validate(data: Path, audio_dir: Path | None = None) -> tuple[list[str], list[str]]:
    """Returns the errors and the warnings for the content files in `data`.

    Missing audio is an error only if `audio_dir` is given.
    """
    words, errors = _read(data / "words.jsonl", WORD)
    sentences, more_errors = _read(data / "sentences.jsonl", SENTENCE)
    errors += more_errors
    if errors:
        return errors, []

    for word in words:
        errors += [f"{word['id']}: {problem}" for problem in _word_problems(word)]
        count = sum(sentence["word_id"] == word["id"] for sentence in sentences)
        if not 1 <= count <= MAX_SENTENCES:
            errors.append(f"{word['id']}: has {count} sentences, but needs 1 to {MAX_SENTENCES}")

    forms = {word["id"]: word["forms"] for word in words}
    places = set()
    for sentence in sentences:
        errors += [
            f"{sentence['id']}: {problem}" for problem in _sentence_problems(sentence, forms)
        ]
        place = (sentence["word_id"], sentence["position"])
        if place in places:
            errors.append(f"{sentence['id']}: position {sentence['position']} is used twice")
        places.add(place)

    warnings = []
    silent = [sentence["id"] for sentence in sentences if not sentence.get("audio")]
    if audio_dir is None:
        if silent:
            warnings.append(f"{len(silent)} sentences have no audio")
    else:
        for sentence in sentences:
            audio = sentence.get("audio")
            if not audio:
                errors.append(f"{sentence['id']}: has no audio")
            elif not (audio_dir / audio).is_file():
                errors.append(f"{sentence['id']}: no audio file `{audio}`")

    unverified = [sentence["id"] for sentence in sentences if sentence.get("alternatives") is None]
    if unverified:
        warnings.append(f"{len(unverified)} sentences have no alternatives")
    return errors, warnings


def _word_problems(word: dict) -> list[str]:
    problems = []
    if not word["pos"].strip():
        problems.append("the part of speech is empty")
    if any(form != form.lower() for form in word["forms"]):
        problems.append("a form is not in lowercase")
    if "en" not in word["definitions"]:
        problems.append("there is no English definition")
    for definition in word["definitions"].values():
        if not definition["text"].strip():
            problems.append("the definition is empty")
        elif contains_form(definition["text"], word["forms"]):
            problems.append("the definition contains the word")
    return problems


def _sentence_problems(sentence: dict, forms_of: dict[str, list[str]]) -> list[str]:
    problems = [
        f"the {field} is empty" for field in ("author", "licence") if not sentence[field].strip()
    ]
    count = len(find_tokens(sentence["before"] + sentence["answer"] + sentence["after"]))
    if not MIN_WORDS <= count <= MAX_WORDS:
        problems.append(f"has {count} words, but needs {MIN_WORDS} to {MAX_WORDS}")
    forms = forms_of.get(sentence["word_id"])
    if forms is None:
        return [*problems, f"unknown word `{sentence['word_id']}`"]
    if plain(sentence["answer"]) not in forms:
        problems.append(f"the answer `{sentence['answer']}` is not a form of the word")
    if contains_form(sentence["before"], forms) or contains_form(sentence["after"], forms):
        problems.append("the sentence gives the answer away")
    alternatives = sentence.get("alternatives")
    if alternatives is not None:
        seen = set()
        for alt in alternatives:
            if not alt or any(ch.isspace() for ch in alt):
                problems.append(f"alternative `{alt}` is empty or has whitespace")
            elif alt != normalise(alt):
                problems.append(f"alternative `{alt}` is not normalised")
            elif alt in seen:
                problems.append(f"duplicate alternative `{alt}`")
            elif alt in forms or alt == normalise(sentence["answer"]):
                problems.append(f"alternative `{alt}` is a form of the word")
            seen.add(alt)
    return problems


def _is_text(value: object) -> bool:
    # Postgres cannot store a NUL.
    return isinstance(value, str) and "\0" not in value


def _is_integer(value: object) -> bool:
    return type(value) is int and -(2**31) <= value < 2**31


def _is_forms(value: object) -> bool:
    return isinstance(value, list) and all(map(_is_text, value))


def _is_definitions(value: object) -> bool:
    return isinstance(value, dict) and all(
        isinstance(definition, dict)
        and _is_text(definition.get("text"))
        and isinstance(definition.get("modified"), bool)
        for definition in value.values()
    )


# The fields that the server's loader (crates/server/src/content.rs) reads, with their types.
WORD = {
    "id": _is_text,
    "word": _is_text,
    "pos": _is_text,
    "rank": _is_integer,
    "forms": _is_forms,
    "definitions": _is_definitions,
}
SENTENCE = {
    "id": _is_text,
    "word_id": _is_text,
    "position": _is_integer,
    "before": _is_text,
    "answer": _is_text,
    "after": _is_text,
    "source": _is_text,
    "source_id": _is_text,
    "author": _is_text,
    "licence": _is_text,
    "audio": lambda value: value is None or _is_text(value),
    "alternatives": lambda value: value is None or _is_forms(value),
}


def _read(path: Path, fields: dict) -> tuple[list[dict], list[str]]:
    """Reads a JSON Lines file as the server does: not empty, no blank lines and no repeated id."""
    entries, errors, seen = [], [], set()
    # Not splitlines(), which also splits at characters that JSON allows in a text.
    lines = path.read_text(encoding="utf-8").split("\n")
    if lines[-1] == "":
        lines.pop()
    if not lines:
        errors.append(f"{path.name} is empty")
    for number, line in enumerate(lines, start=1):
        place = f"{path.name} line {number}"
        try:
            entry = json.loads(line)
        except ValueError as error:
            errors.append(f"{place}: {error}")
            continue
        if not isinstance(entry, dict):
            errors.append(f"{place}: not an object")
            continue
        wrong = [name for name, is_valid in fields.items() if not is_valid(entry.get(name))]
        if wrong:
            errors.append(f"{place}: missing or wrong {', '.join(wrong)}")
        elif entry["id"] in seen:
            errors.append(f"{place}: duplicate id `{entry['id']}`")
        else:
            seen.add(entry["id"])
            entries.append(entry)
    return entries, errors
