# open-cloze

Free, open-source fill-in-the-blank practice for academic English vocabulary.

**Status: early development.** There is no app to use yet. In local mode the
server loads content, serves the practice queue and settings, grades answers and
schedules reviews. The web app still runs on a mock of the API.

## Web app on the mock API

You need [Node.js](https://nodejs.org/) 22.12 or later.

```sh
npm --prefix apps/web ci
VITE_MOCK=1 npm --prefix apps/web run dev   # http://localhost:5173
```

The mock keeps its state until you reload the page. It has 12 sample cards, and
grades simply. The comment at the top of `apps/web/src/mocks/cards.ts` says what
to type to reach each state.

## Local setup

For the Rust code you need
[Docker](https://docs.docker.com/get-started/get-docker/) and
[rustup](https://rustup.rs/), which installs the Rust version in `rust-toolchain.toml`.

```sh
docker compose -f compose.dev.yaml up -d --wait   # Postgres on 127.0.0.1:5433
cp .env.example .env
cargo test --workspace
```

Then run the server from the repo root:

```sh
cargo run -p open-cloze-server -- migrate        # create or update the tables
cargo run -p open-cloze-server -- load-content   # load the words in content/data
cargo run -p open-cloze-server -- serve          # http://127.0.0.1:8080/healthz
```

There are 50 words so far, and no audio yet. The settings are described in
`.env.example`.

Local mode has no sign-in, so do not expose the server to a network. It only
answers requests for the host names in `ALLOWED_HOSTS`.

The database password in `compose.dev.yaml` is for local development only.

## Content pipeline

The pipeline in `content/pipeline` finds candidate sentences for the words. The ones
chosen in a review are listed in `content/review/pilot.jsonl`, and the pipeline builds
the files in `content/data` from it. You need [uv](https://docs.astral.sh/uv/).

```sh
cd content/pipeline
uv run pipeline fetch                # download the word lists and sentences
uv run pipeline candidates --top 50  # leave out --top for all words
uv run pipeline build                # write content/data from the review
uv run pipeline validate             # check content/data
```

The candidates are written to `content/work/candidates.jsonl`. Add `--per-word 50` to
see more than 10 for each word.

## Licence

The code is licensed under [AGPL-3.0](LICENSE). Word, sentence and audio content
has its own licences, listed in [content/LICENCES.md](content/LICENCES.md).
