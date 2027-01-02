"""Generates and verifies natural per-sentence alternatives with an LLM."""

import json
import os
import re
import urllib.error
import urllib.request
from collections.abc import Callable, Mapping
from pathlib import Path

from pipeline.build import write_json_lines
from pipeline.words import normalise

TIMEOUT = 60
_FENCE = re.compile(r"^```(?:json)?\s*\n(.*?)\n```\s*$", re.DOTALL)


class AlternativesError(Exception):
    pass


def load_llm_config(
    env: Mapping[str, str] | None = None,
    *,
    env_file: Path | None = None,
) -> tuple[str, str, str | None]:
    """Reads the OpenAI-compatible endpoint settings from `env` (default `os.environ`).

    If `env_file` is given and exists, it provides defaults; real entries in `env` win.
    """
    source = os.environ if env is None else env
    values: dict[str, str] = {}
    if env_file is not None and env_file.is_file():
        values.update(_read_dotenv(env_file))
    values.update(source)
    api_url = values.get("LLM_API_URL", "").strip()
    model = values.get("LLM_MODEL", "").strip()
    api_key = values.get("LLM_API_KEY", "").strip() or None
    if not api_url:
        raise AlternativesError("LLM_API_URL is not set")
    if not model:
        raise AlternativesError("LLM_MODEL is not set")
    return api_url, model, api_key


def _read_dotenv(path: Path) -> dict[str, str]:
    try:
        text = path.read_text(encoding="utf-8")
    except OSError as error:
        raise AlternativesError("cannot read the .env file") from error
    parsed: dict[str, str] = {}
    for raw_line in text.splitlines():
        line = raw_line.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("export "):
            line = line[len("export ") :].lstrip()
        if "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1]
        if key:
            parsed[key] = value
    return parsed


def call_openai_compatible(
    prompt: str,
    *,
    api_url: str,
    model: str,
    api_key: str | None = None,
    timeout: int = TIMEOUT,
) -> str:
    """Calls an OpenAI-compatible Chat Completions endpoint and returns the text reply."""
    body = {
        "model": model,
        "temperature": 0,
        "messages": [{"role": "user", "content": prompt}],
    }
    headers = {"Content-Type": "application/json"}
    if api_key:
        headers["Authorization"] = f"Bearer {api_key}"
    request = urllib.request.Request(
        api_url,
        data=json.dumps(body).encode("utf-8"),
        headers=headers,
    )
    try:
        with urllib.request.urlopen(request, timeout=timeout) as response:
            reply = json.loads(response.read().decode("utf-8"))
    except urllib.error.HTTPError as error:
        detail = error.read().decode("utf-8", "replace").strip()[:200]
        raise AlternativesError(f"LLM request failed ({error.code}): {detail}") from error
    except (OSError, ValueError) as error:
        raise AlternativesError(f"LLM request failed: {error}") from error

    try:
        content = reply["choices"][0]["message"]["content"]
    except (KeyError, IndexError, TypeError) as error:
        raise AlternativesError("LLM reply has no choices[0].message.content") from error
    if not isinstance(content, str):
        raise AlternativesError("LLM reply content is not text")
    return content


