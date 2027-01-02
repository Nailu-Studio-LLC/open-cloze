import io
import json
import urllib.error
import urllib.request

import pytest

from pipeline.alternatives import (
    AlternativesError,
    call_openai_compatible,
    generate_alternatives,
    load_llm_config,
)


def _word(word_id="obtain", pos="verb", forms=None, definition="to get something"):
    return {
        "id": word_id,
        "word": word_id,
        "pos": pos,
        "rank": 1,
        "forms": forms or [word_id, f"{word_id}ed"],
        "definitions": {"en": {"text": definition, "modified": False}},
    }


def _sentence(
    sentence_id="obtain-1",
    word_id="obtain",
    before="The police ",
    answer="obtained",
    after=" a warrant.",
    alternatives=None,
):
    return {
        "id": sentence_id,
        "word_id": word_id,
        "position": 1,
        "before": before,
        "answer": answer,
        "after": after,
        "source": "tatoeba",
        "source_id": sentence_id.split("-")[-1],
        "author": "ann",
        "licence": "CC BY 2.0 FR",
        "voice": "af_heart",
        "audio": "1.mp3",
        "alternatives": alternatives,
    }


def _write_jsonl(path, entries):
    path.write_text(
        "".join(f"{json.dumps(entry, ensure_ascii=False)}\n" for entry in entries),
        encoding="utf-8",
    )


def _read_jsonl(path):
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def test_two_pass_generation_normalises_and_filters_candidates(tmp_path):
    words_path = tmp_path / "words.jsonl"
    sentences_path = tmp_path / "sentences.jsonl"
    _write_jsonl(words_path, [_word()])
    _write_jsonl(sentences_path, [_sentence()])

    prompts = []
    replies = iter(
        [
            json.dumps(["secured", "got", "gained"]),
            json.dumps(["secured", "got"]),
        ]
    )

    def fake_call(prompt: str) -> str:
        prompts.append(prompt)
        return next(replies)

    updated = generate_alternatives(sentences_path, words_path, fake_call)

    assert updated == 1
    assert len(prompts) == 2
    # Pass 1 receives gapped sentence, target answer, pos, and definition.
    assert "The police _____ a warrant." in prompts[0]
    assert "obtained" in prompts[0]
    assert "verb" in prompts[0]
    assert "to get something" in prompts[0]
    # Pass 2 receives each candidate substituted into the full sentence.
    assert "The police secured a warrant." in prompts[1]
    assert "The police got a warrant." in prompts[1]
    assert "The police gained a warrant." in prompts[1]

    stored = _read_jsonl(sentences_path)
    assert stored[0]["alternatives"] == ["got", "secured"]


def test_empty_first_pass_skips_verification_pass(tmp_path):
    words_path = tmp_path / "words.jsonl"
    sentences_path = tmp_path / "sentences.jsonl"
    _write_jsonl(words_path, [_word()])
    _write_jsonl(sentences_path, [_sentence()])

    calls = []

    def fake_call(prompt: str) -> str:
        calls.append(prompt)
        # Only returns forms of the target word, leaving zero candidates to verify.
        return json.dumps(["obtain", "obtained"])

    updated = generate_alternatives(sentences_path, words_path, fake_call)

    assert updated == 1
    assert len(calls) == 1
    assert _read_jsonl(sentences_path)[0]["alternatives"] == []


def test_dirty_llm_outputs_are_cleaned_and_malformed_json_leaves_file_intact(tmp_path):
    words_path = tmp_path / "words.jsonl"
    sentences_path = tmp_path / "sentences.jsonl"
    _write_jsonl(words_path, [_word()])
    _write_jsonl(sentences_path, [_sentence()])

    dirty = '```json\n["Got", "Don’t", "got", "picked up", "", "obtain", "obtained"]\n```'
    replies = iter([dirty, dirty])

    generate_alternatives(sentences_path, words_path, lambda _prompt: next(replies))
    assert _read_jsonl(sentences_path)[0]["alternatives"] == ["don't", "got"]

    before = sentences_path.read_text(encoding="utf-8")
    with pytest.raises(AlternativesError):
        generate_alternatives(
            sentences_path,
            words_path,
            lambda _prompt: "not valid json",
            regenerate_all=True,
        )
    assert sentences_path.read_text(encoding="utf-8") == before


