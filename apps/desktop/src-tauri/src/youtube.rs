//! YouTube links, search and downloads through yt-dlp (SPEC-015, ADR-0005).

use std::io::Read;
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use url::Url;

use crate::commands::blocking;
use crate::error::{AppError, AppResult};
use crate::tools::{ProcError, Tools, command, installed, run};

/// Mirrors `YoutubeResult` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YoutubeResult {
    pub video_id: String,
    /// Normalized watch URL.
    pub url: String,
    pub title: String,
    pub channel: Option<String>,
    pub duration_s: Option<f64>,
    pub looks_karaoke: bool,
}

/// Title words of a karaoke/playback video (SPEC-015 R3, SPEC-016 R4). Lowercase.
pub const KARAOKE_WORDS: &[&str] = &["karaoke", "karaokê", "playback", "instrumental", "sem voz"];

pub fn looks_karaoke(title: &str) -> bool {
    let t = title.to_lowercase();
    KARAOKE_WORDS.iter().any(|w| t.contains(w))
}

fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

fn valid_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// SPEC-015 R4: watch / youtu.be / m. / music. / shorts links → `https://www.youtube.com/watch?v=<id>`.
/// Playlist and time parameters are dropped. Anything else → `invalid_input`.
pub fn normalize_url(input: &str) -> AppResult<String> {
    let invalid = || {
        AppError::invalid_input(
            "Link do YouTube inválido. Use um link de vídeo, como https://www.youtube.com/watch?v=...",
        )
    };
    let input = input.trim();
    if input.is_empty() || input.len() > 2048 {
        return Err(invalid());
    }
    let with_scheme = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| invalid())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port().is_some()
    {
        return Err(invalid());
    }
    let host = url.host_str().ok_or_else(invalid)?.to_ascii_lowercase();
    let mut segments = url
        .path_segments()
        .ok_or_else(invalid)?
        .filter(|s| !s.is_empty());
    let id = match host.as_str() {
        "youtu.be" => segments.next().map(str::to_owned),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" => {
            match segments.next() {
                Some("watch") => url
                    .query_pairs()
                    .find(|(k, _)| k == "v")
                    .map(|(_, v)| v.into_owned()),
                Some("shorts") => segments.next().map(str::to_owned),
                _ => None,
            }
        }
        _ => None,
    };
    match id {
        Some(id) if valid_id(&id) => Ok(watch_url(&id)),
        _ => Err(invalid()),
    }
}

// ---------- yt-dlp ----------

/// yt-dlp with no user config, its cache inside the tools folder (removed with the tools).
fn yt_dlp(tools: &Tools) -> Command {
    let mut cmd = command(&tools.yt_dlp);
    cmd.args(["--ignore-config", "--no-warnings"]);
    if let Some(dir) = tools.yt_dlp.parent() {
        cmd.arg("--cache-dir").arg(dir.join("cache"));
    }
    cmd
}

fn download_failed(message: &str) -> AppError {
    AppError::new("download_failed", message)
}

