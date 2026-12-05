-- Migration 004 (SPEC-015/016): songs from YouTube links, preparation jobs, the karaoke queue.
-- game_sessions.mode also accepts 'queue': SQLite cannot alter a CHECK, so the table is rebuilt with the
-- official procedure (runner: foreign_keys OFF outside the transaction, foreign_key_check before commit).
-- Ids are kept, so rounds.session_id stays valid. Never edit after integration.

-- Where a song came from (YouTube watch URL, normalized) and which official clip gave its reference.
ALTER TABLE songs ADD COLUMN source_url TEXT;
ALTER TABLE songs ADD COLUMN reference_source_url TEXT;
CREATE UNIQUE INDEX songs_source_url ON songs(source_url) WHERE source_url IS NOT NULL;

CREATE TABLE game_sessions_new (
  id INTEGER PRIMARY KEY,
  mode TEXT NOT NULL CHECK (mode IN ('solo','party','duel','challenge','queue')),
  name TEXT,
  status TEXT NOT NULL CHECK (status IN ('active','completed','abandoned')),
  config_json TEXT NOT NULL DEFAULT '{}',   -- minRounds, targetScore, difficulty, seed
  started_ms INTEGER NOT NULL,
  completed_ms INTEGER
);
INSERT INTO game_sessions_new (id, mode, name, status, config_json, started_ms, completed_ms)
  SELECT id, mode, name, status, config_json, started_ms, completed_ms FROM game_sessions;
DROP TABLE game_sessions;
ALTER TABLE game_sessions_new RENAME TO game_sessions;

-- One preparation job per YouTube video: download, then reference (+ instrumental) when possible.
CREATE TABLE song_jobs (
  id INTEGER PRIMARY KEY,
  source_url TEXT NOT NULL UNIQUE,       -- normalized https://www.youtube.com/watch?v=<id>
  original_url TEXT,                     -- official clip chosen for a karaoke video (no voice)
  title TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('waiting','downloading','needs_original','preparing','ready','no_reference','failed')),
  stage TEXT,                            -- current step while downloading/preparing (contracts.md §4)
  fraction REAL NOT NULL DEFAULT 0,      -- 0..1 within the stage
  song_id TEXT REFERENCES songs(id),     -- set once the file is in the library
  message TEXT,                          -- pt-BR: why no reference / why it failed
  created_ms INTEGER NOT NULL,
  updated_ms INTEGER NOT NULL
);

-- Who sings what, in order, inside a 'queue' session. A YouTube item points at its job until the song exists.
CREATE TABLE queue_items (
  id INTEGER PRIMARY KEY,
  session_id INTEGER NOT NULL REFERENCES game_sessions(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  song_id TEXT REFERENCES songs(id),
  job_id INTEGER REFERENCES song_jobs(id),
  singer_name TEXT NOT NULL,
  participant_id INTEGER REFERENCES participants(id),
  round_id INTEGER REFERENCES rounds(id), -- set when the item starts playing
  status TEXT NOT NULL CHECK (status IN ('queued','playing','done','skipped')),
  created_ms INTEGER NOT NULL,
  CHECK (song_id IS NOT NULL OR job_id IS NOT NULL)
);
CREATE INDEX queue_items_session ON queue_items(session_id, position);
