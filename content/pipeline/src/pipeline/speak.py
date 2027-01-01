"""Makes the sentence audio with VoiceStudio, and checks it by transcribing it."""

import hashlib
import io
import json
import re
import subprocess
import unicodedata
import urllib.request
import wave
from array import array
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

from pipeline.build import write_json_lines

# Kokoro's American voices.
VOICES = ("af_heart", "af_bella", "am_michael", "am_fenrir")
URL = "http://127.0.0.1:3900"
TIMEOUT = 300

_SMALL = (  # noqa: SIM905
    "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen "
    "fifteen sixteen seventeen eighteen nineteen twenty"
).split()
_TENS = "twenty thirty forty fifty sixty seventy eighty ninety".split()  # noqa: SIM905
_NUMBERS = {word: number for number, word in enumerate(_SMALL)} | {
    word: number * 10 for number, word in enumerate(_TENS, start=2)
}
_TOKEN = re.compile(r"\d+(?:\.\d+)?|[^\W\d_]+(?:'[^\W\d_]+)*")


class SpeakError(Exception):
    pass


@dataclass
class Mismatch:
    """A clip whose transcript differs from its sentence."""

    sentence_id: str
    voice: str
    text: str
    heard: str
    path: Path


def pick_voice(sentence_id: str) -> str:
    return VOICES[hashlib.sha256(sentence_id.encode()).digest()[0] % len(VOICES)]


def same_words(a: str, b: str) -> bool:
    """Whether two texts say the same words, however they are written."""
    return _words(a) == _words(b)


def _words(text: str) -> list[str]:
    text = unicodedata.normalize("NFC", text).lower().replace("’", "'")
    text = re.sub(r"(?<=\d),(?=\d{3})", "", text)
    # Only "twenty one" and "twenty-one" are one number, not "twenty, one".
    text = re.sub(
        rf"\b({'|'.join(_TENS)})[ \-‐‑]({'|'.join(_SMALL[1:10])})\b",
        lambda match: str(_NUMBERS[match[1]] + _NUMBERS[match[2]]),
        text,
    )
    return [str(_NUMBERS.get(token, token)) for token in _TOKEN.findall(text)]


def to_mp3(data: bytes) -> bytes:
    """Converts audio to mono MP3 at 64 kbps, without metadata."""
    command = ["ffmpeg", "-v", "error", "-i", "pipe:0", "-ac", "1", "-b:a", "64k"]
    command += ["-map_metadata", "-1", "-id3v2_version", "0"]
    command += ["-fflags", "+bitexact", "-flags:a", "+bitexact", "-f", "mp3", "pipe:1"]
    return _run(command, data)


def transcribe(path: Path, url: str = URL) -> str:
    command = ["voicestudio", "--url", url, "transcribe", str(path)]
    return _run(command).decode("utf-8").strip()


def _run(command: list[str], data: bytes | None = None) -> bytes:
    try:
        return subprocess.run(
            command, input=data, capture_output=True, check=True, timeout=TIMEOUT
        ).stdout
    except subprocess.CalledProcessError as error:
        detail = error.stderr.decode("utf-8", "replace").strip()
        raise SpeakError(f"{command[0]} failed: {detail}") from error
    except (OSError, subprocess.TimeoutExpired) as error:
        raise SpeakError(f"cannot run {command[0]}: {error}") from error


def speak(
    path: Path,
    audio_dir: Path,
    *,
    only: str | None = None,
    voice: str | None = None,
    url: str = URL,
    encode: Callable[[bytes], bytes] = to_mp3,
    transcribe: Callable[[Path], str] = transcribe,
) -> list[Mismatch]:
    """Makes a clip for each sentence in `path` that has none, or again for `only`.

    `path` is saved after each clip. Returns the clips that sound different.
    """
    # Not splitlines(), which also splits at characters that JSON allows in a text.
    sentences = [json.loads(line) for line in path.read_text("utf-8").split("\n") if line]
    if only is None:
        todo = [
            sentence
            for sentence in sentences
            if not (sentence["audio"] and (audio_dir / sentence["audio"]).is_file())
        ]
    else:
        todo = [sentence for sentence in sentences if sentence["id"] == only]
        if not todo:
            raise SpeakError(f"no sentence `{only}`")

    audio_dir.mkdir(parents=True, exist_ok=True)
    mismatches = []
    for number, sentence in enumerate(todo, start=1):
        text = sentence["before"] + sentence["answer"] + sentence["after"]
        # A clip that went missing keeps its voice, which may have been chosen by hand.
        chosen = voice or sentence["voice"] or pick_voice(sentence["id"])
        mp3 = encode(_synthesize(url, chosen, text))
        name = f"{hashlib.sha256(mp3).hexdigest()[:16]}.mp3"
        part = audio_dir / f"{name}.part"
        part.write_bytes(mp3)
        part.replace(audio_dir / name)

        heard = transcribe(audio_dir / name)
        sentence["voice"], sentence["audio"] = chosen, name
        write_json_lines(path, sentences)

        good = same_words(text, heard)
        if not good:
            mismatches.append(Mismatch(sentence["id"], chosen, text, heard, audio_dir / name))
        result = "ok" if good else "DIFFERS"
        print(f"[{number}/{len(todo)}] {sentence['id']} {chosen} {name} {result}", flush=True)
    return mismatches


def _synthesize(url: str, voice: str, text: str) -> bytes:
    """Returns the sentence as a WAV."""
    body = {"model": "mlx-audio", "voice": voice, "input": text, "response_format": "wav"}
    request = urllib.request.Request(
        f"{url}/v1/audio/speech",
        data=json.dumps(body).encode(),
        headers={"Content-Type": "application/json", "Authorization": "Bearer local"},
    )
    try:
        with urllib.request.urlopen(request, timeout=TIMEOUT) as response:
            reply = response.read()
    except OSError as error:
        raise SpeakError(f"VoiceStudio at {url} failed: {error}") from error
    if not _has_sound(reply):
        raise SpeakError(f"VoiceStudio at {url} sent no audio: {reply[:200]!r}")
    return reply


def _has_sound(data: bytes) -> bool:
    """Whether `data` is a 16-bit WAV that is not empty or silent."""
    try:
        with wave.open(io.BytesIO(data)) as file:
            if file.getsampwidth() != 2:
                return False
            frames = file.readframes(file.getnframes())
        return any(array("h", frames))
    except (wave.Error, EOFError, ValueError):
        return False
