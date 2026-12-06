//! YouTube links, search and downloads through yt-dlp (SPEC-015, ADR-0005).

use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use url::Url;

use crate::commands::blocking;
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::{Song, YOUTUBE_DIR, content_id, get_song, lock};
use crate::tools::{ProcError, Tools, ToolsInUse, command, installed, read_to_end, run};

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

/// yt-dlp with no user config or plugins, its cache inside the tools folder (removed with the tools).
fn yt_dlp(tools: &Tools) -> Command {
    let mut cmd = command(&tools.yt_dlp);
    // B2: neither config files nor plugins of the user's own yt-dlp.
    cmd.args(["--ignore-config", "--no-plugin-dirs", "--no-warnings"]);
    // Printed paths (MON_FILE) carry the user's profile folder: UTF-8, not the ANSI code page.
    cmd.args(["--encoding", "utf-8"]);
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
    // The last ERROR line decides (a WARNING above it, e.g. "nsig extraction failed", must not
    // turn a dropped connection into "update yt-dlp"); the whole tail is the fallback.
    let error_line = tail.lines().rev().find(|l| l.starts_with("ERROR:"));
    error_line
        .and_then(classify_yt_failure)
        .or_else(|| classify_yt_failure(tail))
        .unwrap_or_else(|| {
            download_failed(
                "O YouTube recusou o pedido. Tente de novo; se continuar, use \"Atualizar yt-dlp\" em Ajustes → YouTube.",
            )
        })
}

fn classify_yt_failure(text: &str) -> Option<AppError> {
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
    // yt-dlp gave up after its retries because the line dropped or stopped sending.
    const DROPPED: &[&str] = &[
        "timed out",
        "Connection aborted",
        "RemoteDisconnected",
        "Connection reset",
        "IncompleteRead",
    ];
    let any = |list: &[&str]| list.iter().any(|p| text.contains(p));
    Some(if crate::tools::out_of_space(text) {
        AppError::new("disk_full", crate::error::DISK_FULL)
    } else if any(UNAVAILABLE) {
        AppError::new(
            "video_unavailable",
            "Este vídeo não está disponível (privado, removido ou com restrição de idade ou região).",
        )
    } else if any(OUTDATED) {
        download_failed(
            "O YouTube mudou e o yt-dlp precisa ser atualizado. Use \"Atualizar yt-dlp\" em Ajustes → YouTube e tente de novo.",
        )
    } else if text.contains("Unable to download") || text.contains("getaddrinfo") {
        download_failed("Sem conexão com o YouTube. Verifique a internet e tente de novo.")
    } else if any(DROPPED) {
        download_failed(
            "A conexão com o YouTube caiu ou ficou lenta demais durante o download. Verifique a internet e tente de novo.",
        )
    } else {
        return None;
    })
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
    let _in_use = ToolsInUse::acquire()?;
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

// ---------- downloads ----------

/// H.264 + AAC in mp4 up to 1080p: what WebView2 plays (SPEC-015 R5).
const VIDEO_FORMAT: &str = "bv*[height<=1080][vcodec^=avc1][ext=mp4]+ba[ext=m4a]/b[height<=1080][vcodec^=avc1][ext=mp4]/bv*[height<=1080][ext=mp4]+ba[ext=m4a]/b[height<=1080][ext=mp4]";
const AUDIO_FORMAT: &str = "ba[ext=m4a]/ba";
/// Same ceiling as the ffmpeg decode (20 min).
const MAX_DURATION_S: u32 = 20 * 60;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, PartialEq)]
pub struct VideoMeta {
    pub video_id: String,
    pub title: String,
    pub artist: Option<String>,
    pub duration_s: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct MetaJson {
    id: Option<String>,
    title: Option<String>,
    track: Option<String>,
    artist: Option<String>,
    uploader: Option<String>,
    duration: Option<f64>,
    format_id: Option<String>,
}

impl MetaJson {
    /// Title/artist from `track`/`artist`, else `title`/`uploader` (SPEC-015 R5).
    fn into_meta(self) -> Option<VideoMeta> {
        let video_id = self.id.filter(|id| valid_id(id))?;
        let title = clean(self.track)
            .or_else(|| clean(self.title))
            .unwrap_or_else(|| video_id.clone());
        Some(VideoMeta {
            video_id,
            title,
            artist: clean(self.artist).or_else(|| clean(self.uploader)),
            duration_s: self.duration.filter(|d| d.is_finite() && *d > 0.0),
        })
    }
}

/// What yt-dlp printed: metadata, final file, and overall progress (0..1, monotonic).
#[derive(Default)]
struct Fetched {
    /// Printed before the match filter: explains a skipped video.
    pre: Option<PreJson>,
    meta: Option<MetaJson>,
    file: Option<PathBuf>,
}

#[derive(Debug, Default, Deserialize)]
struct PreJson {
    duration: Option<f64>,
    live_status: Option<String>,
}

impl PreJson {
    /// Why the filters (live, length) skipped the video, when that is the reason.
    fn refusal(&self) -> Option<&'static str> {
        if matches!(
            self.live_status.as_deref(),
            Some("is_live" | "is_upcoming" | "post_live")
        ) {
            Some("Transmissões ao vivo e estreias não são aceitas.")
        } else if self.duration.is_some_and(|d| d > f64::from(MAX_DURATION_S)) {
            Some("Vídeo longo demais (máximo de 20 minutos).")
        } else {
            None
        }
    }
}

