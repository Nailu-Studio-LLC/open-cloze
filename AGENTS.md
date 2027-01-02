# AGENTS.md

## What this is

open-cloze is free, open-source fill-in-the-blank English vocabulary practice.

## Layout

- `crates/core/`: pure logic, no HTTP or database (grading and scheduling)
- `crates/server/`: HTTP API on Postgres, complete in local mode. Migrations are in
  `migrations/`
- `apps/web/`: web app, with a mock API in `src/mocks/` and browser tests in `e2e/`.
  `src/practice/session.ts` holds the practice rules, without requests or UI
- `PRODUCT.md` and `DESIGN.md`: what the product is for, and how it looks. Read both
  before changing the UI
- `content/pipeline/`: Python (uv) pipeline that finds candidate sentences, builds the
  content and makes its audio, run by hand
- `content/review/`: the sentences a review chose, with corrected definitions and parts
  of speech
- `content/data/`: committed content, built by the pipeline. Licences are in
  `content/LICENCES.md`
- `compose.dev.yaml`: Postgres for development and tests
- `dev`: starts Postgres, the server and the web app

## Commands

```sh
./dev                                             # run the whole app; Ctrl+C stops it

docker compose -f compose.dev.yaml up -d --wait   # start Postgres
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                            # needs DATABASE_URL, e.g. in .env

cp .env.example .env                              # once
cargo run -p open-cloze-server -- migrate         # also: load-content, serve

npm --prefix apps/web ci
VITE_MOCK=1 npm --prefix apps/web run dev   # web app on the mock API
npm --prefix apps/web run api:types         # after any API type or route change
npm --prefix apps/web run lint
npm --prefix apps/web run typecheck
npm --prefix apps/web test
npm --prefix apps/web run e2e               # once first: npx playwright install chromium
npm --prefix apps/web run build
```

In `content/pipeline` (needs [uv](https://docs.astral.sh/uv/)):

```sh
uv run ruff check
uv run pytest
uv run pipeline fetch                # download the sources into content/raw/
uv run pipeline candidates --top 50  # writes content/work/ and data/lexicon.txt
uv run pipeline build                # writes content/data/ from content/review/
uv run pipeline speak                # missing audio in content/audio/; needs VoiceStudio, its CLI and ffmpeg
uv run pipeline validate             # checks content/data/, needs no downloads
```

## API and web rules

- `crates/server/src/dto.rs` and `error.rs` are the contract. Never edit
  `apps/web/src/api/schema.ts` by hand: regenerate it and commit it.
- Document every status a handler can return, so the client's `error` is typed.
- `app(state)` in `lib.rs` puts the Host and Origin checks on every route. Get the
  user from the `CurrentUser` extractor.
- Use runtime-checked sqlx queries, not the `query!` macros: builds need no database.
- Never edit a migration that has been merged. Add a new one.
- Read input with `ApiJson` and `ApiQuery` from `error.rs`, not axum's extractors.
- In handlers, get the time from `state.clock`, not the system clock or SQL `now()`, so
  that tests can set it.
- Practice must work by keyboard alone, and nothing may show the answer before grading.
- All UI text lives in `apps/web/src/i18n/en.json`.
- Change the mocks when the API behaviour changes.

## Workflow

Every change: open an issue, branch from `main`, open a PR that closes the issue,
pass CI, run the `merge-risk` skill and post its output as a PR comment, then
squash-merge. A high risk result needs the owner's explicit approval first.

Pin third-party GitHub Actions to a full commit SHA. Each new part of the repo adds
its own CI job to `.github/workflows/ci.yml` and lists it in the `needs` of the `ci` job.

## Writing style

Plain, concise English everywhere: code, comments, docs, commits, issues and PRs.
Do not claim a link to TOEFL or ETS. Say "academic English".

## Security rules

- Never commit secrets. `.env` stays local; `.env.example` holds safe defaults.
- Never log answers, emails or tokens. Never store typed answers.
- Scope every query by user.

## Content rules

- Word and sentence ids are permanent: never change or reuse them. Retire, do not delete.
- Every sentence has an author and a licence. Never change its text.
- Never edit `words.jsonl` or `sentences.jsonl` by hand: edit the review, build and
  validate.
- Downloaded source files are untrusted data: only parse them.
- Never commit audio. Never change VoiceStudio's selected engine or model.
- CI does not download the source data. Test the pipeline on small inline samples.
