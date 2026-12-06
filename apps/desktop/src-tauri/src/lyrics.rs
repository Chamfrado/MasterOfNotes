//! Lyrics per song (SPEC-018, ADR-0007): storage with source priority, LRC/VTT parsing,
//! timing fit to the video, pasted text alignment, LRCLIB lookup and YouTube captions.
//!
//! Lyrics are the user's local data: never in the repo or in tests (Law 19, synthetic only).

use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, lock};
use crate::live::{TranscribeError, Transcriber};
use crate::{reference, settings, tools, youtube};

/// One lyric line in SONG time (offset already applied). Mirrors `LyricLine` in ipc.ts.
pub use scoring_engine::LyricLine;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsSource {
    Lrclib,
    Auto,
    Ultrastar,
    Captions,
    Manual,
}

impl LyricsSource {
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Lrclib => "lrclib",
            Self::Auto => "auto",
            Self::Ultrastar => "ultrastar",
            Self::Captions => "captions",
            Self::Manual => "manual",
        }
    }

    fn from_db(s: &str) -> Option<Self> {
        [
            Self::Lrclib,
            Self::Auto,
            Self::Ultrastar,
            Self::Captions,
            Self::Manual,
        ]
        .into_iter()
        .find(|x| x.as_db() == s)
    }

    /// Which one becomes active (ADR-0007 §1): manual > ultrastar > lrclib > captions > auto.
    fn priority(self) -> u8 {
        match self {
            Self::Manual => 5,
            Self::Ultrastar => 4,
            Self::Lrclib => 3,
            Self::Captions => 2,
            Self::Auto => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LyricsStatus {
    Experimental,
    Validated,
}

impl LyricsStatus {
    fn as_db(self) -> &'static str {
        match self {
            Self::Experimental => "experimental",
            Self::Validated => "validated",
        }
    }
}

/// Mirrors `SongLyrics` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SongLyrics {
    pub id: i64,
    pub song_id: String,
    pub source: LyricsSource,
    pub language: Option<String>,
    pub lines: Vec<LyricLine>,
    pub status: LyricsStatus,
    pub revision: i64,
    pub active: bool,
    pub offset_confidence: Option<f64>,
    pub source_ref: Option<String>,
    pub created_ms: i64,
}

/// UltraStar lyrics are stored in the file's time and read with the offset of the song's
/// latest UltraStar reference (like its notes), so moving the offset never loses lines.
macro_rules! ultrastar_offset {
    () => {
        "CASE WHEN source = 'ultrastar' THEN COALESCE((SELECT r.offset_ms FROM melody_references r
         WHERE r.song_id = song_lyrics.song_id AND r.source = 'ultrastar'
         ORDER BY r.id DESC LIMIT 1), 0) ELSE 0 END"
    };
}

const SELECT: &str = concat!(
    "SELECT id, song_id, source, language, lines_json, status, revision, active,
    offset_confidence, source_ref, created_ms, ",
    ultrastar_offset!(),
    " FROM song_lyrics"
);

fn row(r: &rusqlite::Row) -> rusqlite::Result<SongLyrics> {
    let bad = |i: usize, what: String| {
        rusqlite::Error::FromSqlConversionFailure(i, rusqlite::types::Type::Text, what.into())
    };
    let source: String = r.get(2)?;
    let lines: String = r.get(4)?;
    let status: String = r.get(5)?;
    Ok(SongLyrics {
        id: r.get(0)?,
        song_id: r.get(1)?,
        source: LyricsSource::from_db(&source).ok_or_else(|| bad(2, source.clone()))?,
        language: r.get(3)?,
        lines: offset_lines(
            serde_json::from_str(&lines).map_err(|e| bad(4, e.to_string()))?,
            r.get(11)?,
        ),
        status: match status.as_str() {
            "validated" => LyricsStatus::Validated,
            _ => LyricsStatus::Experimental,
        },
        revision: r.get(6)?,
        active: r.get(7)?,
        offset_confidence: r.get(8)?,
        source_ref: r.get(9)?,
        created_ms: r.get(10)?,
    })
}

/// Every version of a song's lyrics: active first, then newest.
pub fn list(conn: &Connection, song_id: &str) -> AppResult<Vec<SongLyrics>> {
    let mut stmt = conn.prepare(&format!(
        "{SELECT} WHERE song_id = ?1 ORDER BY active DESC, created_ms DESC, id DESC"
    ))?;
    let all = stmt.query_map([song_id], row)?.collect::<Result<_, _>>()?;
    Ok(all)
}

pub fn active(conn: &Connection, song_id: &str) -> AppResult<Option<SongLyrics>> {
    Ok(conn
        .query_row(
            &format!("{SELECT} WHERE song_id = ?1 AND active = 1"),
            [song_id],
            row,
        )
        .optional()?)
}

pub fn get(conn: &Connection, id: i64) -> AppResult<SongLyrics> {
    conn.query_row(&format!("{SELECT} WHERE id = ?1"), [id], row)
        .optional()?
        .ok_or_else(|| AppError::new("not_found", "Letra não encontrada."))
}

const MAX_LINES: usize = 2000;
const MAX_LINE_CHARS: usize = 300;
/// A lyric line lasts at most this long (instrumental gaps are not part of a line).
const MAX_LINE_MS: u32 = 10_000;
const MAX_TIME_MS: u32 = 24 * 3600 * 1000;

/// Ordered, non-overlapping lines with text; ends trimmed to the next start.
fn clean_lines(mut lines: Vec<LyricLine>) -> AppResult<Vec<LyricLine>> {
    for l in &mut lines {
        l.text = l.text.split_whitespace().collect::<Vec<_>>().join(" ");
        l.text = l.text.chars().take(MAX_LINE_CHARS).collect();
    }
    lines.retain(|l| !l.text.is_empty() && l.start_ms < MAX_TIME_MS);
    lines.sort_by_key(|l| l.start_ms);
    lines.dedup_by(|b, a| a.start_ms == b.start_ms && a.text == b.text);
    if lines.len() > MAX_LINES {
        return Err(AppError::invalid_input(format!(
            "A letra pode ter no máximo {MAX_LINES} linhas."
        )));
    }
    let starts: Vec<u32> = lines.iter().map(|l| l.start_ms).collect();
    for (i, l) in lines.iter_mut().enumerate() {
        let mut end = l.end_ms.min(l.start_ms.saturating_add(MAX_LINE_MS));
        if let Some(&next) = starts[i + 1..].iter().find(|&&s| s > l.start_ms) {
            end = end.min(next);
        }
        l.end_ms = end.max(l.start_ms + 1);
    }
    Ok(lines)
}

/// pt/en/es guessed from the expected text by counting function words (metadata for the
/// recognizer's language, never a prompt: ADR-0007 holds). None when unclear: the winner
/// needs ≥ 3 hits and more than twice the runner-up.
// ponytail: function-word count, a real language-id model if pt/en/es stops being enough.
fn guess_language(lines: &[LyricLine]) -> Option<&'static str> {
    const LANGS: [&str; 3] = ["pt", "en", "es"];
    let mut hits = [0usize; 3];
    for w in lines
        .iter()
        .flat_map(|l| scoring_engine::normalize(&l.text))
    {
        let lang = match w.as_str() {
            "o" | "os" | "um" | "uma" | "eu" | "voce" | "nao" | "do" | "da" | "dos" | "das"
            | "na" | "em" | "com" | "meu" | "minha" | "isso" | "esse" | "essa" | "pra" | "ao"
            | "e" | "ele" | "ela" | "sou" | "estou" | "tem" | "vai" => 0,
            "the" | "and" | "you" | "i" | "to" | "of" | "is" | "it" | "in" | "my" | "your"
            | "we" | "that" | "this" | "with" | "for" | "on" | "be" | "are" | "dont" | "im" => 1,
            "el" | "los" | "las" | "una" | "y" | "yo" | "es" | "en" | "con" | "mi" | "del"
            | "al" | "pero" | "muy" | "lo" | "le" | "su" | "soy" | "estoy" | "hay" | "ya"
            | "cuando" => 2,
            _ => continue,
        };
        hits[lang] += 1;
    }
    let mut order = [0, 1, 2];
    order.sort_by_key(|&i| std::cmp::Reverse(hits[i]));
    let (best, second) = (hits[order[0]], hits[order[1]]);
    (best >= 3 && best > 2 * second).then(|| LANGS[order[0]])
}

/// The given language (trimmed, lowercase), else the one guessed from the text.
fn language_or_guess(language: Option<String>, lines: &[LyricLine]) -> Option<String> {
    language
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty() && l.len() <= 16)
        .or_else(|| guess_language(lines).map(str::to_owned))
}

/// Stores a new version and activates it by priority (ADR-0007 §1): it becomes active when
/// there is no active lyrics, or it ranks at least as high as the active one; an active
/// VALIDATED version is only replaced by a manual one (never demoted by a lookup).
#[allow(clippy::too_many_arguments)]
pub fn store(
    conn: &mut Connection,
    song_id: &str,
    source: LyricsSource,
    language: Option<&str>,
    lines: Vec<LyricLine>,
    status: LyricsStatus,
    offset_confidence: Option<f64>,
    source_ref: Option<&str>,
) -> AppResult<SongLyrics> {
    let lines = clean_lines(lines)?;
    if lines.is_empty() {
        return Err(AppError::invalid_input("A letra está vazia."));
    }
    let language = language_or_guess(language.map(str::to_owned), &lines);
    let tx = conn.transaction()?;
    let exists: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM songs WHERE id = ?1)",
        [song_id],
        |r| r.get(0),
    )?;
    if !exists {
        return Err(AppError::new("not_found", "Música não encontrada."));
    }
    let current = active(&tx, song_id)?;
    let activate = match &current {
        None => true,
        Some(c) if c.status == LyricsStatus::Validated => source == LyricsSource::Manual,
        Some(c) => source.priority() >= c.source.priority(),
    };
    if activate {
        tx.execute(
            "UPDATE song_lyrics SET active = 0 WHERE song_id = ?1 AND active = 1",
            [song_id],
        )?;
    }
    tx.execute(
        "INSERT INTO song_lyrics (song_id, source, language, lines_json, status, active,
         offset_confidence, source_ref, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        (
            song_id,
            source.as_db(),
            &language,
            serde_json::to_string(&lines)?,
            status.as_db(),
            activate,
            offset_confidence,
            source_ref,
            now_ms(),
        ),
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    get(conn, id)
}

/// New text/timing for an existing version: revision + 1.
fn update_lines(
    conn: &Connection,
    id: i64,
    lines: Vec<LyricLine>,
    language: Option<Option<&str>>,
    status: LyricsStatus,
) -> AppResult<SongLyrics> {
    let lines = clean_lines(lines)?;
    if lines.is_empty() {
        return Err(AppError::invalid_input("A letra está vazia."));
    }
    let current = get(conn, id)?;
    let language = match language {
        Some(l) => language_or_guess(l.map(str::to_owned), &lines),
        None => current.language,
    };
    // Back to stored time (UltraStar: the reference offset is added on read).
    let read_offset: i32 = conn.query_row(
        concat!(
            "SELECT ",
            ultrastar_offset!(),
            " FROM song_lyrics WHERE id = ?1"
        ),
        [id],
        |r| r.get(0),
    )?;
    let lines = offset_lines(lines, -read_offset);
    conn.execute(
        "UPDATE song_lyrics SET lines_json = ?2, language = ?3, status = ?4, revision = revision + 1
         WHERE id = ?1",
        (id, serde_json::to_string(&lines)?, language, status.as_db()),
    )?;
    get(conn, id)
}

