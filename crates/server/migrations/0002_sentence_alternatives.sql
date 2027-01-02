ALTER TABLE sentences
    ADD COLUMN alternatives text[] NOT NULL DEFAULT '{}';