def test_skips_verified_persists_per_sentence_and_supports_only_and_all(tmp_path):
    words_path = tmp_path / "words.jsonl"
    sentences_path = tmp_path / "sentences.jsonl"
    _write_jsonl(words_path, [_word()])
    _write_jsonl(
        sentences_path,
        [
            _sentence("obtain-1", before="First ", after=" one.", alternatives=[]),
            _sentence("obtain-2", before="Second ", after=" two.", alternatives=None),
            _sentence("obtain-3", before="Third ", after=" three.", alternatives=None),
        ],
    )

    seen = []

    def fail_on_third(prompt: str) -> str:
        seen.append(prompt)
        if "Third " in prompt:
            raise AlternativesError("upstream timeout")
        if "Second _____ two." in prompt:
            return json.dumps(["got"])
        return json.dumps(["got"])

    with pytest.raises(AlternativesError, match="upstream timeout"):
        generate_alternatives(sentences_path, words_path, fail_on_third)

    # Sentence 1 (verified []) was skipped; sentence 2 was persisted before sentence 3 failed.
    assert all("First " not in prompt for prompt in seen)
    stored = _read_jsonl(sentences_path)
    assert [s["alternatives"] for s in stored] == [[], ["got"], None]

    # Re-running resumes cleanly and only processes sentence 3.
    resumed = []

    def finish_third(prompt: str) -> str:
        resumed.append(prompt)
        return json.dumps(["secured"])

    updated = generate_alternatives(sentences_path, words_path, finish_third)
    assert updated == 1
    assert all("Third " in prompt for prompt in resumed)
    assert [s["alternatives"] for s in _read_jsonl(sentences_path)] == [[], ["got"], ["secured"]]

    # --only regenerates a single sentence and rejects unknown ids.
    updated = generate_alternatives(
        sentences_path, words_path, lambda _p: json.dumps(["acquired"]), only="obtain-1"
    )
    assert updated == 1
    assert [s["alternatives"] for s in _read_jsonl(sentences_path)] == [
        ["acquired"],
        ["got"],
        ["secured"],
    ]
    with pytest.raises(AlternativesError, match="no sentence `missing-99`"):
        generate_alternatives(sentences_path, words_path, lambda _p: "[]", only="missing-99")

    # --all regenerates every sentence, including verified [] and non-empty lists.
    updated = generate_alternatives(
        sentences_path, words_path, lambda _p: "[]", regenerate_all=True
    )
    assert updated == 3
    assert [s["alternatives"] for s in _read_jsonl(sentences_path)] == [[], [], []]


def test_env_config_requires_url_and_model():
    with pytest.raises(AlternativesError, match="LLM_API_URL"):
        load_llm_config({"LLM_MODEL": "gpt-4o-mini"})
    with pytest.raises(AlternativesError, match="LLM_MODEL"):
        load_llm_config({"LLM_API_URL": "http://127.0.0.1:11434/v1/chat/completions"})
    assert load_llm_config(
        {
            "LLM_API_URL": "http://127.0.0.1:11434/v1/chat/completions",
            "LLM_MODEL": "llama3.1",
        }
    ) == ("http://127.0.0.1:11434/v1/chat/completions", "llama3.1", None)
    assert load_llm_config(
        {
            "LLM_API_URL": "https://api.example.com/v1/chat/completions",
            "LLM_MODEL": "gpt-4o-mini",
            "LLM_API_KEY": "test-key",
        }
    ) == ("https://api.example.com/v1/chat/completions", "gpt-4o-mini", "test-key")


