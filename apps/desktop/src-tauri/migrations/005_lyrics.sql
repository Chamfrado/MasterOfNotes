-- 005: lyrics per song and the lyrics scoring mode of each performance (SPEC-018, ADR-0007).
-- Lyrics are user-local data (never in the repo, Law 19). Never edit after integration.

-- One row per lyrics version of a song. Lines are in SONG time (any LRC/caption offset already applied).
CREATE TABLE song_lyrics (
  id INTEGER PRIMARY KEY,
  song_id TEXT NOT NULL REFERENCES songs(id),
  source TEXT NOT NULL CHECK (source IN ('lrclib','auto','ultrastar','captions','manual')),
  language TEXT,                              -- 'pt', 'en', ...; NULL = unknown
  lines_json TEXT NOT NULL,                   -- [{"startMs","endMs","text"}], ordered, non-overlapping
  status TEXT NOT NULL CHECK (status IN ('experimental','validated')),
  revision INTEGER NOT NULL DEFAULT 1,        -- bumped on every edit (text or timing)
  active INTEGER NOT NULL DEFAULT 0 CHECK (active IN (0,1)),
  offset_confidence REAL,                     -- lrclib/captions: 0..1 fit of the timing to the video
  source_ref TEXT,                            -- display only (e.g. LRCLIB id, caption language)
  created_ms INTEGER NOT NULL
);
CREATE UNIQUE INDEX song_lyrics_one_active ON song_lyrics(song_id) WHERE active = 1;
CREATE INDEX song_lyrics_song ON song_lyrics(song_id);

-- Lyrics scoring: 'off' = pitch only (all older rows). Lyrics runs never share a ranking with pitch-only runs.
ALTER TABLE performances ADD COLUMN lyrics_mode TEXT NOT NULL DEFAULT 'off' CHECK (lyrics_mode IN ('off','gate','combined'));
ALTER TABLE performances ADD COLUMN lyrics_id INTEGER REFERENCES song_lyrics(id);
ALTER TABLE performances ADD COLUMN lyrics_revision INTEGER;
ALTER TABLE performances ADD COLUMN lyrics_algorithm_version INTEGER;

DROP INDEX perf_leaderboard;
CREATE INDEX perf_leaderboard ON performances(song_id, reference_id, reference_revision, algorithm_version, difficulty, lyrics_mode, score DESC) WHERE competitive = 1;
