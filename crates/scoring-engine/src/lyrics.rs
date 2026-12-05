//! Lyrics scoring (SPEC-018 R6–R8, ADR-0007). Owner: Agent 4.
//! Pure function of the recognized text: the score can be recomputed without
//! the speech model (Law 12). Changing any result requires bumping
//! [`LYRICS_ALGORITHM_VERSION`] and the goldens in `tests/lyrics.rs`.
//!
//! - Words: [`normalize`] (lowercase, pt/en/es accents removed, letters and
//!   digits only; apostrophes join, anything else splits).
//! - Each recognized word gets a time, spread evenly over its segment, and counts
//!   only for lines whose window (± 1 s) holds that time.
//! - One alignment for the whole song: the expected words (line order) against the
//!   recognized words (time order), longest common subsequence, so pairs never
//!   cross and each recognized word counts once. Two words pair when they share a
//!   window and their normalized Levenshtein similarity is ≥ 0.75 (number words
//!   compare as digits).
//! - Unpaired recognized words are extras of the nearest line whose window holds
//!   them. A substituted word is already a miss, so only extras beyond the line's
//!   misses count, and past half the line's word count each one cancels a hit
//!   (QA #3: spam).
//! - Bounded work and memory for any input (see [`score_lyrics`]).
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
/// Bounds of [`score_lyrics`] for any input (QA N1). A 20-min song has ~3 000 words.
const MAX_HEARD: usize = 8_000;
const MAX_EXPECTED: usize = 4_000;
/// Cost of the word comparisons: Σ (letters + 1) × (letters + 1) over the pairs compared
/// (expected words × heard words in their line's window), what Levenshtein pays. A
/// 4-min song costs ~0.2 M; at 10 M the worst input measured ~0.2 s in release (0.7 s
/// debug) and a 50 MB peak (`tests/lyrics_bounds.rs`).
const MAX_COMPARE_COST: usize = 10_000_000;
/// Longest recognized text kept per line result.
const MAX_SHOWN_CHARS: usize = 500;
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

/// Segments with a word inside ± [`WINDOW_MS`] of some line: everything
/// [`score_lyrics`] reads, so keeping only these (QA #7, Law 14) still recomputes the
/// same score.
pub fn scored_segments(lines: &[LyricLine], recognized: &[Segment]) -> Vec<Segment> {
    let near = Windows::new(lines);
    recognized
        .iter()
        .filter(|s| word_times(s).any(|(t, _)| near.contain(t)))
        .cloned()
        .collect()
}

/// A recognized word at its time in the song.
struct Heard {
    t: f64,
    seg: usize,
    word: String,
}