def test_env_config_reads_dotenv_with_real_env_winning(tmp_path):
    dotenv = tmp_path / ".env"
    dotenv.write_text(
        "# comment\n"
        "\n"
        "LLM_API_URL='https://api.example.com/v1/chat/completions'\n"
        'export LLM_MODEL="gpt-4o-mini"\n'
        "LLM_API_KEY=from-dotenv\n",
        encoding="utf-8",
    )
    assert load_llm_config({}, env_file=dotenv) == (
        "https://api.example.com/v1/chat/completions",
        "gpt-4o-mini",
        "from-dotenv",
    )
    assert load_llm_config({"LLM_MODEL": "override", "LLM_API_KEY": ""}, env_file=dotenv) == (
        "https://api.example.com/v1/chat/completions",
        "override",
        None,
    )
    with pytest.raises(AlternativesError, match="LLM_API_URL"):
        load_llm_config({}, env_file=tmp_path / "missing.env")


def test_pass2_drops_unlisted_words_and_malformed_pass2_keeps_file_intact(tmp_path):
    words_path = tmp_path / "words.jsonl"
    sentences_path = tmp_path / "sentences.jsonl"
    _write_jsonl(words_path, [_word()])
    _write_jsonl(sentences_path, [_sentence()])

    replies = iter([json.dumps(["got", "secured"]), json.dumps(["got", "hallucinated"])])
    generate_alternatives(sentences_path, words_path, lambda _prompt: next(replies))
    assert _read_jsonl(sentences_path)[0]["alternatives"] == ["got"]

    before = sentences_path.read_text(encoding="utf-8")
    bad_pass2 = iter([json.dumps(["got"]), "not valid json"])
    with pytest.raises(AlternativesError):
        generate_alternatives(
            sentences_path, words_path, lambda _prompt: next(bad_pass2), regenerate_all=True
        )
    assert sentences_path.read_text(encoding="utf-8") == before


def test_call_openai_compatible_request_and_errors(monkeypatch):
    seen_requests = []

    class _Response:
        def __init__(self, payload: bytes):
            self._payload = payload

        def read(self) -> bytes:
            return self._payload

        def __enter__(self):
            return self

        def __exit__(self, *args):
            return False

    def fake_urlopen(request, timeout):
        seen_requests.append((request, timeout))
        return _Response(
            json.dumps({"choices": [{"message": {"content": '["got"]'}}]}).encode("utf-8")
        )

    monkeypatch.setattr(urllib.request, "urlopen", fake_urlopen)

    reply = call_openai_compatible(
        "hello", api_url="http://127.0.0.1:11434/v1/chat/completions", model="llama3.1"
    )
    assert reply == '["got"]'
    req, timeout = seen_requests[-1]
    assert req.full_url == "http://127.0.0.1:11434/v1/chat/completions"
    assert req.get_method() == "POST"
    assert req.get_header("Content-type") == "application/json"
    assert req.get_header("Authorization") is None
    assert json.loads(req.data.decode("utf-8")) == {
        "model": "llama3.1",
        "temperature": 0,
        "messages": [{"role": "user", "content": "hello"}],
    }
    assert timeout == 60

    call_openai_compatible(
        "hello",
        api_url="https://api.example.com/v1/chat/completions",
        model="gpt-4o-mini",
        api_key="secret-token",
    )
    assert seen_requests[-1][0].get_header("Authorization") == "Bearer secret-token"

    # Error cases: HTTPError, OSError, invalid JSON, missing choices, non-string content.
    def raise_http(_req, timeout):
        raise urllib.error.HTTPError(
            "https://api.example.com", 429, "Too Many Requests", {}, io.BytesIO(b"rate limited")
        )

    monkeypatch.setattr(urllib.request, "urlopen", raise_http)
    with pytest.raises(AlternativesError, match="429"):
        call_openai_compatible("hello", api_url="https://api.example.com", model="m")

    def raise_os(_req, timeout):
        raise OSError("connection refused")

    monkeypatch.setattr(urllib.request, "urlopen", raise_os)
    with pytest.raises(AlternativesError, match="connection refused"):
        call_openai_compatible("hello", api_url="https://api.example.com", model="m")

    for bad_payload in [
        b"not json",
        b"{}",
        json.dumps({"choices": [{"message": {"content": 123}}]}).encode("utf-8"),
    ]:
        monkeypatch.setattr(
            urllib.request, "urlopen", lambda _req, timeout, p=bad_payload: _Response(p)
        )
        with pytest.raises(AlternativesError):
            call_openai_compatible("hello", api_url="https://api.example.com", model="m")
