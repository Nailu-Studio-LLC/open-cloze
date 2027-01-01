import io
import json
import shutil
import threading
import wave
from collections import Counter
from http.server import BaseHTTPRequestHandler, HTTPServer

import pytest

from pipeline.speak import VOICES, SpeakError, pick_voice, same_words, speak, to_mp3


def wav(seconds: float = 1.0, sample: bytes = b"\x01\x10") -> bytes:
    data = io.BytesIO()
    with wave.open(data, "wb") as file:
        file.setnchannels(1)
        file.setsampwidth(2)
        file.setframerate(8000)
        file.writeframes(sample * int(8000 * seconds))
    return data.getvalue()


def test_pick_voice_is_stable_and_spread_out():
    ids = [f"word-{number}" for number in range(400)]
    voices = Counter(pick_voice(sentence_id) for sentence_id in ids)

    assert pick_voice("obtain-6974488") == pick_voice("obtain-6974488")
    assert set(voices) == {"af_heart", "af_bella", "am_michael", "am_fenrir"} == set(VOICES)
    assert min(voices.values()) >= 60


@pytest.mark.parametrize(
    ("one", "other"),
    [
        ("The variance is zero.", "the variance is 0"),
        ("A well-designed chair.", "a well designed chair"),
        ("Tom’s ‘new’ car", "Tom's new car"),
        ("It took twenty-one days, or 30.", "it took 21 days or thirty"),
        ("He owes 1,000 yen—now!", "He owes 1000 yen now."),
    ],
)
def test_same_words_ignores_how_it_is_written(one, other):
    assert same_words(one, other)


@pytest.mark.parametrize(
    ("one", "other"),
    [
        ("obtain a copy", "pin a copy"),
        ("It is fifteen.", "It is fifty."),
        ("We had twenty, one each.", "We had 21 each."),
        ("The ship sank.", "The sheep sank."),
        ("It's here.", "Its here."),
        ("obtain a copy", "obtain copy"),
    ],
)
def test_same_words_finds_a_wrong_word(one, other):
    assert not same_words(one, other)


def sentence(sentence_id: str, audio: str | None = None, voice: str | None = None) -> dict:
    return {
        "id": sentence_id,
        "before": "A “quoted” ",
        "answer": sentence_id,
        "after": " here.",
        "voice": voice,
        "audio": audio,
    }


def line(entry: dict) -> str:
    return json.dumps(entry, ensure_ascii=False) + "\n"


@pytest.fixture
def server():
    """A fake VoiceStudio. It answers with `replies` in turn, then with good audio."""

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self):
            body = self.rfile.read(int(self.headers["Content-Length"]))
            fake.requests.append((self.path, self.headers["Authorization"], json.loads(body)))
            status, reply = fake.replies.pop(0) if fake.replies else (200, wav())
            self.send_response(status)
            self.send_header("Content-Length", str(len(reply)))
            self.end_headers()
            self.wfile.write(reply)

        def log_message(self, *arguments):
            pass

    fake = HTTPServer(("127.0.0.1", 0), Handler)
    fake.requests, fake.replies = [], []
    fake.url = f"http://127.0.0.1:{fake.server_port}"
    thread = threading.Thread(target=fake.serve_forever, args=(0.01,))
    thread.start()
    yield fake
    fake.shutdown()
    thread.join()
    fake.server_close()


@pytest.fixture
def content(tmp_path):
    (tmp_path / "audio").mkdir()

    def write(*entries: dict):
        path = tmp_path / "sentences.jsonl"
        path.write_text("".join(map(line, entries)), encoding="utf-8")
        return path

    return write


def run(path, server, heard=None, **options):
    """Speaks with no ffmpeg or transcriber: the MP3 is the WAV, and it says what is asked."""

    def transcribe(_audio):
        return heard if heard is not None else server.requests[-1][2]["input"]

    return speak(
        path,
        path.parent / "audio",
        url=server.url,
        encode=lambda data: data,
        transcribe=transcribe,
        **options,
    )