/// Overall fraction across the streams of a merged download ("137+140" = 2 streams).
#[derive(Default)]
struct StreamProgress {
    streams: usize,
    done: usize,
    current: Option<String>,
    last: f32,
}

impl StreamProgress {
    fn update(&mut self, line: &str) -> Option<f32> {
        let mut it = line.split_whitespace();
        let got: f64 = it.next()?.parse().ok()?;
        let total = it.next().and_then(|t| t.parse::<f64>().ok());
        let estimate = it.next().and_then(|t| t.parse::<f64>().ok());
        let format = it.next().map(str::to_owned);
        let total = total.or(estimate).filter(|t| *t > 0.0)?;
        if self.current.is_some() && self.current != format {
            self.done += 1;
        }
        self.current = format;
        let streams = self.streams.max(self.done + 1) as f32;
        let f = ((self.done as f32 + (got / total).clamp(0.0, 1.0) as f32) / streams).min(0.99);
        (f > self.last).then(|| {
            self.last = f;
            f
        })
    }
}

fn read_output(
    out: impl std::io::BufRead,
    progress: &mut dyn FnMut(f32),
) -> std::io::Result<Fetched> {
    let mut fetched = Fetched::default();
    let mut streams = StreamProgress::default();
    for line in out.lines() {
        let line = line?;
        if let Some(json) = line.strip_prefix("MON_PRE ") {
            fetched.pre = serde_json::from_str(json).ok();
        } else if let Some(json) = line.strip_prefix("MON_META ") {
            let meta: MetaJson = serde_json::from_str(json).unwrap_or_default();
            streams.streams = meta
                .format_id
                .as_deref()
                .map_or(1, |f| f.split('+').count());
            fetched.meta = Some(meta);
        } else if let Some(p) = line.strip_prefix("MON_PROGRESS ") {
            if let Some(f) = streams.update(p) {
                progress(f);
            }
        } else if let Some(path) = line.strip_prefix("MON_FILE ") {
            fetched.file = Some(PathBuf::from(path.trim()));
        }
    }
    Ok(fetched)
}

