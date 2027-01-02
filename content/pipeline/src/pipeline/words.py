"""Reads the NAWL word list and the lemma-and-forms files."""

import csv
import io
from dataclasses import dataclass

PARTS_OF_SPEECH = {
    "n": "noun",
    "n pl.": "plural noun",
    "verb": "verb",
    "adj": "adj.",
    "adv": "adv.",
    "prep": "prep.",
    "pron": "pron.",
    "det": "det.",
    # The source has no part of speech for a word it also does not define.
    "undefined": "",
}


@dataclass
class Word:
    id: str
    word: str
    pos: str
    rank: int
    forms: list[str]
    definition: str


_APOSTROPHES = str.maketrans({"’": "'", "‘": "'", "`": "'"})


def normalise(text: str) -> str:
    """Lowercase, with straight apostrophes."""
    return text.strip().lower().translate(_APOSTROPHES)


def _rows(text: str) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(text.removeprefix("\ufeff"))))


def parse_forms(text: str) -> dict[str, list[str]]:
    """Maps each lemma to its forms, the lemma first. Lines starting `##` are comments."""
    forms = {}
    for row in csv.reader(io.StringIO(text.removeprefix("\ufeff"))):
        cells = [normalise(cell) for cell in row if cell.strip()]
        if cells and not cells[0].startswith("##"):
            forms[cells[0]] = list(dict.fromkeys(cells))
    return forms


def parse_words(defs_csv: str, stats_csv: str, forms_csv: str) -> list[Word]:
    """Returns the words by rank. Prefixes are not words, so they are left out.

    Words that have no rank follow the ranked ones, alphabetically.
    """
    ranks = {normalise(row["Word"]): int(row["Rank"]) for row in _rows(stats_csv)}
    forms = parse_forms(forms_csv)
    entries = []
    for row in _rows(defs_csv):
        pos = row["POS"].strip()
        if pos != "prefix":
            word = normalise(row["Meanings"])
            definition = row["English Definition"].strip()
            if definition == "#NAME?":  # A spreadsheet error in the source.
                definition = ""
            entries.append((word, PARTS_OF_SPEECH[pos], definition))
    entries.sort(key=lambda e: (e[0] not in ranks, ranks.get(e[0], 0), e[0]))

    words = []
    next_rank = max(ranks.values(), default=0)
    for word, pos, definition in entries:
        rank = ranks.get(word)
        if rank is None:
            next_rank += 1
            rank = next_rank
        words.append(Word(word, word, pos, rank, forms.get(word, [word]), definition))
    return words
