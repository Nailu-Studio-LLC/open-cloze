CREATE TABLE users (
    id uuid PRIMARY KEY,
    google_sub text UNIQUE,
    email text,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE settings (
    user_id uuid PRIMARY KEY REFERENCES users ON DELETE CASCADE,
    new_per_day int NOT NULL DEFAULT 10 CHECK (new_per_day BETWEEN 0 AND 100),
    time_zone text NOT NULL DEFAULT 'UTC',
    language text NOT NULL DEFAULT 'en',
    -- Extra new words, counted only on the local date in extra_new_day.
    extra_new int NOT NULL DEFAULT 0,
    extra_new_day date
);

-- Content. Ids are permanent: entries are retired, never deleted, so progress
-- survives content updates.
CREATE TABLE words (
    id text PRIMARY KEY,
    word text NOT NULL,
    pos text NOT NULL,
    rank int NOT NULL,
    forms text[] NOT NULL,
    retired_at timestamptz
);

CREATE TABLE definitions (
    word_id text NOT NULL REFERENCES words,
    language text NOT NULL,
    text text NOT NULL,
    modified boolean NOT NULL,
    PRIMARY KEY (word_id, language)
);

CREATE TABLE sentences (
    id text PRIMARY KEY,
    word_id text NOT NULL REFERENCES words,
    position int NOT NULL,
    before text NOT NULL,
    answer text NOT NULL,
    after text NOT NULL,
    source text NOT NULL,
    source_id text NOT NULL,
    author text NOT NULL,
    licence text NOT NULL,
    audio text,
    retired_at timestamptz
);

CREATE INDEX sentences_word ON sentences (word_id);

CREATE TABLE cards (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    word_id text NOT NULL REFERENCES words,
    stability real NOT NULL,
    stability_fast real NOT NULL,
    difficulty real NOT NULL,
    due_at timestamptz NOT NULL,
    last_reviewed_at timestamptz NOT NULL,
    introduced_at timestamptz NOT NULL,
    PRIMARY KEY (user_id, word_id)
);

CREATE INDEX cards_due ON cards (user_id, due_at);

CREATE TABLE reviews (
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    -- Made by the client, so that a retried request counts once.
    id uuid NOT NULL,
    word_id text NOT NULL REFERENCES words,
    sentence_id text NOT NULL REFERENCES sentences,
    -- 1 Again, 2 Hard, 3 Good.
    rating smallint NOT NULL CHECK (rating BETWEEN 1 AND 3),
    hint_used boolean NOT NULL,
    reviewed_at timestamptz NOT NULL,
    elapsed_days real NOT NULL,
    due_at timestamptz NOT NULL,
    PRIMARY KEY (user_id, id)
);

CREATE INDEX reviews_word ON reviews (user_id, word_id, reviewed_at);
