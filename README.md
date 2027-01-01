# open-cloze

Free, open-source fill-in-the-blank practice for academic English vocabulary.

**Status: early development.** There is no app to use yet. The API is defined but
not implemented, and the web app runs on a mock of it.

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
cargo test --workspace
```

The database password in `compose.dev.yaml` is for local development only.

## Licence

The code is licensed under [AGPL-3.0](LICENSE). Word, sentence and audio content
has its own licences, which will be listed in
[content/LICENCES.md](content/LICENCES.md) when the content is added.
