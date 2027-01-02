import json

import pytest

from pipeline.build import build, changed_text_warnings
from pipeline.candidates import Candidate
from pipeline.words import Word

OBTAIN = Word("obtain", "obtain", "verb", 3, ["obtain", "obtained"], "to get something")
SUBTLE = Word("subtle", "subtle", "adj", 7, ["subtle", "subtler"], "not easy to notice")
CANDIDATES = {
    "obtain": [Candidate("11", "ann", "We ", "obtained", " a map.")],
    "subtle": [
        Candidate("21", "ann", "Tom dropped ", "subtle", " hints."),
        Candidate("22", "bob", "There is a ", "subtle", " difference."),
    ],
}


def review(word_id, *source_ids, **changes):
    return {"word_id": word_id, "source_ids": list(source_ids), "definition": None, **changes}


def run(*reviews, previous=()):
    return build([OBTAIN, SUBTLE], list(reviews), CANDIDATES, list(previous))


def test_a_word_and_its_sentence_have_the_server_format():
    words, sentences = run(review("obtain", "11"))
    assert words == [
        {
            "id": "obtain",
            "word": "obtain",
            "pos": "verb",
            "rank": 3,
            "forms": ["obtain", "obtained"],
            "definitions": {"en": {"text": "to get something", "modified": False}},
        }
    ]
    assert sentences == [
        {
            "id": "obtain-11",
            "word_id": "obtain",
            "position": 1,
            "before": "We ",
            "answer": "obtained",
            "after": " a map.",
            "source": "tatoeba",
            "source_id": "11",
            "author": "ann",
            "licence": "CC BY 2.0 FR",
            "voice": None,
            "audio": None,
            "alternatives": None,
        }
    ]


def test_position_follows_the_order_in_the_review():
    _, sentences = run(review("subtle", "22", "21"))
    assert [(s["id"], s["position"]) for s in sentences] == [("subtle-22", 1), ("subtle-21", 2)]


def test_words_follow_the_word_list_not_the_review():
    words, sentences = run(review("subtle", "21"), review("obtain", "11"))
    assert [w["id"] for w in words] == ["obtain", "subtle"]
    assert [s["word_id"] for s in sentences] == ["obtain", "subtle"]


def test_a_replaced_definition_is_marked_as_modified():
    words, _ = run(review("obtain", "11"), review("subtle", "21", definition="hard to see"))
    assert [w["definitions"]["en"] for w in words] == [
        {"text": "to get something", "modified": False},
        {"text": "hard to see", "modified": True},
    ]


def test_a_part_of_speech_can_be_corrected():
    words, _ = run(review("obtain", "11", pos="noun"), review("subtle", "21"))
    assert [w["pos"] for w in words] == ["noun", "adj"]


def test_a_word_without_source_ids_is_left_out():
    words, sentences = run(review("obtain"), review("subtle", "21"))
    assert [w["id"] for w in words] == ["subtle"]
    assert [s["id"] for s in sentences] == ["subtle-21"]


def test_building_again_keeps_the_audio_of_unchanged_sentences():
    _, previous = run(review("subtle", "21", "22"))
    for sentence in previous:
        sentence.update(voice="af_heart", audio=f"{sentence['id']}.mp3")
    previous[1]["after"] = " change."

    _, sentences = run(review("subtle", "22", "21"), previous=previous)

    assert [(s["id"], s["voice"], s["audio"]) for s in sentences] == [
        ("subtle-22", None, None),
        ("subtle-21", "af_heart", "subtle-21.mp3"),
    ]


def test_building_again_keeps_alternatives_of_unchanged_sentences():
    _, previous = run(review("obtain", "11"), review("subtle", "21", "22"))
    previous[0]["alternatives"] = ["got", "secured"]
    previous[1]["alternatives"] = []
    previous[2]["alternatives"] = ["slight"]
    previous[2]["after"] = " change."

    _, sentences = run(review("obtain", "11"), review("subtle", "21", "22"), previous=previous)

    assert [(s["id"], s["alternatives"]) for s in sentences] == [
        ("obtain-11", ["got", "secured"]),
        ("subtle-21", []),
        ("subtle-22", None),
    ]


def test_a_sentence_whose_text_changed_in_the_source_gives_a_warning():
    _, sentences = run(review("subtle", "21", "22"))
    _, previous = run(review("subtle", "22", "21"), review("obtain", "11"))
    assert changed_text_warnings(previous, sentences) == []

    previous[1]["after"] = " change."
    assert changed_text_warnings(previous, sentences) == [
        "subtle-22: the text changed in the source, so review it again"
    ]


def test_building_twice_gives_the_same_result():
    reviews = [review("subtle", "21", "22"), review("obtain", "11")]
    first = run(*reviews)
    assert json.dumps(run(*reviews, previous=first[1])) == json.dumps(first)


@pytest.mark.parametrize(
    ("reviews", "message"),
    [
        ([review("obtain", "21")], "obtain: sentence 21 is not a candidate"),
        ([review("obtian", "11")], "obtian: not in the word list"),
        ([review("obtain", "11"), review("obtain", "11")], "obtain: reviewed twice"),
    ],
)
def test_a_wrong_review_is_an_error(reviews, message):
    with pytest.raises(ValueError, match=message):
        run(*reviews)
