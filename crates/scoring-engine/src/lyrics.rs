//! Lyrics scoring (SPEC-018 R6–R8, ADR-0007). Owner: Agent 4.
//! Pure function of the recognized text: the score can be recomputed without
//! the speech model (Law 12). Changing any result requires bumping
//! [`LYRICS_ALGORITHM_VERSION`] and the goldens in `tests/lyrics.rs`.
//!
//! - Words: [`normalize`] (lowercase, pt/en/es accents removed, letters and
//!   digits only; apostrophes join, anything else splits).
//! - One alignment for the whole song: the expected words (line order) against the
//!   recognized words (time order), longest common subsequence, so pairs never
//!   cross and each recognized word counts once. Two words pair when the
//!   recognized one's segment overlaps the expected line ± 1 s and their normalized
//!   Levenshtein similarity is ≥ 0.75 (number words compare as digits).
//! - Unpaired recognized words are extras of the nearest line they could belong to;
//!   beyond half the line's word count each extra cancels a hit (QA #3: spam).
//! - A line scores only if the singer was voiced on ≥ 30% of the frames where its
//!   notes are sung, so the guide voice leaking from the speakers earns nothing.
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
/// Extra recognized words a line tolerates (fillers, split words) before each one
/// cancels a hit: half its expected words, rounded up.
const EXTRA_ALLOWANCE: f64 = 0.5;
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
    /// Recognized words that paired with nothing, counted in this line (the nearest
    /// one); those beyond half the line's words cancel hits.
    #[serde(default)]
    pub extra_words: u32,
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

/// Segments within ± [`WINDOW_MS`] of some line: everything [`score_lyrics`] reads, so
/// keeping only these (QA #7, Law 14) still recomputes the same score.
pub fn scored_segments(lines: &[LyricLine], recognized: &[Segment]) -> Vec<Segment> {
    recognized
        .iter()
        .filter(|s| lines.iter().any(|l| overlaps(s, window(l))))
        .cloned()
        .collect()
}