/// Runs a yt-dlp download of the normalized `url` into `dir` as `<id>.<ext>`.
fn fetch(
    tools: &Tools,
    url: &str,
    dir: &Path,
    format: &[&str],
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> AppResult<(PathBuf, MetaJson)> {
    let url = normalize_url(url)?;
    std::fs::create_dir_all(dir)?;
    let dir = dir.canonicalize()?;
    let mut cmd = yt_dlp(tools);
    cmd.args(["--no-playlist", "--no-simulate", "--newline", "--progress"])
        .args(["--progress-template", "download:MON_PROGRESS %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(info.format_id)s"])
        // B4: no lives, at most 20 min (the decode ceiling) and 2 GB.
        .arg("--match-filter")
        .arg(format!("!is_live & duration <=? {MAX_DURATION_S}"))
        .args(["--max-filesize", "2G"])
        .args(["--print", "pre_process:MON_PRE %(.{duration,live_status})j"])
        .args(format)
        .arg("-o")
        .arg(dir.join("%(id)s.%(ext)s"))
        .args(["--print", "before_dl:MON_META %(.{id,title,track,artist,uploader,duration,format_id})j"])
        .args(["--print", "after_move:MON_FILE %(filepath)s"])
        .arg("--")
        .arg(&url);
    let fetched = run(cmd, DOWNLOAD_TIMEOUT, cancel, None, |out| {
        read_output(BufReader::new(out), progress)
    })
    .map_err(|e| yt_error("download", e))?;
    // The file must exist inside `dir` (yt-dlp exits 0 when a filter skips the video, and
    // reports the merged name even when merging did not happen).
    let file = fetched
        .file
        .and_then(|f| f.canonicalize().ok())
        .filter(|f| f.starts_with(&dir) && f.is_file());
    match (file, fetched.meta) {
        (Some(file), Some(meta)) => {
            progress(1.0);
            Ok((file, meta))
        }
        _ => Err(download_failed(
            fetched.pre.as_ref().and_then(PreJson::refusal).unwrap_or(
                "Este vídeo não pôde ser baixado (o YouTube não entregou o arquivo completo). Tente de novo.",
            ),
        )),
    }
}

/// Downloads the video (mp4 H.264 + AAC, ≤ 1080p) into `dir`. Err download_failed/cancelled.
pub fn download_video(
    tools: &Tools,
    url: &str,
    dir: &Path,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> AppResult<(PathBuf, VideoMeta)> {
    let ffmpeg = tools.ffmpeg.as_os_str().to_str().ok_or_else(|| {
        AppError::new(
            "io",
            "Não foi possível usar as ferramentas do YouTube. Remova e instale de novo em Ajustes → YouTube.",
        )
    })?;
    let format = [
        "-f",
        VIDEO_FORMAT,
        "--merge-output-format",
        "mp4",
        "--ffmpeg-location",
        ffmpeg,
    ];
    let (file, meta) = fetch(tools, url, dir, &format, progress, cancel)?;
    if !file
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("mp4"))
    {
        let _ = std::fs::remove_file(&file);
        return Err(download_failed(
            "O YouTube não ofereceu este vídeo em um formato que o app toca (mp4).",
        ));
    }
    let meta = meta
        .into_meta()
        .ok_or_else(|| download_failed("O YouTube não informou os dados deste vídeo."))?;
    Ok((file, meta))
}

/// Downloads only the audio track into `dir` (official clip of a karaoke, SPEC-016 R4).
pub fn download_audio(
    tools: &Tools,
    url: &str,
    dir: &Path,
    progress: &mut dyn FnMut(f32),
    cancel: &AtomicBool,
) -> AppResult<PathBuf> {
    fetch(tools, url, dir, &["-f", AUDIO_FORMAT], progress, cancel).map(|(file, _)| file)
}

// ---------- captions (SPEC-018 R3) ----------

/// A caption track of the video, in WebVTT.
#[derive(Debug, Clone, PartialEq)]
pub struct Captions {
    /// Base language ("pt" / "en").
    pub language: String,
    /// Automatic speech recognition (not typed by a person).
    pub auto: bool,
    pub vtt: String,
}

#[derive(Deserialize)]
struct CaptionInfo {
    language: Option<String>,
    #[serde(default)]
    subtitles: std::collections::HashMap<String, serde::de::IgnoredAny>,
    #[serde(default)]
    automatic_captions: std::collections::HashMap<String, serde::de::IgnoredAny>,
}

fn base_lang(key: &str) -> String {
    key.split(['-', '_'])
        .next()
        .unwrap_or(key)
        .to_ascii_lowercase()
}

/// Which track to fetch: (key, auto, base language). Only the video's ORIGINAL language, pt or
/// en: a typed track first, else its automatic recognition (`<lang>-orig`, else `<lang>`).
/// YouTube also lists ~150 machine translations as automatic captions: never those.
fn choose_captions(
    language: Option<&str>,
    manual: &[String],
    auto: &[String],
) -> Option<(String, bool, String)> {
    let supported = |l: &str| l == "pt" || l == "en";
    let original = language.map(base_lang).or_else(|| {
        auto.iter()
            .find(|k| k.ends_with("-orig"))
            .map(|k| base_lang(k))
    });
    let Some(lang) = original else {
        // Unknown language: only a typed pt/en track (a person wrote it).
        let mut typed: Vec<&String> = manual.iter().filter(|k| supported(&base_lang(k))).collect();
        typed.sort();
        return typed.first().map(|k| ((*k).clone(), false, base_lang(k)));
    };
    if !supported(&lang) {
        return None;
    }
    let mut typed: Vec<&String> = manual.iter().filter(|k| base_lang(k) == lang).collect();
    typed.sort();
    if let Some(k) = typed.first() {
        return Some(((*k).clone(), false, lang));
    }
    [format!("{lang}-orig"), lang.clone()]
        .into_iter()
        .find(|k| auto.contains(k))
        .map(|k| (k, true, lang))
}

const CAPTIONS_TIMEOUT: Duration = Duration::from_secs(60);
const INFO_MAX_OUTPUT: u64 = 8 * 1024 * 1024;
const VTT_MAX_BYTES: u64 = 2 * 1024 * 1024;

/// The video's own captions (pt/en, typed or automatic in the original language) into `dir`.
/// Ok(None) = none usable. Err download_failed/cancelled.
pub fn fetch_captions(
    tools: &Tools,
    url: &str,
    dir: &Path,
    cancel: &AtomicBool,
) -> AppResult<Option<Captions>> {
    let url = normalize_url(url)?;
    let _in_use = ToolsInUse::acquire()?;
    let mut cmd = yt_dlp(tools);
    cmd.args(["--no-playlist", "--skip-download", "-J", "--"])
        .arg(&url);
    let info = run(cmd, CAPTIONS_TIMEOUT, cancel, None, |out| {
        let mut v = Vec::new();
        out.take(INFO_MAX_OUTPUT + 1).read_to_end(&mut v)?;
        if v.len() as u64 > INFO_MAX_OUTPUT {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        Ok(v)
    })
    .map_err(|e| yt_error("captions", e))?;
    let info: CaptionInfo = serde_json::from_slice(&info).map_err(|e| {
        log::warn!("unexpected yt-dlp info: {e}");
        download_failed("Resposta inesperada do YouTube ao listar as legendas.")
    })?;
    let manual: Vec<String> = info.subtitles.into_keys().collect();
    let auto: Vec<String> = info.automatic_captions.into_keys().collect();
    let Some((key, is_auto, language)) = choose_captions(info.language.as_deref(), &manual, &auto)
    else {
        return Ok(None);
    };
    // Track keys are [A-Za-z0-9_-]; the anchored pattern selects exactly that one.
    if !key
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Ok(None);
    }
    std::fs::create_dir_all(dir)?;
    let mut cmd = yt_dlp(tools);
    cmd.args(["--no-playlist", "--skip-download", "--quiet"])
        .arg(if is_auto {
            "--write-auto-subs"
        } else {
            "--write-subs"
        })
        .arg("--sub-langs")
        .arg(format!("^{key}$"))
        .args(["--sub-format", "vtt", "-o"])
        .arg(dir.join("%(id)s.%(ext)s"))
        .arg("--")
        .arg(&url);
    run(cmd, CAPTIONS_TIMEOUT, cancel, None, read_to_end).map_err(|e| yt_error("captions", e))?;
    let file = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("vtt")));
    let Some(file) = file else { return Ok(None) };
    let mut vtt = String::new();
    std::fs::File::open(&file)?
        .take(VTT_MAX_BYTES)
        .read_to_string(&mut vtt)?;
    Ok(Some(Captions {
        language,
        auto: is_auto,
        vtt,
    }))
}

