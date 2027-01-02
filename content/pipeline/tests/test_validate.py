import json

import pytest

from pipeline.validate import validate


def word(**changes):
    return {
        "id": "obtain",
        "word": "obtain",
        "pos": "verb",
        "rank": 3,
        "forms": ["obtain", "obtained"],
        "definitions": {"en": {"text": "to get something", "modified": False}},
        **changes,
    }


def sentence(number=1, **changes):
    return {
        "id": f"obtain-{number}",
        "word_id": "obtain",
        "position": number,
        "before": "We ",
        "answer": "obtained",
        "after": " a new map.",
        "source": "tatoeba",
        "source_id": str(number),
        "author": "ann",
        "licence": "CC BY 2.0 FR",
        "voice": "af_heart",
        "audio": f"{number}.mp3",
        "alternatives": [],
        **changes,
    }


def without(entry, field):
    return {name: value for name, value in entry.items() if name != field}


@pytest.fixture
def check(tmp_path):
    """Writes the entries as content files and validates them."""

    def run(words, sentences, audio_dir=None):
        for name, entries in (("words", words), ("sentences", sentences)):
            lines = [e if isinstance(e, str) else json.dumps(e) for e in entries]
            text = "".join(f"{line}\n" for line in lines)
            (tmp_path / f"{name}.jsonl").write_text(text, encoding="utf-8")
        return validate(tmp_path, audio_dir)

    return run


def definition(text):
    return {"en": {"text": text, "modified": True}}


def test_good_content_has_no_errors(check):
    assert check([word()], [sentence(1), sentence(2), sentence(3)]) == ([], [])


@pytest.mark.parametrize(
    ("changes", "message"),
    [
        ({"pos": ""}, "the part of speech is empty"),
        ({"definitions": definition(" ")}, "the definition is empty"),
        ({"definitions": {}}, "there is no English definition"),
        ({"definitions": definition("to have Obtained it")}, "the definition contains the word"),
        ({"definitions": definition("a well-obtained thing")}, "the definition contains the word"),
        ({"forms": ["obtain", "Obtained"]}, "a form is not in lowercase"),
    ],
)
def test_word_rules(check, changes, message):
    errors, _ = check([word(**changes)], [sentence(answer="obtain")])
    assert errors == [f"obtain: {message}"]


@pytest.mark.parametrize(
    ("changes", "message"),
    [
        ({"answer": "got"}, "the answer `got` is not a form of the word"),
        ({"author": ""}, "the author is empty"),
        ({"licence": " "}, "the licence is empty"),
        ({"before": "To obtain it, we "}, "the sentence gives the answer away"),
        ({"after": " an OBTAINED map."}, "the sentence gives the answer away"),
        ({"after": " the well-obtained map."}, "the sentence gives the answer away"),
        ({"word_id": "subtle"}, "unknown word `subtle`"),
        ({"after": " a map."}, "has 4 words, but needs 5 to 16"),
        ({"after": " a" * 15}, "has 17 words, but needs 5 to 16"),
        ({"position": 1}, "position 1 is used twice"),
        ({"alternatives": [""]}, "alternative `` is empty or has whitespace"),
        ({"alternatives": ["  "]}, "alternative `  ` is empty or has whitespace"),
        ({"alternatives": ["pick up"]}, "alternative `pick up` is empty or has whitespace"),
        ({"alternatives": ["Got"]}, "alternative `Got` is not normalised"),
        ({"alternatives": ["don’t"]}, "alternative `don’t` is not normalised"),
        ({"alternatives": ["got", "got"]}, "duplicate alternative `got`"),
        ({"alternatives": ["obtain"]}, "alternative `obtain` is a form of the word"),
        ({"alternatives": ["obtained"]}, "alternative `obtained` is a form of the word"),
    ],
)
def test_sentence_rules(check, changes, message):
    errors, _ = check([word()], [sentence(1), sentence(2, **changes)])
    assert errors == [f"obtain-2: {message}"]


@pytest.mark.parametrize("length", [5, 16])
def test_length_limits(check, length):
    assert check([word()], [sentence(after=" a" * (length - 2))]) == ([], [])


def test_two_words_may_use_the_same_position(check):
    words = [word(), word(id="get")]
    assert check(words, [sentence(1), sentence(1, id="get-1", word_id="get")]) == ([], [])


