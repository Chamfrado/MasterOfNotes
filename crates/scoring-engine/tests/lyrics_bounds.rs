//! QA N1: `score_lyrics` stays within bounded time and memory for hostile input (an
//! LRC from the internet, a rescored `metrics_json`). Own test binary: it counts
//! allocations with a global allocator.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use scoring_engine::{LyricLine, Segment, score_lyrics};

struct Counting;
static NOW: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let now = NOW.fetch_add(l.size(), Ordering::Relaxed) + l.size();
        PEAK.fetch_max(now, Ordering::Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        NOW.fetch_sub(l.size(), Ordering::Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static A: Counting = Counting;

#[test]
fn hostile_lyrics_and_transcript_stay_bounded() {
    // 2 000 lines × 150 one-letter words, all at the same time, and 3 000 recognized
    // one-letter words in the same window: unbounded, ~300k × 3k comparisons.
    let text = vec!["a"; 150].join(" ");
    let lines: Vec<LyricLine> = (0..2000)
        .map(|_| LyricLine {
            start_ms: 0,
            end_ms: 10_000,
            text: text.clone(),
        })
        .collect();
    let said: Vec<Segment> = (0..30)
        .map(|k| Segment {
            start_ms: 300 * k,
            end_ms: 300 * k + 300,
            text: vec!["a"; 100].join(" "),
        })
        .collect();
    let base = NOW.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let t0 = Instant::now();
    let l = score_lyrics(&lines, &said, &[], &|_, _| 1.0);
    let (elapsed, peak) = (t0.elapsed(), PEAK.load(Ordering::Relaxed) - base);
    eprintln!("hostile: {elapsed:?}, peak {} MB", peak / 1_000_000);
    // Debug build; release is ~10× faster.
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    assert!(peak < 64_000_000, "peak {peak} bytes");
    // Only the first lines within the comparison cost are scored; the rest count 0
    // words (their notes count normally in gate). One line costs 150·2 × 3 000·2.
    assert_eq!(l.lines.len(), 2000);
    assert_eq!(l.lines.iter().filter(|x| x.words_total > 0).count(), 5);
    // 750 pairs, but the 2 250 unpaired words are extras of the first line (all at
    // distance 0), which loses its hits.
    assert_eq!((l.words_hit, l.lines[0].extra_words), (600, 2250));
}

#[test]
fn hostile_long_words_stay_bounded() {
    // Long words make each comparison costly: 40-letter words, all alike in length.
    let word = |k: usize| format!("{:a>40}", k);
    let lines: Vec<LyricLine> = (0..2000)
        .map(|n| LyricLine {
            start_ms: 0,
            end_ms: 10_000,
            text: (0..150)
                .map(|k| word(n * 150 + k))
                .collect::<Vec<_>>()
                .join(" "),
        })
        .collect();
    let said: Vec<Segment> = (0..30)
        .map(|k| Segment {
            start_ms: 300 * k,
            end_ms: 300 * k + 300,
            text: (0..100)
                .map(|i| word(9_000_000 + k as usize * 100 + i))
                .collect::<Vec<_>>()
                .join(" "),
        })
        .collect();
    let base = NOW.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let t0 = Instant::now();
    let l = score_lyrics(&lines, &said, &[], &|_, _| 1.0);
    let (elapsed, peak) = (t0.elapsed(), PEAK.load(Ordering::Relaxed) - base);
    eprintln!("long words: {elapsed:?}, peak {} MB", peak / 1_000_000);
    assert!(elapsed < Duration::from_secs(5), "{elapsed:?}");
    assert!(peak < 64_000_000, "peak {peak} bytes");
    // One line already costs more than the bound: nothing is scored.
    assert_eq!(l.words_total, 0);
}
