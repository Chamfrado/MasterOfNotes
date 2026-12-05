//! YouTube links, search and downloads through yt-dlp (SPEC-015, ADR-0005).

use serde::Serialize;
use url::Url;

use crate::error::{AppError, AppResult};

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

#[cfg(test)]
mod tests {
    use super::*;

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