// ---------- library entry ----------

const MAX_FILE_NAME: usize = 120;

/// Windows-safe name: forbidden characters and control chars dropped, whitespace collapsed,
/// trailing dots/spaces trimmed, reserved device names prefixed.
fn sanitize(s: &str) -> String {
    let kept: String = s
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c))
        .collect();
    let mut out = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    while out.ends_with(['.', ' ']) {
        out.pop();
    }
    let base = out
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reserved = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.len() == 4
            && base.as_bytes()[3].is_ascii_digit());
    if reserved {
        out.insert(0, '_');
    }
    out
}

/// `<Artista - Título> [<id>].mp4`, at most 120 characters (SPEC-015 R5).
pub fn library_file_name(meta: &VideoMeta) -> String {
    let label = match &meta.artist {
        Some(a) if !meta.title.to_lowercase().contains(&a.to_lowercase()) => {
            format!("{a} - {}", meta.title)
        }
        _ => meta.title.clone(),
    };
    let suffix = format!(" [{}].mp4", meta.video_id);
    let room = MAX_FILE_NAME - suffix.chars().count();
    let mut label: String = sanitize(&label).chars().take(room).collect();
    label = sanitize(&label); // truncation may leave a trailing dot/space
    if label.is_empty() {
        label = "YouTube".into();
    }
    format!("{label}{suffix}")
}

/// Moves `file` into `<library>/YouTube/` and records it with `source_url`. Idempotent: a
/// song already there for that URL is returned; a row the watcher created first is updated.
pub fn add_to_library(
    db: &std::sync::Mutex<Connection>,
    library_root: &Path,
    file: &Path,
    meta: &VideoMeta,
    source_url: &str,
) -> AppResult<Song> {
    add_with(db, library_root, file, meta, source_url, move_into)
}

/// `place` moves the file into the library without the database lock: across volumes it is a
/// copy of up to 2 GB, and every command waits on that lock. A scan indexing the file in
/// between is fine: the upsert below updates its row.
fn add_with(
    db: &std::sync::Mutex<Connection>,
    library_root: &Path,
    file: &Path,
    meta: &VideoMeta,
    source_url: &str,
    place: impl FnOnce(&Path, &Path) -> AppResult<()>,
) -> AppResult<Song> {
    let source_url = normalize_url(source_url)?;
    let existing = song_by_source(&lock(db), &source_url)?;
    if let Some(song) = existing
        && song.available
        && Path::new(&song.path).is_file()
    {
        let _ = std::fs::remove_file(file);
        return Ok(song);
    }
    if !library_root.is_dir() {
        return Err(AppError::new(
            "no_library_folder",
            "Escolha a pasta da biblioteca antes de adicionar músicas do YouTube.",
        ));
    }
    let dir = library_root.join(YOUTUBE_DIR);
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(library_file_name(meta));
    place(file, &dest)?;
    let dest_str = dest
        .to_str()
        .ok_or_else(|| AppError::new("io", "Caminho da biblioteca inválido."))?;

    let id = content_id(&dest)?;
    let fs_meta = std::fs::metadata(&dest)?;
    let mtime = fs_meta
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    // Known from the metadata (the UI also fills it on playback); LRCLIB matches by it.
    let duration_ms = meta.duration_s.map(|d| (d * 1000.0).round() as i64);
    let now = now_ms();
    let mut conn = lock(db);
    let tx = conn.transaction()?;
    // An older song of this URL with other content (its file was deleted) keeps its history
    // but gives the URL up (UNIQUE); a row at this path with other content steps aside.
    tx.execute(
        "UPDATE songs SET source_url = NULL WHERE source_url = ?1 AND id <> ?2",
        (&source_url, &id),
    )?;
    tx.execute(
        "UPDATE songs SET path = path || '#' || id, available = 0 WHERE path = ?1 AND id <> ?2",
        (dest_str, &id),
    )?;
    let exists: Option<(String, String)> = tx
        .query_row(
            "SELECT title, file_name FROM songs WHERE id = ?1",
            [&id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    match exists {
        None => {
            tx.execute(
                "INSERT INTO songs (id, path, file_name, title, artist, extension, size_bytes,
                 modified_ms, added_ms, updated_ms, source_url, duration_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, 'mp4', ?6, ?7, ?8, ?8, ?9, ?10)",
                (
                    &id,
                    dest_str,
                    file_name,
                    &meta.title,
                    &meta.artist,
                    fs_meta.len() as i64,
                    mtime,
                    now,
                    &source_url,
                    duration_ms,
                ),
            )?;
        }
        Some((title, old_file_name)) => {
            // Same rule as the scan: a title never edited follows the metadata.
            let unedited = Path::new(&old_file_name)
                .file_stem()
                .is_some_and(|s| s.to_str() == Some(title.as_str()));
            tx.execute(
                "UPDATE songs SET path = ?2, file_name = ?3, size_bytes = ?4, modified_ms = ?5,
                 available = 1, source_url = ?6, updated_ms = ?7,
                 title = CASE WHEN ?8 THEN ?9 ELSE title END,
                 artist = CASE WHEN ?8 AND artist IS NULL THEN ?10 ELSE artist END,
                 duration_ms = COALESCE(duration_ms, ?11)
                 WHERE id = ?1",
                (
                    &id,
                    dest_str,
                    file_name,
                    fs_meta.len() as i64,
                    mtime,
                    &source_url,
                    now,
                    unedited,
                    &meta.title,
                    &meta.artist,
                    duration_ms,
                ),
            )?;
        }
    }
    tx.commit()?;
    log::info!("youtube song {} added as {id}", meta.video_id);
    get_song(&conn, &id)
}

fn song_by_source(conn: &Connection, source_url: &str) -> AppResult<Option<Song>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM songs WHERE source_url = ?1",
            [source_url],
            |r| r.get(0),
        )
        .optional()?;
    id.map(|id| get_song(conn, &id)).transpose()
}