/// `notes` = `ScoreResult::notes` of the same run; `voiced(t0, t1)` = fraction of the
/// singer's voiced frames in `[t0, t1)` (song ms).
pub fn score_lyrics(
    lines: &[LyricLine],
    recognized: &[Segment],
    notes: &[NoteScore],
    voiced: &dyn Fn(u32, u32) -> f32,
) -> LyricsScore {
    let windows: Vec<(u32, u32)> = lines.iter().map(window).collect();
    let is_voiced: Vec<bool> = lines
        .iter()
        .map(|l| {
            let (t0, t1) = sung_span(l, notes);
            voiced(t0, t1) >= MIN_VOICED
        })
        .collect();
    // Expected words in line order; recognized words in time order, each with its
    // segment and a time estimate (spread evenly over the segment).
    let expected: Vec<(usize, String)> = lines
        .iter()
        .enumerate()
        .flat_map(|(k, l)| normalize(&l.text).into_iter().map(move |w| (k, w)))
        .collect();
    let mut segs: Vec<&Segment> = recognized
        .iter()
        .filter(|s| windows.iter().any(|w| overlaps(s, *w)))
        .collect();
    segs.sort_by_key(|s| (s.start_ms, s.end_ms));
    let heard: Vec<(&Segment, f64, String)> = segs
        .iter()
        .flat_map(|&s| {
            let words = normalize(&s.text);
            let (n, span) = (
                words.len() as f64,
                s.end_ms.saturating_sub(s.start_ms) as f64,
            );
            words
                .into_iter()
                .enumerate()
                .map(move |(k, w)| (s, s.start_ms as f64 + (k as f64 + 0.5) / n * span, w))
        })
        .collect();
    let (hit, used) = align(expected.len(), heard.len(), |i, j| {
        let (k, e) = &expected[i];
        let (s, _, g) = &heard[j];
        is_voiced[*k] && overlaps(s, windows[*k]) && similar(e, g)
    });
    // Each unpaired recognized word is an extra of the nearest line it can belong to.
    let mut extras = vec![0u32; lines.len()];
    for ((s, t, _), _) in heard.iter().zip(&used).filter(|(_, u)| !**u) {
        let dist = |k: &usize| {
            let l = &lines[*k];
            (l.start_ms as f64 - t).max(t - l.end_ms as f64).max(0.0)
        };
        if let Some(k) = (0..lines.len())
            .filter(|&k| overlaps(s, windows[k]))
            .min_by(|a, b| dist(a).total_cmp(&dist(b)))
        {
            extras[k] += 1;
        }
    }
    let lines: Vec<LyricsLineResult> = lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let mine = || {
                expected
                    .iter()
                    .zip(&hit)
                    .filter(move |((line, _), _)| *line == k)
            };
            let total = mine().count() as u32;
            let paired = mine().filter(|(_, h)| **h).count() as u32;
            let allowed = (EXTRA_ALLOWANCE * total as f64).ceil() as u32;
            LyricsLineResult {
                start_ms: l.start_ms,
                end_ms: l.end_ms,
                expected: l.text.clone(),
                recognized: segs
                    .iter()
                    .filter(|s| overlaps(s, windows[k]))
                    .map(|s| s.text.trim())
                    .filter(|t| !t.is_empty())
                    .collect::<Vec<_>>()
                    .join(" "),
                words_total: total,
                // Extras beyond the allowance cancel hits one for one.
                words_hit: paired.saturating_sub(extras[k].saturating_sub(allowed)),
                missed: mine()
                    .filter(|(_, h)| !**h)
                    .map(|((_, w), _)| w.clone())
                    .collect(),
                extra_words: extras[k],
                voiced: is_voiced[k],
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

fn window(l: &LyricLine) -> (u32, u32) {
    (
        l.start_ms.saturating_sub(WINDOW_MS),
        l.end_ms.saturating_add(WINDOW_MS),
    )
}

fn overlaps(s: &Segment, (w0, w1): (u32, u32)) -> bool {
    s.start_ms < w1 && s.end_ms > w0
}

/// A note belongs to the line holding its midpoint.
fn holds(l: &LyricLine, n: &NoteScore) -> bool {
    let mid = n.start_ms as u64 + n.dur_ms as u64 / 2;
    (l.start_ms as u64) <= mid && mid < l.end_ms as u64
}

/// Where the line is sung (QA #2): first note start → last note end of its notes, so
/// an LRC line running into an instrumental break is not judged on the break. The
/// whole line when it holds no note.
fn sung_span(l: &LyricLine, notes: &[NoteScore]) -> (u32, u32) {
    notes
        .iter()
        .filter(|n| holds(l, n))
        .map(|n| (n.start_ms, n.start_ms.saturating_add(n.dur_ms)))
        .reduce(|(a, b), (s, e)| (a.min(s), b.max(e)))
        .unwrap_or((l.start_ms, l.end_ms))
}

fn similar(a: &str, b: &str) -> bool {
    strsim::normalized_levenshtein(canon(a), canon(b)) >= MIN_SIMILARITY
}

/// Number words (pt/en: 0–20 and the tens) as digits, which the recognizer writes
/// (QA #12). Compounds ("vinte e dois" vs "22") still miss.
fn canon(w: &str) -> &str {
    match w {
        "zero" => "0",
        "um" | "uma" | "one" => "1",
        "dois" | "duas" | "two" => "2",
        "tres" | "three" => "3",
        "quatro" | "four" => "4",
        "cinco" | "five" => "5",
        "seis" | "six" => "6",
        "sete" | "seven" => "7",
        "oito" | "eight" => "8",
        "nove" | "nine" => "9",
        "dez" | "ten" => "10",
        "onze" | "eleven" => "11",
        "doze" | "twelve" => "12",
        "treze" | "thirteen" => "13",
        "catorze" | "quatorze" | "fourteen" => "14",
        "quinze" | "fifteen" => "15",
        "dezesseis" | "dezasseis" | "sixteen" => "16",
        "dezessete" | "dezassete" | "seventeen" => "17",
        "dezoito" | "eighteen" => "18",
        "dezenove" | "dezanove" | "nineteen" => "19",
        "vinte" | "twenty" => "20",
        "trinta" | "thirty" => "30",
        "quarenta" | "forty" => "40",
        "cinquenta" | "fifty" => "50",
        "sessenta" | "sixty" => "60",
        "setenta" | "seventy" => "70",
        "oitenta" | "eighty" => "80",
        "noventa" | "ninety" => "90",
        w => w,
    }
}

/// Longest ordered pairing of `n` expected × `m` recognized items (LCS with a pair
/// predicate): each item pairs at most once and pairs never cross. Returns which
/// expected and which recognized items paired.
// ponytail: full (n+1)(m+1) table, ~0.8 MB for a 4-min song and up to ~64 MB for 20
// min of dense rap; band it by the line windows if that ever matters.
fn align(n: usize, m: usize, pairs: impl Fn(usize, usize) -> bool) -> (Vec<bool>, Vec<bool>) {
    let at = |i: usize, j: usize| i * (m + 1) + j;
    // dp[i][j] = best pair count of expected[i..] × recognized[j..].
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let diag = if pairs(i, j) {
                dp[at(i + 1, j + 1)] + 1
            } else {
                0
            };
            dp[at(i, j)] = diag.max(dp[at(i + 1, j)]).max(dp[at(i, j + 1)]);
        }
    }
    let (mut hit, mut used) = (vec![false; n], vec![false; m]);
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if dp[at(i, j)] == dp[at(i + 1, j + 1)] + 1 && pairs(i, j) {
            hit[i] = true;
            used[j] = true;
            i += 1;
            j += 1;
        } else if dp[at(i + 1, j)] >= dp[at(i, j + 1)] {
            i += 1;
        } else {
            j += 1;
        }
    }
    (hit, used)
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
                let weight = lines
                    .iter()
                    .zip(&lyrics.lines)
                    .find(|(l, _)| holds(l, n))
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
    fn align_pairs_in_order_and_once() {
        let al = |e: &str, g: &str| {
            let (e, g) = (normalize(e), normalize(g));
            align(e.len(), g.len(), |i, j| similar(&e[i], &g[j]))
        };
        let (hit, used) = al("a lua brilha no mar", "e a lua brilhava ali no mar");
        assert_eq!(hit, [true; 5]);
        assert_eq!(used, [false, true, true, true, false, true, true]);
        // Out of order: only the longest ordered subsequence pairs.
        assert_eq!(al("one two three", "three two one").0, [false, false, true]);
        // One recognized word pairs with one expected word only.
        assert_eq!(al("sol sol", "sol").0, [true, false]);
        assert_eq!(al("casa", "").0, [false]);
    }

    #[test]
    fn number_words_pair_with_digits() {
        let pairs = |a: &str, b: &str| similar(&normalize(a)[0], &normalize(b)[0]);
        for (word, digit) in [
            ("dois", "2"),
            ("Três", "3"),
            ("vinte", "20"),
            ("fifty", "50"),
        ] {
            assert!(pairs(word, digit) && pairs(digit, word), "{word}");
        }
        assert!(pairs("uma", "um") && !pairs("dois", "3") && pairs("sol", "sol"));
    }
}
