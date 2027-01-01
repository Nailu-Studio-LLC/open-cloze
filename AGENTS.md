# AGENTS.md

## What this is

open-cloze is free, open-source fill-in-the-blank English vocabulary practice.

## Layout

- `crates/core/`: pure logic, no HTTP or database (grading and scheduling are planned)
- `crates/server/`: HTTP API. The contract is written; handlers are stubs, Postgres is planned
- `apps/web/`: web app, with a mock API in `src/mocks/`
- `content/` (planned): content pipeline, word and sentence data, licences
- `compose.dev.yaml`: Postgres for development and tests

## Commands

```sh
docker compose -f compose.dev.yaml up -d --wait   # start Postgres
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

npm --prefix apps/web ci
VITE_MOCK=1 npm --prefix apps/web run dev   # web app on the mock API
npm --prefix apps/web run api:types         # after any API type or route change
npm --prefix apps/web run lint
npm --prefix apps/web run typecheck
npm --prefix apps/web test
npm --prefix apps/web run build
```

## API and web rules

- `crates/server/src/dto.rs` and `error.rs` are the contract. Never edit
  `apps/web/src/api/schema.ts` by hand: regenerate it and commit it.
- Document every status a handler can return, so the client's `error` is typed.
- Read input with `ApiJson` and `ApiQuery` from `error.rs`, not axum's extractors.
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
- Every sentence has an author and a licence.