def records(path):
    return [json.loads(text) for text in path.read_text(encoding="utf-8").split("\n") if text]


def test_makes_the_missing_clips_and_skips_the_rest(content, server, tmp_path):
    (tmp_path / "audio" / "kept.mp3").write_bytes(b"mp3")
    path = content(
        sentence("done", audio="kept.mp3", voice="af_bella"),
        sentence("lost", audio="gone.mp3", voice="am_fenrir"),
        sentence("new"),
    )

    assert run(path, server) == []

    assert [(url, token) for url, token, _ in server.requests] == [
        ("/v1/audio/speech", "Bearer local")
    ] * 2
    assert server.requests[0][2] == {
        "model": "mlx-audio",
        "voice": "am_fenrir",
        "input": "A “quoted” lost here.",
        "response_format": "wav",
    }
    done, lost, new = records(path)
    assert done == sentence("done", audio="kept.mp3", voice="af_bella")
    assert new["voice"] == pick_voice("new")
    for record in (lost, new):
        assert len(record["audio"]) == len("0123456789abcdef.mp3")
        assert (tmp_path / "audio" / record["audio"]).is_file()
    assert path.read_text(encoding="utf-8") == "".join(map(line, (done, lost, new)))
    assert sorted(file.name for file in tmp_path.iterdir()) == ["audio", "sentences.jsonl"]


def test_an_http_error_stops_the_run_and_keeps_what_was_saved(content, server):
    server.replies = [(200, wav()), (500, b"boom")]
    path = content(sentence("one"), sentence("two"), sentence("three"))

    with pytest.raises(SpeakError, match="VoiceStudio.*500"):
        run(path, server)

    assert len(server.requests) == 2
    assert [record["audio"] is not None for record in records(path)] == [True, False, False]


@pytest.mark.parametrize("reply", [b"", b'{"error": "no"}', wav(0), wav(sample=b"\x00\x00")])
def test_a_reply_that_is_not_audio_is_not_saved(content, server, tmp_path, reply):
    server.replies = [(200, reply)]
    path = content(sentence("one"))

    with pytest.raises(SpeakError, match="VoiceStudio"):
        run(path, server)

    assert records(path) == [sentence("one")]
    assert list((tmp_path / "audio").iterdir()) == []


def test_only_redoes_one_clip_with_another_voice(content, server, tmp_path):
    (tmp_path / "audio" / "kept.mp3").write_bytes(b"mp3")
    other = sentence("other")
    path = content(sentence("done", audio="kept.mp3", voice="af_bella"), other)

    run(path, server, only="done", voice="am_michael")

    done, untouched = records(path)
    assert (done["voice"], untouched) == ("am_michael", other)
    assert done["audio"] != "kept.mp3"
    assert (tmp_path / "audio" / "kept.mp3").is_file()


def test_only_needs_a_known_sentence(content, server):
    with pytest.raises(SpeakError, match="nothing"):
        run(content(sentence("one")), server, only="nothing")


def test_lists_the_clips_that_sound_different(content, server, tmp_path):
    path = content(sentence("one"))

    (mismatch,) = run(path, server, heard="A quoted won here.")

    (record,) = records(path)
    assert (mismatch.sentence_id, mismatch.voice) == ("one", record["voice"])
    assert (mismatch.text, mismatch.heard) == ("A “quoted” one here.", "A quoted won here.")
    assert mismatch.path == tmp_path / "audio" / record["audio"]
    assert mismatch.path.is_file()


@pytest.mark.skipif(shutil.which("ffmpeg") is None, reason="needs ffmpeg")
def test_to_mp3_writes_mono_audio_without_metadata():
    mp3 = to_mp3(wav())

    assert mp3[:1] == b"\xff"  # no ID3 tag before the first frame
    assert mp3[3] >> 6 == 0b11  # mono
