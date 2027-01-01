"""Finds the forms of a word in a text."""

import re
from collections.abc import Container

# A word may hold apostrophes and hyphens, and a number may hold separators.
TOKEN = re.compile(r"[^\W_]+(?:(?:['\-]|(?<=\d)[.,:](?=\d))[^\W_]+)*")
# Each replacement is one character, so positions in the original text stay the same.
PLAIN = str.maketrans({"’": "'", "‘": "'", "ʼ": "'", "‐": "-", "‑": "-"})


def plain(text: str) -> str:
    """Lowercase, with straight apostrophes and plain hyphens."""
    return text.translate(PLAIN).lower()


def find_tokens(text: str) -> list[re.Match[str]]:
    return list(TOKEN.finditer(text.translate(PLAIN)))


def forms_in(token: str, forms: Container[str]) -> list[str]:
    """The forms in a lowercase token: the whole token, or parts of a compound.

    A possessive ending is ignored.
    """
    form = token if token in forms else token.removesuffix("'s")
    if form in forms:
        return [form]
    if "-" not in token:
        return []
    parts = (part.removesuffix("'s") for part in token.split("-"))
    return [part for part in parts if part in forms]


def contains_form(text: str, forms: Container[str]) -> bool:
    return any(forms_in(match.group().lower(), forms) for match in find_tokens(text))
