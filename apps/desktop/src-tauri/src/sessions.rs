//! Participants, game sessions, rounds and leaderboards (SPEC-007 T-007-02, SPEC-008 T-008-02),
//! and the history of karaoke queue sessions with their night scoreboard (SPEC-016 T-016-05).
//! Ranking rules live in `crates/game`; this module only loads/stores.

use std::collections::HashSet;

use game::{CompatKey, GameMode, PerformanceRecord, RoundOrder, Standing};
use rusqlite::{Connection, OptionalExtension};
use scoring_engine::LyricsMode;
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::commands::AppState;
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{self, lock};
use crate::settings::{self, Difficulty};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Participant {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    pub id: i64,
    pub position: i64,
    pub song_id: String,
    pub participant_id: Option<i64>,
    pub status: String,
    /// Score of the latest competitive performance of this round; in a queue session, of the
    /// latest scored performance, competitive or not (SPEC-016 R6).
    pub score: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_rounds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_score: Option<f32>,
    pub difficulty: Difficulty,
    /// < 2^53 so it survives a JS number.
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSession {
    pub id: i64,
    /// `GameMode` in snake_case, or `"queue"` (created by `queue::queue_state` only).
    pub mode: String,
    pub name: Option<String>,
    pub status: String,
    pub config: SessionConfig,
    pub started_ms: i64,
    pub completed_ms: Option<i64>,
    pub rounds: Vec<Round>,
    pub standings: Vec<Standing>,
    /// Duel only, once both rounds are completed (T-008-05).
    pub duel: Option<DuelResult>,
    /// Queue sessions only (SPEC-016 R6).
    pub scoreboard: Option<Vec<NightScoreRow>>,
}

/// `game::NightScore` with the participant's name; mirrors `NightScore` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightScoreRow {
    pub rank: u32,
    pub participant_id: i64,
    pub name: String,
    pub best: f32,
    pub runs: u32,
}

/// Mirrors `DuelResult` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DuelResult {
    /// `winner` = participant id; `None` = draw.
    Result { winner: Option<i64>, margin: f32 },
    /// The two performances have different CompatKeys (pt-BR message).
    Incompatible { message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrderArg {
    Manual,
    Shuffle,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateSession {
    pub mode: GameMode,
    pub name: Option<String>,
    pub participant_ids: Vec<i64>,
    pub song_ids: Vec<String>,
    pub order: OrderArg,
    pub min_rounds: Option<u32>,
    pub target_score: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoundStatusArg {
    Pending,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardRow {
    pub rank: u32,
    pub participant_name: String,
    pub score: f32,
    pub created_ms: i64,
    pub performance_id: i64,
}

const ANONYMOUS: &str = "Anônimo";
pub const MAX_NAME: usize = 40;
pub const QUEUE_MODE: &str = "queue";
const MAX_SESSION_SONGS: usize = 100;
const MAX_SESSION_PARTICIPANTS: usize = 20;

fn mode_str(m: GameMode) -> &'static str {
    match m {
        GameMode::Solo => "solo",
        GameMode::Party => "party",
        GameMode::Duel => "duel",
        GameMode::Challenge => "challenge",
    }
}

pub fn require_participant(conn: &Connection, id: i64) -> AppResult<()> {
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM participants WHERE id = ?1)",
        [id],
        |r| r.get(0),
    )?;
    if exists {
        Ok(())
    } else {
        Err(AppError::new("not_found", "Participante não encontrado."))
    }
}

pub fn difficulty_str(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Normal => "normal",
        Difficulty::Hard => "hard",
    }
}

/// Invisible characters that let one name pass for another on the scoreboard (QA B2): bidi
/// embeddings/overrides/isolates, zero-width spaces/joiners/marks, word joiner, BOM.
fn is_format_char(c: char) -> bool {
    // Soft hyphen, combining grapheme joiner, Arabic letter mark, Mongolian vowel separator,
    // invisible math operators (T-018-05), plus the zero-width/bidi/BOM set (QA B2).
    matches!(c, '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// Combining diacritical marks (the blocks real names use).
fn is_combining(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}' | '\u{FE20}'..='\u{FE2F}')
}

/// A letter takes at most this many combining marks in a row (e.g. Vietnamese "ệ" decomposed).
const MAX_COMBINING_RUN: usize = 2;

/// Trimmed name, 1..=MAX_NAME characters, no control/format characters, short accent runs.
/// ponytail: no NFC (unicode-normalization is not a dependency); "é" and "e\u{301}" stay distinct.
pub fn clean_name(name: &str, what: &str) -> AppResult<String> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME {
        return Err(AppError::invalid_input(format!(
            "O nome {what} deve ter entre 1 e {MAX_NAME} caracteres."
        )));
    }
    let mut run = 0;
    let bad = n.chars().any(|c| {
        run = if is_combining(c) { run + 1 } else { 0 };
        c.is_control() || is_format_char(c) || run > MAX_COMBINING_RUN
    });
    if bad {
        return Err(AppError::invalid_input(
            "O nome tem caracteres não permitidos.",
        ));
    }
    Ok(n.to_owned())
}

/// Participant with this name, ignoring case in any script: the column's NOCASE folds ASCII
/// only, so "érica" and "ÉRICA" were two people (QA B3).
/// ponytail: full scan of a table with one row per singer; an index on a folded column if it grows.
pub fn find_participant(conn: &Connection, name: &str) -> AppResult<Option<i64>> {
    let key = name.to_lowercase();
    let mut stmt = conn.prepare("SELECT id, name FROM participants")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        if r.get::<_, String>(1)?.to_lowercase() == key {
            return Ok(Some(r.get(0)?));
        }
    }
    Ok(None)
}

// ---------- Participants ----------