def generate_alternatives(
    sentences_path: Path,
    words_path: Path,
    call: Callable[[str], str],
    *,
    only: str | None = None,
    regenerate_all: bool = False,
) -> int:
    """Populates `alternatives` in `sentences_path` using two LLM passes per sentence.

    Saves `sentences_path` after each processed sentence so interrupted runs resume cleanly.
    Returns the number of sentences updated.
    """
    if only is not None and regenerate_all:
        raise AlternativesError("--only and --all cannot be used together")

    words = {word["id"]: word for word in _read_lines(words_path)}
    sentences = _read_lines(sentences_path)

    if only is not None:
        todo = [sentence for sentence in sentences if sentence["id"] == only]
        if not todo:
            raise AlternativesError(f"no sentence `{only}`")
    elif regenerate_all:
        todo = list(sentences)
    else:
        todo = [sentence for sentence in sentences if sentence.get("alternatives") is None]

    for number, sentence in enumerate(todo, start=1):
        word = words.get(sentence["word_id"])
        if word is None:
            raise AlternativesError(f"{sentence['id']}: unknown word `{sentence['word_id']}`")
        excluded = {normalise(form) for form in word["forms"]} | {normalise(sentence["answer"])}

        pass1_raw = call(_pass1_prompt(sentence, word))
        candidates = _clean_candidates(_parse_json_list(pass1_raw), excluded)
        if candidates:
            pass2_raw = call(_pass2_prompt(sentence, word, candidates))
            verified = _clean_candidates(_parse_json_list(pass2_raw), excluded)
            allowed = set(candidates)
            alternatives = [alt for alt in verified if alt in allowed]
        else:
            alternatives = []

        sentence["alternatives"] = alternatives
        write_json_lines(sentences_path, sentences)
        print(f"[{number}/{len(todo)}] {sentence['id']}: {alternatives}", flush=True)

    return len(todo)


def _pass1_prompt(sentence: dict, word: dict) -> str:
    gapped = f"{sentence['before']}_____{sentence['after']}"
    definition = word["definitions"]["en"]["text"]
    return (
        "You are helping build a fill-in-the-blank English vocabulary exercise.\n"
        "Given the gapped sentence, target word, part of speech, and English definition, list "
        "every single-word English substitute that a learner could reasonably type into the blank "
        "for that definition.\n"
        "- Each item must be a single word (no spaces or multi-word phrases), already inflected "
        "to fit the blank grammatically.\n"
        "- Do not include the target word or any of its inflected forms.\n"
        "- Return ONLY a JSON array of strings (for example, [\"got\", \"secured\"] or []).\n\n"
        f"Sentence: {gapped}\n"
        f"Target answer: {sentence['answer']}\n"
        f"Part of speech: {word['pos']}\n"
        f"Definition: {definition}\n"
    )


def _pass2_prompt(sentence: dict, word: dict, candidates: list[str]) -> str:
    definition = word["definitions"]["en"]["text"]
    capitalise = sentence["before"] == "" and sentence["answer"][:1].isupper()
    lines = []
    for candidate in candidates:
        shown = candidate[0].upper() + candidate[1:] if capitalise else candidate
        lines.append(f'- "{candidate}": {sentence["before"]}{shown}{sentence["after"]}')
    substituted = "\n".join(lines)
    return (
        "You are a strict native English editor checking candidate fill-in-the-blank answers.\n"
        "Below is a definition and several complete sentences, each testing one candidate word.\n"
        "Keep a candidate ONLY if its completed sentence is:\n"
        "1. Natural and idiomatic to a native English speaker (reject awkward collocations),\n"
        "2. Grammatically correct in exact form (tense, number, part of speech), and\n"
        "3. Compatible with the given definition.\n"
        "Return ONLY a JSON array containing the kept candidate keys (or []).\n\n"
        f"Part of speech: {word['pos']}\n"
        f"Definition: {definition}\n"
        f"Candidates:\n{substituted}\n"
    )


def _parse_json_list(raw: str) -> list[str]:
    text = raw.strip()
    match = _FENCE.match(text)
    if match:
        text = match.group(1).strip()
    try:
        parsed = json.loads(text)
    except ValueError as error:
        raise AlternativesError(f"LLM did not return valid JSON: {error}") from error
    if not isinstance(parsed, list) or not all(isinstance(item, str) for item in parsed):
        raise AlternativesError("LLM reply must be a JSON array of strings")
    return parsed


def _clean_candidates(items: list[str], excluded: set[str]) -> list[str]:
    cleaned = set()
    for item in items:
        word = normalise(item)
        if not word or "\0" in word or any(ch.isspace() for ch in word):
            continue
        if word in excluded:
            continue
        cleaned.add(word)
    return sorted(cleaned)


def _read_lines(path: Path) -> list[dict]:
    # Not splitlines(), which also splits at characters that JSON allows in a text.
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]
