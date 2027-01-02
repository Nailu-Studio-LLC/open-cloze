"""Command line: `uv run pipeline <command>`."""

import argparse
import bz2
import json
import sys
import tarfile
from collections.abc import Iterator
from dataclasses import asdict
from pathlib import Path

from pipeline import fetch
from pipeline.alternatives import (
    AlternativesError,
    call_openai_compatible,
    generate_alternatives,
    load_llm_config,
)
from pipeline.build import build, changed_text_warnings, write_json_lines, write_lines
from pipeline.candidates import PER_WORD, find_candidates
from pipeline.speak import VOICES, SpeakError, speak
from pipeline.validate import validate
from pipeline.words import Word, parse_forms, parse_words

CONTENT = Path(__file__).resolve().parents[3]
RAW = CONTENT / "raw"
WORK = CONTENT / "work"
DATA = CONTENT / "data"
REVIEW = CONTENT / "review" / "pilot.jsonl"


def main() -> None:
    parser = argparse.ArgumentParser(prog="pipeline")
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("fetch", help="download the sources into content/raw")
    candidates = commands.add_parser("candidates", help="find sentences for each word")
    candidates.add_argument("--top", type=_positive, metavar="N", help="only the first N words")
    candidates.add_argument(
        "--per-word",
        type=_positive,
        metavar="N",
        default=PER_WORD,
        help=f"the most sentences for a word (default {PER_WORD})",
    )
    commands.add_parser("build", help="write content/data from the reviewed sentences")
    speech = commands.add_parser("speak", help="make the missing sentence audio with VoiceStudio")
    speech.add_argument("--only", metavar="SENTENCE_ID", help="make this clip again")
    speech.add_argument("--voice", choices=VOICES, help="the voice for --only")
    alternatives = commands.add_parser(
        "alternatives", help="generate natural sentence alternatives with an LLM"
    )
    alt_scope = alternatives.add_mutually_exclusive_group()
    alt_scope.add_argument("--only", metavar="SENTENCE_ID", help="regenerate only this sentence")
    alt_scope.add_argument(
        "--all", dest="regenerate_all", action="store_true", help="regenerate every sentence"
    )
    validation = commands.add_parser("validate", help="check content/data")
    validation.add_argument(
        "--audio-dir", type=Path, metavar="DIR", help="also check that every sentence has audio"
    )
    arguments = parser.parse_args()
    if arguments.command == "speak" and arguments.voice and not arguments.only:
        parser.error("--voice needs --only")

    if arguments.command == "fetch":
        fetch.fetch(RAW)
    elif arguments.command == "validate":
        sys.exit(_validate(arguments.audio_dir))
    elif arguments.command == "speak":
        sys.exit(_speak(arguments.only, arguments.voice))
    elif arguments.command == "alternatives":
        sys.exit(_alternatives(arguments.only, arguments.regenerate_all))
    else:
        missing = [name for name in fetch.SOURCES if not (RAW / name).exists()]
        if missing:
            parser.error(f"missing {', '.join(missing)}: run `pipeline fetch` first")
        if arguments.command == "candidates":
            _write_candidates(arguments.top, arguments.per_word)
        else:
            _build()


def _positive(text: str) -> int:
    number = int(text)
    if number < 1:
        raise argparse.ArgumentTypeError("must be 1 or more")
    return number


def _read_words() -> list[Word]:
    return parse_words(
        _read(fetch.DEFINITIONS, "utf-8-sig"),
        _read(fetch.STATS, "utf-8-sig"),
        _read(fetch.NAWL_FORMS, "cp1252"),
    )


def _read_lexicon() -> set[str]:
    """Every form in both word lists."""
    return {
        form
        for name in (fetch.NGSL_FORMS, fetch.NAWL_FORMS)
        for forms in parse_forms(_read(name, "cp1252")).values()
        for form in forms
    }


