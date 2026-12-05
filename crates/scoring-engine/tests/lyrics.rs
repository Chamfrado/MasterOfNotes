//! Lyrics scoring (SPEC-018 R6–R8): goldens on synthetic transcriptions, the
//! anti-cheat criteria and the UltraStar lyric lines. Lyrics are our own (Law 19).

use scoring_engine::{
    Difficulty, LYRICS_ALGORITHM_VERSION, LyricLine, LyricsMode, LyricsScore, MelodyReference,
    Note, ScoreResult, Scorer, Segment, VoiceFrame, final_score, import_ultrastar,
    import_ultrastar_lyrics, score_lyrics, scored_segments,
};

const TEXTS: [&str; 4] = [
    "O sol nasceu na serra,",
    "a chuva cai devagar",
    "meu barco segue o rio",
    "e volta pra casa!",
];
const MIDIS: [f32; 4] = [60.0, 62.0, 64.0, 65.0];

/// Line k spans [3000k, 3000k + 2000) with four 500 ms notes.
fn lines() -> Vec<LyricLine> {
    TEXTS
        .iter()
        .enumerate()
        .map(|(k, t)| LyricLine {
            start_ms: 3000 * k as u32,
            end_ms: 3000 * k as u32 + 2000,
            text: t.to_string(),
        })
        .collect()
}

fn reference(extra: &[(u32, u32, f32)]) -> MelodyReference {
    let mut notes: Vec<Note> = (0..4u32)
        .flat_map(|k| {
            (0..4u32).map(move |i| Note {
                start_ms: 3000 * k + 500 * i,
                dur_ms: 500,
                midi: MIDIS[i as usize],
                lyric: None,
            })
        })
        .collect();
    notes.extend(extra.iter().map(|&(s, d, m)| Note {
        start_ms: s,
        dur_ms: d,
        midi: m,
        lyric: None,
    }));
    MelodyReference {
        format_version: 1,
        notes,
    }
}

/// Frames every 10 ms; `detune` semitones off the target inside notes, silent outside.
fn sing(r: &MelodyReference, detune: f64) -> ScoreResult {
    let end = r
        .notes
        .iter()
        .map(|n| n.start_ms + n.dur_ms)
        .max()
        .unwrap_or(0)
        + 500;
    let mut s = Scorer::new(r, 0, Difficulty::Normal);
    for i in 0..end / 10 {
        let t = i as f64 * 10.0;
        let m = r
            .notes
            .iter()
            .find(|n| t >= n.start_ms as f64 && t < (n.start_ms + n.dur_ms) as f64)
            .map(|n| n.midi as f64 + detune);
        s.push(VoiceFrame {
            t_ms: t,
            f0_hz: m.map(|m| (440.0 * 2f64.powf((m - 69.0) / 12.0)) as f32),
            confidence: 0.95,
            voiced: m.is_some(),
        });
    }
    s.finish()
}

/// One recognized segment per line, exactly over the line.
fn heard(texts: &[&str]) -> Vec<Segment> {
    texts
        .iter()
        .enumerate()
        .map(|(k, t)| Segment {
            start_ms: 3000 * k as u32,
            end_ms: 3000 * k as u32 + 2000,
            text: t.to_string(),
        })
        .collect()
}

fn voiced(f: f32) -> impl Fn(u32, u32) -> f32 {
    move |_, _| f
}

fn scores(pitch: &ScoreResult, l: &LyricsScore) -> (f32, f32) {
    (
        final_score(LyricsMode::Gate, pitch, l, &lines()),
        final_score(LyricsMode::Combined, pitch, l, &lines()),
    )
}

