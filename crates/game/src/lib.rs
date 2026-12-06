//! Game rules: sessions, rounds, standings, leaderboard compatibility, night scoreboard.
//! Owner: Agent 4. Specs: SPEC-007, SPEC-008, SPEC-016 (R6).
//!
//! Pure functions, no I/O. Persistence and name lookup live in `src-tauri`.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// Max rows returned by [`leaderboard`] (SPEC-007 R4).
pub const LEADERBOARD_SIZE: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GameMode {
    Solo,
    Party,
    Duel,
    Challenge,
}

/// Scores are only comparable when every field matches (SPEC-007 R3, SPEC-018 R9).
/// `Default` is the neutral key of rankings that do not compare keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatKey {
    pub reference_id: i64,
    pub reference_revision: i64,
    pub algorithm_version: u32,
    pub difficulty: String,
    /// `"off"` (pitch only), `"gate"` or `"combined"`: lyrics runs never rank with pitch-only ones.
    #[serde(default = "lyrics_off")]
    pub lyrics_mode: String,
    /// Lyrics modes: (lyrics id, lyrics revision, `LYRICS_ALGORITHM_VERSION`). `None` when off.
    #[serde(default)]
    pub lyrics: Option<(i64, i64, u32)>,
}

fn lyrics_off() -> String {
    "off".into()
}