def test_a_longer_word_does_not_give_the_answer_away(check):
    assert check([word()], [sentence(after=" an unobtainable map.")]) == ([], [])


def test_an_answer_may_have_a_capital_and_a_curly_apostrophe(check):
    clock = word(forms=["o'clock"])
    assert check([clock], [sentence(answer="O’clock")]) == ([], [])


@pytest.mark.parametrize(("count", "errors"), [(0, 1), (1, 0), (3, 0), (4, 1)])
def test_a_word_has_one_to_three_sentences(check, count, errors):
    other = sentence(id="get-1", word_id="get")
    words = [word(), word(id="get")]
    found, _ = check(words, [other, *(sentence(n + 1) for n in range(count))])
    expected = f"obtain: has {count} sentences, but needs 1 to 3"
    assert found == [expected] * errors


@pytest.mark.parametrize(
    ("words", "sentences", "files"),
    [
        ([], [sentence()], ["words"]),
        ([word()], [], ["sentences"]),
        ([], [], ["words", "sentences"]),
    ],
)
def test_empty_files(check, words, sentences, files):
    errors, _ = check(words, sentences)
    assert errors == [f"{name}.jsonl is empty" for name in files]


def test_duplicate_ids(check):
    errors, _ = check([word(), word()], [sentence(1), sentence(1)])
    assert errors == [
        "words.jsonl line 2: duplicate id `obtain`",
        "sentences.jsonl line 2: duplicate id `obtain-1`",
    ]


@pytest.mark.parametrize(
    "line",
    [
        "",
        "{",
        "[]",
        without(sentence(2), "author"),
        sentence(2, author=None),
        sentence(2, position="2"),
        sentence(2, position=True),
        sentence(2, position=2**31),
        sentence(2, audio=5),
        sentence(2, before="\0"),
        sentence(2, alternatives="got"),
        sentence(2, alternatives=[1]),
        sentence(2, alternatives=["a\0"]),
    ],
)
def test_sentences_the_server_cannot_load(check, line):
    errors, _ = check([word()], [sentence(1), line])
    assert len(errors) == 1
    assert errors[0].startswith("sentences.jsonl line 2: ")


@pytest.mark.parametrize(
    "line",
    [
        without(word(), "pos"),
        word(rank=1.5),
        word(forms="obtain"),
        word(forms=[1]),
        word(definitions={"en": "to get"}),
        word(definitions={"en": {"text": "to get"}}),
        word(definitions={"en": {"text": "to get", "modified": 1}}),
    ],
)
def test_words_the_server_cannot_load(check, line):
    errors, _ = check([line], [sentence(1)])
    assert len(errors) == 1
    assert errors[0].startswith("words.jsonl line 1: ")


def test_a_line_separator_inside_a_text_is_not_a_new_line(check):
    line = json.dumps(sentence(after=" a\u2028new map."), ensure_ascii=False)
    assert check([word()], [line]) == ([], [])


def test_missing_audio_is_a_warning_without_an_audio_folder(check):
    errors, warnings = check([word()], [sentence(1, audio=None), without(sentence(2), "audio")])
    assert errors == []
    assert warnings == ["2 sentences have no audio"]


def test_missing_audio_is_an_error_with_an_audio_folder(check, tmp_path):
    audio = tmp_path / "audio"
    audio.mkdir()
    (audio / "1.mp3").write_bytes(b"mp3")
    errors, warnings = check([word()], [sentence(1), sentence(2), sentence(3, audio=None)], audio)
    assert errors == ["obtain-2: no audio file `2.mp3`", "obtain-3: has no audio"]
    assert warnings == []


def test_valid_alternatives_have_no_errors_or_warnings(check):
    sentences = [
        sentence(1, alternatives=["got", "secured"]),
        sentence(2, alternatives=[]),
    ]
    assert check([word()], sentences) == ([], [])


def test_missing_alternatives_is_a_warning(check):
    sentences = [
        sentence(1, alternatives=None),
        without(sentence(2), "alternatives"),
        sentence(3, alternatives=[]),
    ]
    errors, warnings = check([word()], sentences)
    assert errors == []
    assert warnings == ["2 sentences have no alternatives"]
