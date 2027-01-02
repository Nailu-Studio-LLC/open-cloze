# open-cloze

Free, open-source fill-in-the-blank practice for academic English vocabulary.

![A practice card: the word obtained, fixed in its sentence](docs/practice.png)

**Status: early development.** You can practise the first 50 words on your own
computer: see [Local setup](#local-setup). There is no hosted site yet.

The keyboard is enough for everything in practice:

| Key | What it does |
|---|---|
| Enter | Check the answer, then go to the next card |
| `/` | Hint: show the first and last letters |
| Shift + Enter | I don't know |
| Space | Play the sentence again, after answering |

## Web app on the mock API

You need [Node.js](https://nodejs.org/) 22.12 or later.

```sh
npm --prefix apps/web ci
VITE_MOCK=1 npm --prefix apps/web run dev   # http://localhost:5173
```

The mock keeps its state until you reload the page. It has 12 sample cards, and
grades simply. The comment at the top of `apps/web/src/mocks/cards.ts` says what
to type to reach each state.

The end-to-end tests use the same mock, in a real browser:

```sh
(cd apps/web && npx playwright install chromium)   # once
npm --prefix apps/web run e2e
```

## Local setup

You need [Docker](https://docs.docker.com/get-started/get-docker/),
[Node.js](https://nodejs.org/) 22.12 or later, and [rustup](https://rustup.rs/), which
installs the Rust version in `rust-toolchain.toml`. With Docker running:

```sh
./dev   # http://localhost:5173
```

It creates `.env`, starts Postgres, updates the tables, loads the words, installs the web
packages if they changed, and starts the server and the web app. Run it again at any time:
it keeps your practice history. Changes to the web app show at once. After a change to the
Rust code, press Ctrl+C and run it again.

Ctrl+C stops the server and the web app, but not Postgres. To stop that too:

```sh
docker compose -f compose.dev.yaml down
```

To run one step by hand, copy the command from [`dev`](dev). The Rust tests need Postgres
and `.env`, so run `./dev` once before `cargo test --workspace`.

There are 50 words so far. The settings are described in `.env.example`.

### Audio

The audio files are not in the repo. Practice works without them. To make them, start
VoiceStudio, which needs its MLX-Audio engine (Apple Silicon). With
[ffmpeg](https://ffmpeg.org/) and the `voicestudio` command on your PATH, run this with
[uv](https://docs.astral.sh/uv/):

```sh
(cd content/pipeline && uv run pipeline speak)    # writes content/audio/
cargo run -p open-cloze-server -- load-content    # from the repo root
```

`speak` only makes the clips that are missing, and records their names in
`content/data/sentences.jsonl`. A clip made again gets a new name, so this changes the
file in a fresh clone. At the end it lists the clips whose transcript differs
from the sentence: listen to them. To make one again, run
`uv run pipeline speak --only SENTENCE_ID --voice VOICE`.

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
uv run pipeline speak                # make the missing audio (see Audio above)
uv run pipeline validate             # check content/data
```

The candidates are written to `content/work/candidates.jsonl`. Add `--per-word 50` to
see more than 10 for each word.

## Licence

The code is licensed under [AGPL-3.0](LICENSE). Word, sentence and audio content
has its own licences, listed in [content/LICENCES.md](content/LICENCES.md).