pub fn validate(conn: &Connection, id: i64) -> AppResult<SongLyrics> {
    get(conn, id)?;
    conn.execute(
        "UPDATE song_lyrics SET status = 'validated' WHERE id = ?1",
        [id],
    )?;
    get(conn, id)
}

pub fn set_active(conn: &mut Connection, id: i64) -> AppResult<SongLyrics> {
    let l = get(conn, id)?;
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE song_lyrics SET active = 0 WHERE song_id = ?1 AND active = 1",
        [&l.song_id],
    )?;
    tx.execute("UPDATE song_lyrics SET active = 1 WHERE id = ?1", [id])?;
    tx.commit()?;
    get(conn, id)
}

const MAX_SHIFT_MS: i64 = 60_000;

/// Moves every line by `delta_ms` (revision + 1, back to experimental like a reference
/// offset). Lines pushed before 0 are dropped.
pub fn shift(conn: &Connection, id: i64, delta_ms: i64) -> AppResult<SongLyrics> {
    if delta_ms == 0 || delta_ms.abs() > MAX_SHIFT_MS {
        return Err(AppError::invalid_input(
            "O ajuste deve estar entre -60 e +60 segundos (e não pode ser zero).",
        ));
    }
    let l = get(conn, id)?;
    let lines: Vec<LyricLine> = l
        .lines
        .into_iter()
        .filter_map(|x| {
            let start = i64::from(x.start_ms) + delta_ms;
            let end = i64::from(x.end_ms) + delta_ms;
            (end > 0).then(|| LyricLine {
                start_ms: start.max(0) as u32,
                end_ms: end as u32,
                text: x.text,
            })
        })
        .collect();
    if lines.is_empty() {
        return Err(AppError::invalid_input(
            "Com esse ajuste nenhuma linha ficaria na música.",
        ));
    }
    update_lines(conn, id, lines, None, LyricsStatus::Experimental)
}

/// UltraStar import (SPEC-018, T-018-11): stores the lyrics that came with the `.txt`.
/// Nothing is stored for a file without lyrics. `language` from [`ultrastar_language`];
/// None → guessed from the text.
pub fn store_ultrastar(
    conn: &mut Connection,
    song_id: &str,
    lines: Vec<LyricLine>,
    language: Option<&str>,
) -> AppResult<Option<SongLyrics>> {
    if lines.iter().all(|l| l.text.trim().is_empty()) {
        return Ok(None);
    }
    store(
        conn,
        song_id,
        LyricsSource::Ultrastar,
        language,
        lines,
        LyricsStatus::Experimental,
        None,
        Some("UltraStar"),
    )
    .map(Some)
}

/// The UltraStar `#LANGUAGE:` header (an English or native language name) → pt/en/es.
/// Read as lossy UTF-8: a CP1252 "Português" still starts with "portugu".
pub fn ultrastar_language(bytes: &[u8]) -> Option<&'static str> {
    let text = String::from_utf8_lossy(bytes);
    let value = text.lines().find_map(|l| {
        let (key, value) = l.trim().split_once(':')?;
        key.eq_ignore_ascii_case("#LANGUAGE")
            .then(|| value.trim().to_lowercase())
    })?;
    [
        ("portugu", "pt"),
        ("brazil", "pt"),
        ("engl", "en"),
        ("ingl", "en"),
        ("span", "es"),
        ("espa", "es"),
    ]
    .iter()
    .find(|(name, _)| value.starts_with(name))
    .map(|&(_, code)| code)
}

// ---------- LRC ----------

/// "mm:ss", "mm:ss.xx", "mm:ss.xxx", "mm:ss:xx" (hundredths after ':') or "h:mm:ss.xxx" → ms.
fn parse_clock(tag: &str) -> Option<i64> {
    let num = |x: &str| -> Option<i64> {
        (!x.is_empty() && x.len() <= 6 && x.bytes().all(|b| b.is_ascii_digit()))
            .then(|| x.parse().ok())?
    };
    fn split_frac(s: &str) -> (&str, &str) {
        s.split_once('.').unwrap_or((s, ""))
    }
    let parts: Vec<&str> = tag.trim().split(':').collect();
    let (h, m, s, frac) = match parts.as_slice() {
        [m, s] => {
            let (s, f) = split_frac(s);
            ("0", *m, s, f)
        }
        [h, m, s] if s.contains('.') => {
            let (s, f) = split_frac(s);
            (*h, *m, s, f)
        }
        [m, s, f] => ("0", *m, *s, *f),
        _ => return None,
    };
    let frac_ms = if frac.is_empty() {
        0
    } else {
        let f = &frac[..frac.len().min(3)];
        num(f)? * 10i64.pow(3 - f.len() as u32)
    };
    let (h, m, s) = (num(h)?, num(m)?, num(s)?);
    if s >= 60 || (h > 0 && m >= 60) {
        return None;
    }
    Some((h * 3600 + m * 60 + s) * 1000 + frac_ms)
}