impl Default for CompatKey {
    fn default() -> Self {
        Self {
            reference_id: 0,
            reference_revision: 0,
            algorithm_version: 0,
            difficulty: String::new(),
            lyrics_mode: lyrics_off(),
            lyrics: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerformanceRecord {
    /// `None` = anonymous (Solo without a name).
    pub participant_id: Option<i64>,
    pub song_id: String,
    pub score: f32,
    pub compat: CompatKey,
    /// Unix epoch ms; older wins ties in [`leaderboard`].
    pub created_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub participant_id: i64,
    pub total: f32,
    pub average: f32,
    pub rounds: u32,
    /// `rounds >= min_rounds`. Ineligible participants rank below every eligible one.
    pub eligible: bool,
    /// 1-based, sequential over the returned list.
    pub rank: u32,
}

/// Party standings (SPEC-008): eligible first, then average desc, total desc, id asc
/// (ids are assigned in registration order). Anonymous records are ignored.
/// Sums are exact, in integer tenths (the score's precision), so the order of the rounds never
/// matters (T-022-22: f32 sums differed by one ulp). The average is compared as shown, rounded
/// to 0.1 (half up), and `average` carries that rounded value: "85,0" and "85,0" tie and go to
/// the total, like the duel and the night scoreboard.
pub fn party_standings(records: &[PerformanceRecord], min_rounds: u32) -> Vec<Standing> {
    // (participant, total in tenths, rounds)
    let mut sums: Vec<(i64, i64, u32)> = Vec::new();
    for r in records {
        let Some(id) = r.participant_id else { continue };
        let t = tenths(r.score);
        match sums.iter_mut().find(|s| s.0 == id) {
            Some(s) => (s.1, s.2) = (s.1 + t, s.2 + 1),
            None => sums.push((id, t, 1)),
        }
    }
    // Average in tenths, rounded half up: (2t + r) / 2r (scores are ≥ 0).
    let avg = |s: &(i64, i64, u32)| (2 * s.1 + s.2 as i64) / (2 * s.2 as i64);
    sums.sort_by(|a, b| {
        let eligible = |s: &(i64, i64, u32)| s.2 >= min_rounds;
        eligible(b)
            .cmp(&eligible(a))
            .then(avg(b).cmp(&avg(a)))
            .then(b.1.cmp(&a.1))
            .then(a.0.cmp(&b.0))
    });
    sums.into_iter()
        .enumerate()
        .map(|(i, s @ (id, t, rounds))| Standing {
            participant_id: id,
            total: (t as f64 / 10.0) as f32,
            average: (avg(&s) as f64 / 10.0) as f32,
            rounds,
            eligible: rounds >= min_rounds,
            rank: i as u32 + 1,
        })
        .collect()
}

/// A score in integer tenths, its displayed precision (SPEC-006).
fn tenths(score: f32) -> i64 {
    (score * 10.0).round() as i64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RoundOrder {
    /// Keep the given order of participants and songs.
    Manual,
    /// Shuffle participants and songs deterministically from `seed`.
    Shuffled,
}

/// Plans `max(participants, songs)` rounds; round `i` = `(participants[i % p], songs[i % s])`,
/// so everyone sings at least once and every song is used at least once.
/// Same inputs + seed => same plan. Empty input => no rounds.
pub fn plan_rounds(
    participants: &[i64],
    songs: &[String],
    order: RoundOrder,
    seed: u64,
) -> Vec<(i64, String)> {
    if participants.is_empty() || songs.is_empty() {
        return Vec::new();
    }
    let mut people = participants.to_vec();
    let mut tracks = songs.to_vec();
    if order == RoundOrder::Shuffled {
        let mut state = seed;
        shuffle(&mut people, &mut state);
        shuffle(&mut tracks, &mut state);
    }
    (0..people.len().max(tracks.len()))
        .map(|i| (people[i % people.len()], tracks[i % tracks.len()].clone()))
        .collect()
}

/// splitmix64: tiny, well-distributed, stable across platforms and releases.
fn next_u64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Fisher-Yates. ponytail: modulo bias is ~n/2^64, irrelevant for party-sized lists.
fn shuffle<T>(items: &mut [T], state: &mut u64) {
    for i in (1..items.len()).rev() {
        let j = (next_u64(state) % (i as u64 + 1)) as usize;
        items.swap(i, j);
    }
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum GameError {
    #[error(
        "as performances não são comparáveis (referência, revisão, algoritmo ou dificuldade diferentes)"
    )]
    IncompatibleRecords,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuelOutcome {
    /// `None` = draw (equal after rounding to 0.1) or the winner sang anonymously.
    pub winner: Option<i64>,
    /// `|round(a) - round(b)|`, scores rounded to 0.1. Zero iff draw.
    pub margin: f32,
}

/// Duel result. Errors when the two records have different [`CompatKey`]s (SPEC-008).
pub fn duel_outcome(
    a: &PerformanceRecord,
    b: &PerformanceRecord,
) -> Result<DuelOutcome, GameError> {
    if a.compat != b.compat {
        return Err(GameError::IncompatibleRecords);
    }
    // Compare in integer tenths (SPEC-006 display precision) so draw <=> margin == 0.
    let (ta, tb) = (tenths(a.score), tenths(b.score));
    let winner = match ta.cmp(&tb) {
        Ordering::Greater => a.participant_id,
        Ordering::Less => b.participant_id,
        Ordering::Equal => None,
    };
    Ok(DuelOutcome {
        winner,
        margin: (ta - tb).abs() as f32 / 10.0,
    })
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaderboardRow {
    /// 1-based.
    pub position: u32,
    /// `None` = "Anônimo".
    pub participant_id: Option<i64>,
    pub score: f32,
    pub created_ms: i64,
}

/// Song leaderboard (SPEC-007 R3/R4): only records with `compat`, score desc, ties older first,
/// top [`LEADERBOARD_SIZE`]. Caller passes competitive performances only.
pub fn leaderboard(records: &[PerformanceRecord], compat: &CompatKey) -> Vec<LeaderboardRow> {
    let mut rows: Vec<&PerformanceRecord> =
        records.iter().filter(|r| &r.compat == compat).collect();
    rows.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then(a.created_ms.cmp(&b.created_ms))
    });
    rows.iter()
        .take(LEADERBOARD_SIZE)
        .enumerate()
        .map(|(i, r)| LeaderboardRow {
            position: i as u32 + 1,
            participant_id: r.participant_id,
            score: r.score,
            created_ms: r.created_ms,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NightScore {
    pub participant_id: i64,
    /// Best score of the person in the session.
    pub best: f32,
    /// Scored runs of the person in the session.
    pub runs: u32,
    /// 1-based; equal `best` (after rounding to 0.1, the displayed precision) = same rank.
    pub rank: u32,
}

/// Night scoreboard of a queue session (SPEC-016 R6): best score per participant, competitive
/// or not (the caller passes every scored run of the session). Order: best desc, then whoever
/// sang first (oldest first run), then id. Anonymous records are ignored.
pub fn night_scoreboard(records: &[PerformanceRecord]) -> Vec<NightScore> {
    // (score, first run time) per participant.
    let mut rows: Vec<(NightScore, i64)> = Vec::new();
    for r in records {
        let Some(id) = r.participant_id else { continue };
        match rows.iter_mut().find(|(s, _)| s.participant_id == id) {
            Some((s, first)) => {
                s.best = s.best.max(r.score);
                s.runs += 1;
                *first = (*first).min(r.created_ms);
            }
            None => rows.push((
                NightScore {
                    participant_id: id,
                    best: r.score,
                    runs: 1,
                    rank: 0,
                },
                r.created_ms,
            )),
        }
    }
    rows.sort_by(|(a, fa), (b, fb)| {
        tenths(b.best)
            .cmp(&tenths(a.best))
            .then(fa.cmp(fb))
            .then(a.participant_id.cmp(&b.participant_id))
    });
    let mut out: Vec<NightScore> = Vec::with_capacity(rows.len());
    for (i, (mut s, _)) in rows.into_iter().enumerate() {
        s.rank = match out.last() {
            Some(prev) if tenths(prev.best) == tenths(s.best) => prev.rank,
            _ => i as u32 + 1,
        };
        out.push(s);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(difficulty: &str) -> CompatKey {
        CompatKey {
            reference_id: 1,
            reference_revision: 1,
            algorithm_version: 1,
            difficulty: difficulty.into(),
            ..CompatKey::default()
        }
    }

    fn rec(participant: i64, score: f32) -> PerformanceRecord {
        rec_at(Some(participant), score, 0)
    }

    fn rec_at(participant: Option<i64>, score: f32, created_ms: i64) -> PerformanceRecord {
        PerformanceRecord {
            participant_id: participant,
            song_id: "song".into(),
            score,
            compat: key("normal"),
            created_ms,
        }
    }

    fn songs(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("s{i}")).collect()
    }

    // SPEC-008: A 3 rounds (avg 80, total 240), B 2 rounds (avg 90, total 180), minRounds 2 → B first.
    #[test]
    fn average_beats_total() {
        let r = [
            rec(1, 80.0),
            rec(1, 80.0),
            rec(1, 80.0),
            rec(2, 90.0),
            rec(2, 90.0),
        ];
        let s = party_standings(&r, 2);
        assert_eq!(s[0].participant_id, 2);
        assert_eq!(
            (s[0].total, s[0].average, s[0].rounds, s[0].rank),
            (180.0, 90.0, 2, 1)
        );
        assert_eq!(
            (s[1].total, s[1].average, s[1].rounds, s[1].rank),
            (240.0, 80.0, 3, 2)
        );
        assert!(s.iter().all(|s| s.eligible));
    }

    // SPEC-008: minRounds 3 → B ineligible, listed below eligible ones.
    #[test]
    fn ineligible_ranks_below_eligible() {
        let r = [
            rec(1, 80.0),
            rec(1, 80.0),
            rec(1, 80.0),
            rec(2, 90.0),
            rec(2, 90.0),
        ];
        let s = party_standings(&r, 3);
        assert_eq!(s[0].participant_id, 1);
        assert!(s[0].eligible);
        assert_eq!(s[1].participant_id, 2);
        assert!(!s[1].eligible);
    }

    #[test]
    fn tie_breaks_by_total_then_id() {
        // Same average 70: participant 3 has more total; 1 and 2 fully tied → lower id first.
        let r = [rec(2, 70.0), rec(1, 70.0), rec(3, 70.0), rec(3, 70.0)];
        let ids: Vec<i64> = party_standings(&r, 1)
            .iter()
            .map(|s| s.participant_id)
            .collect();
        assert_eq!(ids, [3, 1, 2]);
    }

    /// T-022-22: the same scores in another order are an exact tie (f32 sums used to differ by
    /// one ulp: 50 + 52.2 + 52.6 = 154.79999, 52.6 + 52.2 + 50 = 154.8), so the id decides.
    #[test]
    fn exact_ties_do_not_depend_on_the_order_of_the_rounds() {
        let scores = [50.0, 52.2, 52.6];
        let mut records: Vec<PerformanceRecord> = scores.iter().map(|&s| rec(2, s)).collect();
        records.extend(scores.iter().rev().map(|&s| rec(1, s)));
        for recs in [records.clone(), records.into_iter().rev().collect()] {
            let s = party_standings(&recs, 1);
            assert_eq!((s[0].participant_id, s[1].participant_id), (1, 2), "{s:?}");
            assert_eq!((s[0].total, s[0].average), (s[1].total, s[1].average));
            assert_eq!(s[0].total, 154.8);
        }
    }

    /// T-022-22: averages equal as shown (same tenth) tie; the total decides, then the id.
    #[test]
    fn averages_equal_on_screen_tie_and_the_total_decides() {
        // 1: 85.1 × 4 + 85.3 = 425.7, average 85.14 → "85,1"; 2: 85.1 × 6 = 510.6, average 85.1.
        // Exactly, 1 is ahead by 0.04; as shown it is a tie, and 2's larger total wins.
        let mut recs: Vec<_> = [85.1, 85.1, 85.1, 85.1, 85.3]
            .iter()
            .map(|&x| rec(1, x))
            .collect();
        recs.extend((0..6).map(|_| rec(2, 85.1)));
        let s = party_standings(&recs, 1);
        let got: Vec<_> = s.iter().map(|x| (x.participant_id, x.average)).collect();
        assert_eq!(got, [(2, 85.1), (1, 85.1)]);
        // Rounded half up, as shown: 85.0 + 85.1 → 85.05 → 85.1.
        assert_eq!(
            party_standings(&[rec(3, 85.0), rec(3, 85.1)], 1)[0].average,
            85.1
        );
    }

    #[test]
    fn standings_ignore_anonymous() {
        let r = [rec(1, 50.0), rec_at(None, 99.0, 0)];
        let s = party_standings(&r, 1);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].participant_id, 1);
    }

    // SPEC-008: same seed + inputs → same order.
    #[test]
    fn shuffle_is_deterministic() {
        let p = [1, 2, 3, 4, 5, 6];
        let s = songs(8);
        let a = plan_rounds(&p, &s, RoundOrder::Shuffled, 42);
        assert_eq!(a, plan_rounds(&p, &s, RoundOrder::Shuffled, 42));
        assert_ne!(a, plan_rounds(&p, &s, RoundOrder::Manual, 42));
        assert_ne!(a, plan_rounds(&p, &s, RoundOrder::Shuffled, 43));
    }

    #[test]
    fn plan_covers_everyone_and_every_song() {
        let p = [10, 20, 30];
        let s = songs(5);
        for order in [RoundOrder::Manual, RoundOrder::Shuffled] {
            let plan = plan_rounds(&p, &s, order, 7);
            assert_eq!(plan.len(), 5);
            assert!(p.iter().all(|id| plan.iter().any(|(pid, _)| pid == id)));
            assert!(s.iter().all(|song| plan.iter().any(|(_, ps)| ps == song)));
        }
        assert!(plan_rounds(&[], &s, RoundOrder::Manual, 0).is_empty());
        assert!(plan_rounds(&p, &[], RoundOrder::Shuffled, 0).is_empty());
    }

    #[test]
    fn manual_keeps_order() {
        let plan = plan_rounds(&[1, 2], &songs(2), RoundOrder::Manual, 0);
        assert_eq!(plan, [(1, "s0".to_string()), (2, "s1".to_string())]);
    }

    #[test]
    fn duel_picks_winner_or_draw() {
        let out = duel_outcome(&rec(1, 70.0), &rec(2, 85.5)).expect("compatible");
        assert_eq!(
            out,
            DuelOutcome {
                winner: Some(2),
                margin: 15.5
            }
        );
        let draw = duel_outcome(&rec(1, 60.0), &rec(2, 60.0)).expect("compatible");
        assert_eq!(draw.winner, None);
    }

    // Coordinator rule: scores equal after rounding to 0.1 are a draw; margin in tenths.
    #[test]
    fn duel_rounds_to_tenths() {
        let draw = duel_outcome(&rec(1, 80.04), &rec(2, 79.96)).expect("compatible");
        assert_eq!(
            draw,
            DuelOutcome {
                winner: None,
                margin: 0.0
            }
        );
        let close = duel_outcome(&rec(1, 80.06), &rec(2, 79.94)).expect("compatible");
        assert_eq!(
            close,
            DuelOutcome {
                winner: Some(1),
                margin: 0.2
            }
        );
    }

    /// T-022-22: a duel sung across the update (v5 on one side, v6 on the other) has no winner.
    #[test]
    fn duel_across_algorithm_versions_is_incompatible() {
        let a = rec(1, 80.0);
        let mut b = rec(2, 70.0);
        b.compat.algorithm_version += 1;
        assert_eq!(duel_outcome(&a, &b), Err(GameError::IncompatibleRecords));
    }

    #[test]
    fn duel_incompatible_errors() {
        let mut b = rec(2, 90.0);
        b.compat = key("hard");
        assert_eq!(
            duel_outcome(&rec(1, 80.0), &b),
            Err(GameError::IncompatibleRecords)
        );
    }

    // SPEC-007 TEST
    #[test]
    fn leaderboard_excludes_incompatible() {
        let mut other_rev = rec(2, 99.0);
        other_rev.compat.reference_revision = 2;
        let mut other_algo = rec(3, 98.0);
        other_algo.compat.algorithm_version = 2;
        let mut other_diff = rec(4, 97.0);
        other_diff.compat = key("hard");
        let rows = leaderboard(
            &[rec(1, 50.0), other_rev, other_algo, other_diff],
            &key("normal"),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].participant_id, Some(1));
    }

    // SPEC-018 R9: with-lyrics and pitch-only rankings never mix.
    #[test]
    fn leaderboard_separates_lyrics_modes_revisions_and_versions() {
        let lyrics = |mode: &str, l: Option<(i64, i64, u32)>| CompatKey {
            lyrics_mode: mode.into(),
            lyrics: l,
            ..key("normal")
        };
        let gate = lyrics("gate", Some((7, 1, 1)));
        let mut recs = Vec::new();
        for (i, k) in [
            key("normal"),
            gate.clone(),
            lyrics("combined", Some((7, 1, 1))),
            lyrics("gate", Some((7, 2, 1))),
            lyrics("gate", Some((8, 1, 1))),
            lyrics("gate", Some((7, 1, 2))),
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = rec(i as i64 + 1, 90.0 - i as f32);
            r.compat = k;
            recs.push(r);
        }
        let ids = |k: &CompatKey| -> Vec<_> {
            leaderboard(&recs, k)
                .iter()
                .map(|r| r.participant_id)
                .collect()
        };
        assert_eq!(ids(&key("normal")), [Some(1)]);
        assert_eq!(ids(&gate), [Some(2)]);
        // Older records (no lyrics fields) read as pitch-only.
        let old: CompatKey = serde_json::from_str(
            r#"{"referenceId":1,"referenceRevision":1,"algorithmVersion":1,"difficulty":"normal"}"#,
        )
        .unwrap();
        assert_eq!(old, key("normal"));
    }

    #[test]
    fn ties_older_first() {
        let r = [
            rec_at(Some(1), 90.0, 300),
            rec_at(None, 90.0, 100),
            rec_at(Some(3), 95.0, 500),
        ];
        let rows = leaderboard(&r, &key("normal"));
        let order: Vec<_> = rows.iter().map(|r| (r.position, r.created_ms)).collect();
        assert_eq!(order, [(1, 500), (2, 100), (3, 300)]);
        assert_eq!(rows[1].participant_id, None);
    }

    #[test]
    fn top_50() {
        let r: Vec<_> = (0..60).map(|i| rec_at(Some(i), i as f32, i)).collect();
        let rows = leaderboard(&r, &key("normal"));
        assert_eq!(rows.len(), LEADERBOARD_SIZE);
        assert_eq!((rows[0].position, rows[0].score), (1, 59.0));
        assert_eq!(rows[49].score, 10.0);
    }

    // SPEC-016 R6 criterion: Ana 60 and 80 (one not competitive: the caller passes both), Beto 70.
    #[test]
    fn night_scoreboard_best_per_person() {
        let mut ana_training = rec_at(Some(1), 80.0, 300);
        ana_training.compat = key("easy");
        let r = [
            rec_at(Some(1), 60.0, 100),
            rec_at(Some(2), 70.0, 200),
            ana_training,
            rec_at(None, 99.0, 50),
        ];
        let view: Vec<_> = night_scoreboard(&r)
            .iter()
            .map(|s| (s.participant_id, s.best, s.runs, s.rank))
            .collect();
        assert_eq!(view, [(1, 80.0, 2, 1), (2, 70.0, 1, 2)]);
        assert!(night_scoreboard(&[]).is_empty());
    }

    #[test]
    fn night_scoreboard_ties_share_rank_earliest_first() {
        // 3 and 2 tie at 75.0 (75.04 rounds to 75.0); 3 sang first. 1 is below them: rank 3.
        let r = [
            rec_at(Some(3), 75.04, 100),
            rec_at(Some(2), 75.0, 200),
            rec_at(Some(1), 50.0, 50),
        ];
        let view: Vec<_> = night_scoreboard(&r)
            .iter()
            .map(|s| (s.participant_id, s.rank))
            .collect();
        assert_eq!(view, [(3, 1), (2, 1), (1, 3)]);
        let json = serde_json::to_string(&night_scoreboard(&r)[0]).expect("serialize");
        assert!(json.contains("\"participantId\":3") && json.contains("\"runs\":1"));
    }

    #[test]
    fn ipc_types_are_camel_case() {
        let json = serde_json::to_string(&rec_at(None, 1.0, 2)).expect("serialize");
        assert!(json.contains("\"participantId\":null") && json.contains("\"createdMs\":2"));
        assert!(json.contains("\"referenceRevision\""));
    }
}
