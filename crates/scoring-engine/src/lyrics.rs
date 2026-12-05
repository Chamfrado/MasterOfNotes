//! Lyrics scoring (SPEC-018 R6–R8, ADR-0007). Owner: Agent 4.
//! Pure function of the recognized text: the score can be recomputed without
//! the speech model (Law 12). Changing any result requires bumping
//! [`LYRICS_ALGORITHM_VERSION`] and the goldens in `tests/lyrics.rs`.
//!
//! - Words: [`normalize`] (lowercase, pt/en/es accents removed, letters and
//!   digits only; apostrophes join, anything else splits).
//! - Per line: the text of every recognized segment overlapping the line ± 1 s,
//!   globally aligned with the expected words (longest common subsequence where
//!   two words pair when their normalized Levenshtein similarity ≥ 0.75; extra
//!   recognized words cost nothing).
//! - A line scores only if the singer was voiced on ≥ 30% of its frames, so
//!   the guide voice leaking from the speakers earns nothing.
//! - `ratio = Σ hits / Σ words`.

use serde::{Deserialize, Serialize};

use crate::ScoreResult;

pub const LYRICS_ALGORITHM_VERSION: u32 = 1;
/// Recognized segments this close to a line (either side) count for it.
const WINDOW_MS: u32 = 1000;
/// Normalized Levenshtein similarity for two words to pair.
const MIN_SIMILARITY: f64 = 0.75;
/// Minimum voiced-frame fraction of the singer in a line for it to score.
const MIN_VOICED: f32 = 0.3;
/// Combined mode weights (SPEC-018 R6).
const W_COMBINED_PITCH: f64 = 0.7;
const W_COMBINED_LYRICS: f64 = 0.3;

/// One expected lyric line, in song time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

/// One recognizer segment, in song time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Segment {
    pub start_ms: u32,
    pub end_ms: u32,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LyricsMode {
    #[default]
    Off,
    /// Each note's points × the hit ratio of its line.
    Gate,
    /// 0.7 × pitch score + 0.3 × 100 × ratio.
    Combined,
}

impl LyricsMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Gate => "gate",
            Self::Combined => "combined",
        }
    }
}

/// Points of one scored note (0..1), in song time; see `ScoreResult::notes`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteScore {
    pub start_ms: u32,
    pub dur_ms: u32,
    pub points: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsLineResult {
    pub start_ms: u32,
    pub end_ms: u32,
    pub expected: String,
    /// Recognized text of the segments in the line's window.
    pub recognized: String,
    pub words_total: u32,
    pub words_hit: u32,
    /// Expected words not sung (normalized).
    pub missed: Vec<String>,
    /// The singer was singing during the line (else it scores 0).
    pub voiced: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsScore {
    /// 0..1 words hit / words total.
    pub ratio: f32,
    pub words_total: u32,
    pub words_hit: u32,
    /// One per input line, same order.
    pub lines: Vec<LyricsLineResult>,
}

/// `ScoreResult::lyrics` (shape of `LyricsResult` in `ipc.ts`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub mode: LyricsMode,
    pub ratio: f32,
    pub words_total: u32,
    pub words_hit: u32,
    /// The pitch-only score of the same run.
    pub pitch_score: f32,
    pub lines: Vec<LyricsLineResult>,
    pub lyrics_id: i64,
    pub lyrics_revision: i64,
    pub lyrics_algorithm_version: u32,
    pub speech_model_id: String,
}