/// Drops "<mm:ss.xx>" word timestamps (enhanced LRC). Linear: a stamp is short, so the
/// closing '>' is only looked for in the next few bytes.
fn strip_word_stamps(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let close = rest.as_bytes()[i + 1..]
            .iter()
            .take(16)
            .position(|&b| b == b'>');
        match close {
            Some(j) if parse_clock(&rest[i + 1..i + 1 + j]).is_some() => rest = &rest[i + j + 2..],
            _ => {
                out.push('<');
                rest = &rest[i + 1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Bounds for untrusted LRC (an LRCLIB record): time tags per line and in total.
const MAX_TAGS_PER_LINE: usize = 64;
const MAX_STAMPS: usize = 4 * MAX_LINES;
/// `[offset:]` is clamped to ±24 h.
const MAX_LRC_OFFSET_MS: i64 = MAX_TIME_MS as i64;

/// LRC → lines: several time tags per line, `[offset:±ms]` (positive = lyrics earlier),
/// metadata tags and empty lines ignored. A line ends at the next time tag (an empty timed
/// line ends the previous one), at most 10 s later; the last one lasts 5 s.
/// Hostile input stays bounded: each text is cut to `MAX_LINE_CHARS` and stored once,
/// at most `MAX_TAGS_PER_LINE` tags per line and `MAX_STAMPS` overall.
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut offset = 0i64;
    let mut texts: Vec<String> = Vec::new();
    let mut stamps: Vec<(i64, usize)> = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            if let Some(t) = parse_clock(tag) {
                if times.len() < MAX_TAGS_PER_LINE {
                    times.push(t);
                }
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v
                    .trim()
                    .trim_start_matches('+')
                    .parse::<i64>()
                    .unwrap_or(0)
                    .clamp(-MAX_LRC_OFFSET_MS, MAX_LRC_OFFSET_MS);
            }
            rest = &r[end + 1..];
        }
        if times.is_empty() {
            continue;
        }
        times.truncate(MAX_STAMPS.saturating_sub(stamps.len()));
        let text: String = strip_word_stamps(rest)
            .trim()
            .chars()
            .take(MAX_LINE_CHARS)
            .collect();
        stamps.extend(times.into_iter().map(|t| (t, texts.len())));
        texts.push(text);
        if stamps.len() >= MAX_STAMPS {
            break;
        }
    }
    stamps.sort_by_key(|s| s.0);
    let mut times: Vec<i64> = stamps.iter().map(|s| s.0).collect();
    times.dedup();
    let mut lines = Vec::new();
    for &(t, i) in &stamps {
        if texts[i].is_empty() {
            continue;
        }
        let start = (t - offset).max(0);
        let next = times.partition_point(|&x| x <= t);
        let end = times
            .get(next)
            .map_or(start + 5000, |n| n - offset)
            .min(start + i64::from(MAX_LINE_MS));
        if end > start && start < i64::from(MAX_TIME_MS) {
            lines.push(LyricLine {
                start_ms: start as u32,
                end_ms: end as u32,
                text: texts[i].clone(),
            });
        }
    }
    lines
}

// ---------- WebVTT (YouTube captions) ----------

/// Removes `<...>` tags (word timings, `<c>`) and decodes the common entities.
fn strip_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Drops caption annotations: "[Music]", "[Música]", "♪".
fn strip_annotations(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut depth = 0u32;
    for c in text.chars() {
        match c {
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            '♪' | '♫' | '♬' => {}
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// WebVTT → lines in video time. Automatic captions repeat the previous line at the top of
/// each cue and add tiny "hold" cues: a text equal to the last emitted one is skipped.
pub fn parse_vtt(text: &str) -> Vec<LyricLine> {
    let mut lines: Vec<LyricLine> = Vec::new();
    let mut last_text = String::new();
    let mut cue: Option<(i64, i64)> = None;
    for raw in text.lines() {
        // Only a truly empty line ends a cue: YouTube puts a " " line inside cues.
        if raw.trim_end_matches('\r').is_empty() {
            cue = None;
            continue;
        }
        let line = raw.trim();
        if let Some((a, b)) = line.split_once("-->") {
            let end = b.split_whitespace().next().unwrap_or("");
            cue = parse_clock(a).zip(parse_clock(end));
            continue;
        }
        let Some((start, end)) = cue else { continue };
        let clean = strip_annotations(&strip_tags(line));
        if clean.is_empty() || clean == last_text {
            continue;
        }
        if end > start && start >= 0 && start < i64::from(MAX_TIME_MS) {
            lines.push(LyricLine {
                start_ms: start as u32,
                end_ms: end.min(start + i64::from(MAX_LINE_MS)) as u32,
                text: clean.clone(),
            });
        }
        last_text = clean;
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}

// ---------- timing ----------

/// Song-time spans of the active reference's notes (offset applied).
pub fn note_spans(r: &reference::Reference) -> Vec<(i64, i64)> {
    r.notes
        .iter()
        .map(|n| {
            let start = i64::from(n.start_ms) + i64::from(r.offset_ms);
            (start, start + i64::from(n.dur_ms))
        })
        .collect()
}

/// Merged, sorted spans + prefix sums: covered ms in any window in O(log n).
struct Coverage {
    spans: Vec<(i64, i64)>,
    before: Vec<i64>,
}

impl Coverage {
    fn new(spans: &[(i64, i64)]) -> Self {
        let mut sorted: Vec<(i64, i64)> = spans.iter().copied().filter(|(a, b)| b > a).collect();
        sorted.sort_unstable();
        let mut merged: Vec<(i64, i64)> = Vec::new();
        for (a, b) in sorted {
            match merged.last_mut() {
                Some(last) if a <= last.1 => last.1 = last.1.max(b),
                _ => merged.push((a, b)),
            }
        }
        let mut before = Vec::with_capacity(merged.len());
        let mut sum = 0;
        for (a, b) in &merged {
            before.push(sum);
            sum += b - a;
        }
        Self {
            spans: merged,
            before,
        }
    }

    /// Covered ms before `t`.
    fn upto(&self, t: i64) -> i64 {
        let i = self.spans.partition_point(|s| s.0 <= t);
        if i == 0 {
            return 0;
        }
        let (a, b) = self.spans[i - 1];
        self.before[i - 1] + (t.min(b) - a)
    }

    fn within(&self, a: i64, b: i64) -> i64 {
        self.upto(b) - self.upto(a)
    }
}

const FIT_RANGE_MS: i64 = 30_000;
const FIT_STEP_MS: i64 = 50;

/// SPEC-018 R2: global offset (ms to ADD to the lyrics times) within ±30 s, step 50 ms, with
/// the largest overlap between the lines and the reference's notes (the first half of each
/// line weighted twice; ties → the smallest shift); confidence = share of
/// lines that fall on notes (≥ 30% of the line covered) at that offset. (0, 0.0) without data.
pub fn fit_offset(lines: &[LyricLine], spans: &[(i64, i64)]) -> (i32, f32) {
    if lines.is_empty() || spans.is_empty() {
        return (0, 0.0);
    }
    let cov = Coverage::new(spans);
    // A timed line runs until the next one starts, so it is longer than what is sung: the
    // plain overlap is flat over a range of offsets. Singing starts with the line, so its
    // first half counts twice, which puts the peak where line starts meet phrase starts.
    let overlap = |o: i64| -> i64 {
        lines
            .iter()
            .map(|l| {
                let (s, e) = (i64::from(l.start_ms) + o, i64::from(l.end_ms) + o);
                cov.within(s, e) + cov.within(s, s + (e - s) / 2)
            })
            .sum()
    };
    let mut best = (0i64, overlap(0));
    let mut o = -FIT_RANGE_MS;
    while o <= FIT_RANGE_MS {
        let s = overlap(o);
        if s > best.1 || (s == best.1 && o.abs() < best.0.abs()) {
            best = (o, s);
        }
        o += FIT_STEP_MS;
    }
    (best.0 as i32, confidence(lines, &cov, best.0))
}

/// Share of lines with ≥ 30% of their time on notes, at `offset`.
fn confidence(lines: &[LyricLine], cov: &Coverage, offset: i64) -> f32 {
    if lines.is_empty() {
        return 0.0;
    }
    let on_notes = lines
        .iter()
        .filter(|l| {
            let len = i64::from(l.end_ms.saturating_sub(l.start_ms));
            let covered = cov.within(i64::from(l.start_ms) + offset, i64::from(l.end_ms) + offset);
            covered * 10 >= len * 3
        })
        .count();
    on_notes as f32 / lines.len() as f32
}

/// Applies an offset to every line (times clamped at 0; lines that end before 0 dropped).
pub fn offset_lines(lines: Vec<LyricLine>, offset_ms: i32) -> Vec<LyricLine> {
    lines
        .into_iter()
        .filter_map(|l| {
            let end = i64::from(l.end_ms) + i64::from(offset_ms);
            (end > 0).then(|| LyricLine {
                start_ms: (i64::from(l.start_ms) + i64::from(offset_ms)).max(0) as u32,
                end_ms: end as u32,
                text: l.text,
            })
        })
        .collect()
}

// ---------- pasted text (SPEC-018 R5) ----------

/// Same normalization as the lyrics scoring (SPEC-018 R8).
fn words(text: &str) -> Vec<String> {
    scoring_engine::normalize(text)
}

/// 1 − Levenshtein / longer length.
fn similarity(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 1.0;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    1.0 - prev[b.len()] as f32 / longest as f32
}

const WORD_MATCH: f32 = 0.75;
const MAX_ALIGN_WORDS: usize = 3000;

/// Global word alignment (maximum total similarity, a pair counts only at ≥ 0.75): for each
/// word of `new`, the index of its partner in `old`.
fn align_words(new: &[String], old: &[String]) -> Vec<Option<usize>> {
    let (n, m) = (new.len(), old.len());
    let mut score = vec![0f32; (n + 1) * (m + 1)];
    let at = |i: usize, j: usize| i * (m + 1) + j;
    for i in 1..=n {
        for j in 1..=m {
            let sim = similarity(&new[i - 1], &old[j - 1]);
            let diag = if sim >= WORD_MATCH {
                score[at(i - 1, j - 1)] + sim
            } else {
                f32::MIN
            };
            score[at(i, j)] = diag.max(score[at(i - 1, j)]).max(score[at(i, j - 1)]);
        }
    }
    let mut pairs = vec![None; n];
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        let here = score[at(i, j)];
        if here == score[at(i - 1, j)] {
            i -= 1;
        } else if here == score[at(i, j - 1)] {
            j -= 1;
        } else {
            pairs[i - 1] = Some(j - 1);
            i -= 1;
            j -= 1;
        }
    }
    pairs
}

/// Each word of `lines` with its line index, plus the word's time inside its timed line
/// (spread evenly over the line).
fn timed_words(lines: &[LyricLine]) -> (Vec<String>, Vec<i64>) {
    let (mut ws, mut ts) = (Vec::new(), Vec::new());
    for l in lines {
        let w = words(&l.text);
        let n = w.len().max(1) as i64;
        let span = i64::from(l.end_ms.saturating_sub(l.start_ms));
        for (k, word) in w.into_iter().enumerate() {
            ws.push(word);
            ts.push(i64::from(l.start_ms) + span * k as i64 / n);
        }
    }
    (ws, ts)
}

fn text_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !words(l).is_empty())
        .collect()
}

/// Line timings from word times (first word of each line); ends at the next line, ≤ 10 s.
fn lines_from_starts(texts: Vec<String>, starts: Vec<i64>, last_end: i64) -> Vec<LyricLine> {
    let mut out: Vec<LyricLine> = Vec::with_capacity(texts.len());
    let mut prev = -1i64;
    for (k, (text, start)) in texts.into_iter().zip(&starts).enumerate() {
        let start = (*start).max(prev + 1).max(0);
        prev = start;
        let next = starts
            .get(k + 1)
            .copied()
            .unwrap_or(last_end.max(start + 1000));
        let end = next.min(start + i64::from(MAX_LINE_MS)).max(start + 1);
        out.push(LyricLine {
            start_ms: start as u32,
            end_ms: end as u32,
            text,
        });
    }
    out
}

/// SPEC-018 R5 with timed lyrics: the pasted words take the times of their aligned words;
/// the others are interpolated between aligned neighbours (or extrapolated at the ends).
pub fn transfer_timing(text: &str, timed: &[LyricLine]) -> AppResult<Vec<LyricLine>> {
    let texts = text_lines(text);
    let (old, old_t) = timed_words(timed);
    let mut new: Vec<String> = Vec::new();
    let mut first_word = Vec::with_capacity(texts.len());
    for t in &texts {
        first_word.push(new.len());
        new.extend(words(t));
    }
    if new.is_empty() || old.is_empty() {
        return Err(AppError::invalid_input("A letra está vazia."));
    }
    if new.len() > MAX_ALIGN_WORDS || old.len() > MAX_ALIGN_WORDS {
        return Err(AppError::invalid_input(
            "A letra é longa demais para alinhar.",
        ));
    }
    let pairs = align_words(&new, &old);
    let span_start = old_t.first().copied().unwrap_or(0);
    let last_end = timed.last().map_or(span_start, |l| i64::from(l.end_ms));
    let avg = ((last_end - span_start) / old.len() as i64).max(1);
    let anchors: Vec<(usize, i64)> = pairs
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|j| (i, old_t[j])))
        .collect();
    let time_of = |i: usize| -> i64 {
        if anchors.is_empty() {
            return span_start + (last_end - span_start) * i as i64 / new.len() as i64;
        }
        let k = anchors.partition_point(|a| a.0 <= i);
        match (k.checked_sub(1).map(|p| anchors[p]), anchors.get(k)) {
            (Some((i1, t1)), _) if i1 == i => t1,
            (Some((i1, t1)), Some(&(i2, t2))) => {
                t1 + (t2 - t1) * (i - i1) as i64 / (i2 - i1) as i64
            }
            (Some((i1, t1)), None) => t1 + avg * (i - i1) as i64,
            (None, Some(&(i2, t2))) => t2 - avg * (i2 - i) as i64,
            (None, None) => span_start,
        }
    };
    let starts = first_word.iter().map(|&w| time_of(w)).collect();
    Ok(lines_from_starts(texts, starts, last_end))
}

/// Gap between notes that ends a phrase (SPEC-018 R5).
const PHRASE_GAP_MS: i64 = 1500;

fn vowels(text: &str) -> usize {
    words(text)
        .iter()
        .flat_map(|w| w.chars())
        .filter(|c| "aeiouy".contains(*c))
        .count()
        .max(1)
}

/// SPEC-018 R5 without timed lyrics: the lines are spread over the reference's phrases
/// (notes separated by gaps ≥ 1.5 s), in proportion to their vowels (≈ syllables).
pub fn spread_over_phrases(text: &str, spans: &[(i64, i64)]) -> AppResult<Vec<LyricLine>> {
    let texts = text_lines(text);
    if texts.is_empty() {
        return Err(AppError::invalid_input("A letra está vazia."));
    }
    let cov = Coverage::new(spans);
    // Phrases = merged note spans joined over gaps < 1.5 s.
    let mut phrases: Vec<(i64, i64)> = Vec::new();
    for &(a, b) in &cov.spans {
        match phrases.last_mut() {
            Some(p) if a - p.1 < PHRASE_GAP_MS => p.1 = b,
            _ => phrases.push((a, b)),
        }
    }
    let total: i64 = phrases.iter().map(|(a, b)| b - a).sum();
    if total <= 0 {
        return Err(AppError::invalid_input(
            "Sem letra com tempo nem referência melódica para distribuir o texto. Busque a letra ou importe uma referência antes.",
        ));
    }
    // Position `x` (0..=total ms of singing) → song time.
    let at = |x: i64| -> i64 {
        let mut left = x;
        for &(a, b) in &phrases {
            if left <= b - a {
                return a + left;
            }
            left -= b - a;
        }
        phrases.last().map_or(0, |p| p.1)
    };
    let weights: Vec<usize> = texts.iter().map(|t| vowels(t)).collect();
    let sum: usize = weights.iter().sum();
    let mut acc = 0usize;
    let mut starts = Vec::with_capacity(texts.len());
    for w in &weights {
        starts.push(at(total * acc as i64 / sum as i64));
        acc += w;
    }
    // The last line ends with the last phrase.
    let last_end = phrases.last().map_or(0, |p| p.1);
    let mut lines = lines_from_starts(texts, starts, last_end);
    // A line never runs over the gap after its phrase.
    for l in &mut lines {
        if let Some(p) = phrases.iter().find(|p| i64::from(l.start_ms) < p.1) {
            l.end_ms = l.end_ms.min(p.1.max(i64::from(l.start_ms) + 1) as u32);
        }
    }
    Ok(lines)
}

/// SPEC-018 R5: pasted/edited text, one lyric line per text line, becomes the active manual
/// version (validated: the user wrote it). Editing the active manual version bumps its revision.
pub fn save_text(
    conn: &mut Connection,
    song_id: &str,
    text: &str,
    language: Option<&str>,
) -> AppResult<SongLyrics> {
    if text.chars().count() > 20_000 {
        return Err(AppError::invalid_input(
            "A letra pode ter no máximo 20.000 caracteres.",
        ));
    }
    library::get_song(conn, song_id)?;
    let current = active(conn, song_id)?;
    let lines = match &current {
        Some(c) => transfer_timing(text, &c.lines)?,
        None => spread_over_phrases(text, &reference_spans(conn, song_id)?)?,
    };
    match current {
        Some(c) if c.source == LyricsSource::Manual => {
            update_lines(conn, c.id, lines, Some(language), LyricsStatus::Validated)
        }
        _ => store(
            conn,
            song_id,
            LyricsSource::Manual,
            language,
            lines,
            LyricsStatus::Validated,
            None,
            None,
        ),
    }
}