/// Maps a yt-dlp failure to a pt-BR message; typical YouTube-side breakage suggests the update.
fn yt_error(what: &str, e: ProcError) -> AppError {
    log::warn!("yt-dlp {what} failed: {e:?}");
    let ProcError::Failed(tail) = &e else {
        return match e {
            ProcError::Cancelled => AppError::new("cancelled", "Operação cancelada."),
            ProcError::TimedOut => {
                download_failed("O YouTube demorou demais para responder. Tente de novo.")
            }
            _ => download_failed("Não foi possível falar com o YouTube. Tente de novo."),
        };
    };
    const UNAVAILABLE: &[&str] = &[
        "Video unavailable",
        "Private video",
        "confirm your age",
        "members-only",
        "This live event",
        "is not available in your country",
    ];
    const OUTDATED: &[&str] = &[
        "Unable to extract",
        "nsig",
        "Signature extraction failed",
        "HTTP Error 403",
        "Requested format is not available",
        "Sign in to confirm you",
        "Unsupported URL",
    ];
    if UNAVAILABLE.iter().any(|p| tail.contains(p)) {
        download_failed(
            "Este vídeo não está disponível (privado, removido ou com restrição de idade ou região).",
        )
    } else if OUTDATED.iter().any(|p| tail.contains(p)) {
        download_failed(
            "O YouTube mudou e o yt-dlp precisa ser atualizado. Use \"Atualizar yt-dlp\" em Ajustes → YouTube e tente de novo.",
        )
    } else if tail.contains("Unable to download") || tail.contains("getaddrinfo") {
        download_failed("Sem conexão com o YouTube. Verifique a internet e tente de novo.")
    } else {
        download_failed(
            "O YouTube recusou o pedido. Tente de novo; se continuar, use \"Atualizar yt-dlp\" em Ajustes → YouTube.",
        )
    }
}

const SEARCH_TIMEOUT: Duration = Duration::from_secs(20);
const SEARCH_MAX_OUTPUT: u64 = 2 * 1024 * 1024;
pub const SEARCH_LIMIT: usize = 8;