pub fn list_participants(conn: &Connection) -> AppResult<Vec<Participant>> {
    let mut stmt =
        conn.prepare("SELECT id, name FROM participants ORDER BY name COLLATE NOCASE, id")?;
    let rows = stmt
        .query_map([], |r| {
            Ok(Participant {
                id: r.get(0)?,
                name: r.get(1)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn create_participant(conn: &Connection, name: &str) -> AppResult<Participant> {
    let name = clean_name(name, "do participante")?;
    if find_participant(conn, &name)?.is_some() {
        return Err(AppError::new(
            "participant_exists",
            format!("Já existe um participante chamado \"{name}\"."),
        ));
    }
    conn.execute(
        "INSERT INTO participants (name, created_ms) VALUES (?1, ?2)",
        (&name, now_ms()),
    )?;
    Ok(Participant {
        id: conn.last_insert_rowid(),
        name,
    })
}

// ---------- Sessions ----------

fn active_ref_status(conn: &Connection, song_id: &str) -> AppResult<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT status FROM melody_references WHERE song_id = ?1 AND active = 1",
            [song_id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn create_session(conn: &mut Connection, args: CreateSession) -> AppResult<GameSession> {
    let n_p = args.participant_ids.len();
    let n_s = args.song_ids.len();
    let rule = |ok: bool, msg: &str| {
        if ok {
            Ok(())
        } else {
            Err(AppError::invalid_input(msg))
        }
    };
    match args.mode {
        GameMode::Solo => rule(
            n_s == 1 && n_p <= 1,
            "O modo solo usa 1 música e no máximo 1 participante.",
        )?,
        GameMode::Party => rule(
            n_s >= 1 && n_p >= 2,
            "A festa precisa de pelo menos 2 participantes e 1 música.",
        )?,
        GameMode::Duel => rule(
            n_s == 1 && n_p == 2,
            "O duelo usa exatamente 2 participantes e 1 música.",
        )?,
        GameMode::Challenge => rule(
            n_s >= 1 && n_p <= 1,
            "O desafio precisa de pelo menos 1 música e no máximo 1 participante.",
        )?,
    }
    rule(
        n_s <= MAX_SESSION_SONGS && n_p <= MAX_SESSION_PARTICIPANTS,
        "Sessão grande demais.",
    )?;
    let unique: HashSet<_> = args.participant_ids.iter().collect();
    rule(unique.len() == n_p, "Participante repetido na sessão.")?;
    for &pid in &args.participant_ids {
        require_participant(conn, pid)?;
    }
    for song_id in &args.song_ids {
        let song = library::get_available_song(conn, song_id)?;
        // Competitive modes need a validated reference (SPEC-008).
        if args.mode != GameMode::Solo
            && active_ref_status(conn, song_id)?.as_deref() != Some("validated")
        {
            return Err(AppError::new(
                "reference_not_validated",
                format!(
                    "\"{}\" ainda não tem referência melódica validada; ela é necessária para pontuação competitiva.",
                    song.title
                ),
            ));
        }
    }
    let name = match args
        .name
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
    {
        Some(n) => Some(clean_name(n, "da sessão")?),
        None => None,
    };
    if let Some(t) = args.target_score
        && !(0.0..=100.0).contains(&t)
    {
        return Err(AppError::invalid_input("A meta deve estar entre 0 e 100."));
    }
    if args.mode == GameMode::Challenge && args.target_score.is_none() {
        return Err(AppError::invalid_input(
            "O desafio precisa de uma meta de pontuação.",
        ));
    }
    if args.min_rounds == Some(0) {
        return Err(AppError::invalid_input(
            "O mínimo de rodadas deve ser pelo menos 1.",
        ));
    }

    let seed = (now_ms() as u64) & ((1 << 53) - 1);
    let order = match args.order {
        OrderArg::Manual => RoundOrder::Manual,
        OrderArg::Shuffle => RoundOrder::Shuffled,
    };
    let plan: Vec<(Option<i64>, String)> = if args.participant_ids.is_empty() {
        // Anonymous solo/challenge: one round per song.
        args.song_ids.iter().map(|s| (None, s.clone())).collect()
    } else {
        game::plan_rounds(&args.participant_ids, &args.song_ids, order, seed)
            .into_iter()
            .map(|(p, s)| (Some(p), s))
            .collect()
    };
    let min_rounds = match args.mode {
        // Default = fewest rounds assigned to any participant (SPEC-008).
        GameMode::Party => Some(args.min_rounds.unwrap_or_else(|| {
            args.participant_ids
                .iter()
                .map(|p| plan.iter().filter(|(q, _)| *q == Some(*p)).count() as u32)
                .min()
                .unwrap_or(1)
        })),
        _ => None,
    };
    let config = SessionConfig {
        min_rounds,
        target_score: args.target_score,
        difficulty: settings::load(conn)?.difficulty,
        seed,
    };

    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO game_sessions (mode, name, status, config_json, started_ms) VALUES (?1, ?2, 'active', ?3, ?4)",
        (mode_str(args.mode), &name, serde_json::to_string(&config)?, now_ms()),
    )?;
    let id = tx.last_insert_rowid();
    for (i, (pid, song)) in plan.iter().enumerate() {
        tx.execute(
            "INSERT INTO rounds (session_id, position, song_id, participant_id, status) VALUES (?1, ?2, ?3, ?4, 'pending')",
            (id, i as i64 + 1, song, pid),
        )?;
    }
    tx.commit()?;
    get_session(conn, id)
}

pub fn get_session(conn: &Connection, id: i64) -> AppResult<GameSession> {
    let (mode, name, status, config_json, started_ms, completed_ms): (String, Option<String>, String, String, i64, Option<i64>) = conn
        .query_row(
            "SELECT mode, name, status, config_json, started_ms, completed_ms FROM game_sessions WHERE id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::new("not_found", "Sessão não encontrada."))?;
    let config: SessionConfig = serde_json::from_str(&config_json)?;
    let queue = mode == QUEUE_MODE;

    let mut stmt = conn.prepare(
        "SELECT r.id, r.position, r.song_id, r.participant_id, r.status,
                (SELECT p.score FROM performances p WHERE p.round_id = r.id AND (p.competitive = 1 OR ?2)
                 ORDER BY p.id DESC LIMIT 1)
         FROM rounds r WHERE r.session_id = ?1 ORDER BY r.position",
    )?;
    let rounds: Vec<Round> = stmt
        .query_map((id, queue), |r| {
            Ok(Round {
                id: r.get(0)?,
                position: r.get(1)?,
                song_id: r.get(2)?,
                participant_id: r.get(3)?,
                status: r.get(4)?,
                score: r.get::<_, Option<f64>>(5)?.map(|s| s as f32),
            })
        })?
        .collect::<Result<_, _>>()?;

    // One record per completed round (its latest competitive performance).
    let records: Vec<PerformanceRecord> = rounds
        .iter()
        .filter(|r| r.status == "completed")
        .filter_map(|r| {
            Some(PerformanceRecord {
                participant_id: r.participant_id,
                song_id: r.song_id.clone(),
                score: r.score?,
                // Standings don't compare keys; every round of a session shares its rules.
                compat: CompatKey::default(),
                created_ms: 0,
            })
        })
        .collect();
    // A queue session ranks by its night scoreboard, not by party standings.
    let mut standings = if queue {
        Vec::new()
    } else {
        game::party_standings(&records, config.min_rounds.unwrap_or(1))
    };
    // Participants with no completed round yet are shown last, ineligible.
    let mut seen: HashSet<i64> = standings.iter().map(|s| s.participant_id).collect();
    for pid in rounds.iter().filter_map(|r| r.participant_id) {
        if !queue && seen.insert(pid) {
            standings.push(Standing {
                participant_id: pid,
                total: 0.0,
                average: 0.0,
                rounds: 0,
                eligible: false,
                rank: standings.len() as u32 + 1,
            });
        }
    }

    let duel = match mode.as_str() {
        "duel" => duel_result(conn, &rounds)?,
        _ => None,
    };
    let scoreboard = if queue {
        Some(night_scoreboard(conn, id)?)
    } else {
        None
    };
    Ok(GameSession {
        id,
        mode,
        name,
        status,
        config,
        started_ms,
        completed_ms,
        rounds,
        standings,
        duel,
        scoreboard,
    })
}

/// Night scoreboard of a session: every scored performance of its rounds, competitive or not,
/// except rounds the host skipped (QA I3). SPEC-016 R6; ranking rules in `game::night_scoreboard`.
pub fn night_scoreboard(conn: &Connection, session_id: i64) -> AppResult<Vec<NightScoreRow>> {
    let mut stmt = conn.prepare(
        "SELECT p.participant_id, pa.name, p.score, p.created_ms FROM performances p
         JOIN rounds r ON r.id = p.round_id
         JOIN participants pa ON pa.id = p.participant_id
         WHERE r.session_id = ?1 AND r.status != 'skipped'
         ORDER BY p.created_ms, p.id",
    )?;
    let mut names: Vec<(i64, String)> = Vec::new();
    let records: Vec<PerformanceRecord> = stmt
        .query_map([session_id], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })?
        .map(|row| {
            let (pid, name, score, created_ms) = row?;
            if !names.iter().any(|(id, _)| *id == pid) {
                names.push((pid, name));
            }
            Ok(PerformanceRecord {
                participant_id: Some(pid),
                song_id: String::new(),
                score: score as f32,
                // The night scoreboard does not compare keys (competitive or not).
                compat: CompatKey::default(),
                created_ms,
            })
        })
        .collect::<Result<_, rusqlite::Error>>()?;
    Ok(game::night_scoreboard(&records)
        .into_iter()
        .map(|s| NightScoreRow {
            rank: s.rank,
            participant_id: s.participant_id,
            name: names
                .iter()
                .find(|(id, _)| *id == s.participant_id)
                .map(|(_, n)| n.clone())
                .unwrap_or_default(),
            best: s.best,
            runs: s.runs,
        })
        .collect())
}

/// Compares the latest competitive performance of each duel round (game::duel_outcome).
fn duel_result(conn: &Connection, rounds: &[Round]) -> AppResult<Option<DuelResult>> {
    if rounds.len() != 2 || rounds.iter().any(|r| r.status != "completed") {
        return Ok(None);
    }
    let mut records = Vec::with_capacity(2);
    for round in rounds {
        let record = conn
            .query_row(
                "SELECT participant_id, song_id, score, reference_id, reference_revision,
                        algorithm_version, difficulty, created_ms,
                        lyrics_mode, lyrics_id, lyrics_revision, lyrics_algorithm_version
                 FROM performances WHERE round_id = ?1 AND competitive = 1
                 ORDER BY id DESC LIMIT 1",
                [round.id],
                |r| {
                    Ok(PerformanceRecord {
                        participant_id: r.get(0)?,
                        song_id: r.get(1)?,
                        score: r.get::<_, f64>(2)? as f32,
                        compat: CompatKey {
                            reference_id: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                            reference_revision: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                            algorithm_version: r.get(5)?,
                            difficulty: r.get(6)?,
                            lyrics_mode: r.get(8)?,
                            lyrics: lyrics_key(r.get(9)?, r.get(10)?, r.get(11)?),
                        },
                        created_ms: r.get(7)?,
                    })
                },
            )
            .optional()?;
        let Some(record) = record else {
            return Ok(None);
        };
        records.push(record);
    }
    Ok(Some(match game::duel_outcome(&records[0], &records[1]) {
        Ok(o) => DuelResult::Result {
            winner: o.winner,
            margin: o.margin,
        },
        Err(e) => DuelResult::Incompatible {
            message: e.to_string(),
        },
    }))
}

/// History, newest first. A queue session without rounds is left out: `get_queue` creates
/// the next one as soon as the Fila screen opens, before anyone sings.
pub fn list_sessions(conn: &Connection) -> AppResult<Vec<GameSession>> {
    let ids: Vec<i64> = conn
        .prepare(
            "SELECT id FROM game_sessions g
             WHERE g.mode <> ?1 OR EXISTS (SELECT 1 FROM rounds r WHERE r.session_id = g.id)
             ORDER BY started_ms DESC, id DESC",
        )?
        .query_map([QUEUE_MODE], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    ids.into_iter().map(|id| get_session(conn, id)).collect()
}

pub fn require_active(conn: &Connection, session_id: i64) -> AppResult<()> {
    let status: Option<String> = conn
        .query_row(
            "SELECT status FROM game_sessions WHERE id = ?1",
            [session_id],
            |r| r.get(0),
        )
        .optional()?;
    match status.as_deref() {
        None => Err(AppError::new("not_found", "Sessão não encontrada.")),
        Some("active") => Ok(()),
        Some(_) => Err(AppError::invalid_input("Esta sessão já foi encerrada.")),
    }
}

pub fn set_round_status(
    conn: &Connection,
    round_id: i64,
    status: RoundStatusArg,
) -> AppResult<GameSession> {
    let (session_id, current): (i64, String) = conn
        .query_row(
            "SELECT session_id, status FROM rounds WHERE id = ?1",
            [round_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::new("not_found", "Rodada não encontrada."))?;
    require_active(conn, session_id)?;
    if current == "completed" {
        return Err(AppError::invalid_input("Esta rodada já foi concluída."));
    }
    let s = match status {
        RoundStatusArg::Pending => "pending",
        RoundStatusArg::Skipped => "skipped",
    };
    conn.execute("UPDATE rounds SET status = ?2 WHERE id = ?1", (round_id, s))?;
    get_session(conn, session_id)
}

pub fn complete_session(conn: &Connection, id: i64) -> AppResult<GameSession> {
    require_active(conn, id)?;
    conn.execute(
        "UPDATE game_sessions SET status = 'completed', completed_ms = ?2 WHERE id = ?1",
        (id, now_ms()),
    )?;
    get_session(conn, id)
}

// ---------- Leaderboards ----------

/// (lyrics id, revision, lyrics algorithm version) of a stored lyrics run; `None` = pitch only.
fn lyrics_key(
    id: Option<i64>,
    revision: Option<i64>,
    version: Option<u32>,
) -> Option<(i64, i64, u32)> {
    Some((id?, revision?, version?))
}

/// Compatibility key of the song's active reference for `difficulty` and `lyrics_mode`
/// (lyrics modes: + active lyrics revision + `LYRICS_ALGORITHM_VERSION`, SPEC-018 R9);
/// `None` without reference (or, for a lyrics mode, without active lyrics).
pub fn current_compat(
    conn: &Connection,
    song_id: &str,
    difficulty: &str,
    lyrics_mode: LyricsMode,
) -> AppResult<Option<CompatKey>> {
    let lyrics = if lyrics_mode == LyricsMode::Off {
        None
    } else {
        let active = conn
            .query_row(
                "SELECT id, revision FROM song_lyrics WHERE song_id = ?1 AND active = 1",
                [song_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        scoring_engine::LYRICS_ALGORITHM_VERSION,
                    ))
                },
            )
            .optional()?;
        if active.is_none() {
            return Ok(None);
        }
        active
    };
    Ok(conn
        .query_row(
            "SELECT id, revision FROM melody_references WHERE song_id = ?1 AND active = 1",
            [song_id],
            |r| {
                Ok(CompatKey {
                    reference_id: r.get(0)?,
                    reference_revision: r.get(1)?,
                    algorithm_version: scoring_engine::ALGORITHM_VERSION,
                    difficulty: difficulty.to_owned(),
                    lyrics_mode: lyrics_mode.as_str().to_owned(),
                    lyrics,
                })
            },
        )
        .optional()?)
}

/// Competitive performances of a song under `compat`, with ids and participant names.
pub fn competitive_records(
    conn: &Connection,
    song_id: &str,
    compat: &CompatKey,
) -> AppResult<Vec<(i64, Option<String>, PerformanceRecord)>> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.participant_id, pa.name, p.score, p.created_ms FROM performances p
         LEFT JOIN participants pa ON pa.id = p.participant_id
         WHERE p.song_id = ?1 AND p.competitive = 1 AND p.reference_id = ?2 AND p.reference_revision = ?3
           AND p.algorithm_version = ?4 AND p.difficulty = ?5 AND p.lyrics_mode = ?6
           AND p.lyrics_id IS ?7 AND p.lyrics_revision IS ?8 AND p.lyrics_algorithm_version IS ?9
         ORDER BY p.created_ms, p.id",
    )?;
    let lyrics = compat.lyrics;
    let rows = stmt
        .query_map(
            rusqlite::params![
                song_id,
                compat.reference_id,
                compat.reference_revision,
                compat.algorithm_version,
                &compat.difficulty,
                &compat.lyrics_mode,
                lyrics.map(|l| l.0),
                lyrics.map(|l| l.1),
                lyrics.map(|l| l.2),
            ],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(2)?,
                    PerformanceRecord {
                        participant_id: r.get(1)?,
                        song_id: song_id.to_owned(),
                        score: r.get::<_, f64>(3)? as f32,
                        compat: compat.clone(),
                        created_ms: r.get(4)?,
                    },
                ))
            },
        )?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

pub fn leaderboard(
    conn: &Connection,
    song_id: &str,
    difficulty: Difficulty,
    lyrics_mode: LyricsMode,
) -> AppResult<Vec<LeaderboardRow>> {
    let Some(compat) = current_compat(conn, song_id, difficulty_str(difficulty), lyrics_mode)?
    else {
        return Ok(Vec::new());
    };
    let rows = competitive_records(conn, song_id, &compat)?;
    let records: Vec<PerformanceRecord> = rows.iter().map(|(_, _, r)| r.clone()).collect();
    // game::LeaderboardRow has no performance id: match each ranked row back to an unused
    // record with the same (participant, score, time). Identical tuples are interchangeable.
    let mut used = vec![false; rows.len()];
    Ok(game::leaderboard(&records, &compat)
        .into_iter()
        .filter_map(|row| {
            let i = rows.iter().enumerate().position(|(i, (_, _, r))| {
                !used[i]
                    && r.participant_id == row.participant_id
                    && r.score == row.score
                    && r.created_ms == row.created_ms
            })?;
            used[i] = true;
            let (perf_id, name, _) = &rows[i];
            Some(LeaderboardRow {
                rank: row.position,
                participant_name: name.clone().unwrap_or_else(|| ANONYMOUS.to_owned()),
                score: row.score,
                created_ms: row.created_ms,
                performance_id: *perf_id,
            })
        })
        .collect())
}

// ---------- Performance history (SPEC-007 R6, T-007-04) ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceRow {
    pub performance_id: i64,
    pub song_id: String,
    pub song_title: String,
    pub participant_name: Option<String>,
    pub score: f32,
    pub competitive: bool,
    pub algorithm_version: u32,
    pub reference_revision: i64,
    pub difficulty: String,
    pub lyrics_mode: LyricsMode,
    pub created_ms: i64,
    /// Same CompatKey as the song has today (active reference + revision + current
    /// algorithm; lyrics modes also the active lyrics revision + lyrics algorithm);
    /// `false` = "versão anterior".
    pub is_current_key: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ListPerformances {
    pub song_id: Option<String>,
    pub participant_id: Option<i64>,
    pub limit: u32,
}

const MAX_HISTORY: u32 = 500;

/// Newest first; competitive and training; songs whose file vanished stay (history).
pub fn list_performances(
    conn: &Connection,
    args: &ListPerformances,
) -> AppResult<Vec<PerformanceRow>> {
    if !(1..=MAX_HISTORY).contains(&args.limit) {
        return Err(AppError::invalid_input(format!(
            "O limite deve estar entre 1 e {MAX_HISTORY}."
        )));
    }
    let mut stmt = conn.prepare(
        "SELECT p.id, p.song_id, s.title, pa.name, p.score, p.competitive, p.algorithm_version,
                COALESCE(p.reference_revision, 0), p.difficulty, p.created_ms,
                r.id IS NOT NULL AND r.id = p.reference_id AND r.revision = p.reference_revision
                    AND p.algorithm_version = ?3
                    AND (p.lyrics_mode = 'off' OR (l.id IS NOT NULL AND l.id = p.lyrics_id
                         AND l.revision = p.lyrics_revision AND p.lyrics_algorithm_version = ?5)),
                p.lyrics_mode
         FROM performances p
         JOIN songs s ON s.id = p.song_id
         LEFT JOIN participants pa ON pa.id = p.participant_id
         LEFT JOIN melody_references r ON r.song_id = p.song_id AND r.active = 1
         LEFT JOIN song_lyrics l ON l.song_id = p.song_id AND l.active = 1
         WHERE (?1 IS NULL OR p.song_id = ?1) AND (?2 IS NULL OR p.participant_id = ?2)
         ORDER BY p.created_ms DESC, p.id DESC
         LIMIT ?4",
    )?;
    let rows = stmt
        .query_map(
            (
                &args.song_id,
                args.participant_id,
                scoring_engine::ALGORITHM_VERSION,
                args.limit,
                scoring_engine::LYRICS_ALGORITHM_VERSION,
            ),
            |r| {
                Ok(PerformanceRow {
                    performance_id: r.get(0)?,
                    song_id: r.get(1)?,
                    song_title: r.get(2)?,
                    participant_name: r.get(3)?,
                    score: r.get::<_, f64>(4)? as f32,
                    competitive: r.get(5)?,
                    algorithm_version: r.get(6)?,
                    reference_revision: r.get(7)?,
                    difficulty: r.get(8)?,
                    created_ms: r.get(9)?,
                    is_current_key: r.get(10)?,
                    lyrics_mode: match r.get::<_, String>(11)?.as_str() {
                        "gate" => LyricsMode::Gate,
                        "combined" => LyricsMode::Combined,
                        _ => LyricsMode::Off,
                    },
                })
            },
        )?
        .collect::<Result<_, _>>()?;
    Ok(rows)
}

/// Tauri commands; names match ipc.ts.
pub mod cmd {
    use super::*;

    #[tauri::command]
    pub async fn list_participants(state: State<'_, AppState>) -> AppResult<Vec<Participant>> {
        super::list_participants(&lock(state.db()?))
    }

    #[tauri::command]
    pub async fn create_participant(
        state: State<'_, AppState>,
        name: String,
    ) -> AppResult<Participant> {
        super::create_participant(&lock(state.db()?), &name)
    }

    #[tauri::command]
    pub async fn create_session(
        state: State<'_, AppState>,
        args: CreateSession,
    ) -> AppResult<GameSession> {
        super::create_session(&mut lock(state.db()?), args)
    }

    #[tauri::command]
    pub async fn get_session(state: State<'_, AppState>, id: i64) -> AppResult<GameSession> {
        super::get_session(&lock(state.db()?), id)
    }

    #[tauri::command]
    pub async fn list_sessions(state: State<'_, AppState>) -> AppResult<Vec<GameSession>> {
        super::list_sessions(&lock(state.db()?))
    }

    #[tauri::command]
    pub async fn set_round_status(
        state: State<'_, AppState>,
        round_id: i64,
        status: RoundStatusArg,
    ) -> AppResult<GameSession> {
        super::set_round_status(&lock(state.db()?), round_id, status)
    }

    #[tauri::command]
    pub async fn complete_session(state: State<'_, AppState>, id: i64) -> AppResult<GameSession> {
        super::complete_session(&lock(state.db()?), id)
    }

    #[tauri::command]
    pub async fn get_leaderboard(
        state: State<'_, AppState>,
        song_id: String,
        difficulty: Difficulty,
        lyrics_mode: Option<LyricsMode>,
    ) -> AppResult<Vec<LeaderboardRow>> {
        super::leaderboard(
            &lock(state.db()?),
            &song_id,
            difficulty,
            lyrics_mode.unwrap_or_default(),
        )
    }

    #[tauri::command]
    pub async fn list_performances(
        state: State<'_, AppState>,
        args: ListPerformances,
    ) -> AppResult<Vec<PerformanceRow>> {
        super::list_performances(&lock(state.db()?), &args)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Env {
        _dir: tempfile::TempDir,
        conn: Connection,
    }

    fn env() -> Env {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        for (song, status) in [
            ("s1", Some("validated")),
            ("s2", Some("validated")),
            ("s3", Some("experimental")),
            ("s4", None),
        ] {
            conn.execute(
                "INSERT INTO songs (id, path, file_name, title, extension, size_bytes, modified_ms, added_ms, updated_ms)
                 VALUES (?1, ?2, ?3, ?1, 'mp4', 1, 1, 1, 1)",
                (song, format!("C:/v/{song}.mp4"), format!("{song}.mp4")),
            )
            .unwrap();
            if let Some(st) = status {
                conn.execute(
                    "INSERT INTO melody_references (song_id, source, format_version, status, notes_json, created_ms, updated_ms)
                     VALUES (?1, 'json', 1, ?2, '{}', 1, 1)",
                    (song, st),
                )
                .unwrap();
            }
        }
        Env { _dir: dir, conn }
    }

    fn args(mode: GameMode, participants: &[i64], songs: &[&str]) -> CreateSession {
        CreateSession {
            mode,
            name: Some(" Festa ".into()),
            participant_ids: participants.to_vec(),
            song_ids: songs.iter().map(|s| s.to_string()).collect(),
            order: OrderArg::Manual,
            min_rounds: None,
            target_score: None,
        }
    }

    /// Simulates finish_performance: competitive performance + round completed.
    fn sing(conn: &Connection, round: &Round, score: f64) {
        sing_with(conn, round, score, true, scoring_engine::ALGORITHM_VERSION);
    }

    fn sing_with(conn: &Connection, round: &Round, score: f64, competitive: bool, version: u32) {
        let (ref_id, rev): (i64, i64) = conn
            .query_row(
                "SELECT id, revision FROM melody_references WHERE song_id = ?1 AND active = 1",
                [&round.song_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        conn.execute(
            "INSERT INTO performances (round_id, song_id, participant_id, reference_id, reference_revision, algorithm_version,
             difficulty, competitive, score, metrics_json, capture_json, created_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'normal', ?7, ?8, '{}', '{}', ?9)",
            (round.id, &round.song_id, round.participant_id, ref_id, rev, version, competitive, score, now_ms()),
        )
        .unwrap();
        conn.execute(
            "UPDATE rounds SET status = 'completed' WHERE id = ?1",
            [round.id],
        )
        .unwrap();
    }

    #[test]
    fn performance_history_filters_and_flags_old_keys() {
        let mut e = env();
        let ana = create_participant(&e.conn, "Ana").unwrap().id;
        let hist = |e: &Env, song: Option<&str>, participant: Option<i64>, limit: u32| {
            list_performances(
                &e.conn,
                &ListPerformances {
                    song_id: song.map(str::to_owned),
                    participant_id: participant,
                    limit,
                },
            )
        };
        let s1 = create_session(&mut e.conn, args(GameMode::Solo, &[ana], &["s1"])).unwrap();
        sing(&e.conn, &s1.rounds[0], 70.0);
        let anon = create_session(&mut e.conn, args(GameMode::Solo, &[], &["s1"])).unwrap();
        sing(&e.conn, &anon.rounds[0], 85.0);
        let s2 = create_session(&mut e.conn, args(GameMode::Solo, &[ana], &["s2"])).unwrap();
        sing(&e.conn, &s2.rounds[0], 60.0);

        let all = hist(&e, None, None, 50).unwrap();
        let view: Vec<_> = all
            .iter()
            .map(|r| (r.song_id.as_str(), r.participant_name.as_deref(), r.score))
            .collect();
        assert_eq!(
            view,
            [
                ("s2", Some("Ana"), 60.0),
                ("s1", None, 85.0),
                ("s1", Some("Ana"), 70.0)
            ],
            "newest first"
        );
        assert!(
            all.iter()
                .all(|r| r.is_current_key && r.competitive && r.reference_revision == 1)
        );
        assert_eq!(all[0].song_title, "s2");
        assert_eq!(hist(&e, Some("s1"), None, 50).unwrap().len(), 2);
        assert_eq!(hist(&e, None, Some(ana), 50).unwrap().len(), 2);
        assert_eq!(hist(&e, Some("s1"), Some(ana), 50).unwrap().len(), 1);
        assert_eq!(hist(&e, None, None, 1).unwrap()[0].song_id, "s2");
        assert!(hist(&e, Some("nope"), None, 50).unwrap().is_empty());

        // New reference revision → s1 rows become "versão anterior"; s2 untouched.
        e.conn
            .execute(
                "UPDATE melody_references SET revision = 2 WHERE song_id = 's1'",
                [],
            )
            .unwrap();
        let all = hist(&e, None, None, 50).unwrap();
        let current: Vec<_> = all
            .iter()
            .map(|r| (r.song_id.as_str(), r.is_current_key))
            .collect();
        assert_eq!(current, [("s2", true), ("s1", false), ("s1", false)]);
        // Song file gone: history stays.
        e.conn
            .execute("UPDATE songs SET available = 0 WHERE id = 's2'", [])
            .unwrap();
        assert_eq!(hist(&e, Some("s2"), None, 50).unwrap().len(), 1);

        for bad in [0, 501] {
            assert_eq!(hist(&e, None, None, bad).unwrap_err().code, "invalid_input");
        }
    }

    #[test]
    fn duel_result_same_key_and_incompatible() {
        let mut e = env();
        let a = create_participant(&e.conn, "A").unwrap().id;
        let b = create_participant(&e.conn, "B").unwrap().id;
        let mut duel = |scores: (f64, f64), bump_between: bool| {
            let s = create_session(&mut e.conn, args(GameMode::Duel, &[a, b], &["s1"])).unwrap();
            assert_eq!(s.duel, None, "no result before singing");
            sing(&e.conn, &s.rounds[0], scores.0);
            assert_eq!(
                get_session(&e.conn, s.id).unwrap().duel,
                None,
                "one round left"
            );
            if bump_between {
                e.conn
                    .execute(
                        "UPDATE melody_references SET revision = revision + 1 WHERE song_id = 's1'",
                        [],
                    )
                    .unwrap();
            }
            sing(&e.conn, &s.rounds[1], scores.1);
            get_session(&e.conn, s.id).unwrap().duel
        };

        assert_eq!(
            duel((80.0, 70.0), false),
            Some(DuelResult::Result {
                winner: Some(a),
                margin: 10.0
            })
        );
        assert_eq!(
            duel((75.0, 75.0), false),
            Some(DuelResult::Result {
                winner: None,
                margin: 0.0
            }),
            "draw"
        );
        let Some(DuelResult::Incompatible { message }) = duel((90.0, 60.0), true) else {
            panic!("different revision must be incompatible");
        };
        assert!(message.contains("não são comparáveis"));

        let json = serde_json::to_value(DuelResult::Result {
            winner: None,
            margin: 0.0,
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "result", "winner": null, "margin": 0.0})
        );
        let json = serde_json::to_value(DuelResult::Incompatible {
            message: "x".into(),
        })
        .unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "incompatible", "message": "x"})
        );
    }

    /// T-022-22: a training run mixed into a round never replaces its competitive score, and a
    /// game resumed across the update (v5 scores, then v6) behaves as the CHANGELOG says: the
    /// duel has no winner, the party adds both.
    #[test]
    fn training_runs_and_games_across_the_update() {
        let mut e = env();
        let a = create_participant(&e.conn, "A").unwrap().id;
        let b = create_participant(&e.conn, "B").unwrap().id;
        let v6 = scoring_engine::ALGORITHM_VERSION;

        // Duel: A 80 then a training re-sing at 95; B 85 → B wins by 5.
        let s = create_session(&mut e.conn, args(GameMode::Duel, &[a, b], &["s1"])).unwrap();
        sing(&e.conn, &s.rounds[0], 80.0);
        sing_with(&e.conn, &s.rounds[0], 95.0, false, v6);
        sing(&e.conn, &s.rounds[1], 85.0);
        let g = get_session(&e.conn, s.id).unwrap();
        assert_eq!(
            g.duel,
            Some(DuelResult::Result {
                winner: Some(b),
                margin: 5.0
            })
        );
        assert_eq!(
            g.rounds[0].score,
            Some(80.0),
            "the round shows its competitive score"
        );

        // Duel across the update: A at v5, B at v6 → no winner.
        let s = create_session(&mut e.conn, args(GameMode::Duel, &[a, b], &["s1"])).unwrap();
        sing_with(&e.conn, &s.rounds[0], 80.0, true, v6 - 1);
        sing(&e.conn, &s.rounds[1], 70.0);
        let duel = get_session(&e.conn, s.id).unwrap().duel;
        assert!(
            matches!(duel, Some(DuelResult::Incompatible { .. })),
            "{duel:?}"
        );

        // Party across the update: both versions count (no key is compared in a party).
        let s = create_session(&mut e.conn, args(GameMode::Party, &[a, b], &["s1"])).unwrap();
        sing_with(&e.conn, &s.rounds[0], 70.0, true, v6 - 1);
        sing(&e.conn, &s.rounds[1], 75.0);
        sing_with(&e.conn, &s.rounds[1], 99.0, false, v6); // training: ignored
        let st = get_session(&e.conn, s.id).unwrap().standings;
        let got: Vec<_> = st
            .iter()
            .map(|x| (x.participant_id, x.total, x.rounds))
            .collect();
        assert_eq!(got, [(b, 75.0, 1), (a, 70.0, 1)]);
    }

    /// SPEC-016 R6: Ana 60 (training) and 80, Beto 70 → Ana 80 (2), Beto 70 (1); the queue
    /// session shows in the history with its scoreboard; the official ranking ignores training.
    #[test]
    fn queue_session_history_and_night_scoreboard() {
        let mut e = env();
        let ana = create_participant(&e.conn, "Ana").unwrap().id;
        let beto = create_participant(&e.conn, "Beto").unwrap().id;
        e.conn
            .execute(
                r#"INSERT INTO game_sessions (mode, status, config_json, started_ms)
                   VALUES ('queue', 'active', '{"difficulty":"normal","seed":0}', 1)"#,
                [],
            )
            .unwrap();
        let sid = e.conn.last_insert_rowid();
        // Opened by the Fila screen, nobody sang yet: not in the history.
        assert!(list_sessions(&e.conn).unwrap().is_empty());
        let run = |e: &Env, pos: i64, song: &str, pid: i64, competitive: bool, score: f64| {
            e.conn
                .execute(
                    "INSERT INTO rounds (session_id, position, song_id, participant_id, status) VALUES (?1, ?2, ?3, ?4, 'completed')",
                    (sid, pos, song, pid),
                )
                .unwrap();
            e.conn
                .execute(
                    "INSERT INTO performances (round_id, song_id, participant_id, reference_id, reference_revision, algorithm_version,
                     difficulty, competitive, score, metrics_json, capture_json, created_ms)
                     VALUES (?1, ?2, ?3, 1, 1, ?4, 'normal', ?5, ?6, '{}', '{}', ?7)",
                    (e.conn.last_insert_rowid(), song, pid, scoring_engine::ALGORITHM_VERSION, competitive, score, pos),
                )
                .unwrap();
        };
        run(&e, 1, "s3", ana, false, 60.0);
        run(&e, 2, "s3", beto, false, 70.0);
        run(&e, 3, "s1", ana, true, 80.0);

        let s = get_session(&e.conn, sid).unwrap();
        assert_eq!(s.mode, "queue");
        assert!(s.standings.is_empty() && s.duel.is_none());
        let board: Vec<_> = s
            .scoreboard
            .unwrap()
            .into_iter()
            .map(|r| (r.rank, r.name, r.best, r.runs))
            .collect();
        assert_eq!(
            board,
            [
                (1, "Ana".to_string(), 80.0, 2),
                (2, "Beto".to_string(), 70.0, 1)
            ]
        );
        let scores: Vec<_> = s.rounds.iter().map(|r| r.score).collect();
        assert_eq!(
            scores,
            [Some(60.0), Some(70.0), Some(80.0)],
            "training counts"
        );
        let listed = list_sessions(&e.conn).unwrap();
        assert_eq!((listed.len(), listed[0].mode.as_str()), (1, "queue"));
        // Other sessions: no scoreboard; the official ranking only has the competitive run.
        let solo = create_session(&mut e.conn, args(GameMode::Solo, &[], &["s4"])).unwrap();
        assert_eq!((solo.mode.as_str(), solo.scoreboard), ("solo", None));
        assert!(
            leaderboard(&e.conn, "s3", Difficulty::Normal, LyricsMode::Off)
                .unwrap()
                .is_empty()
        );
        // "queue" is not a mode create_session accepts.
        assert!(
            serde_json::from_value::<CreateSession>(serde_json::json!({
                "mode": "queue", "name": null, "participantIds": [], "songIds": ["s4"], "order": "manual"
            }))
            .is_err()
        );
    }

    #[test]
    fn participants_unique_case_insensitive() {
        let e = env();
        let a = create_participant(&e.conn, "  Ana ").unwrap();
        assert_eq!(a.name, "Ana");
        assert_eq!(
            create_participant(&e.conn, "ANA").unwrap_err().code,
            "participant_exists"
        );
        assert_eq!(
            create_participant(&e.conn, "   ").unwrap_err().code,
            "invalid_input"
        );
        create_participant(&e.conn, "bia").unwrap();
        let names: Vec<_> = list_participants(&e.conn)
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["Ana", "bia"]);
    }

    #[test]
    fn mode_rules() {
        let mut e = env();
        let a = create_participant(&e.conn, "A").unwrap().id;
        let b = create_participant(&e.conn, "B").unwrap().id;
        let err = |e: &mut Env, x: CreateSession| create_session(&mut e.conn, x).unwrap_err().code;
        assert_eq!(
            err(&mut e, args(GameMode::Party, &[a], &["s1"])),
            "invalid_input"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Party, &[a, a], &["s1"])),
            "invalid_input"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Duel, &[a, b], &["s1", "s2"])),
            "invalid_input"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Party, &[a, b], &["s3"])),
            "reference_not_validated"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Party, &[a, b], &["s4"])),
            "reference_not_validated"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Party, &[a, 999], &["s1"])),
            "not_found"
        );
        assert_eq!(
            err(&mut e, args(GameMode::Challenge, &[], &["s1"])),
            "invalid_input",
            "target required"
        );
        // Solo works without a reference and without a participant.
        let solo = create_session(&mut e.conn, args(GameMode::Solo, &[], &["s4"])).unwrap();
        assert_eq!(solo.rounds.len(), 1);
        assert_eq!(solo.rounds[0].participant_id, None);
        assert!(solo.standings.is_empty());
        let mut ch = args(GameMode::Challenge, &[], &["s1", "s2"]);
        ch.target_score = Some(70.0);
        let ch = create_session(&mut e.conn, ch).unwrap();
        assert_eq!((ch.rounds.len(), ch.config.target_score), (2, Some(70.0)));
    }

    #[test]
    fn party_standings_average_and_zero_round_participants() {
        let mut e = env();
        let a = create_participant(&e.conn, "A").unwrap().id;
        let b = create_participant(&e.conn, "B").unwrap().id;
        let c = create_participant(&e.conn, "C").unwrap().id;
        let s = create_session(
            &mut e.conn,
            args(GameMode::Party, &[a, b, c], &["s1", "s2"]),
        )
        .unwrap();
        assert_eq!(s.name.as_deref(), Some("Festa"));
        assert_eq!(s.rounds.len(), 3);
        assert_eq!(s.config.min_rounds, Some(1));
        assert_eq!(s.standings.len(), 3, "everyone listed before singing");
        assert!(s.standings.iter().all(|x| !x.eligible && x.rounds == 0));

        sing(&e.conn, &s.rounds[0], 80.0); // A
        sing(&e.conn, &s.rounds[1], 90.0); // B
        let s = get_session(&e.conn, s.id).unwrap();
        let order: Vec<_> = s
            .standings
            .iter()
            .map(|x| (x.participant_id, x.rank, x.eligible))
            .collect();
        assert_eq!(order, [(b, 1, true), (a, 2, true), (c, 3, false)]);
        assert_eq!(s.rounds[0].score, Some(80.0));

        let s = set_round_status(&e.conn, s.rounds[2].id, RoundStatusArg::Skipped).unwrap();
        assert_eq!(s.rounds[2].status, "skipped");
        assert_eq!(
            set_round_status(&e.conn, s.rounds[0].id, RoundStatusArg::Pending)
                .unwrap_err()
                .code,
            "invalid_input"
        );
        let done = complete_session(&e.conn, s.id).unwrap();
        assert_eq!(done.status, "completed");
        assert!(done.completed_ms.is_some());
        assert_eq!(
            complete_session(&e.conn, s.id).unwrap_err().code,
            "invalid_input"
        );
        assert_eq!(list_sessions(&e.conn).unwrap().len(), 1);
    }

    #[test]
    fn shuffle_is_reproducible_from_saved_seed() {
        let mut e = env();
        let ids: Vec<i64> = (0..5)
            .map(|i| create_participant(&e.conn, &format!("P{i}")).unwrap().id)
            .collect();
        let mut a = args(GameMode::Party, &ids, &["s1", "s2"]);
        a.order = OrderArg::Shuffle;
        let s = create_session(&mut e.conn, a).unwrap();
        let songs = vec!["s1".to_string(), "s2".to_string()];
        let replay = game::plan_rounds(&ids, &songs, RoundOrder::Shuffled, s.config.seed);
        let stored: Vec<_> = s
            .rounds
            .iter()
            .map(|r| (r.participant_id.unwrap(), r.song_id.clone()))
            .collect();
        assert_eq!(stored, replay);
        assert!(s.config.seed < 1 << 53);
    }

    #[test]
    fn leaderboard_current_key_only() {
        let mut e = env();
        let a = create_participant(&e.conn, "Ana").unwrap().id;
        let solo = create_session(&mut e.conn, args(GameMode::Solo, &[a], &["s1"])).unwrap();
        sing(&e.conn, &solo.rounds[0], 70.0);
        let anon = create_session(&mut e.conn, args(GameMode::Solo, &[], &["s1"])).unwrap();
        sing(&e.conn, &anon.rounds[0], 85.0);
        let rows = leaderboard(&e.conn, "s1", Difficulty::Normal, LyricsMode::Off).unwrap();
        let view: Vec<_> = rows
            .iter()
            .map(|r| (r.rank, r.participant_name.as_str(), r.score))
            .collect();
        assert_eq!(view, [(1, "Anônimo", 85.0), (2, "Ana", 70.0)]);
        assert_ne!(rows[0].performance_id, rows[1].performance_id);
        assert!(
            leaderboard(&e.conn, "s1", Difficulty::Hard, LyricsMode::Off)
                .unwrap()
                .is_empty(),
            "other difficulty"
        );
        // A new reference revision starts a fresh ranking.
        e.conn
            .execute(
                "UPDATE melody_references SET revision = 2 WHERE song_id = 's1'",
                [],
            )
            .unwrap();
        assert!(
            leaderboard(&e.conn, "s1", Difficulty::Normal, LyricsMode::Off)
                .unwrap()
                .is_empty()
        );
        assert!(
            leaderboard(&e.conn, "s4", Difficulty::Normal, LyricsMode::Off)
                .unwrap()
                .is_empty(),
            "no reference"
        );
    }

    #[test]
    fn names_refuse_invisible_control_and_stacked_marks() {
        // QA B2 PoC: zero-width, RTL override, BOM, isolate, BEL, three combining marks in a row.
        for n in [
            "Ana\u{200B}",
            "\u{202E}anA",
            "\u{FEFF}Ana",
            "Bo\u{2066}b",
            "Ana\u{7}",
            "A\u{301}\u{302}\u{303}na",
            "A\u{00AD}na",
            "A\u{034F}na",
            "A\u{061C}na",
            "A\u{180E}na",
            "A\u{2061}na",
            "A\u{2064}na",
        ] {
            let e = clean_name(n, "de quem canta").unwrap_err();
            assert_eq!(e.code, "invalid_input", "{n:?}");
            assert_eq!(e.message, "O nome tem caracteres não permitidos.", "{n:?}");
        }
        for n in ["Érica", "José da Silva", "Zoë", "Nguye\u{302}\u{303}n"] {
            assert_eq!(clean_name(n, "de quem canta").unwrap(), n);
        }
    }

    #[test]
    fn participant_names_match_case_beyond_ascii() {
        // QA B3: NOCASE folds ASCII only; "ÉRICA" must be the existing "érica".
        let e = env();
        let erica = create_participant(&e.conn, "érica").unwrap().id;
        assert_eq!(
            create_participant(&e.conn, "ÉRICA").unwrap_err().code,
            "participant_exists"
        );
        assert_eq!(find_participant(&e.conn, "Érica").unwrap(), Some(erica));
        assert_eq!(
            find_participant(&e.conn, "erica").unwrap(),
            None,
            "accents still tell names apart"
        );
    }

    #[test]
    fn queue_singer_in_another_case_is_the_same_person_on_the_scoreboard() {
        use crate::queue::{self, AddToQueue};
        let mut e = env();
        let erica = create_participant(&e.conn, "érica").unwrap().id;
        for (singer, song) in [("érica", "s1"), ("ÉRICA", "s2")] {
            let item = AddToQueue {
                singer: singer.into(),
                song_id: Some(song.into()),
                url: None,
                original_url: None,
                title: None,
            };
            queue::add_item(&mut e.conn, item).unwrap();
        }
        let ids: Vec<i64> = queue::queue_state(&e.conn)
            .unwrap()
            .items
            .iter()
            .map(|i| i.id)
            .collect();
        for (id, score) in ids.into_iter().zip([60.0, 80.0]) {
            let st = queue::start(&mut e.conn, id).unwrap();
            assert_eq!(
                st.participant_id, erica,
                "\"Cantar\" reuses the participant"
            );
            // What live.rs does at the end of the song.
            e.conn
                .execute(
                    "INSERT INTO performances (round_id, song_id, participant_id, algorithm_version, difficulty, competitive,
                     score, metrics_json, capture_json, created_ms) VALUES (?1, ?2, ?3, 1, 'normal', 0, ?4, '{}', '{}', ?5)",
                    (st.round_id, &st.song_id, st.participant_id, score, now_ms()),
                )
                .unwrap();
            e.conn
                .execute(
                    "UPDATE rounds SET status = 'completed' WHERE id = ?1",
                    [st.round_id],
                )
                .unwrap();
        }
        let board: Vec<_> = queue::queue_state(&e.conn)
            .unwrap()
            .scoreboard
            .into_iter()
            .map(|r| (r.name, r.best, r.runs))
            .collect();
        assert_eq!(board, [("érica".to_string(), 80.0, 2)]);
    }
}