fn reference_spans(conn: &Connection, song_id: &str) -> AppResult<Vec<(i64, i64)>> {
    Ok(reference::active(conn, song_id)?
        .map(|r| note_spans(&r))
        .unwrap_or_default())
}

// ---------- from the voice (SPEC-018 R4, T-018-16) ----------

/// Sample rate of the separated voice (song analysis).
const VOICE_RATE: u32 = 44_100;

/// Recognized segments → lyric lines. The voice is the song's own, so buffer time = song time.
fn lines_from_segments(segments: &[scoring_engine::Segment]) -> Vec<LyricLine> {
    segments
        .iter()
        .filter(|s| s.end_ms > s.start_ms && !words(&s.text).is_empty())
        .map(|s| LyricLine {
            start_ms: s.start_ms,
            end_ms: s.end_ms,
            text: s.text.trim().to_owned(),
        })
        .collect()
}

/// SPEC-018 R4: recognizes the lyrics in the separated voice (mono 44.1 kHz, taken by value)
/// and stores them as `auto`, experimental, with the detected language; by the `store` rule
/// they become active only when no other source exists. The voice and its 16 kHz copy are
/// dropped before anything is saved, and nothing is ever written to disk (ADR-0007 §4).
/// Ok(None) = no text recognized.
pub fn recognize_and_store(
    db: &Mutex<Connection>,
    song_id: &str,
    vocals: Vec<f32>,
    recognizer: &mut dyn Transcriber,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> AppResult<Option<SongLyrics>> {
    let pcm = speech::resample_to_16k(&vocals, VOICE_RATE);
    drop(vocals);
    let heard = recognizer.transcribe_detecting(&pcm, None, progress, cancel);
    drop(pcm);
    let (language, segments) = heard.map_err(|e| match e {
        TranscribeError::Cancelled => AppError::new("cancelled", "Geração cancelada."),
        TranscribeError::Failed(why) => {
            log::warn!("lyrics from the voice failed: {why}");
            AppError::new(
                "analysis_failed",
                "Não foi possível reconhecer a letra na voz desta música.",
            )
        }
    })?;
    // QA A1: a hallucinated loop ("Obrigado." ×16 over music) becomes one line here only;
    // the singer's scoring keeps every segment (a real chorus ×3 must score 3 lines).
    let segments = speech::collapse_segment_loops(segments, |s| &s.text);
    let lines = lines_from_segments(&segments);
    if lines.is_empty() {
        return Ok(None);
    }
    store(
        &mut lock(db),
        song_id,
        LyricsSource::Auto,
        language.as_deref(),
        lines,
        LyricsStatus::Experimental,
        None,
        Some("Reconhecida da voz"),
    )
    .map(Some)
}

// ---------- LRCLIB (SPEC-018 R2) ----------

pub const LRCLIB: &str = "https://lrclib.net";
const LRCLIB_TIMEOUT: Duration = Duration::from_secs(15);
const LRCLIB_MAX_BYTES: usize = 512 * 1024;

/// One LRCLIB lyrics record (only the fields used).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LrcRecord {
    pub id: i64,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub plain_lyrics: Option<String>,
    #[serde(default)]
    pub synced_lyrics: Option<String>,
}

impl LrcRecord {
    fn synced(&self) -> Option<&str> {
        self.synced_lyrics
            .as_deref()
            .filter(|s| !s.trim().is_empty())
    }
    fn plain(&self) -> Option<&str> {
        self.plain_lyrics
            .as_deref()
            .filter(|s| !s.trim().is_empty())
    }
}

fn lrclib_failed(message: &str) -> AppError {
    AppError::new("download_failed", message)
}

/// GET → JSON. 404 → None. Body ≤ 512 KB, 15 s.
async fn get_json<T: serde::de::DeserializeOwned>(
    client: &reqwest::Client,
    url: url::Url,
) -> AppResult<Option<T>> {
    let net = |e: reqwest::Error| {
        log::warn!("LRCLIB request failed: {e}");
        lrclib_failed("Não foi possível falar com o LRCLIB. Verifique a internet e tente de novo.")
    };
    let mut resp = client
        .get(url)
        .timeout(LRCLIB_TIMEOUT)
        .send()
        .await
        .map_err(net)?;
    match resp.status().as_u16() {
        404 => return Ok(None),
        // LRCLIB asks clients to honor Retry-After: no automatic retry here.
        429 | 503 => {
            return Err(lrclib_failed(
                "O LRCLIB pediu para esperar um pouco. Tente de novo em instantes.",
            ));
        }
        s if !(200..300).contains(&s) => {
            log::warn!("LRCLIB answered {s}");
            return Err(lrclib_failed(
                "O LRCLIB não respondeu como esperado. Tente de novo mais tarde.",
            ));
        }
        _ => {}
    }
    let mut body = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(net)? {
        body.extend_from_slice(&chunk);
        if body.len() > LRCLIB_MAX_BYTES {
            return Err(lrclib_failed(
                "A resposta do LRCLIB é grande demais. Tente de novo mais tarde.",
            ));
        }
    }
    serde_json::from_slice(&body).map(Some).map_err(|e| {
        log::warn!("unexpected LRCLIB answer: {e}");
        lrclib_failed("Resposta inesperada do LRCLIB. Tente de novo mais tarde.")
    })
}

fn lrclib_url(base: &str, path: &str, params: &[(&str, String)]) -> AppResult<url::Url> {
    url::Url::parse_with_params(&format!("{base}{path}"), params).map_err(|e| {
        log::error!("LRCLIB url: {e}");
        AppError::new(
            "internal",
            "Endereço do LRCLIB inválido. Tente de novo mais tarde.",
        )
    })
}

/// `/api/get` (exact, needs the artist) and, when nothing comes, `/api/search`. Only title,
/// artist and duration leave the PC (ADR-0007).
pub async fn lrclib_lookup(
    client: &reqwest::Client,
    base: &str,
    title: &str,
    artist: Option<&str>,
    duration_s: Option<f64>,
) -> AppResult<Option<LrcRecord>> {
    let duration = duration_s
        .filter(|d| (1.0..=3600.0).contains(d))
        .map(|d| d.round() as i64);
    let mut params = vec![("track_name", title.to_owned())];
    if let Some(a) = artist {
        params.push(("artist_name", a.to_owned()));
        let mut exact = params.clone();
        if let Some(d) = duration {
            exact.push(("duration", d.to_string()));
        }
        let url = lrclib_url(base, "/api/get", &exact)?;
        if let Some(r) = get_json::<LrcRecord>(client, url).await? {
            return Ok(Some(r));
        }
    }
    let url = lrclib_url(base, "/api/search", &params)?;
    let found: Vec<LrcRecord> = get_json(client, url).await?.unwrap_or_default();
    Ok(pick(found, duration_s))
}

/// Search results: synced first, then plain, then instrumental; with a known duration only
/// records within ±3 s (another version of the song is worse than nothing).
fn pick(records: Vec<LrcRecord>, duration_s: Option<f64>) -> Option<LrcRecord> {
    let near = |r: &LrcRecord| match (duration_s, r.duration) {
        (Some(d), Some(rd)) => (d - rd).abs() <= 3.0,
        (Some(_), None) => false,
        (None, _) => true,
    };
    let candidates: Vec<LrcRecord> = records.into_iter().filter(near).collect();
    let rank = |r: &LrcRecord| {
        if r.synced().is_some() {
            0
        } else if r.plain().is_some() {
            1
        } else if r.instrumental {
            2
        } else {
            3
        }
    };
    candidates
        .into_iter()
        .filter(|r| rank(r) < 3)
        .min_by_key(rank)
}

/// Record → lines in song time + fit confidence (SPEC-018 R2): synced lyrics fitted to the
/// reference; plain lyrics timed like pasted text.
fn record_lines(
    rec: &LrcRecord,
    spans: &[(i64, i64)],
    timed: Option<&[LyricLine]>,
) -> AppResult<(Vec<LyricLine>, Option<f64>)> {
    if rec.instrumental {
        return Err(AppError::new(
            "lyrics_not_found",
            "Esta música não tem letra.",
        ));
    }
    if let Some(lrc) = rec.synced() {
        let lines = parse_lrc(lrc);
        if !lines.is_empty() {
            if spans.is_empty() {
                // No reference to fit against: kept as is, flagged for checking.
                return Ok((lines, Some(0.0)));
            }
            let (offset, conf) = fit_offset(&lines, spans);
            return Ok((offset_lines(lines, offset), Some(f64::from(conf))));
        }
    }
    let Some(plain) = rec.plain() else {
        return Err(AppError::new(
            "lyrics_not_found",
            "O LRCLIB não tem a letra desta música.",
        ));
    };
    let lines = match timed {
        Some(t) if !t.is_empty() => transfer_timing(plain, t),
        _ => spread_over_phrases(plain, spans),
    }
    .map_err(|_| {
        AppError::new(
            "lyrics_not_found",
            "O LRCLIB só tem a letra sem tempo, e esta música ainda não tem referência para distribuí-la. Gere ou importe a referência e busque de novo.",
        )
    })?;
    Ok((lines, None))
}

/// Words that are not part of a song title (SPEC-018 R2), lowercase.
const TITLE_NOISE: &[&str] = &[
    "karaoke",
    "karaokê",
    "playback",
    "instrumental",
    "sem voz",
    "lyrics",
    "lyric video",
    "letra",
    "com letra",
    "clipe oficial",
    "videoclipe oficial",
    "official video",
    "official music video",
    "official audio",
    "vídeo oficial",
    "video oficial",
    "áudio oficial",
    "audio oficial",
    "hd",
];

/// Title without bracketed parts ("(Ao Vivo)", "[Official Video]") and noise words.
pub fn clean_title(title: &str) -> String {
    let mut plain = String::with_capacity(title.len());
    let mut depth = 0u32;
    for c in title.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' if depth > 0 => depth -= 1,
            '|' => plain.push(' '),
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let mut ws: Vec<&str> = plain.split_whitespace().collect();
    let phrases: Vec<Vec<&str>> = TITLE_NOISE.iter().map(|p| p.split(' ').collect()).collect();
    let mut i = 0;
    while i < ws.len() {
        let hit = phrases.iter().find(|p| {
            p.len() <= ws.len() - i
                && p.iter().zip(&ws[i..]).all(|(a, b)| {
                    b.trim_matches(|c: char| !c.is_alphanumeric())
                        .to_lowercase()
                        == *a
                })
        });
        match hit {
            Some(p) => {
                ws.drain(i..i + p.len());
            }
            None => i += 1,
        }
    }
    let joined = ws.join(" ");
    joined
        .trim_matches(|c: char| c == '-' || c == '–' || c.is_whitespace())
        .to_owned()
}