/// SPEC-015 R3: up to `limit` (≤ 8) videos for `query` (1–100 chars). Err invalid_input,
/// download_failed.
pub fn search(tools: &Tools, query: &str, limit: usize) -> AppResult<Vec<YoutubeResult>> {
    let query = query.trim();
    let chars = query.chars().count();
    if !(1..=100).contains(&chars) {
        return Err(AppError::invalid_input(
            "A busca deve ter entre 1 e 100 caracteres.",
        ));
    }
    let limit = limit.clamp(1, SEARCH_LIMIT);
    let mut cmd = yt_dlp(tools);
    // The query is one argument after a fixed prefix: never parsed as an option.
    cmd.args(["--flat-playlist", "-J"])
        .arg(format!("ytsearch{limit}:{query}"));
    let out = run(cmd, SEARCH_TIMEOUT, &AtomicBool::new(false), None, |out| {
        let mut v = Vec::new();
        out.take(SEARCH_MAX_OUTPUT + 1).read_to_end(&mut v)?;
        if v.len() as u64 > SEARCH_MAX_OUTPUT {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        Ok(v)
    })
    .map_err(|e| yt_error("search", e))?;
    parse_search(&out, limit)
}

#[derive(Deserialize)]
struct SearchOut {
    #[serde(default)]
    entries: Vec<Option<Entry>>,
}

#[derive(Deserialize)]
struct Entry {
    id: Option<String>,
    title: Option<String>,
    channel: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
    live_status: Option<String>,
}

const MAX_TITLE: usize = 300;

fn clean(s: Option<String>) -> Option<String> {
    s.map(|s| s.trim().chars().take(MAX_TITLE).collect::<String>())
        .filter(|s| !s.is_empty())
}

/// yt-dlp `-J --flat-playlist` output → results; entries without a valid id/title and live
/// streams are skipped.
fn parse_search(json: &[u8], limit: usize) -> AppResult<Vec<YoutubeResult>> {
    let out: SearchOut = serde_json::from_slice(json).map_err(|e| {
        log::warn!("unexpected yt-dlp search output: {e}");
        download_failed(
            "Resposta inesperada do YouTube. Use \"Atualizar yt-dlp\" em Ajustes → YouTube e tente de novo.",
        )
    })?;
    Ok(out
        .entries
        .into_iter()
        .flatten()
        .filter(|e| {
            !matches!(
                e.live_status.as_deref(),
                Some("is_live" | "is_upcoming" | "post_live")
            )
        })
        .filter_map(|e| {
            let id = e.id.filter(|id| valid_id(id))?;
            let title = clean(e.title)?;
            Some(YoutubeResult {
                url: watch_url(&id),
                video_id: id,
                looks_karaoke: looks_karaoke(&title),
                title,
                channel: clean(e.channel).or_else(|| clean(e.uploader)),
                duration_s: e.duration.filter(|d| d.is_finite() && *d > 0.0),
            })
        })
        .take(limit)
        .collect())
}

#[tauri::command]
pub async fn search_youtube(app: AppHandle, query: String) -> AppResult<Vec<YoutubeResult>> {
    let tools = installed(&app)?;
    blocking(move || search(&tools, &query, SEARCH_LIMIT)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Synthetic, hand-written in the shape of `yt-dlp -J --flat-playlist "ytsearchN:..."`.
    const SEARCH_JSON: &str = r#"{
      "id": "q", "title": "q", "_type": "playlist", "extractor": "youtube:search",
      "entries": [
        {"_type": "url", "ie_key": "Youtube", "id": "AAAAAAAAAAA",
         "url": "https://www.youtube.com/watch?v=AAAAAAAAAAA", "title": "  Canção Teste (Clipe Oficial) ",
         "channel": "Canal Um", "uploader": "Canal Um", "duration": 215.0, "live_status": null},
        {"_type": "url", "id": "BBBBBBBBBBB", "title": "Canção Teste - Karaokê",
         "channel": null, "uploader": "Uploader Dois", "duration": 214},
        {"_type": "url", "id": "CCCCCCCCCCC", "title": "Ao vivo agora", "duration": null,
         "live_status": "is_live"},
        {"_type": "url", "id": "short", "title": "id inválido"},
        {"_type": "url", "id": "DDDDDDDDDDD", "title": "   "},
        null,
        {"_type": "url", "id": "EEEEEEEEEEE", "title": "Sem duração", "duration": -1,
         "extra_field": {"nested": [1, 2]}}
      ]
    }"#;

    #[test]
    fn parses_search_output() {
        let r = parse_search(SEARCH_JSON.as_bytes(), 8).unwrap();
        assert_eq!(r.len(), 3);
        assert_eq!(
            r[0],
            YoutubeResult {
                video_id: "AAAAAAAAAAA".into(),
                url: "https://www.youtube.com/watch?v=AAAAAAAAAAA".into(),
                title: "Canção Teste (Clipe Oficial)".into(),
                channel: Some("Canal Um".into()),
                duration_s: Some(215.0),
                looks_karaoke: false,
            }
        );
        assert_eq!(r[1].channel.as_deref(), Some("Uploader Dois"));
        assert!(r[1].looks_karaoke);
        assert_eq!(
            (r[2].video_id.as_str(), r[2].duration_s),
            ("EEEEEEEEEEE", None)
        );
        assert_eq!(parse_search(SEARCH_JSON.as_bytes(), 1).unwrap().len(), 1);
        assert!(
            parse_search(br#"{"_type": "playlist"}"#, 8)
                .unwrap()
                .is_empty()
        );
        let json = serde_json::to_value(&r[0]).unwrap();
        for key in [
            "videoId",
            "url",
            "title",
            "channel",
            "durationS",
            "looksKaraoke",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(
            parse_search(b"not json", 8).unwrap_err().code,
            "download_failed"
        );
    }

    #[test]
    fn maps_yt_dlp_failures() {
        let msg = |tail: &str| yt_error("t", ProcError::Failed(tail.into())).message;
        assert!(msg("ERROR: [youtube] x: Video unavailable").contains("não está disponível"));
        assert!(msg("ERROR: Unable to extract nsig function").contains("Atualizar yt-dlp"));
        assert!(
            msg("ERROR: [youtube] x: Sign in to confirm you're not a bot")
                .contains("Atualizar yt-dlp")
        );
        assert!(msg("ERROR: Unable to download webpage: getaddrinfo failed").contains("internet"));
        assert_eq!(yt_error("t", ProcError::Cancelled).code, "cancelled");
        assert_eq!(yt_error("t", ProcError::TimedOut).code, "download_failed");
    }

    /// Network + real yt-dlp: MON_TOOLS_DIR with the pinned yt-dlp.exe.
    #[test]
    #[ignore = "searches youtube.com with the real yt-dlp"]
    fn real_search() {
        let dir = std::path::PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"));
        let cache = tempfile::tempdir().unwrap();
        let exe = cache.path().join("yt-dlp.exe");
        std::fs::copy(dir.join("yt-dlp.exe"), &exe).unwrap();
        let tools = Tools {
            yt_dlp: exe,
            ffmpeg: dir.join("ffmpeg.exe"),
        };
        let r = search(&tools, "creative commons music", 3).unwrap();
        assert!(!r.is_empty() && r.len() <= 3, "{r:?}");
        for x in &r {
            assert_eq!(normalize_url(&x.url).unwrap(), x.url);
        }
    }

    #[test]
    fn search_validates_query_before_running() {
        let tools = Tools {
            yt_dlp: "Z:/missing/yt-dlp.exe".into(),
            ffmpeg: "Z:/missing/ffmpeg.exe".into(),
        };
        for q in ["", "   ", &"x".repeat(101)] {
            assert_eq!(search(&tools, q, 8).unwrap_err().code, "invalid_input");
        }
    }

    #[test]
    fn normalizes_accepted_links() {
        let want = "https://www.youtube.com/watch?v=abcdefghijk";
        for ok in [
            "https://youtu.be/abcdefghijk?t=3",
            "https://www.youtube.com/watch?v=abcdefghijk",
            "http://youtube.com/watch?v=abcdefghijk&list=PL123&index=2",
            "https://www.youtube.com/watch?list=PL123&v=abcdefghijk",
            "https://m.youtube.com/watch?v=abcdefghijk",
            "https://music.youtube.com/watch?v=abcdefghijk&feature=share",
            "https://www.youtube.com/shorts/abcdefghijk",
            "  www.youtube.com/watch?v=abcdefghijk  ",
            "youtu.be/abcdefghijk",
            "HTTPS://WWW.YOUTUBE.COM/watch?v=abcdefghijk",
        ] {
            assert_eq!(normalize_url(ok).unwrap(), want, "{ok}");
        }
        assert_eq!(
            normalize_url("https://youtu.be/A-b_C1d2E3f").unwrap(),
            "https://www.youtube.com/watch?v=A-b_C1d2E3f"
        );
    }

    #[test]
    fn rejects_everything_else() {
        for bad in [
            "",
            "https://evil.com/watch?v=abcdefghijk",
            "https://www.youtube.com/watch?v=abcdefghij", // 10 chars
            "https://www.youtube.com/watch?v=abcdefghijkl", // 12 chars
            "https://www.youtube.com/watch?v=abcdefghi!k",
            "https://www.youtube.com/playlist?list=PL123",
            "https://www.youtube.com/@channel",
            "https://youtube.com.evil.com/watch?v=abcdefghijk",
            "https://evil.com/?u=https://youtu.be/abcdefghijk",
            "https://user@www.youtube.com/watch?v=abcdefghijk",
            "https://www.youtube.com:8080/watch?v=abcdefghijk",
            "ftp://youtu.be/abcdefghijk",
            "file:///C:/x.mp4",
            "javascript:alert(1)",
            "--exec calc youtu.be/abcdefghijk",
        ] {
            assert_eq!(
                normalize_url(bad).unwrap_err().code,
                "invalid_input",
                "{bad}"
            );
        }
    }

    #[test]
    fn karaoke_titles() {
        for t in [
            "Song - KARAOKÊ",
            "Song (Karaoke Version)",
            "Song playback",
            "Song Instrumental",
            "Song sem voz",
        ] {
            assert!(looks_karaoke(t), "{t}");
        }
        assert!(!looks_karaoke("Song (Clipe Oficial)"));
    }
}