def _write_candidates(top: int | None, per_word: int) -> None:
    words = _read_words()[:top]
    lexicon = _read_lexicon()
    DATA.mkdir(parents=True, exist_ok=True)
    write_lines(DATA / "lexicon.txt", sorted(lexicon))

    found = find_candidates(words, _sentences(), _native_authors(), lexicon, per_word)

    lines = [
        json.dumps(
            {
                "word_id": word.id,
                "word": word.word,
                "pos": word.pos,
                "definition": word.definition,
                "candidates": [asdict(candidate) for candidate in found[word.id]],
            },
            ensure_ascii=False,
        )
        for word in words
    ]
    WORK.mkdir(parents=True, exist_ok=True)
    write_lines(WORK / "candidates.jsonl", lines)

    enough = sum(len(found[word.id]) >= 3 for word in words)
    print(f"{len(words)} words, {enough} with 3+ candidates")


def _build() -> None:
    words = _read_words()
    reviews = _read_lines(REVIEW)
    reviewed = {review["word_id"] for review in reviews}
    # Any sentence that passes the rules may be chosen, whatever its place in the ranking.
    candidates = find_candidates(
        [word for word in words if word.id in reviewed],
        _sentences(),
        _native_authors(),
        _read_lexicon(),
        per_word=None,
    )
    path = DATA / "sentences.jsonl"
    previous = _read_lines(path) if path.exists() else []
    built_words, built_sentences = build(words, reviews, candidates, previous)
    for name, entries in (("words.jsonl", built_words), ("sentences.jsonl", built_sentences)):
        write_json_lines(DATA / name, entries)
    for warning in changed_text_warnings(previous, built_sentences):
        print(f"warning: {warning}")
    print(f"{len(built_words)} words, {len(built_sentences)} sentences")


def _speak(only: str | None, voice: str | None) -> int:
    """Prints the clips that sound different and returns the exit code."""
    try:
        mismatches = speak(DATA / "sentences.jsonl", CONTENT / "audio", only=only, voice=voice)
    except SpeakError as error:
        print(f"error: {error}")
        return 1
    if mismatches:
        print(f"{len(mismatches)} clips sound different. Listen to them:")
    for clip in mismatches:
        print(f"{clip.sentence_id} ({clip.voice}) {clip.path}")
        print(f"  text:  {clip.text}")
        print(f"  heard: {clip.heard}")
    return 0


def _alternatives(only: str | None, regenerate_all: bool) -> int:
    try:
        api_url, model, api_key = load_llm_config(env_file=CONTENT.parent / ".env")
        updated = generate_alternatives(
            DATA / "sentences.jsonl",
            DATA / "words.jsonl",
            lambda prompt: call_openai_compatible(
                prompt, api_url=api_url, model=model, api_key=api_key
            ),
            only=only,
            regenerate_all=regenerate_all,
        )
    except AlternativesError as error:
        print(f"error: {error}")
        return 1
    print(f"updated {updated} sentences")
    return 0


def _validate(audio_dir: Path | None) -> int:
    """Prints what is wrong and returns the exit code."""
    errors, warnings = validate(DATA, audio_dir)
    for warning in warnings:
        print(f"warning: {warning}")
    for error in errors:
        print(f"error: {error}")
    if errors:
        return 1
    print("OK")
    return 0


def _read_lines(path: Path) -> list[dict]:
    text = path.read_text(encoding="utf-8")
    return [json.loads(line) for line in text.split("\n") if line]


def _read(name: str, encoding: str) -> str:
    return (RAW / name).read_text(encoding=encoding)


def _sentences() -> Iterator[tuple[str, str, str]]:
    """Streams (id, text, author) from the Tatoeba export."""
    with bz2.open(RAW / fetch.SENTENCES, "rt", encoding="utf-8", newline="\n") as file:
        for line in file:
            fields = line.rstrip("\n").split("\t")
            if len(fields) >= 4 and fields[0].isdecimal():
                yield fields[0], fields[2], fields[3]


def _native_authors() -> set[str]:
    """People who rate their own English as native (skill 5)."""
    # The archive is read in memory. Nothing in it is written to disk.
    with tarfile.open(RAW / fetch.USER_LANGUAGES, "r:bz2") as archive:
        for member in archive:
            if member.isfile() and Path(member.name).name == "user_languages.csv":
                text = archive.extractfile(member).read().decode("utf-8")
                rows = (line.split("\t") for line in text.split("\n"))
                return {row[2] for row in rows if row[:2] == ["eng", "5"]}
    raise ValueError(f"no user_languages.csv in {fetch.USER_LANGUAGES}")


if __name__ == "__main__":
    main()