/// "BandaVEVO", "Banda - Topic" → "Banda".
pub fn clean_artist(artist: &str) -> String {
    let a = artist.trim();
    let a = a.strip_suffix(" - Topic").unwrap_or(a);
    let a = a.strip_suffix("VEVO").unwrap_or(a);
    let a = a.strip_suffix(" Oficial").unwrap_or(a);
    let a = a.strip_suffix(" Official").unwrap_or(a);
    a.trim().to_owned()
}

/// "Artista - Música" titles (common on YouTube): the artist part becomes the artist when it
/// matches the given one, or when there is none.
fn split_artist(title: &str, artist: Option<&str>) -> (String, Option<String>) {
    let title = clean_title(title);
    let artist = artist.map(clean_artist).filter(|a| !a.is_empty());
    if let Some((left, right)) = title.split_once(" - ") {
        let left = left.trim();
        let same = artist.as_deref().is_some_and(|a| words(a) == words(left));
        if (artist.is_none() || same) && !left.is_empty() && !right.trim().is_empty() {
            return (right.trim().to_owned(), Some(left.to_owned()));
        }
    }
    (title, artist)
}

/// LRCLIB lookup for a song + storage (fitted to the active reference). Ok(None) = not found.
pub async fn find_and_store(
    client: &reqwest::Client,
    base: &str,
    db: &Mutex<Connection>,
    song_id: &str,
    title: &str,
    artist: Option<&str>,
) -> AppResult<Option<SongLyrics>> {
    let (duration_s, spans, timed) = {
        let conn = lock(db);
        let song = library::get_song(&conn, song_id)?;
        (
            song.duration_ms.map(|d| d as f64 / 1000.0),
            reference_spans(&conn, song_id)?,
            active(&conn, song_id)?.map(|l| l.lines),
        )
    };
    let (title, artist) = split_artist(title, artist);
    if title.is_empty() || title.chars().count() > 200 {
        return Err(AppError::invalid_input(
            "Informe o título da música (até 200 caracteres).",
        ));
    }
    let Some(rec) = lrclib_lookup(client, base, &title, artist.as_deref(), duration_s).await?
    else {
        return Ok(None);
    };
    let (lines, conf) = record_lines(&rec, &spans, timed.as_deref())?;
    let source_ref = format!("LRCLIB #{}", rec.id);
    store(
        &mut lock(db),
        song_id,
        LyricsSource::Lrclib,
        None,
        lines,
        LyricsStatus::Experimental,
        conf,
        Some(&source_ref),
    )
    .map(Some)
}

/// `lyrics://changed` with the song id (SPEC-018).
pub fn emit_changed(app: &AppHandle, song_id: &str) {
    if let Err(e) = app.emit("lyrics://changed", song_id) {
        log::warn!("emit lyrics://changed: {e}");
    }
}

/// IPC commands (names = ipc.ts). Every change emits `lyrics://changed`.
pub mod cmd {
    use super::*;

    fn changed(app: &AppHandle, l: SongLyrics) -> SongLyrics {
        emit_changed(app, &l.song_id);
        l
    }

    #[tauri::command]
    pub async fn get_lyrics(app: AppHandle, song_id: String) -> AppResult<Vec<SongLyrics>> {
        list(&lock(app.state::<AppState>().db()?), &song_id)
    }

    #[tauri::command]
    pub async fn find_lyrics(
        app: AppHandle,
        song_id: String,
        title: String,
        artist: Option<String>,
    ) -> AppResult<Option<SongLyrics>> {
        let state = app.state::<AppState>();
        let db = state.db()?;
        if !settings::load(&lock(db))?.lyrics_online {
            return Err(AppError::new(
                "lyrics_online_off",
                "Ative \"Buscar letras na internet\" em Ajustes para buscar a letra.",
            ));
        }
        let client = tools::http_client()?;
        let found =
            find_and_store(&client, LRCLIB, db, &song_id, &title, artist.as_deref()).await?;
        Ok(found.map(|l| changed(&app, l)))
    }

    #[tauri::command]
    pub async fn fetch_captions(app: AppHandle, song_id: String) -> AppResult<Option<SongLyrics>> {
        let (url, spans) = {
            let state = app.state::<AppState>();
            let conn = lock(state.db()?);
            let song = library::get_song(&conn, &song_id)?;
            let url = song.source_url.ok_or_else(|| {
                AppError::invalid_input("Só músicas adicionadas do YouTube têm legendas.")
            })?;
            (url, reference_spans(&conn, &song_id)?)
        };
        let tools = tools::installed(&app)?;
        let dir = app
            .path()
            .app_data_dir()
            .map_err(crate::error::data_dir_err)?
            .join("downloads")
            .join(format!("captions-{}", now_ms()));
        let app2 = app.clone();
        let found = blocking(move || {
            let fetched = youtube::fetch_captions(&tools, &url, &dir, &AtomicBool::new(false));
            let _ = std::fs::remove_dir_all(&dir);
            let Some(c) = fetched? else { return Ok(None) };
            let lines = parse_vtt(&c.vtt);
            if lines.is_empty() {
                return Ok(None);
            }
            let conf = (!spans.is_empty())
                .then(|| f64::from(confidence(&lines, &Coverage::new(&spans), 0)));
            let source_ref = format!(
                "{} ({})",
                if c.auto {
                    "Legendas automáticas"
                } else {
                    "Legendas"
                },
                c.language
            );
            let state = app2.state::<AppState>();
            store(
                &mut lock(state.db()?),
                &song_id,
                LyricsSource::Captions,
                Some(&c.language),
                lines,
                LyricsStatus::Experimental,
                conf,
                Some(&source_ref),
            )
            .map(Some)
        })
        .await?;
        Ok(found.map(|l| changed(&app, l)))
    }

    #[tauri::command]
    pub async fn save_lyrics(
        app: AppHandle,
        song_id: String,
        text: String,
        language: Option<String>,
    ) -> AppResult<SongLyrics> {
        let l = save_text(
            &mut lock(app.state::<AppState>().db()?),
            &song_id,
            &text,
            language.as_deref(),
        )?;
        Ok(changed(&app, l))
    }

    #[tauri::command]
    pub async fn shift_lyrics(
        app: AppHandle,
        lyrics_id: i64,
        delta_ms: i64,
    ) -> AppResult<SongLyrics> {
        let l = shift(&lock(app.state::<AppState>().db()?), lyrics_id, delta_ms)?;
        Ok(changed(&app, l))
    }

    #[tauri::command]
    pub async fn set_active_lyrics(app: AppHandle, lyrics_id: i64) -> AppResult<SongLyrics> {
        let l = set_active(&mut lock(app.state::<AppState>().db()?), lyrics_id)?;
        Ok(changed(&app, l))
    }

    #[tauri::command]
    pub async fn validate_lyrics(app: AppHandle, lyrics_id: i64) -> AppResult<SongLyrics> {
        let l = validate(&lock(app.state::<AppState>().db()?), lyrics_id)?;
        Ok(changed(&app, l))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(s: u32, e: u32, t: &str) -> LyricLine {
        LyricLine {
            start_ms: s,
            end_ms: e,
            text: t.into(),
        }
    }

    fn db() -> (tempfile::TempDir, Connection) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        conn.execute(
            "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
             VALUES ('s1', 'C:/x.mp4', 'x.mp4', 'x', 'mp4', 1, 0, 0, 0)",
            [],
        )
        .unwrap();
        (dir, conn)
    }

    fn put(conn: &mut Connection, source: LyricsSource, status: LyricsStatus) -> SongLyrics {
        store(
            conn,
            "s1",
            source,
            Some("PT"),
            vec![line(1000, 2000, "linha um"), line(3000, 4000, "linha dois")],
            status,
            None,
            None,
        )
        .unwrap()
    }

    fn active_id(conn: &Connection) -> i64 {
        active(conn, "s1").unwrap().unwrap().id
    }

    #[test]
    fn priority_decides_the_active_version() {
        use LyricsSource::*;
        use LyricsStatus::*;
        let (_d, mut conn) = db();
        let auto = put(&mut conn, Auto, Experimental);
        assert!(auto.active && auto.language.as_deref() == Some("pt"));
        let captions = put(&mut conn, Captions, Experimental);
        assert_eq!(active_id(&conn), captions.id, "captions > auto");
        let lower = put(&mut conn, Auto, Experimental);
        assert!(!lower.active, "lower priority never takes over");
        let lrclib = put(&mut conn, Lrclib, Experimental);
        assert_eq!(active_id(&conn), lrclib.id);
        let again = put(&mut conn, Lrclib, Experimental);
        assert_eq!(active_id(&conn), again.id, "same priority: the newest");
        let manual = put(&mut conn, Manual, Validated);
        assert_eq!(active_id(&conn), manual.id);
        let us = put(&mut conn, Ultrastar, Experimental);
        assert!(!us.active, "a manual one is never demoted");

        // A validated active version is only replaced by a manual one.
        set_active(&mut conn, again.id).unwrap();
        validate(&conn, again.id).unwrap();
        let us2 = put(&mut conn, Ultrastar, Experimental);
        assert!(
            !us2.active,
            "higher priority but the active one is validated"
        );
        let m2 = put(&mut conn, Manual, Validated);
        assert_eq!(active_id(&conn), m2.id);

        let all = list(&conn, "s1").unwrap();
        assert_eq!(all[0].id, m2.id, "active first");
        assert_eq!(all.iter().filter(|l| l.active).count(), 1);
        assert!(all[1].created_ms >= all[2].created_ms, "then newest");
        let json = serde_json::to_value(&all[0]).unwrap();
        assert_eq!(json["source"], "manual");
        assert_eq!(json["lines"][0]["startMs"], 1000);
        for key in ["songId", "offsetConfidence", "sourceRef", "createdMs"] {
            assert!(json.get(key).is_some(), "{key}");
        }
    }

    #[test]
    fn store_cleans_and_validates() {
        let (_d, mut conn) = db();
        let l = store(
            &mut conn,
            "s1",
            LyricsSource::Lrclib,
            None,
            vec![
                line(5000, 9000, "  depois  "),
                line(1000, 30_000, "primeira   linha"),
                line(2000, 2500, "   "),
            ],
            LyricsStatus::Experimental,
            Some(0.8),
            Some("LRCLIB #1"),
        )
        .unwrap();
        assert_eq!(
            l.lines,
            vec![
                line(1000, 5000, "primeira linha"),
                line(5000, 9000, "depois")
            ],
            "sorted, empty dropped, end trimmed to the next start"
        );
        assert_eq!(
            (l.offset_confidence, l.source_ref.as_deref()),
            (Some(0.8), Some("LRCLIB #1"))
        );
        let empty = store(
            &mut conn,
            "s1",
            LyricsSource::Manual,
            None,
            vec![line(0, 1, " ")],
            LyricsStatus::Validated,
            None,
            None,
        );
        assert_eq!(empty.unwrap_err().code, "invalid_input");
        let missing = store(
            &mut conn,
            "nope",
            LyricsSource::Manual,
            None,
            vec![line(0, 1, "x")],
            LyricsStatus::Validated,
            None,
            None,
        );
        assert_eq!(missing.unwrap_err().code, "not_found");
        assert_eq!(get(&conn, 999).unwrap_err().code, "not_found");
    }