/// `notes` = `ScoreResult::notes` of the same run; `voiced(t0, t1)` = fraction of the
/// singer's voiced frames in `[t0, t1)` (song ms).
///
/// Bounded for any input (QA N1: lyrics come from the internet, `metrics_json` is
/// rescored): at most [`MAX_HEARD`] recognized words (time order) and, in line order,
/// lines while the expected words stay ≤ [`MAX_EXPECTED`] and the comparison cost ≤
/// [`MAX_COMPARE_COST`]. Lines past that are not scored (`words_total` 0: their notes
/// count normally in gate).
pub fn score_lyrics(
    lines: &[LyricLine],
    recognized: &[Segment],
    notes: &[NoteScore],
    voiced: &dyn Fn(u32, u32) -> f32,
) -> LyricsScore {
    let windows: Vec<(u32, u32)> = lines.iter().map(window).collect();
    let near = Windows::new(lines);
    let mut heard: Vec<Heard> = recognized
        .iter()
        .enumerate()
        .flat_map(|(seg, s)| word_times(s).map(move |(t, word)| Heard { t, seg, word }))
        .filter(|h| near.contain(h.t))
        .collect();
    heard.sort_by(|a, b| a.t.total_cmp(&b.t)); // stable: segment order on ties
    heard.truncate(MAX_HEARD);
    let cost = |w: &String| w.chars().count() + 1;
    // cost_until[j] = Σ cost of heard[..j].
    let cost_until: Vec<usize> = std::iter::once(0)
        .chain(heard.iter().scan(0, |sum, h| {
            *sum += cost(&h.word);
            Some(*sum)
        }))
        .collect();
    // Lines in order while within bounds: expected words, voiced, the heard range of
    // their window (heard is sorted by time).
    struct Scored {
        words: Vec<String>,
        first: usize,
        voiced: bool,
        range: std::ops::Range<usize>,
    }
    let (mut scored, mut n_expected, mut spent) = (Vec::new(), 0usize, 0usize);
    for (l, &(w0, w1)) in lines.iter().zip(&windows) {
        let words = normalize(&l.text);
        let range =
            heard.partition_point(|h| h.t < w0 as f64)..heard.partition_point(|h| h.t < w1 as f64);
        n_expected += words.len();
        spent += words.iter().map(cost).sum::<usize>().max(1)
            * (cost_until[range.end] - cost_until[range.start]);
        if n_expected > MAX_EXPECTED || spent > MAX_COMPARE_COST {
            break;
        }
        let (t0, t1) = sung_span(l, notes);
        scored.push(Scored {
            first: n_expected - words.len(),
            voiced: voiced(t0, t1) >= MIN_VOICED,
            words,
            range,
        });
    }
    // Candidate pairs (expected i, heard j): same window and similar words.
    let mut pairs: Vec<(u32, u32)> = Vec::new();
    for line in scored.iter().filter(|x| x.voiced) {
        for (k, e) in line.words.iter().enumerate() {
            // j descending within one i, as `align` needs.
            for j in line.range.clone().rev() {
                if similar(e, &heard[j].word) {
                    pairs.push(((line.first + k) as u32, j as u32));
                }
            }
        }
    }
    let partner = align(&pairs, heard.len());
    let mut hit = vec![false; n_expected.min(MAX_EXPECTED)];
    for i in partner.iter().flatten() {
        hit[*i as usize] = true;
    }
    // Each unpaired heard word is an extra of the nearest line whose window holds it.
    let mut nearest: Vec<Option<(f64, usize)>> = vec![None; heard.len()];
    for (k, line) in scored.iter().enumerate() {
        let l = &lines[k];
        for j in line.range.clone().filter(|&j| partner[j].is_none()) {
            let t = heard[j].t;
            let d = (l.start_ms as f64 - t).max(t - l.end_ms as f64).max(0.0);
            if nearest[j].is_none_or(|(best, _)| d < best) {
                nearest[j] = Some((d, k));
            }
        }
    }
    let mut extras = vec![0u32; scored.len()];
    let mut shown: Vec<Vec<usize>> = vec![Vec::new(); scored.len()];
    for (j, n) in nearest.iter().enumerate() {
        if let Some((_, k)) = n {
            extras[*k] += 1;
            shown[*k].push(heard[j].seg);
        }
    }
    let lines: Vec<LyricsLineResult> = lines
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let Some(line) = scored.get(k) else {
                return LyricsLineResult {
                    start_ms: l.start_ms,
                    end_ms: l.end_ms,
                    expected: l.text.clone(),
                    recognized: String::new(),
                    words_total: 0,
                    words_hit: 0,
                    missed: Vec::new(),
                    extra_words: 0,
                    voiced: false,
                };
            };
            let hits = &hit[line.first..line.first + line.words.len()];
            let total = line.words.len() as u32;
            let paired = hits.iter().filter(|h| **h).count() as u32;
            // The segments of the words heard for this line, paired or extra.
            let mine = line.first as u32..(line.first + line.words.len()) as u32;
            let mut segs = shown[k].clone();
            segs.extend(
                line.range
                    .clone()
                    .filter(|&j| partner[j].is_some_and(|i| mine.contains(&i)))
                    .map(|j| heard[j].seg),
            );
            // A substituted word is a miss and an extra: count it once (QA N2), so only
            // extras beyond the misses, past the allowance, cancel hits.
            let beyond = extras[k].saturating_sub(total - paired);
            let allowed = (EXTRA_ALLOWANCE * total as f64).ceil() as u32;
            LyricsLineResult {
                start_ms: l.start_ms,
                end_ms: l.end_ms,
                expected: l.text.clone(),
                recognized: shown_text(recognized, segs),
                words_total: total,
                words_hit: paired.saturating_sub(beyond.saturating_sub(allowed)),
                missed: line
                    .words
                    .iter()
                    .zip(hits)
                    .filter(|(_, h)| !**h)
                    .map(|(w, _)| w.clone())
                    .collect(),
                extra_words: extras[k],
                voiced: line.voiced,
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

/// Longest ordered pairing (LCS) over the candidate `pairs` (expected i, heard j),
/// sorted by i ascending and j descending within one i: the longest chain strictly
/// increasing in both, so each word pairs at most once and pairs never cross. Sparse
/// (patience LIS on j): O(pairs · log) time, O(pairs) memory. Returns, per heard word,
/// the expected word it paired with.
fn align(pairs: &[(u32, u32)], m: usize) -> Vec<Option<u32>> {
    // tails[len] = pair ending the best chain of length len + 1 (smallest j).
    let mut tails: Vec<u32> = Vec::new();
    let mut prev = vec![u32::MAX; pairs.len()];
    for (p, &(_, j)) in pairs.iter().enumerate() {
        let len = tails.partition_point(|&t| pairs[t as usize].1 < j);
        if len > 0 {
            prev[p] = tails[len - 1];
        }
        if len == tails.len() {
            tails.push(p as u32);
        } else {
            tails[len] = p as u32;
        }
    }
    let mut partner = vec![None; m];
    let mut p = tails.last().copied().unwrap_or(u32::MAX);
    while p != u32::MAX {
        let (i, j) = pairs[p as usize];
        partner[j as usize] = Some(i);
        p = prev[p as usize];
    }
    partner
}

/// Merged line windows, sorted, for "is this time near some line".
struct Windows(Vec<(f64, f64)>);

impl Windows {
    fn new(lines: &[LyricLine]) -> Self {
        let mut w: Vec<(f64, f64)> = lines
            .iter()
            .map(|l| {
                let (a, b) = window(l);
                (a as f64, b as f64)
            })
            .collect();
        w.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::with_capacity(w.len());
        for (a, b) in w {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        Self(merged)
    }

    fn contain(&self, t: f64) -> bool {
        let i = self.0.partition_point(|w| w.0 <= t);
        i > 0 && t < self.0[i - 1].1
    }
}

/// The words of a segment, each at a time spread evenly over it (QA N2: a word counts
/// for a line only when this estimate falls in the line's window).
fn word_times(s: &Segment) -> impl Iterator<Item = (f64, String)> + '_ {
    let words = normalize(&s.text);
    let (n, span) = (
        words.len() as f64,
        s.end_ms.saturating_sub(s.start_ms) as f64,
    );
    words
        .into_iter()
        .enumerate()
        .map(move |(k, w)| (s.start_ms as f64 + (k as f64 + 0.5) / n * span, w))
}

/// Text of the given segments (indices into `recognized`), in order, at most
/// [`MAX_SHOWN_CHARS`] characters.
fn shown_text(recognized: &[Segment], mut segs: Vec<usize>) -> String {
    segs.sort_unstable();
    segs.dedup();
    let text = segs
        .iter()
        .map(|&i| recognized[i].text.trim())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    match text.char_indices().nth(MAX_SHOWN_CHARS) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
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
            let pairs: Vec<(u32, u32)> = (0..e.len())
                .flat_map(|i| (0..g.len()).rev().map(move |j| (i, j)))
                .filter(|&(i, j)| similar(&e[i], &g[j]))
                .map(|(i, j)| (i as u32, j as u32))
                .collect();
            let partner = align(&pairs, g.len());
            let mut hit = vec![false; e.len()];
            partner
                .iter()
                .flatten()
                .for_each(|&i| hit[i as usize] = true);
            (hit, partner)
        };
        let (hit, partner) = al("a lua brilha no mar", "e a lua brilhava ali no mar");
        assert_eq!(hit, [true; 5]);
        assert_eq!(
            partner,
            [None, Some(0), Some(1), Some(2), None, Some(3), Some(4)]
        );
        // Out of order: only the longest ordered subsequence pairs.
        assert_eq!(
            al("one two three", "three two one")
                .0
                .iter()
                .filter(|h| **h)
                .count(),
            1
        );
        // One recognized word pairs with one expected word only.
        assert_eq!(al("sol sol", "sol").0.iter().filter(|h| **h).count(), 1);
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
