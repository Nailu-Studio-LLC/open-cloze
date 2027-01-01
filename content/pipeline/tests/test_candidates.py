import pytest

from pipeline.candidates import find_candidates
from pipeline.words import Word

OBTAIN = Word(
    "obtain", "obtain", "verb", 1, ["obtain", "obtains", "obtained", "obtaining"], "to get"
)
COMMON = {"obtain", "obtained", "we", "will", "the", "a", "map", "now", "can", "not", "it", "is"}


def find(*texts, authors=None, native=(), word=OBTAIN):
    sentences = [
        (str(i + 1), text, authors[i] if authors else "ann") for i, text in enumerate(texts)
    ]
    return find_candidates([word], sentences, set(native), COMMON)[word.id]


def texts(found):
    return [c.before + c.answer + c.after for c in found]


def sentence_of(length):
    return "We obtain " + " ".join(["map"] * (length - 2)) + "."


@pytest.mark.parametrize(("length", "kept"), [(4, False), (5, True), (16, True), (17, False)])
def test_length_limits(length, kept):
    assert bool(find(sentence_of(length))) is kept


def test_two_forms_of_the_target_are_dropped():
    assert find("He obtained what she could not obtain.") == []


def test_a_form_inside_a_compound_counts_as_a_second_form():
    assert find("We obtain only well-obtained goods here.") == []


def test_a_compound_is_not_an_occurrence():
    assert find("These are very well-obtained goods here.") == []


def test_part_of_a_longer_word_is_not_an_occurrence():
    assert find("The goods were unobtainable last year.") == []


def test_capital_letter_and_start_of_sentence_are_kept():
    [found] = find("Obtained goods were sold at the market.")
    assert found.answer == "Obtained"
    assert found.before == ""


def test_the_parts_join_to_the_original_text():
    original = [
        "Obtained goods were sold at the market.",
        "I can’t say how we’ll obtain it now.",
        "  “Did she OBTAIN the map?” he asked. ",
    ]
    assert sorted(texts(find(*original))) == sorted(original)


def test_curly_apostrophes_match_and_are_kept():
    word = Word("oclock", "o'clock", "adv.", 1, ["o'clock"], "")
    [found] = find("We will leave at nine o’clock.", word=word)
    assert found.answer == "o’clock"


def test_a_possessive_is_an_occurrence_without_the_ending():
    word = Word("author", "author", "noun", 1, ["author", "authors"], "")
    [found] = find("We read the author’s first book.", word=word)
    assert (found.answer, found.after) == ("author", "’s first book.")


@pytest.mark.parametrize("author", ["\\N", ""])
def test_a_sentence_without_an_author_is_dropped(author):
    assert find("We will obtain a map.", authors=[author]) == []


@pytest.mark.parametrize(
    "bad",
    ["suicide", "Rape", "SEX", "kill", "Nazi", "damn", "killed", "sexual", "Nazi's", "sex-mad"],
)
def test_blocked_words_drop_the_sentence(bad):
    assert find(f"We will obtain the {bad} map.") == []


def test_blocked_words_match_whole_words_only():
    assert find("We will obtain the skill in Essex.")


def test_source_and_author_are_kept():
    [found] = find("We will obtain a map.", authors=["bob"])
    assert (found.source_id, found.author) == ("1", "bob")


def test_native_authors_come_first():
    found = find(
        "We will obtain a map.", "We will obtain a zyx.", authors=["ann", "bob"], native=["bob"]
    )
    assert [c.source_id for c in found] == ["2", "1"]


def test_then_fewer_uncommon_words():
    found = find("We will obtain a zyx.", "We will obtain the map now.")
    assert [c.source_id for c in found] == ["2", "1"]


def test_common_contractions_are_not_uncommon():
    found = find("We will obtain a zyx.", "We can't obtain it's map.")
    assert [c.source_id for c in found] == ["2", "1"]


def test_then_length_closest_to_nine():
    found = find(sentence_of(5), sentence_of(12), sentence_of(10))
    assert [c.source_id for c in found] == ["3", "2", "1"]


def test_then_lowest_id_as_a_number():
    sentences = [("10", "We will obtain a map.", "ann"), ("9", "We will obtain the map.", "ann")]
    found = find_candidates([OBTAIN], sentences, set(), COMMON)["obtain"]
    assert [c.source_id for c in found] == ["9", "10"]


def test_at_most_ten_a_word():
    found = find(*["We will obtain a map."] * 12)
    assert [c.source_id for c in found] == [str(i) for i in range(1, 11)]


@pytest.mark.parametrize(("per_word", "count"), [(2, 2), (None, 12)])
def test_the_number_of_candidates_can_be_changed(per_word, count):
    sentences = [(str(i), sentence_of(9), "ann") for i in range(12)]
    found = find_candidates([OBTAIN], sentences, set(), COMMON, per_word=per_word)
    assert len(found["obtain"]) == count