    #[test]
    fn shift_bumps_revision_and_unvalidates() {
        let (_d, mut conn) = db();
        let l = put(&mut conn, LyricsSource::Lrclib, LyricsStatus::Experimental);
        validate(&conn, l.id).unwrap();
        assert_eq!(get(&conn, l.id).unwrap().status, LyricsStatus::Validated);
        let s = shift(&conn, l.id, -1500).unwrap();
        assert_eq!(
            s.lines,
            vec![line(0, 500, "linha um"), line(1500, 2500, "linha dois")]
        );
        assert_eq!((s.revision, s.status), (2, LyricsStatus::Experimental));
        let s = shift(&conn, l.id, 250).unwrap();
        assert_eq!((s.lines[0].start_ms, s.revision), (250, 3));
        for bad in [0, 60_001, -60_001] {
            assert_eq!(shift(&conn, l.id, bad).unwrap_err().code, "invalid_input");
        }
        assert_eq!(
            shift(&conn, l.id, -59_000).unwrap_err().code,
            "invalid_input",
            "nothing left"
        );
        assert_eq!(
            get(&conn, l.id).unwrap().revision,
            3,
            "a refused shift changes nothing"
        );
    }

    #[test]
    fn ultrastar_lyrics_only_when_present() {
        let (_d, mut conn) = db();
        assert!(
            store_ultrastar(&mut conn, "s1", vec![line(0, 100, " ")], None)
                .unwrap()
                .is_none()
        );
        assert!(
            store_ultrastar(&mut conn, "s1", vec![], None)
                .unwrap()
                .is_none()
        );
        let l = store_ultrastar(&mut conn, "s1", vec![line(0, 900, "sílaba")], Some("es"))
            .unwrap()
            .unwrap();
        assert_eq!(
            (l.source, l.status, l.active, l.language.as_deref()),
            (
                LyricsSource::Ultrastar,
                LyricsStatus::Experimental,
                true,
                Some("es")
            )
        );
    }

    /// QA #4: the `#LANGUAGE` header, English or native name, CP1252 included.
    #[test]
    fn ultrastar_language_header() {
        assert_eq!(
            ultrastar_language(b"#TITLE:x\n#LANGUAGE:English\n"),
            Some("en")
        );
        assert_eq!(ultrastar_language(b"#language: Spanish\r\n"), Some("es"));
        assert_eq!(ultrastar_language(b"#LANGUAGE:Portugu\xEAs\n"), Some("pt"));
        assert_eq!(
            ultrastar_language("#LANGUAGE:Español\n".as_bytes()),
            Some("es")
        );
        assert_eq!(ultrastar_language(b"#LANGUAGE:German\n"), None);
        assert_eq!(ultrastar_language(b"#BPM:300\n: 0 4 0 la\n"), None);
    }

    /// QA #4: lyrics stored without a language get one guessed from the text (invented lines).
    #[test]
    fn language_guessed_from_the_text() {
        let guess = |t: &str| guess_language(&[line(0, 1000, t)]);
        assert_eq!(
            guess("eu não sei o que fazer com você na minha casa"),
            Some("pt")
        );
        assert_eq!(
            guess("I know that you are the one for me in my dreams"),
            Some("en")
        );
        assert_eq!(
            guess("yo no sé qué hacer con el corazón y la luna"),
            Some("es")
        );
        assert_eq!(guess("la la la oh oh"), None, "no function words");
        assert_eq!(guess("the casa eu"), None, "too few hits");
        let (_d, mut conn) = db();
        let l = store(
            &mut conn,
            "s1",
            LyricsSource::Lrclib,
            None,
            vec![
                line(0, 900, "eu vou com você"),
                line(1000, 1900, "o mar e o céu"),
            ],
            LyricsStatus::Experimental,
            None,
            None,
        )
        .unwrap();
        assert_eq!(l.language.as_deref(), Some("pt"));
        let l = store(
            &mut conn,
            "s1",
            LyricsSource::Lrclib,
            Some("EN"),
            vec![
                line(0, 900, "eu vou com você"),
                line(1000, 1900, "o mar e o céu"),
            ],
            LyricsStatus::Experimental,
            None,
            None,
        )
        .unwrap();
        assert_eq!(l.language.as_deref(), Some("en"), "a given language wins");
    }

    /// QA #1: a planted LRC (thousands of tags on a huge text line) stays small and fast.
    #[test]
    fn hostile_lrc_is_bounded() {
        let tags = "[0:0]".repeat(4000);
        let filler = "x".repeat(40_000);
        let mut text = String::new();
        while text.len() < 200_000 {
            text.push_str(&format!("{tags}{filler}\n"));
        }
        text.push_str(&"[0:01]y\n".repeat(30_000)); // 30k equal stamps
        text.push_str(&format!("[0:02]{}\n", "<".repeat(20_000)));
        assert!(text.len() <= LRCLIB_MAX_BYTES);
        let t0 = std::time::Instant::now();
        let lines = parse_lrc(&text);
        let took = t0.elapsed();
        assert!(took < std::time::Duration::from_secs(1), "took {took:?}");
        assert!(lines.len() <= MAX_STAMPS, "{} lines", lines.len());
        assert!(
            lines
                .iter()
                .all(|l| l.text.chars().count() <= MAX_LINE_CHARS)
        );
        // A huge text line: word-stamp stripping stays linear.
        let t0 = std::time::Instant::now();
        let l = parse_lrc(&format!("[0:02]{}>\n", "<".repeat(400_000)));
        assert!(t0.elapsed() < std::time::Duration::from_secs(1));
        assert_eq!(l[0].text.chars().count(), MAX_LINE_CHARS);
        assert_eq!(
            parse_lrc("[00:01.00]a <00:01.50>b <c> <<00:02.00>d")[0].text,
            "a b <c> <d"
        );
    }

    /// QA #13/#14: extreme offsets and cue times neither overflow nor wrap around.
    #[test]
    fn extreme_times_do_not_wrap() {
        let l = parse_lrc("[offset:-9223372036854775808]\n[00:01.00]a\n");
        assert!(l.is_empty(), "pushed beyond 24 h: dropped");
        let l = parse_lrc("[offset:9223372036854775807]\n[00:01.00]a\n");
        assert_eq!((l[0].start_ms, l[0].text.as_str()), (0, "a"));
        let vtt = "WEBVTT\n\n999999:00:00.000 --> 999999:00:05.000\nlonge\n\n\
                   00:01.000 --> 00:59.000\nperto\n";
        assert_eq!(parse_vtt(vtt), vec![line(1000, 11_000, "perto")]);
    }

    /// Synthetic LRC (invented text).
    const LRC: &str = "[ti:Canção de teste]\n[ar:Ninguém]\n[offset:+500]\n\
        [00:01.00][00:21.50]refrão repetido\n\
        [00:05.250]segunda <00:05.80>com <00:06.10>palavras\n\
        \n\
        [00:09.00]\n\
        [00:12:50]formato com dois pontos\n\
        [00:30.00]última";

    #[test]
    fn parses_lrc() {
        let l = parse_lrc(LRC);
        assert_eq!(
            l,
            vec![
                line(500, 4750, "refrão repetido"),
                line(4750, 8500, "segunda com palavras"),
                line(12_000, 21_000, "formato com dois pontos"),
                line(21_000, 29_500, "refrão repetido"),
                line(29_500, 34_500, "última"),
            ]
        );
        assert!(parse_lrc("sem tempo nenhum\n[ar:x]").is_empty());
        assert_eq!(
            parse_lrc("[00:00.00]a\n[05:00.00]b")[0].end_ms,
            10_000,
            "capped at 10 s"
        );
        assert_eq!(parse_clock("1:02:03.5"), Some(3_723_500));
        assert_eq!(parse_clock("00:61.00"), None);
        assert_eq!(parse_clock("ab:cd"), None);
    }

    /// Synthetic automatic-caption VTT (invented text), in the shape YouTube produces.
    const VTT: &str = "WEBVTT\nKind: captions\nLanguage: pt\n\n\
        00:00:01.000 --> 00:00:03.000 align:start position:0%\n \n\
        primeira<00:00:01.500><c> frase</c>\n\
        \n\
        00:00:03.000 --> 00:00:03.010 align:start position:0%\n\
        primeira frase\n\
        \n\
        00:00:03.010 --> 00:00:05.000 align:start position:0%\n\
        primeira frase\n\
        segunda<00:00:03.600><c> &amp;</c><00:00:04.000><c> mais</c>\n\
        \n\
        00:05.000 --> 00:07.000\n\
        <i>terceira</i>\n";

    #[test]
    fn parses_vtt_without_repeats() {
        assert_eq!(
            parse_vtt(VTT),
            vec![
                line(1000, 3000, "primeira frase"),
                line(3010, 5000, "segunda & mais"),
                line(5000, 7000, "terceira"),
            ]
        );
        assert!(parse_vtt("WEBVTT\n\nNOTE só um comentário\n").is_empty());
    }

    /// Reference notes: phrases of irregular length and gaps (synthetic).
    fn phrases() -> Vec<(i64, i64)> {
        let mut spans = Vec::new();
        let mut t = 8_000i64;
        for (k, len) in [2600i64, 4100, 1800, 3300, 5200, 2200, 3900, 2900]
            .iter()
            .enumerate()
        {
            let mut n = t;
            while n < t + len {
                spans.push((n, (n + 380).min(t + len)));
                n += 420;
            }
            t += len + 1700 + 300 * k as i64;
        }
        spans
    }

    /// Lyrics lines = the phrases, as an LRC with a different intro would time them.
    fn lines_for(spans: &[(i64, i64)], shift: i64) -> Vec<LyricLine> {
        let cov = Coverage::new(spans);
        let mut out = Vec::new();
        let mut cur: Option<(i64, i64)> = None;
        for &(a, b) in &cov.spans {
            match cur {
                Some((s, e)) if a - e < PHRASE_GAP_MS => cur = Some((s, b)),
                Some((s, e)) => {
                    out.push(line((s - shift) as u32, (e - shift) as u32, "linha"));
                    cur = Some((a, b));
                }
                None => cur = Some((a, b)),
            }
        }
        if let Some((s, e)) = cur {
            out.push(line((s - shift) as u32, (e - shift) as u32, "linha"));
        }
        out
    }

    #[test]
    fn fits_an_lrc_shifted_by_4_2_s() {
        let spans = phrases();
        let lrc = lines_for(&spans, 4200);
        assert_eq!(lrc.len(), 8);
        let (offset, confidence) = fit_offset(&lrc, &spans);
        assert!((offset - 4200).abs() <= 100, "offset {offset}");
        assert!(confidence >= 0.99, "confidence {confidence}");
        let fitted = offset_lines(lrc.clone(), offset);
        assert!((i64::from(fitted[0].start_ms) - 8000).abs() <= 100);

        // The realistic case: an LRC text whose lines run until the next line starts.
        let text: String = lrc
            .iter()
            .enumerate()
            .map(|(k, l)| {
                let (m, s) = (l.start_ms / 60_000, l.start_ms % 60_000);
                format!("[{m:02}:{:02}.{:02}]linha {k}\n", s / 1000, (s % 1000) / 10)
            })
            .collect();
        let parsed = parse_lrc(&text);
        assert!(
            parsed.windows(2).all(|w| w[0].end_ms == w[1].start_ms),
            "contiguous lines"
        );
        let (offset, confidence) = fit_offset(&parsed, &spans);
        assert!((offset - 4200).abs() <= 100, "parsed LRC offset {offset}");
        assert!(confidence >= 0.99, "confidence {confidence}");

        // Lines longer than the singing: only part of them can fall on notes.
        let long: Vec<LyricLine> = (0..12)
            .map(|k| line(k * 5_000, k * 5_000 + 4_999, "x"))
            .collect();
        let (_, c) = fit_offset(&long, &spans);
        assert!(c < 1.0, "confidence {c}");
        assert_eq!(fit_offset(&[], &spans), (0, 0.0));
        assert_eq!(
            fit_offset(&lines_for(&spans, 0), &[]),
            (0, 0.0),
            "no reference"
        );
    }

