from pipeline.words import parse_words

DEFS = """\ufeffMeanings,English Definition,POS,J Translation\r
subtle,not easy to notice,adj,x\r
DESCENDENT,,undefined,x\r
anti,a prefix meaning 'against',prefix,x\r
multi,a prefix meaning 'more than one',prefix,x\r
cheers,"a toast, said when drinking",n,x\r
criteria,standard used to make decisions,n pl.,x\r
obtain,to get something,verb,x\r
"""

STATS = """\ufeffWord,Rank,Band,SFI,U\r
obtain,3,1,60,1\r
subtle,7,1,50,1\r
anti,1,1,70,1\r
"""

FORMS = """obtain,obtains,Obtained,obtaining\r
subtle,subtler,subtlest\r
descendent,descendents\r
"""


def parse():
    return {word.id: word for word in parse_words(DEFS, STATS, FORMS)}


def test_descendent_is_lowercase_with_an_empty_definition():
    word = parse()["descendent"]
    assert word.word == "descendent"
    assert word.definition == ""
    assert word.pos == ""


def test_prefixes_are_dropped():
    assert {"anti", "multi"}.isdisjoint(parse())


def test_unranked_words_sort_after_ranked_ones_then_alphabetically():
    words = parse_words(DEFS, STATS, FORMS)
    assert [w.id for w in words] == ["obtain", "subtle", "cheers", "criteria", "descendent"]
    assert [w.rank for w in words] == [3, 7, 8, 9, 10]


def test_forms_are_lowercase_and_start_with_the_word():
    words = parse()
    assert words["obtain"].forms == ["obtain", "obtains", "obtained", "obtaining"]
    # No row in the forms file.
    assert words["cheers"].forms == ["cheers"]


def test_definition_is_kept():
    assert parse()["cheers"].definition == "a toast, said when drinking"


def test_a_spreadsheet_error_is_not_a_definition():
    defs = "Meanings,English Definition,POS,J\ndistribution,#NAME?,n,x\n"
    [word] = parse_words(defs, "Word,Rank\n", "")
    assert word.definition == ""


def test_parts_of_speech_are_mapped():
    sources = ["n", "n pl.", "verb", "adj", "adv", "prep", "pron", "det"]
    rows = "".join(f"w{i},d,{pos},x\n" for i, pos in enumerate(sources))
    words = parse_words("Meanings,English Definition,POS,J\n" + rows, "Word,Rank\n", "")
    assert [w.pos for w in words] == [
        "noun",
        "plural noun",
        "verb",
        "adj.",
        "adv.",
        "prep.",
        "pron.",
        "det.",
    ]
