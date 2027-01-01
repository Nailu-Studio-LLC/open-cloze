"""Downloads the source files. They are untrusted data: they are only parsed."""

import shutil
import urllib.request
from pathlib import Path

NGSL_SITE = "https://www.newgeneralservicelist.com/s/"
TATOEBA = "https://downloads.tatoeba.org/exports/"

DEFINITIONS = "NAWL_12_with_en_definitions.csv"
STATS = "NAWL_12_stats.csv"
NAWL_FORMS = "NAWL_12_lemmatized_for_research.csv"
NGSL_FORMS = "NGSL_12_lemmatized_for_research.csv"
SENTENCES = "eng_sentences_detailed.tsv.bz2"
USER_LANGUAGES = "user_languages.tar.bz2"

SOURCES = {
    DEFINITIONS: NGSL_SITE + DEFINITIONS,
    STATS: NGSL_SITE + STATS,
    NAWL_FORMS: NGSL_SITE + NAWL_FORMS,
    NGSL_FORMS: NGSL_SITE + NGSL_FORMS,
    SENTENCES: TATOEBA + "per_language/eng/" + SENTENCES,
    USER_LANGUAGES: TATOEBA + USER_LANGUAGES,
}

# The word list site refuses the default Python User-Agent.
USER_AGENT = "Mozilla/5.0 (compatible; content-pipeline)"


def fetch(raw: Path) -> None:
    """Downloads every source that is not already in `raw`."""
    raw.mkdir(parents=True, exist_ok=True)
    for name, url in SOURCES.items():
        path = raw / name
        if path.exists():
            print(f"have {name}")
            continue
        print(f"get  {name}")
        _download(url, path)


def _download(url: str, path: Path) -> None:
    """Writes to a temporary name first, so a broken download is never reused."""
    part = path.with_name(path.name + ".part")
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(request, timeout=60) as response, part.open("wb") as file:
        shutil.copyfileobj(response, file)
        expected = response.headers.get("Content-Length")
    # A connection that closes early does not raise an error by itself.
    if expected is not None and part.stat().st_size != int(expected):
        raise OSError(f"incomplete download: {url}")
    part.replace(path)