    #[test]
    fn pasted_text_takes_the_existing_timing() {
        let timed = vec![
            line(10_000, 14_000, "o sol nasceu de manhã cedo"),
            line(15_000, 18_000, "e a gente foi andar"),
            line(20_000, 24_000, "na beira do rio azul"),
        ];
        // Corrected words, a line split in two, a brand new line, accents/case changed.
        let pasted = "O Sol nasceu\nde manha cedinho\n\nE A GENTE FOI ANDAR\nlinha totalmente nova aqui\nna beira do rio azul";
        let got = transfer_timing(pasted, &timed).unwrap();
        let starts: Vec<u32> = got.iter().map(|l| l.start_ms).collect();
        assert_eq!(got.len(), 5);
        assert_eq!(got[0].text, "O Sol nasceu");
        assert_eq!(starts[0], 10_000, "first word kept its time");
        assert!(
            (11_500..=12_500).contains(&starts[1]),
            "'de' ≈ word 4 of 6 in line 1: {starts:?}"
        );
        assert_eq!(starts[2], 15_000);
        assert!(
            starts[3] > 15_000 && starts[3] < 20_000,
            "new line interpolated: {starts:?}"
        );
        assert_eq!(starts[4], 20_000);
        assert!(
            got.windows(2)
                .all(|w| w[0].end_ms <= w[1].start_ms && w[0].start_ms < w[1].start_ms)
        );
        assert_eq!(
            transfer_timing("   \n", &timed).unwrap_err().code,
            "invalid_input"
        );
    }

    #[test]
    fn pasted_text_spreads_over_phrases() {
        let spans = phrases();
        let text = (0..8)
            .map(|k| format!("frase número {k} cantada"))
            .collect::<Vec<_>>()
            .join("\n");
        let got = spread_over_phrases(&text, &spans).unwrap();
        assert_eq!(got.len(), 8);
        assert_eq!(got[0].start_ms, 8000, "starts with the first note");
        assert!(got.windows(2).all(|w| w[0].end_ms <= w[1].start_ms));
        // Equal lines over 8 phrases: every line starts inside the singing.
        let cov = Coverage::new(&spans);
        for l in &got {
            let t = i64::from(l.start_ms);
            assert!(
                cov.within(t - 500, t + 500) > 0,
                "line at {t} is near notes"
            );
        }
        assert_eq!(
            spread_over_phrases("texto", &[]).unwrap_err().code,
            "invalid_input"
        );
    }

    use crate::tools::test_http::{client, serve_status};

    /// Synthetic LRC (invented text).
    const SYNCED: &str = "[00:10.00]linha um\n[00:14.00]linha dois\n[00:20.00]linha três";

    fn record(
        id: i64,
        duration: f64,
        synced: Option<&str>,
        plain: Option<&str>,
    ) -> serde_json::Value {
        serde_json::json!({
            "id": id, "name": "Teste", "trackName": "Teste", "artistName": "Ninguem",
            "albumName": "Nada", "duration": duration, "instrumental": false,
            "plainLyrics": plain, "syncedLyrics": synced, "lyricsfile": "x"
        })
    }