#[test]
fn version_and_serde_shapes_match_the_contract() {
    assert_eq!(LYRICS_ALGORITHM_VERSION, 1);
    let modes: Vec<_> = [LyricsMode::Off, LyricsMode::Gate, LyricsMode::Combined]
        .iter()
        .map(|m| serde_json::to_string(m).unwrap())
        .collect();
    assert_eq!(modes, [r#""off""#, r#""gate""#, r#""combined""#]);
    assert_eq!(
        serde_json::to_string(&lines()[1]).unwrap(),
        r#"{"startMs":3000,"endMs":5000,"text":"a chuva cai devagar"}"#
    );
    // metrics_json of older runs (no notes, no lyrics) still reads.
    let old = r#"{"score":80.0,"pitch":0.8,"rhythm":0.8,"sustain":0.8,"coverage":1.0,"notesTotal":1,"notesHit":1,"algorithmVersion":5}"#;
    let r: ScoreResult = serde_json::from_str(old).unwrap();
    assert!(r.notes.is_empty() && r.lyrics.is_none() && r.score == 80.0);
}

#[test]
fn note_points_reproduce_the_pitch_score() {
    for detune in [0.0, 0.4, 0.8] {
        let r = sing(&reference(&[]), detune);
        assert_eq!(r.notes.len(), 16);
        let total: f64 = r.notes.iter().map(|n| n.dur_ms as f64).sum();
        let mean: f64 = r
            .notes
            .iter()
            .map(|n| n.dur_ms as f64 * n.points as f64)
            .sum::<f64>()
            / total;
        assert!(
            (100.0 * mean - r.score as f64).abs() <= 0.06,
            "{detune}: {mean} vs {}",
            r.score
        );
        assert_eq!((r.notes[5].start_ms, r.notes[5].dur_ms), (3500, 500));
    }
}

#[test]
fn right_words_keep_the_pitch_score() {
    let pitch = sing(&reference(&[]), 0.0);
    assert_eq!(pitch.score, 100.0);
    // Case, accents and punctuation of the recognizer do not matter.
    let l = score_lyrics(
        &lines(),
        &heard(&[
            "o sol nasceu na serra",
            "A CHUVA CAÍ DEVAGAR.",
            "Meu barco, segue o rio",
            "e volta pra casa",
        ]),
        &pitch.notes,
        &voiced(0.8),
    );
    assert_eq!((l.words_hit, l.words_total, l.ratio), (18, 18, 1.0));
    assert_eq!(scores(&pitch, &l), (100.0, 100.0));
    assert_eq!(final_score(LyricsMode::Off, &pitch, &l, &lines()), 100.0);
}

/// SPEC-018 criterion: "lalala" on the right melody → hits ≤ 15%, gate ≤ 15.
#[test]
fn lalala_on_the_right_melody_earns_no_lyrics() {
    let pitch = sing(&reference(&[]), 0.0);
    for syllables in ["la la la la la", "lalala lalala", "aaa aaa", "na na na na"] {
        let l = score_lyrics(
            &lines(),
            &heard(&[syllables; 4]),
            &pitch.notes,
            &voiced(0.9),
        );
        let (gate, combined) = scores(&pitch, &l);
        assert!(l.ratio <= 0.15, "{syllables}: {}", l.ratio);
        assert!(gate <= 15.0, "{syllables}: gate {gate}");
        assert!(combined <= 70.0 + 4.5, "{syllables}: combined {combined}");
    }
}

/// SPEC-018 criterion: silent singer, guide voice leaking into the mic → ~0.
#[test]
fn leaking_guide_with_a_silent_singer_scores_zero() {
    let pitch = sing(&reference(&[]), 0.0);
    // The recognizer hears every right word, but the singer is voiced on 10% of the frames.
    let l = score_lyrics(&lines(), &heard(&TEXTS), &pitch.notes, &voiced(0.1));
    assert_eq!((l.words_hit, l.ratio), (0, 0.0));
    assert!(
        l.lines
            .iter()
            .all(|x| !x.voiced && x.missed.len() == x.words_total as usize)
    );
    assert_eq!(scores(&pitch, &l).0, 0.0);
    // At exactly the threshold the line counts.
    let l = score_lyrics(&lines(), &heard(&TEXTS), &pitch.notes, &voiced(0.3));
    assert_eq!(l.ratio, 1.0);
}

/// Golden: mixed transcript. Changing any value needs LYRICS_ALGORITHM_VERSION + 1.
#[test]
fn golden_partial_transcript() {
    let pitch = sing(&reference(&[]), 0.0);
    let voiced_by_line = |t0: u32, _: u32| if t0 == 6000 { 0.1 } else { 0.7 };
    let l = score_lyrics(
        &lines(),
        &heard(&[
            "o sol nasceu na sera",  // "sera"~"serra" (0.8): 5/5
            "a chuva caiu",          // "caiu"~"cai" (0.75): 3/4
            "meu barco segue o rio", // singer not voiced: 0/5
            "e volta pra cá",        // "ca" vs "casa" (0.5): 3/4
        ]),
        &pitch.notes,
        &voiced_by_line,
    );
    let got: Vec<_> = l
        .lines
        .iter()
        .map(|x| (x.words_hit, x.words_total, x.voiced, x.missed.join(" ")))
        .collect();
    assert_eq!(
        got,
        [
            (5, 5, true, "".into()),
            (3, 4, true, "devagar".into()),
            (0, 5, false, "meu barco segue o rio".into()),
            (3, 4, true, "casa".into()),
        ]
    );
    assert_eq!(l.lines[1].recognized, "a chuva caiu");
    assert_eq!(l.lines[1].expected, "a chuva cai devagar");
    assert_eq!((l.words_hit, l.words_total, l.ratio), (11, 18, 11.0 / 18.0));
    // Gate: line weights 1, 0.75, 0, 0.75 over equal durations; combined: 70 + 30·11/18.
    assert_eq!(scores(&pitch, &l), (62.5, 88.3));
}

#[test]
fn window_is_one_second_either_side() {
    let shifted = |by: i64| {
        vec![Segment {
            start_ms: (3000 + by) as u32,
            end_ms: (5000 + by) as u32,
            text: "a chuva cai devagar".into(),
        }]
    };
    let hits = |by| score_lyrics(&lines()[1..2], &shifted(by), &[], &voiced(1.0)).words_hit;
    // 4 words over 2 s: estimated at +250, +750, +1250, +1750 ms of the segment. The
    // window is 2000–6000 ms.
    assert_eq!(hits(1240), 4, "last word at 5990");
    assert_eq!(hits(1260), 3, "last word at 6010: outside");
    assert_eq!(hits(-1250), 4, "first word at 2000");
    assert_eq!(hits(-1260), 3, "first word at 1990: outside");
    assert_eq!(hits(3000), 0);
    // A word sung near another line does not pay this one, even in the right order.
    let l = score_lyrics(
        &lines(),
        &heard(&["", "", "", "sol casa"]),
        &[],
        &voiced(1.0),
    );
    let got: Vec<_> = l.lines.iter().map(|x| x.words_hit).collect();
    assert_eq!(got, [0, 0, 0, 1]);
}

#[test]
fn gate_counts_notes_outside_lines_normally() {
    // An instrumental-section note after the last line (hummed perfectly).
    let pitch = sing(&reference(&[(12_500, 500, 67.0)]), 0.0);
    let l = score_lyrics(&lines(), &heard(&["la la"; 4]), &pitch.notes, &voiced(0.9));
    assert_eq!(l.ratio, 0.0);
    // 16 gated notes at 0 + one free note: 100 · 500 / 8500.
    assert_eq!(scores(&pitch, &l).0, 5.9);
}

#[test]
fn ultrastar_lyrics_keep_words_and_lines() {
    // Both word-boundary styles (trailing and leading space), "~" melisma, F/R
    // syllables, a P2 line left out, #GAP 1000 and 300 BPM (50 ms per beat).
    let file = "#TITLE:Teste\n#BPM:300\n#GAP:1000\n\
        P1\n\
        : 0 2 0 Can\n: 2 2 2 ta \n: 4 4 4 co\n: 8 2 4 ~\n: 10 2 2 mi\n: 12 2 0 go\n\
        - 16\n\
        : 20 2 0 o\nR 22 2 0  so\n* 24 2 2 l\nF 26 2 0  vem\n\
        - 30\n\
        P2\n: 32 4 0 Eu\n\
        E\n";
    let lines = import_ultrastar_lyrics(file.as_bytes()).unwrap();
    assert_eq!(
        lines,
        [
            LyricLine {
                start_ms: 1000,
                end_ms: 1700,
                text: "Canta comigo".into()
            },
            LyricLine {
                start_ms: 2000,
                end_ms: 2400,
                text: "o sol vem".into()
            },
        ]
    );
    // The melody import is unchanged: F/R stay out, the syllables trimmed.
    let (r, _) = import_ultrastar(file.as_bytes()).unwrap();
    let lyric: Vec<_> = r.notes.iter().map(|n| n.lyric.as_deref()).collect();
    assert_eq!(
        lyric,
        [
            Some("Can"),
            Some("ta"),
            Some("co"),
            None,
            Some("mi"),
            Some("go"),
            Some("o"),
            Some("l")
        ]
    );
}

#[test]
fn a_chorus_line_sung_three_times_scores_all_three() {
    // QA A1: the recognizer's segments reach scoring uncollapsed, so a real chorus ×3
    // (heard ×3) gives the singer every word of the 3 lines.
    let chorus = "Eu vou cantar até o sol nascer";
    let expected: Vec<LyricLine> = heard(&[chorus; 3])
        .into_iter()
        .map(|s| LyricLine {
            start_ms: s.start_ms,
            end_ms: s.end_ms,
            text: s.text,
        })
        .collect();
    let l = score_lyrics(&expected, &heard(&[chorus; 3]), &[], &voiced(0.9));
    assert_eq!((l.words_hit, l.words_total, l.ratio), (21, 21, 1.0));
    assert!(
        l.lines
            .iter()
            .all(|r| r.words_hit == 7 && r.missed.is_empty())
    );
}

/// Voiced fraction of a singer voiced exactly on `[from, to)` (frames every 10 ms).
fn voiced_on(from: u32, to: u32) -> impl Fn(u32, u32) -> f32 {
    move |t0, t1| {
        let overlap = t1.min(to).saturating_sub(t0.max(from));
        overlap as f32 / t1.saturating_sub(t0).max(1) as f32
    }
}

/// QA #2 golden: an LRC line lasts until the next one, here 10 s with the last 8 s
/// instrumental. Singing its notes right must score, judged where the notes are.
#[test]
fn long_lrc_line_is_judged_where_its_notes_are() {
    let line = [LyricLine {
        start_ms: 0,
        end_ms: 10_000,
        text: TEXTS[0].into(),
    }];
    let r = MelodyReference {
        format_version: 1,
        notes: (0..4u32)
            .map(|i| Note {
                start_ms: 500 * i,
                dur_ms: 500,
                midi: MIDIS[i as usize],
                lyric: None,
            })
            .collect(),
    };
    let pitch = sing(&r, 0.0);
    let said = [Segment {
        start_ms: 0,
        end_ms: 2000,
        text: "o sol nasceu na serra".into(),
    }];
    let l = score_lyrics(&line, &said, &pitch.notes, &voiced_on(0, 2000));
    assert!(l.lines[0].voiced);
    assert_eq!((l.words_hit, l.ratio), (5, 1.0));
    assert_eq!(final_score(LyricsMode::Gate, &pitch, &l, &line), 100.0);
    // Without notes (no melody in the line) the whole line counts: 2 s of 10 s.
    assert!(!score_lyrics(&line, &said, &[], &voiced_on(0, 2000)).lines[0].voiced);
}

/// QA #3 golden: the same stopwords sung on every line, in tune, score ≤ 15%.
#[test]
fn stopword_spam_earns_almost_nothing() {
    let pitch = sing(&reference(&[]), 0.0);
    let spam = "o a e de que meu na pra um eu se no";
    let l = score_lyrics(&lines(), &heard(&[spam; 4]), &pitch.notes, &voiced(0.9));
    let (gate, _) = scores(&pitch, &l);
    assert!(l.ratio <= 0.15, "ratio {}", l.ratio);
    assert!(gate <= 15.0, "gate {gate}");
    // Every spam word without a pair is charged to its line.
    assert!(l.lines.iter().all(|x| x.extra_words >= 10), "{:?}", l.lines);
}

/// QA #3 golden: the whole lyric backwards (line order) in one long segment.
#[test]
fn lyrics_in_reverse_order_score_low() {
    let pitch = sing(&reference(&[]), 0.0);
    let mut backwards = TEXTS;
    backwards.reverse();
    let one = [Segment {
        start_ms: 0,
        end_ms: 11_000,
        text: backwards.join(" "),
    }];
    let l = score_lyrics(&lines(), &one, &pitch.notes, &voiced(0.9));
    assert!(l.ratio <= 0.2, "ratio {}", l.ratio); // 2 of 18
    // The same segment in the right order scores in full.
    let right = [Segment {
        text: TEXTS.join(" "),
        ..one[0].clone()
    }];
    assert_eq!(
        score_lyrics(&lines(), &right, &pitch.notes, &voiced(0.9)).ratio,
        1.0
    );
}

/// QA #3: one recognized word pays one expected word. Two identical lines, the
/// recognizer heard it once (its segment reaches both windows): one line only.
#[test]
fn a_recognized_word_counts_in_one_line_only() {
    let twice = [
        LyricLine {
            start_ms: 0,
            end_ms: 2000,
            text: "vem o sol".into(),
        },
        LyricLine {
            start_ms: 2500,
            end_ms: 4500,
            text: "vem o sol".into(),
        },
    ];
    let once = [Segment {
        start_ms: 1000,
        end_ms: 3000,
        text: "vem o sol".into(),
    }];
    let l = score_lyrics(&twice, &once, &[], &voiced(1.0));
    assert_eq!((l.words_hit, l.words_total), (3, 6));
}

/// Honest singer with a few recognizer extras ("oh", a split word) keeps the hits.
#[test]
fn a_few_extra_words_cost_nothing() {
    let pitch = sing(&reference(&[]), 0.0);
    let l = score_lyrics(
        &lines(),
        &heard(&[
            "oh o sol nasceu na serra yeah",
            "a chuva cai de vagar",
            "meu barco segue o rio",
            "e volta pra casa",
        ]),
        &pitch.notes,
        &voiced(0.9),
    );
    let got: Vec<_> = l.lines.iter().map(|x| x.words_hit).collect();
    assert_eq!(got, [5, 3, 5, 4], "split \"de vagar\" misses one word only");
    // The extras each line was charged ("oh yeah"; "de vagar"), shown by the UI.
    let extra: Vec<_> = l.lines.iter().map(|x| x.extra_words).collect();
    assert_eq!(extra, [2, 2, 0, 0]);
    let json = serde_json::to_value(&l.lines[0]).unwrap();
    assert_eq!(json["extraWords"], 2);
    // Lines saved before the field read as 0.
    let mut old = json.clone();
    old.as_object_mut().unwrap().remove("extraWords");
    let back: scoring_engine::LyricsLineResult = serde_json::from_value(old).unwrap();
    assert_eq!(back.extra_words, 0);
}

/// QA #7: only segments near a line are kept, and they give the same score.
#[test]
fn kept_segments_recompute_the_same_score() {
    let pitch = sing(&reference(&[]), 0.0);
    let mut all = heard(&TEXTS);
    all.push(Segment {
        start_ms: 20_000,
        end_ms: 23_000,
        text: "conversa no intervalo".into(),
    });
    all.push(Segment {
        start_ms: 10_500,
        end_ms: 11_200,
        text: "e".into(), // 0.5 s after the last line: kept
    });
    let kept = scored_segments(&lines(), &all);
    assert_eq!(kept.len(), 5);
    assert!(kept.iter().all(|s| s.text != "conversa no intervalo"));
    let score = |segs: &[Segment]| score_lyrics(&lines(), segs, &pitch.notes, &voiced(0.9));
    assert_eq!(score(&kept), score(&all));
}

/// QA N2: a word heard wrong is a miss; it must not cost a second time as an extra.
#[test]
fn a_substituted_word_is_one_miss_not_also_an_extra() {
    let line = [LyricLine {
        start_ms: 0,
        end_ms: 2000,
        text: "a chuva cai devagar".into(),
    }];
    let said = [Segment {
        start_ms: 0,
        end_ms: 2000,
        text: "a luva mal sabia".into(),
    }];
    let l = score_lyrics(&line, &said, &[], &voiced(1.0));
    assert_eq!((l.words_hit, l.lines[0].extra_words), (1, 3));
    assert_eq!(l.lines[0].missed, ["chuva", "cai", "devagar"]);
}

/// QA N2: a remark right after a line (its segment starts inside the ± 1 s window but
/// its words are estimated after it) is not charged to the line.
#[test]
fn a_remark_after_the_line_keeps_its_hits() {
    let line = [LyricLine {
        start_ms: 0,
        end_ms: 2000,
        text: "vem o sol".into(),
    }];
    let said = [
        Segment {
            start_ms: 0,
            end_ms: 2000,
            text: "vem o sol".into(),
        },
        Segment {
            start_ms: 2500,
            end_ms: 8000,
            text: "nossa que música difícil gente".into(),
        },
    ];
    let l = score_lyrics(&line, &said, &[], &voiced(1.0));
    assert_eq!(
        (l.words_hit, l.words_total, l.lines[0].extra_words),
        (3, 3, 0)
    );
    assert_eq!(l.lines[0].recognized, "vem o sol");
    // And it is not kept in the saved transcript.
    assert_eq!(scored_segments(&line, &said), said[..1]);
}
