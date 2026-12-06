//! Melody references and deterministic vocal scoring. Owner: Agent 2. Specs: SPEC-005, SPEC-006, SPEC-013.
//! Pure: no I/O, no randomness, no threads.

mod exploratory;
mod lyrics;
mod reference;
mod scorer;
mod segment;
mod ultrastar;

pub use exploratory::{ExploratoryMetrics, exploratory_metrics};
pub use lyrics::{
    LYRICS_ALGORITHM_VERSION, LyricLine, LyricsLineResult, LyricsMode, LyricsResult, LyricsScore,
    NoteScore, Segment, final_score, normalize, score_lyrics, scored_segments,
};
pub use reference::{
    MelodyReference, MidiTrackInfo, Note, REFERENCE_FORMAT_VERSION, RefError, import_midi,
    midi_tracks, parse_reference_json, to_reference_json,
};
pub use scorer::{
    ALGORITHM_VERSION, Difficulty, FeedbackLabel, LiveFeedback, OctaveHold, SYNC_TOLERANCE_MS,
    ScoreResult, Scorer, VoiceFrame,
};
pub use segment::segment_notes;
pub use ultrastar::{UltraStarInfo, import_ultrastar, import_ultrastar_lyrics};
