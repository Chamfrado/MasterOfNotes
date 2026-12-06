-- 006: guide vocal per song (SPEC-020, ADR-0008). Never edit after integration.
-- The separated song voice lives in app_data/guides/<song_id>.m4a (never microphone audio, Law 14).
-- guide_offset_ms = video time (ms) where the guide's first sample plays; NULL = no guide vocal.
ALTER TABLE songs ADD COLUMN guide_offset_ms INTEGER;