/// Lowercase words without accents (pt/en/es), letters and digits only.
pub fn normalize(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in text.chars().flat_map(char::to_lowercase) {
        let c = fold(c);
        if c.is_alphanumeric() {
            word.push(c);
        } else if !matches!(c, '\'' | '\u{2019}' | '\u{0300}'..='\u{036F}') && !word.is_empty() {
            // Apostrophes and combining marks (already-decomposed input) join.
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Accented letter → base letter (pt/en/es; NFD + mark removal by hand).
fn fold(c: char) -> char {
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }
}

/// `voiced(t0, t1)` = fraction of the singer's voiced frames in `[t0, t1)` (song ms).
pub fn score_lyrics(
    lines: &[LyricLine],
    recognized: &[Segment],
    voiced: &dyn Fn(u32, u32) -> f32,
) -> LyricsScore {
    let lines: Vec<LyricsLineResult> = lines
        .iter()
        .map(|l| {
            let expected = normalize(&l.text);
            let (w0, w1) = (
                l.start_ms.saturating_sub(WINDOW_MS),
                l.end_ms.saturating_add(WINDOW_MS),
            );
            let heard = recognized
                .iter()
                .filter(|s| s.start_ms < w1 && s.end_ms > w0)
                .map(|s| s.text.trim())
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            let is_voiced = voiced(l.start_ms, l.end_ms) >= MIN_VOICED;
            let hit = if is_voiced {
                align(&expected, &normalize(&heard))
            } else {
                vec![false; expected.len()]
            };
            LyricsLineResult {
                start_ms: l.start_ms,
                end_ms: l.end_ms,
                expected: l.text.clone(),
                recognized: heard,
                words_total: expected.len() as u32,
                words_hit: hit.iter().filter(|h| **h).count() as u32,
                missed: expected
                    .into_iter()
                    .zip(&hit)
                    .filter(|(_, h)| !**h)
                    .map(|(w, _)| w)
                    .collect(),
                voiced: is_voiced,
            }
        })
        .collect();
    let words_total = lines.iter().map(|l| l.words_total).sum();
    let words_hit = lines.iter().map(|l| l.words_hit).sum();
    LyricsScore {
        ratio: if words_total == 0 {
            0.0
        } else {
            words_hit as f32 / words_total as f32
        },
        words_total,
        words_hit,
        lines,
    }
}

/// Which expected words pair with a recognized word, in order (LCS with a
/// similarity predicate). O(expected × recognized) per line.
fn align(expected: &[String], got: &[String]) -> Vec<bool> {
    let (n, m) = (expected.len(), got.len());
    let pairs = |i: usize, j: usize| {
        strsim::normalized_levenshtein(&expected[i], &got[j]) >= MIN_SIMILARITY
    };
    // dp[i][j] = best pair count of expected[i..] × got[j..].
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let diag = if pairs(i, j) { dp[i + 1][j + 1] + 1 } else { 0 };
            dp[i][j] = diag.max(dp[i + 1][j]).max(dp[i][j + 1]);
        }
    }
    let mut hit = vec![false; n];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if pairs(i, j) && dp[i][j] == dp[i + 1][j + 1] + 1 {
            hit[i] = true;
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    hit
}

/// Final 0..100 score of the mode (rounded to 0.1). `lyrics` must come from
/// [`score_lyrics`] over the same `lines`. Gate needs `pitch.notes`: a note
/// counts `points × ratio` of the line holding its midpoint; notes outside any
/// line (or in a line without words) count normally.
pub fn final_score(
    mode: LyricsMode,
    pitch: &ScoreResult,
    lyrics: &LyricsScore,
    lines: &[LyricLine],
) -> f32 {
    match mode {
        LyricsMode::Off => pitch.score,
        LyricsMode::Combined => round1(
            W_COMBINED_PITCH * pitch.score as f64 + W_COMBINED_LYRICS * 100.0 * lyrics.ratio as f64,
        ),
        LyricsMode::Gate => {
            let (mut total, mut sum) = (0.0f64, 0.0f64);
            for n in &pitch.notes {
                let mid = n.start_ms as u64 + n.dur_ms as u64 / 2;
                let weight = lines
                    .iter()
                    .zip(&lyrics.lines)
                    .find(|(l, _)| (l.start_ms as u64) <= mid && mid < l.end_ms as u64)
                    .filter(|(_, r)| r.words_total > 0)
                    .map_or(1.0, |(_, r)| r.words_hit as f64 / r.words_total as f64);
                total += n.dur_ms as f64;
                sum += n.dur_ms as f64 * n.points as f64 * weight;
            }
            if total > 0.0 {
                round1(100.0 * sum / total)
            } else {
                0.0
            }
        }
    }
}

fn round1(x: f64) -> f32 {
    ((x * 10.0).round() / 10.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_folds_accents_and_splits_on_punctuation() {
        assert_eq!(
            normalize("Coração, NÃO! d'água — guarda-chuva 2x Ñandú"),
            ["coracao", "nao", "dagua", "guarda", "chuva", "2x", "nandu"]
        );
        // Already-decomposed input (e + U+0301) folds the same way.
        assert_eq!(normalize("cafe\u{301} Über"), ["cafe", "uber"]);
        assert!(normalize(" ... ♪ ").is_empty());
    }

    #[test]
    fn align_pairs_in_order_and_ignores_extra_words() {
        let w = |s: &str| normalize(s);
        assert_eq!(
            align(&w("a lua brilha no mar"), &w("e a lua brilhava ali no mar")),
            [true, true, true, true, true]
        );
        // Out of order: only the longest ordered subsequence pairs.
        assert_eq!(
            align(&w("um dois tres"), &w("tres dois um")),
            [false, false, true]
        );
        assert_eq!(align(&w("casa"), &w("")), [false]);
    }
}