/// Rename, or copy through a `.part` name (never seen by the watcher) across volumes.
fn move_into(file: &Path, dest: &Path) -> AppResult<()> {
    if std::fs::rename(file, dest).is_ok() {
        return Ok(());
    }
    let part = dest.with_extension("mp4.part");
    let copied = std::fs::copy(file, &part).and_then(|_| std::fs::rename(&part, dest));
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    let _ = std::fs::remove_file(file);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yt_dlp_out_of_space_is_a_full_disk() {
        let e = yt_error(
            "download",
            ProcError::Failed(
                "ERROR: unable to write data: [Errno 28] No space left on device".into(),
            ),
        );
        assert_eq!(
            (e.code, e.message.as_str()),
            ("disk_full", crate::error::DISK_FULL)
        );
    }

    #[test]
    fn yt_dlp_prints_paths_in_utf8() {
        // Without `--encoding utf-8`, yt-dlp prints to a pipe in the ANSI code page on Windows:
        // a profile like C:\Users\João gives the byte 0xE3 and the MON_FILE line is rejected.
        assert!(read_output(&b"MON_FILE C:\\Users\\Jo\xe3o\\v.mp4\n"[..], &mut |_| {}).is_err());
        let tools = Tools {
            yt_dlp: PathBuf::from("yt-dlp.exe"),
            ffmpeg: PathBuf::from("ffmpeg.exe"),
        };
        let args: Vec<String> = yt_dlp(&tools)
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert!(
            args.windows(2).any(|w| w == ["--encoding", "utf-8"]),
            "{args:?}"
        );
    }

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
        let gone = yt_error(
            "t",
            ProcError::Failed("ERROR: [youtube] x: Private video".into()),
        );
        assert_eq!(gone.code, "video_unavailable");
        assert!(msg("ERROR: Unable to extract nsig function").contains("Atualizar yt-dlp"));
        assert!(
            msg("ERROR: [youtube] x: Sign in to confirm you're not a bot")
                .contains("Atualizar yt-dlp")
        );
        assert!(msg("ERROR: Unable to download webpage: getaddrinfo failed").contains("internet"));
        // The connection dropped or stalled mid-download (real yt-dlp 2026.10.26 output against
        // a local server that cuts the line / stops sending): not "update yt-dlp".
        for tail in [
            "ERROR: [download] Got error: ('Connection aborted.', RemoteDisconnected('Remote end closed connection without response')). Giving up after 10 retries",
            "ERROR: [download] Got error: HTTPConnectionPool(host='127.0.0.1', port=18432): Read timed out.. Giving up after 10 retries",
        ] {
            assert!(
                msg(tail).starts_with("A conexão com o YouTube caiu"),
                "{tail}"
            );
        }
        // A refusal that gives up after retries is still YouTube refusing.
        assert!(
            msg(
                "ERROR: [download] Got error: HTTP Error 403: Forbidden. Giving up after 10 retries"
            )
            .contains("Atualizar yt-dlp")
        );
        // T-022-33 (3): the last ERROR line decides; a WARNING above it does not.
        let warned = concat!(
            "WARNING: [youtube] abcdefghijk: nsig extraction failed: some formats may be missing\n",
            "ERROR: [download] Got error: HTTPConnectionPool(host='rr1.example', port=443): Read timed out.. Giving up after 10 retries",
        );
        assert!(
            msg(warned).starts_with("A conexão com o YouTube caiu"),
            "{}",
            msg(warned)
        );
        // ...but a generic ERROR still falls back to what the warnings say.
        let generic = "WARNING: [youtube] abcdefghijk: nsig extraction failed\nERROR: [youtube] abcdefghijk: something odd";
        assert!(
            msg(generic).contains("Atualizar yt-dlp"),
            "{}",
            msg(generic)
        );
        assert_eq!(yt_error("t", ProcError::Cancelled).code, "cancelled");
        assert_eq!(yt_error("t", ProcError::TimedOut).code, "download_failed");
    }

    fn meta(title: &str, artist: Option<&str>) -> VideoMeta {
        VideoMeta {
            video_id: "abcdefghijk".into(),
            title: title.into(),
            artist: artist.map(Into::into),
            duration_s: Some(200.0),
        }
    }

    #[test]
    fn sanitized_file_names() {
        assert_eq!(
            library_file_name(&meta("Canção: \"Teste\"?", Some("Banda/X"))),
            "BandaX - Canção Teste [abcdefghijk].mp4"
        );
        assert_eq!(
            library_file_name(&meta("Banda X - Canção", Some("Banda X"))),
            "Banda X - Canção [abcdefghijk].mp4",
            "artist already in the title"
        );
        assert_eq!(
            library_file_name(&meta("a\tb\u{7}  c...", None)),
            "a b c [abcdefghijk].mp4"
        );
        assert_eq!(
            library_file_name(&meta("<>|*", None)),
            "YouTube [abcdefghijk].mp4"
        );
        let long = library_file_name(&meta(&"á".repeat(300), Some("B")));
        assert_eq!(long.chars().count(), 120);
        assert!(long.ends_with(" [abcdefghijk].mp4"));
        let dotted = library_file_name(&meta(&format!("{}.  x", "y".repeat(100)), None));
        assert!(!dotted.contains(". ["), "{dotted}");
        for (raw, want) in [
            ("CON", "_CON"),
            ("con.txt", "_con.txt"),
            ("COM1", "_COM1"),
            ("LPT9", "_LPT9"),
            ("COMA", "COMA"),
            ("Console", "Console"),
            ("x. . ", "x"),
        ] {
            assert_eq!(sanitize(raw), want);
        }
    }

    /// Synthetic stdout in the shape of the templates passed to yt-dlp.
    const DOWNLOAD_STDOUT: &str = "\
MON_META {\"id\": \"abcdefghijk\", \"title\": \"Vídeo\", \"uploader\": \"Canal\", \"duration\": 200, \"format_id\": \"137+140\"}
MON_PROGRESS 0 1000 NA 137
MON_PROGRESS 500 1000 NA 137
MON_PROGRESS 1000 1000 NA 137
MON_PROGRESS 1000 1000 NA 137
noise line
MON_PROGRESS 100 NA 200 140
MON_PROGRESS 200 NA 200 140
MON_PROGRESS NA NA NA 140
MON_FILE C:\\dl\\abcdefghijk.mp4
";

    /// Synthetic: what yt-dlp prints when the match filter skips a video (exit 0, no file).
    #[test]
    fn explains_skipped_videos() {
        let out = "MON_PRE {\"duration\": 3600, \"live_status\": \"not_live\"}\n";
        let f = read_output(out.as_bytes(), &mut |_| {}).unwrap();
        assert!(f.file.is_none() && f.meta.is_none());
        let pre = f.pre.unwrap();
        assert_eq!(
            pre.refusal(),
            Some("Vídeo longo demais (máximo de 20 minutos).")
        );
        for (json, want) in [
            (
                r#"{"duration": null, "live_status": "is_live"}"#,
                Some("Transmissões ao vivo e estreias não são aceitas."),
            ),
            (
                r#"{"duration": 1200, "live_status": "is_upcoming"}"#,
                Some("Transmissões ao vivo e estreias não são aceitas."),
            ),
            (r#"{"duration": 1200, "live_status": "not_live"}"#, None),
            (r#"{"duration": null, "live_status": null}"#, None),
        ] {
            let pre: PreJson = serde_json::from_str(json).unwrap();
            assert_eq!(pre.refusal(), want, "{json}");
        }
    }

    #[test]
    fn reads_download_output() {
        let mut seen = Vec::new();
        let f = read_output(DOWNLOAD_STDOUT.as_bytes(), &mut |p| seen.push(p)).unwrap();
        assert_eq!(seen, vec![0.25, 0.5, 0.75, 0.99]);
        assert_eq!(f.file, Some(PathBuf::from("C:\\dl\\abcdefghijk.mp4")));
        let m = f.meta.unwrap().into_meta().unwrap();
        assert_eq!(
            m,
            VideoMeta {
                video_id: "abcdefghijk".into(),
                title: "Vídeo".into(),
                artist: Some("Canal".into()),
                duration_s: Some(200.0),
            }
        );
        let track: MetaJson = serde_json::from_str(
            r#"{"id": "abcdefghijk", "title": "Clipe", "track": "Música", "artist": "Banda", "uploader": "BandaVEVO"}"#,
        )
        .unwrap();
        let m = track.into_meta().unwrap();
        assert_eq!(
            (m.title.as_str(), m.artist.as_deref()),
            ("Música", Some("Banda"))
        );
        let bad: MetaJson = serde_json::from_str(r#"{"id": "../../x", "title": "t"}"#).unwrap();
        assert!(bad.into_meta().is_none());
    }

    struct Lib {
        _tmp: tempfile::TempDir,
        root: PathBuf,
        dl: PathBuf,
        db: std::sync::Mutex<Connection>,
    }

    fn lib() -> Lib {
        let tmp = tempfile::tempdir().unwrap();
        let (root, dl) = (tmp.path().join("lib"), tmp.path().join("dl"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&dl).unwrap();
        let db = std::sync::Mutex::new(crate::db::open(&tmp.path().join("t.db")).unwrap());
        Lib {
            _tmp: tmp,
            root,
            dl,
            db,
        }
    }

    /// A finished download in the temp folder.
    fn dl(dir: &Path, bytes: &[u8]) -> PathBuf {
        let p = dir.join("abcdefghijk.mp4");
        std::fs::write(&p, bytes).unwrap();
        p
    }

    const SRC: &str = "https://www.youtube.com/watch?v=abcdefghijk";

    #[test]
    fn adds_to_library_once() {
        let l = lib();
        let m = meta("Canção", Some("Banda"));
        let file = dl(&l.dl, b"video-1");
        let song = add_to_library(&l.db, &l.root, &file, &m, "youtu.be/abcdefghijk").unwrap();
        let want = l
            .root
            .join("YouTube")
            .join("Banda - Canção [abcdefghijk].mp4");
        assert_eq!(Path::new(&song.path), want);
        assert!(
            want.is_file() && !file.exists(),
            "moved, nothing left behind"
        );
        assert_eq!(
            (
                song.title.as_str(),
                song.artist.as_deref(),
                song.source_url.as_deref()
            ),
            ("Canção", Some("Banda"), Some(SRC))
        );
        assert_eq!(song.reference_source_url, None);
        assert_eq!(song.id, content_id(&want).unwrap());

        // Same link again: the existing song, the new download discarded.
        let again = dl(&l.dl, b"video-2");
        let same = add_to_library(&l.db, &l.root, &again, &m, SRC).unwrap();
        assert_eq!(same, song);
        assert!(!again.exists());

        // The scan sees the file as already known.
        let (s, _) = crate::library::scan(&l.db, &l.root, false).unwrap();
        assert_eq!((s.added, s.updated, s.removed), (0, 0, 0));
        let json = serde_json::to_value(&song).unwrap();
        assert_eq!(json["sourceUrl"], SRC);
        assert!(json["referenceSourceUrl"].is_null());
    }

    #[test]
    fn watcher_row_first_gets_the_source() {
        let l = lib();
        let m = meta("Canção", Some("Banda"));
        let file = dl(&l.dl, b"video-1");
        // The watcher indexed the file between the move and the upsert.
        let dest = l.root.join("YouTube").join(library_file_name(&m));
        std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
        std::fs::copy(&file, &dest).unwrap();
        crate::library::scan(&l.db, &l.root, true).unwrap();
        let song = add_to_library(&l.db, &l.root, &file, &m, SRC).unwrap();
        assert_eq!(
            (
                song.title.as_str(),
                song.artist.as_deref(),
                song.source_url.as_deref()
            ),
            ("Canção", Some("Banda"), Some(SRC)),
            "unedited title follows the metadata"
        );
        assert_eq!(crate::library::list_songs(&lock(&l.db)).unwrap().len(), 1);
    }

    #[test]
    fn deleted_song_is_added_again() {
        let l = lib();
        let m = meta("Canção", None);
        let first = add_to_library(&l.db, &l.root, &dl(&l.dl, b"video-1"), &m, SRC).unwrap();
        std::fs::remove_file(&first.path).unwrap();
        // New download with other bytes (e.g. instrumental remux): new id, URL moves to it.
        let second = add_to_library(&l.db, &l.root, &dl(&l.dl, b"video-2"), &m, SRC).unwrap();
        assert_ne!(second.id, first.id);
        assert_eq!(second.source_url.as_deref(), Some(SRC));
        assert!(Path::new(&second.path).is_file());
        let old = get_song(&lock(&l.db), &first.id).unwrap();
        assert_eq!(
            (old.source_url, old.available),
            (None, false),
            "history row kept"
        );

        let none = Path::new("Z:/no/such/folder");
        let err = add_to_library(
            &l.db,
            none,
            &dl(&l.dl, b"v"),
            &meta("x", None),
            "https://youtu.be/zzzzzzzzzzz",
        )
        .unwrap_err();
        assert_eq!(err.code, "no_library_folder");
    }

    #[test]
    fn the_database_is_free_while_the_file_moves() {
        // Across volumes the move is a copy of up to 2 GB: every command waits on this lock.
        let l = lib();
        let file = dl(&l.dl, b"video-1");
        let (moving, moving_rx) = std::sync::mpsc::channel();
        let (verdict, verdict_rx) = std::sync::mpsc::channel();
        let db = &l.db;
        std::thread::scope(|s| {
            s.spawn(move || {
                moving_rx.recv().unwrap();
                verdict.send(db.try_lock().is_ok()).unwrap();
            });
            let song = add_with(
                &l.db,
                &l.root,
                &file,
                &meta("Canção", None),
                SRC,
                |from, to| {
                    moving.send(()).unwrap();
                    assert!(
                        verdict_rx.recv().unwrap(),
                        "database locked during the move"
                    );
                    move_into(from, to)
                },
            )
            .unwrap();
            assert!(Path::new(&song.path).is_file());
            assert_eq!(get_song(&lock(&l.db), &song.id).unwrap(), song);
        });
    }

    /// Network + real tools: downloads a Creative Commons video (Big Buck Bunny, Blender
    /// Foundation, CC BY) into a temp folder that is deleted at the end. MON_TOOLS_DIR holds
    /// yt-dlp.exe and ffmpeg.exe.
    #[test]
    #[ignore = "downloads a CC BY video from youtube.com"]
    fn real_download_cc_video() {
        let dir = std::path::PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"));
        let tmp = tempfile::tempdir().unwrap();
        let tools = Tools {
            yt_dlp: tmp.path().join("yt-dlp.exe"),
            ffmpeg: dir.join("ffmpeg.exe"),
        };
        std::fs::copy(dir.join("yt-dlp.exe"), &tools.yt_dlp).unwrap();
        let url = "https://www.youtube.com/watch?v=aqz-KE-bpKQ";
        let cancel = AtomicBool::new(false);

        let mut seen = Vec::new();
        let audio = download_audio(
            &tools,
            url,
            &tmp.path().join("a"),
            &mut |p| seen.push(p),
            &cancel,
        )
        .unwrap();
        assert!(audio.is_file() && seen.last() == Some(&1.0));
        let (l, _) = crate::tools::decode_stereo_44k(&tools, &audio, &cancel).unwrap();
        assert!(l.len() > 600 * 44_100);

        let mut seen = Vec::new();
        let (video, m) = download_video(
            &tools,
            url,
            &tmp.path().join("v"),
            &mut |p| seen.push(p),
            &cancel,
        )
        .unwrap();
        assert_eq!(m.video_id, "aqz-KE-bpKQ");
        assert!(video.extension().unwrap() == "mp4" && video.is_file());
        assert!(seen.windows(2).all(|w| w[0] < w[1]) && seen.last() == Some(&1.0));

        let db = std::sync::Mutex::new(crate::db::open(&tmp.path().join("t.db")).unwrap());
        let root = tmp.path().join("lib");
        std::fs::create_dir_all(&root).unwrap();
        let song = add_to_library(&db, &root, &video, &m, url).unwrap();
        assert!(song.path.ends_with("[aqz-KE-bpKQ].mp4"), "{}", song.path);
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

    /// Network + real yt-dlp: captions of a Creative Commons film (Sintel, Blender
    /// Foundation, CC BY). Checks the structure only; nothing is kept. MON_TOOLS_DIR as above.
    #[test]
    #[ignore = "downloads CC BY captions from youtube.com"]
    fn real_captions_cc_video() {
        let dir = std::path::PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"));
        let tmp = tempfile::tempdir().unwrap();
        let tools = Tools {
            yt_dlp: tmp.path().join("yt-dlp.exe"),
            ffmpeg: dir.join("ffmpeg.exe"),
        };
        std::fs::copy(dir.join("yt-dlp.exe"), &tools.yt_dlp).unwrap();
        let out = tmp.path().join("caps");
        let c = fetch_captions(
            &tools,
            "https://www.youtube.com/watch?v=eRsGyueVLvQ",
            &out,
            &AtomicBool::new(false),
        )
        .unwrap()
        .expect("captions");
        assert_eq!(c.language, "en");
        assert!(c.vtt.starts_with("WEBVTT"));
        let lines = crate::lyrics::parse_vtt(&c.vtt);
        assert!(!lines.is_empty());
        assert!(lines.windows(2).all(|w| w[0].start_ms <= w[1].start_ms));
        assert!(
            lines
                .iter()
                .all(|l| !l.text.contains('<') && !l.text.contains("[Music]"))
        );
    }

    #[test]
    fn captions_only_in_the_original_language() {
        let keys = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        // Shape seen on a real video: typed tracks with ids, ~150 machine translations.
        let manual = keys(&["en", "pt-EP72IGCJZ2Y", "fr-4FRWk5BldbA"]);
        let auto = keys(&["en-orig", "en", "pt", "pt-PT", "de", "ja"]);
        assert_eq!(
            choose_captions(Some("en"), &manual, &auto),
            Some(("en".into(), false, "en".into()))
        );
        assert_eq!(
            choose_captions(Some("pt-BR"), &manual, &auto),
            Some(("pt-EP72IGCJZ2Y".into(), false, "pt".into())),
            "typed track in the original language"
        );
        assert_eq!(
            choose_captions(Some("en"), &[], &auto),
            Some(("en-orig".into(), true, "en".into())),
            "speech recognition of the original audio"
        );
        assert_eq!(
            choose_captions(Some("pt"), &[], &auto),
            Some(("pt".into(), true, "pt".into())),
            "no -orig variant: the plain key of the original language"
        );
        assert_eq!(
            choose_captions(None, &[], &auto),
            Some(("en-orig".into(), true, "en".into()))
        );
        assert_eq!(
            choose_captions(Some("en"), &[], &keys(&["pt", "de"])),
            None,
            "translations only"
        );
        assert_eq!(
            choose_captions(Some("ja"), &manual, &auto),
            None,
            "only pt/en"
        );
        assert_eq!(
            choose_captions(None, &keys(&["pt-x1"]), &keys(&["pt", "en"])),
            Some(("pt-x1".into(), false, "pt".into()))
        );
        assert_eq!(
            choose_captions(None, &[], &keys(&["pt", "en"])),
            None,
            "unknown language: never a translation"
        );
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