    fn body(v: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&v).unwrap()
    }

    const GET: &str = "/api/get?track_name=Teste&artist_name=Ninguem&duration=200";
    const SEARCH: &str = "/api/search?track_name=Teste&artist_name=Ninguem";

    fn lookup(base: &str, duration: Option<f64>) -> AppResult<Option<LrcRecord>> {
        tauri::async_runtime::block_on(lrclib_lookup(
            &client(),
            base,
            "Teste",
            Some("Ninguem"),
            duration,
        ))
    }

    #[test]
    fn lrclib_exact_then_search() {
        // Exact hit.
        let base = serve_status(
            vec![(GET.into(), 200, body(record(7, 200.0, Some(SYNCED), None)))],
            1,
        );
        let r = lookup(&base, Some(200.4)).unwrap().unwrap();
        assert_eq!((r.id, r.synced().is_some()), (7, true));

        // 404 on /api/get → /api/search, best match by duration and kind.
        let results = serde_json::json!([
            record(1, 260.0, Some(SYNCED), None), // other version (too long)
            record(2, 201.0, None, Some("só texto")), // plain, near
            record(3, 198.5, Some(SYNCED), None), // synced, near → wins
        ]);
        let base = serve_status(vec![(SEARCH.into(), 200, body(results.clone()))], 2);
        assert_eq!(lookup(&base, Some(200.0)).unwrap().unwrap().id, 3);
        let base = serve_status(
            vec![(
                SEARCH.into(),
                200,
                body(serde_json::json!([record(1, 260.0, Some(SYNCED), None)])),
            )],
            2,
        );
        assert!(
            lookup(&base, Some(200.0)).unwrap().is_none(),
            "other version only → nothing"
        );
        let base = serve_status(vec![(SEARCH.into(), 200, body(serde_json::json!([])))], 2);
        assert!(lookup(&base, Some(200.0)).unwrap().is_none());

        // Rate limit / server error / garbage: clear errors, no retries.
        let base = serve_status(vec![(GET.into(), 429, b"{}".to_vec())], 1);
        let e = lookup(&base, Some(200.0)).unwrap_err();
        assert!(e.code == "download_failed" && e.message.contains("esperar"));
        let base = serve_status(vec![(GET.into(), 500, Vec::new())], 1);
        assert_eq!(
            lookup(&base, Some(200.0)).unwrap_err().code,
            "download_failed"
        );
        let base = serve_status(vec![(GET.into(), 200, b"<html>".to_vec())], 1);
        assert_eq!(
            lookup(&base, Some(200.0)).unwrap_err().code,
            "download_failed"
        );
        let big = vec![b' '; LRCLIB_MAX_BYTES + 10];
        let base = serve_status(vec![(GET.into(), 200, big)], 1);
        assert!(
            lookup(&base, Some(200.0))
                .unwrap_err()
                .message
                .contains("grande")
        );
    }

    #[test]
    fn record_to_lines() {
        let spans: Vec<(i64, i64)> = [(13_000, 16_600), (17_200, 20_600), (23_000, 27_000)]
            .iter()
            .flat_map(|&(a, b)| (a..b).step_by(350).map(move |t| (t, (t + 300).min(b))))
            .collect();
        let synced = LrcRecord {
            id: 1,
            duration: None,
            instrumental: false,
            plain_lyrics: None,
            synced_lyrics: Some(SYNCED.into()),
        };
        let (lines, conf) = record_lines(&synced, &spans, None).unwrap();
        assert!(
            (i64::from(lines[0].start_ms) - 13_000).abs() <= 200,
            "{lines:?}"
        );
        assert!(conf.unwrap() >= 0.99);
        let (raw, conf) = record_lines(&synced, &[], None).unwrap();
        assert_eq!(
            (raw[0].start_ms, conf),
            (10_000, Some(0.0)),
            "no reference: as is, flagged"
        );

        let instrumental = LrcRecord {
            instrumental: true,
            ..synced.clone()
        };
        let e = record_lines(&instrumental, &spans, None).unwrap_err();
        assert_eq!(
            (e.code, e.message.as_str()),
            ("lyrics_not_found", "Esta música não tem letra.")
        );

        let plain = LrcRecord {
            synced_lyrics: None,
            plain_lyrics: Some("um dois\ntrês quatro\ncinco seis".into()),
            ..synced.clone()
        };
        let (lines, conf) = record_lines(&plain, &spans, None).unwrap();
        assert_eq!(
            (lines.len(), conf, lines[0].start_ms),
            (3, None, 13_000),
            "spread over the phrases"
        );
        let timed = vec![line(5000, 6000, "um dois"), line(7000, 8000, "três quatro")];
        let (lines, _) = record_lines(&plain, &[], Some(&timed)).unwrap();
        assert_eq!(lines[0].start_ms, 5000, "or timed like pasted text");
        assert_eq!(
            record_lines(&plain, &[], None).unwrap_err().code,
            "lyrics_not_found"
        );
    }

    #[test]
    fn find_and_store_end_to_end() {
        let (_d, conn) = db();
        conn.execute("UPDATE songs SET duration_ms = 200000 WHERE id = 's1'", [])
            .unwrap();
        let db = Mutex::new(conn);
        let base = serve_status(
            vec![(GET.into(), 200, body(record(9, 200.0, Some(SYNCED), None)))],
            1,
        );
        let got = tauri::async_runtime::block_on(find_and_store(
            &client(),
            &base,
            &db,
            "s1",
            "Ninguem - Teste (Official Video) [HD]",
            Some("NinguemVEVO"),
        ))
        .unwrap()
        .unwrap();
        assert_eq!(
            (got.source, got.status, got.active),
            (LyricsSource::Lrclib, LyricsStatus::Experimental, true)
        );
        assert_eq!(
            (got.source_ref.as_deref(), got.offset_confidence),
            (Some("LRCLIB #9"), Some(0.0))
        );
        assert_eq!(got.lines.len(), 3);

        // Not found anywhere → None, nothing stored.
        let base = serve_status(vec![(SEARCH.into(), 200, body(serde_json::json!([])))], 2);
        let none = tauri::async_runtime::block_on(find_and_store(
            &client(),
            &base,
            &db,
            "s1",
            "Teste",
            Some("Ninguem"),
        ))
        .unwrap();
        assert!(none.is_none());
        assert_eq!(list(&lock(&db), "s1").unwrap().len(), 1);
        let bad = tauri::async_runtime::block_on(find_and_store(
            &client(),
            &base,
            &db,
            "s1",
            "  (ao vivo) ",
            None,
        ));
        assert_eq!(bad.unwrap_err().code, "invalid_input");
    }

    #[test]
    fn titles_and_artists_are_cleaned() {
        assert_eq!(
            clean_title("Canção Teste (Ao Vivo) [Official Video] | Karaokê"),
            "Canção Teste"
        );
        assert_eq!(clean_title("Canção - Lyric Video"), "Canção");
        assert_eq!(clean_title("Música com Letra HD"), "Música");
        assert_eq!(clean_artist("BandaVEVO"), "Banda");
        assert_eq!(clean_artist("Banda - Topic"), "Banda");
        assert_eq!(
            split_artist("Banda X - Música Y (Clipe Oficial)", Some("Banda X")),
            ("Música Y".into(), Some("Banda X".into()))
        );
        assert_eq!(
            split_artist("Banda X - Música Y", None),
            ("Música Y".into(), Some("Banda X".into()))
        );
        assert_eq!(
            split_artist("Parte A - Parte B", Some("Outro Canal")),
            ("Parte A - Parte B".into(), Some("Outro Canal".into())),
            "an unrelated channel name: title kept whole"
        );
    }

    #[test]
    fn caption_annotations_dropped() {
        assert_eq!(strip_annotations("[Música] ♪ olá mundo ♪"), "olá mundo");
        assert_eq!(strip_annotations("[Applause]"), "");
        let vtt = "WEBVTT\n\n00:01.000 --> 00:02.000\n[Music]\n\n00:02.000 --> 00:04.000\n♪ canto aqui ♪\n";
        assert_eq!(parse_vtt(vtt), vec![line(2000, 4000, "canto aqui")]);
    }

    #[test]
    fn saved_text_becomes_the_manual_version() {
        let (_d, mut conn) = db();
        // No lyrics, no reference: nothing to time the text with.
        assert_eq!(
            save_text(&mut conn, "s1", "uma linha", None)
                .unwrap_err()
                .code,
            "invalid_input"
        );
        // With a reference: spread over its phrases; manual = validated and active.
        let notes: Vec<scoring_engine::Note> = (0..20)
            .map(|k| scoring_engine::Note {
                start_ms: 5000 + k * 450,
                dur_ms: 400,
                midi: 60.0,
                lyric: None,
            })
            .collect();
        reference::store_notes(&mut conn, "s1", "json", notes, None).unwrap();
        let m = save_text(&mut conn, "s1", "primeira linha\nsegunda linha", Some("pt")).unwrap();
        assert_eq!(
            (m.source, m.status, m.active, m.revision),
            (LyricsSource::Manual, LyricsStatus::Validated, true, 1)
        );
        assert_eq!(m.lines[0].start_ms, 5000);
        // Editing it again: same version, revision + 1, timing taken from itself.
        let e = save_text(
            &mut conn,
            "s1",
            "primeira linha corrigida\nsegunda linha",
            None,
        )
        .unwrap();
        assert_eq!((e.id, e.revision, e.lines[0].start_ms), (m.id, 2, 5000));
        assert_eq!(e.language.as_deref(), None, "language replaced by the edit");
        // A non-manual active version → a new manual version on top of it.
        let l = put(&mut conn, LyricsSource::Lrclib, LyricsStatus::Experimental);
        assert!(!l.active, "manual stays active");
        assert_eq!(
            save_text(&mut conn, "nope", "x", None).unwrap_err().code,
            "not_found"
        );
        assert_eq!(
            save_text(&mut conn, "s1", &"a".repeat(20_001), None)
                .unwrap_err()
                .code,
            "invalid_input"
        );
    }

    /// Test double of the speech recognizer (Law 03: tests only): fixed segments, records
    /// what it heard.
    /// (language, segments as (start, end, text)) or Err = the recognizer fails.
    type FakeOut = Result<(Option<&'static str>, Vec<(u32, u32, &'static str)>), bool>;

    struct FakeTranscriber {
        out: FakeOut,
        heard: usize,
    }

    impl Transcriber for FakeTranscriber {
        fn transcribe(
            &mut self,
            pcm16k: &[f32],
            language: Option<&str>,
            progress: &mut dyn FnMut(f32),
            cancel: &AtomicBool,
        ) -> Result<Vec<scoring_engine::Segment>, TranscribeError> {
            self.transcribe_detecting(pcm16k, language, progress, cancel)
                .map(|(_, s)| s)
        }

        fn transcribe_detecting(
            &mut self,
            pcm16k: &[f32],
            language: Option<&str>,
            progress: &mut dyn FnMut(f32),
            cancel: &AtomicBool,
        ) -> Result<(Option<String>, Vec<scoring_engine::Segment>), TranscribeError> {
            assert_eq!(language, None, "never a hint: the language is detected");
            self.heard = pcm16k.len();
            progress(1.0);
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(TranscribeError::Cancelled);
            }
            match &self.out {
                Ok((lang, segs)) => Ok((
                    lang.map(str::to_owned),
                    segs.iter()
                        .map(|&(s, e, t)| scoring_engine::Segment {
                            start_ms: s,
                            end_ms: e,
                            text: t.into(),
                        })
                        .collect(),
                )),
                Err(_) => Err(TranscribeError::Failed("boom".into())),
            }
        }
    }

    fn fake(lang: Option<&'static str>, segs: Vec<(u32, u32, &'static str)>) -> FakeTranscriber {
        FakeTranscriber {
            out: Ok((lang, segs)),
            heard: 0,
        }
    }

    /// Files in the folder (the database files aside): the voice never touches the disk.
    fn files(dir: &std::path::Path) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.starts_with("t.db"))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn lyrics_from_the_voice() {
        let (dir, conn) = db();
        let db = Mutex::new(conn);
        let before = files(dir.path());
        let voice = vec![0.1f32; 44_100 * 3]; // 3 s of "voice" at 44.1 kHz
        let mut t = fake(
            Some("pt"),
            vec![
                (900, 2_500, " primeira frase "),
                (3_000, 3_000, "vazia"),
                (3_100, 4_000, "♪ ... ♪"),
                (4_000, 6_200, "segunda frase"),
            ],
        );
        let got = recognize_and_store(
            &db,
            "s1",
            voice,
            &mut t,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap()
        .unwrap();
        assert!(
            (t.heard as i64 - 48_000).abs() <= 2,
            "resampled to 16 kHz: {}",
            t.heard
        );
        assert_eq!(
            got.lines,
            vec![
                line(900, 2_500, "primeira frase"),
                line(4_000, 6_200, "segunda frase")
            ],
            "buffer time = song time; empty and textless segments dropped"
        );
        assert_eq!(
            (got.source, got.status, got.active, got.language.as_deref()),
            (
                LyricsSource::Auto,
                LyricsStatus::Experimental,
                true,
                Some("pt")
            )
        );
        assert_eq!(got.source_ref.as_deref(), Some("Reconhecida da voz"));
        assert_eq!(
            files(dir.path()),
            before,
            "no audio file anywhere (ADR-0007 §4)"
        );

        // Another source exists: stored, but not active.
        put(
            &mut lock(&db),
            LyricsSource::Lrclib,
            LyricsStatus::Experimental,
        );
        let mut t = fake(None, vec![(0, 900, "outra")]);
        let again = recognize_and_store(
            &db,
            "s1",
            vec![0.0; 4410],
            &mut t,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap()
        .unwrap();
        assert!(!again.active && again.language.is_none());

        // Nothing recognized → None, nothing stored.
        let n = list(&lock(&db), "s1").unwrap().len();
        let mut t = fake(Some("en"), vec![(0, 500, "  ")]);
        assert!(
            recognize_and_store(
                &db,
                "s1",
                vec![0.0; 4410],
                &mut t,
                &mut |_| {},
                &AtomicBool::new(false)
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(list(&lock(&db), "s1").unwrap().len(), n);

        // Cancelled / failed → the codes of the contract.
        let cancel = AtomicBool::new(true);
        let mut t = fake(Some("pt"), vec![(0, 500, "x")]);
        let e = recognize_and_store(&db, "s1", vec![0.0; 4410], &mut t, &mut |_| {}, &cancel)
            .unwrap_err();
        assert_eq!(e.code, "cancelled");
        let mut t = FakeTranscriber {
            out: Err(true),
            heard: 0,
        };
        let e = recognize_and_store(
            &db,
            "s1",
            vec![0.0; 4410],
            &mut t,
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap_err();
        assert_eq!(e.code, "analysis_failed");
        assert_eq!(files(dir.path()), before);
    }

    #[test]
    fn a_hallucinated_loop_becomes_one_auto_line() {
        // QA A1: the same one-word segment ×16, every 2 s over music, between real lines.
        let (_dir, conn) = db();
        let db = Mutex::new(conn);
        let mut segs = vec![(0, 1_500, "E aí, tudo bem?")];
        segs.extend((1..=16).map(|k| (2_000 * k, 2_000 * k + 800, "Obrigado.")));
        segs.push((40_000, 41_500, "até amanhã"));
        let got = recognize_and_store(
            &db,
            "s1",
            vec![0.0; 4410],
            &mut fake(Some("pt"), segs),
            &mut |_| {},
            &AtomicBool::new(false),
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            got.lines,
            vec![
                line(0, 1_500, "E aí, tudo bem?"),
                line(2_000, 2_800, "Obrigado."),
                line(40_000, 41_500, "até amanhã"),
            ]
        );
    }

    /// T-018-16 with the real model: a synthetic sung /a/ at 44.1 kHz (no third-party audio)
    /// through resample → `speech::Recognizer` → store. MON_SPEECH_MODEL_DIR = folder with the
    /// pinned files (local names), ORT_DYLIB_PATH = onnxruntime.dll.
    #[test]
    #[ignore = "needs the speech model and ONNX Runtime"]
    fn real_lyrics_from_a_synthetic_voice() {
        use std::f64::consts::TAU;
        let dir = std::env::var_os("MON_SPEECH_MODEL_DIR").expect("MON_SPEECH_MODEL_DIR");
        let mut recognizer = speech::Recognizer::load(
            std::path::Path::new(&dir),
            &speech::known_speech_models()[0],
            crate::prepare::intra_threads(),
        )
        .expect("the speech model loads");
        let voice: Vec<f32> = (0..44_100 * 4)
            .map(|i| {
                let t = i as f64 / 44_100.0;
                let Some(f0) = [220.0, 247.0, 262.0].get(t as usize) else {
                    return 0.0;
                };
                let x: f64 = (1..=20)
                    .map(|k| {
                        let f = f0 * k as f64;
                        let formant = [
                            (700.0, 8.0, 130.0),
                            (1220.0, 6.0, 150.0),
                            (2600.0, 3.0, 250.0),
                        ]
                        .iter()
                        .map(|&(fc, a, bw): &(f64, f64, f64)| a * (-((f - fc) / bw).powi(2)).exp())
                        .sum::<f64>()
                            + 1.0;
                        formant / k as f64 * (TAU * f * t).sin()
                    })
                    .sum();
                (0.02 * x) as f32
            })
            .collect();
        let (tmp, conn) = db();
        let before = files(tmp.path());
        let db = Mutex::new(conn);
        let started = std::time::Instant::now();
        let mut last = 0.0;
        let got = recognize_and_store(
            &db,
            "s1",
            voice,
            &mut recognizer,
            &mut |f| last = f,
            &AtomicBool::new(false),
        )
        .expect("recognizes");
        eprintln!(
            "real auto lyrics: {:.1} s, progress {last}, got {got:?}",
            started.elapsed().as_secs_f64()
        );
        if let Some(l) = &got {
            assert_eq!(
                (l.source, l.status),
                (LyricsSource::Auto, LyricsStatus::Experimental)
            );
            assert!(l.language.is_some(), "detected language recorded");
            assert!(l.lines.iter().all(|x| x.end_ms <= 4_000 + 1_000));
        }
        assert_eq!(files(tmp.path()), before, "no audio file");
    }

    #[test]
    fn words_and_similarity() {
        assert_eq!(
            words("Coração, NÃO! d'água — 2x"),
            vec!["coracao", "nao", "dagua", "2x"]
        );
        assert!(similarity("cedo", "cedinho") < WORD_MATCH);
        assert!(similarity("manha", "manha") == 1.0);
        assert!(similarity("andar", "andara") >= WORD_MATCH);
        assert_eq!(vowels("ritmo"), 2);
        assert_eq!(vowels("--"), 1);
    }
}
