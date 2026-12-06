//! yt-dlp + ffmpeg, downloaded on demand into `app_data/tools` (SPEC-015, ADR-0005).
//!
//! Versions and SHA-256 are pinned below (evidence in SPEC-015 STATUS). Nothing is installed
//! unless every download matches. Processes run with explicit arguments, no shell, no window.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, ChildStdout, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::commands::{AppState, blocking};
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::lock;
use crate::settings::{self, InstalledTools};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToolName {
    YtDlp,
    Ffmpeg,
}

/// A pinned download. `zip_entry`: the exe inside the archive (None = the download is the exe).
#[derive(Debug, Clone, Copy)]
struct Pinned {
    name: ToolName,
    version: &'static str,
    url: &'static str,
    sha256: &'static str,
    size: u64,
    page_url: &'static str,
    license: &'static str,
    file_name: &'static str,
    zip_entry: Option<&'static str>,
    exe: &'static str,
}

const YT_DLP_EXE: &str = "yt-dlp.exe";
const FFMPEG_EXE: &str = "ffmpeg.exe";

const PINNED: [Pinned; 2] = [
    Pinned {
        name: ToolName::YtDlp,
        version: "2026.10.26",
        url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.10.26/yt-dlp.exe",
        sha256: "f5389d3698ecde4ef06f4e6b1ce0294fe9ac1396228c8990b8d3416d6d177a7d",
        size: 23_575_744,
        page_url: "https://github.com/yt-dlp/yt-dlp/releases/tag/2026.10.26",
        license: "Unlicense (domínio público)",
        file_name: "yt-dlp.exe.part",
        zip_entry: None,
        exe: YT_DLP_EXE,
    },
    Pinned {
        name: ToolName::Ffmpeg,
        version: "9.1",
        url: "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip",
        sha256: "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd",
        size: 119_467_219,
        page_url: "https://github.com/GyanD/codexffmpeg/releases/tag/9.1",
        license: "GPL-3.0 (build essentials de Gyan Doshi)",
        file_name: "ffmpeg.zip.part",
        zip_entry: Some("ffmpeg-9.1-essentials_build/bin/ffmpeg.exe"),
        exe: FFMPEG_EXE,
    },
];

/// Mirrors `KnownTool` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownTool {
    pub name: ToolName,
    pub version: &'static str,
    pub size_bytes: u64,
    pub source_url: &'static str,
    pub license: &'static str,
}

/// Mirrors `ToolsStatus` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsStatus {
    pub known: Vec<KnownTool>,
    pub installed: Option<InstalledTools>,
}

/// Mirrors `ToolsProgress` in ipc.ts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolsProgress {
    pub tool: ToolName,
    pub fraction: f32,
}

/// Paths of the installed tools.
#[derive(Debug, Clone, PartialEq)]
pub struct Tools {
    pub yt_dlp: PathBuf,
    pub ffmpeg: PathBuf,
}

pub fn tools_dir(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("tools"))
        .map_err(crate::error::data_dir_err)
}

fn not_installed() -> AppError {
    AppError::new(
        "tools_not_installed",
        "Instale as ferramentas do YouTube em Ajustes → YouTube.",
    )
}

/// Both tools, when accepted in settings and present on disk. Err `tools_not_installed`.
pub fn installed(app: &AppHandle) -> AppResult<Tools> {
    let accepted = settings::load(&lock(app.state::<AppState>().db()?))?.youtube_tools;
    installed_in(&tools_dir(app)?, accepted.as_ref())
}

fn installed_in(dir: &Path, accepted: Option<&InstalledTools>) -> AppResult<Tools> {
    let tools = Tools {
        yt_dlp: dir.join(YT_DLP_EXE),
        ffmpeg: dir.join(FFMPEG_EXE),
    };
    if accepted.is_none() || !tools.yt_dlp.is_file() || !tools.ffmpeg.is_file() {
        return Err(not_installed());
    }
    Ok(tools)
}

fn status(conn: &Connection, dir: &Path) -> AppResult<ToolsStatus> {
    let accepted = settings::load(conn)?.youtube_tools;
    let present = installed_in(dir, accepted.as_ref()).is_ok();
    Ok(ToolsStatus {
        known: PINNED
            .iter()
            .map(|p| KnownTool {
                name: p.name,
                version: p.version,
                size_bytes: p.size,
                source_url: p.page_url,
                license: p.license,
            })
            .collect(),
        installed: accepted.filter(|_| present),
    })
}

// ---------- download, verify, install ----------

fn download_failed() -> AppError {
    AppError::new(
        "download_failed",
        "Não foi possível concluir o download. Verifique a conexão com a internet e tente de novo.",
    )
}

fn checksum_mismatch() -> AppError {
    AppError::new(
        "tool_checksum_mismatch",
        "O download veio com defeito e foi descartado. Nada foi instalado. Tente de novo.",
    )
}

/// Install/update/remove (exclusive) vs. searches and jobs using the tools (shared).
struct ToolsLock {
    exclusive: bool,
    users: usize,
}

static TOOLS_LOCK: Mutex<ToolsLock> = Mutex::new(ToolsLock {
    exclusive: false,
    users: 0,
});

fn tools_in_use() -> AppError {
    AppError::new(
        "busy",
        "As ferramentas estão em uso por um download, preparo ou busca. Espere terminar e tente de novo.",
    )
}

fn tools_changing() -> AppError {
    AppError::new(
        "busy",
        "As ferramentas estão sendo instaladas ou atualizadas. Tente de novo em instantes.",
    )
}

/// Held by install/update/remove: refused while a search or job uses the tools (B1).
struct BusyGuard;

impl BusyGuard {
    fn acquire() -> AppResult<Self> {
        let mut l = lock(&TOOLS_LOCK);
        if l.exclusive {
            return Err(tools_changing());
        }
        if l.users > 0 {
            return Err(tools_in_use());
        }
        l.exclusive = true;
        Ok(Self)
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        lock(&TOOLS_LOCK).exclusive = false;
    }
}

/// Held while yt-dlp/ffmpeg may run (a search, a job): install/update/remove wait for it.
pub struct ToolsInUse;

impl ToolsInUse {
    /// Err `busy` while the tools are being installed, updated or removed.
    pub fn acquire() -> AppResult<Self> {
        let mut l = lock(&TOOLS_LOCK);
        if l.exclusive {
            return Err(tools_changing());
        }
        l.users += 1;
        Ok(Self)
    }
}

impl Drop for ToolsInUse {
    fn drop(&mut self) {
        let mut l = lock(&TOOLS_LOCK);
        l.users = l.users.saturating_sub(1);
    }
}

/// B4: a tool still running keeps its exe locked; say so instead of the raw OS text.
fn tools_io(e: std::io::Error) -> AppError {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        log::warn!("tools folder in use: {e}");
        tools_in_use()
    } else {
        e.into()
    }
}

/// HTTPS-only client with the app's generic User-Agent (tools, speech model, LRCLIB).
pub fn http_client() -> AppResult<reqwest::Client> {
    // reqwest is built without a default crypto provider (same setup as the updater plugin).
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(20))
        .read_timeout(Duration::from_secs(60))
        .user_agent(concat!("MasterOfNotes/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| {
            log::error!("http client: {e}");
            download_failed()
        })
}

async fn download(
    client: &reqwest::Client,
    t: &Pinned,
    dest: &Path,
    progress: &(dyn Fn(ToolsProgress) + Sync),
) -> AppResult<()> {
    let tool = t.name;
    download_capped(client, t.url, t.size, dest, &|fraction| {
        progress(ToolsProgress { tool, fraction })
    })
    .await
}

/// Streams `url` into `dest`, never past `size` bytes (the pinned size); `progress` gets the
/// fraction of this file at most every 1%. Shared by the tools and the speech model.
pub async fn download_capped(
    client: &reqwest::Client,
    url: &str,
    size: u64,
    dest: &Path,
    progress: &(dyn Fn(f32) + Sync),
) -> AppResult<()> {
    let net = |e: reqwest::Error| {
        log::warn!("download {url} failed: {e}");
        download_failed()
    };
    let resp = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(net)?;
    let mut file = std::fs::File::create(dest)?;
    write_capped(resp, url, size, &mut file, progress).await
}

/// The body into `out`, at most `size` bytes. A write error (disk full) is returned as is;
/// the caller deletes its staging folder.
async fn write_capped(
    mut resp: reqwest::Response,
    url: &str,
    size: u64,
    file: &mut impl Write,
    progress: &(dyn Fn(f32) + Sync),
) -> AppResult<()> {
    let net = |e: reqwest::Error| {
        log::warn!("download {url} failed: {e}");
        download_failed()
    };
    let mut got = 0u64;
    let mut last = -1f32;
    while let Some(chunk) = resp.chunk().await.map_err(net)? {
        got += chunk.len() as u64;
        if got > size {
            log::warn!("download {url} larger than pinned");
            return Err(checksum_mismatch());
        }
        file.write_all(&chunk)?;
        let fraction = got as f32 / size as f32;
        if fraction - last >= 0.01 || got == size {
            progress(fraction);
            last = fraction;
        }
    }
    file.flush()?;
    Ok(())
}

fn verify(file: &Path, t: &Pinned) -> AppResult<()> {
    verify_file(file, t.size, t.sha256)
}

/// Size, then SHA-256, against the pinned values. Err `tool_checksum_mismatch`.
pub fn verify_file(file: &Path, size: u64, sha256: &str) -> AppResult<()> {
    let got = std::fs::metadata(file)?.len();
    if got != size || song_analysis::sha256_file(file)? != sha256 {
        log::warn!("{} failed verification ({got} bytes)", file.display());
        return Err(checksum_mismatch());
    }
    Ok(())
}

/// Verifies a downloaded file and puts its exe into `staging`.
fn place(t: &Pinned, downloaded: &Path, staging: &Path) -> AppResult<()> {
    verify(downloaded, t)?;
    let exe = staging.join(t.exe);
    let Some(entry) = t.zip_entry else {
        std::fs::rename(downloaded, &exe)?;
        return Ok(());
    };
    let bad_zip = |e: zip::result::ZipError| {
        log::error!("pinned archive {} unreadable: {e}", t.url);
        checksum_mismatch()
    };
    let mut archive = zip::ZipArchive::new(std::fs::File::open(downloaded)?).map_err(bad_zip)?;
    let mut src = archive.by_name(entry).map_err(bad_zip)?;
    std::io::copy(&mut src, &mut std::fs::File::create(&exe)?)?;
    drop(src);
    drop(archive);
    std::fs::remove_file(downloaded)?;
    Ok(())
}

fn remove_dir(path: &Path) -> AppResult<()> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(tools_io(e)),
        _ => Ok(()),
    }
}

/// "Remover": the tools folder and the staging/backup left by an install cut midway.
fn remove_in(dir: &Path) -> AppResult<()> {
    remove_dir(&dir.with_extension("new"))?;
    remove_dir(&dir.with_extension("old"))?;
    remove_dir(dir)
}

/// Replaces `dir` with `staging`; on failure the previous tools stay.
fn swap_in(staging: &Path, dir: &Path) -> AppResult<()> {
    let old = dir.with_extension("old");
    let _ = remove_dir(&old); // best effort: a leftover from an older run
    if dir.exists() {
        std::fs::rename(dir, &old).map_err(tools_io)?;
    }
    if let Err(e) = std::fs::rename(staging, dir) {
        let _ = std::fs::rename(&old, dir);
        return Err(tools_io(e));
    }
    let _ = remove_dir(&old);
    Ok(())
}

/// Verifies every download, swaps the staging folder in and records the acceptance.
fn finish_install(
    conn: &mut Connection,
    pinned: &[Pinned],
    staging: &Path,
    dir: &Path,
) -> AppResult<InstalledTools> {
    for t in pinned {
        place(t, &staging.join(t.file_name), staging)?;
    }
    swap_in(staging, dir)?;
    let version = |n| {
        pinned
            .iter()
            .find(|t| t.name == n)
            .map_or("", |t| t.version)
            .to_owned()
    };
    let installed = InstalledTools {
        yt_dlp_version: version(ToolName::YtDlp),
        ffmpeg_version: version(ToolName::Ffmpeg),
        accepted_ms: now_ms(),
        yt_dlp_sha256: pinned
            .iter()
            .find(|t| t.name == ToolName::YtDlp)
            .map(|t| t.sha256.to_owned()),
    };
    write_setting(conn, Some(&installed))?;
    log::info!("youtube tools installed: {installed:?}");
    Ok(installed)
}

fn write_setting(conn: &mut Connection, value: Option<&InstalledTools>) -> AppResult<()> {
    let mut patch = serde_json::Map::new();
    patch.insert("youtubeTools".into(), serde_json::to_value(value)?);
    settings::write(conn, patch)?;
    Ok(())
}

#[tauri::command]
pub async fn get_tools_status(app: AppHandle) -> AppResult<ToolsStatus> {
    let dir = tools_dir(&app)?;
    status(&lock(app.state::<AppState>().db()?), &dir)
}

#[tauri::command]
pub async fn install_tools(
    app: AppHandle,
    accept_terms: bool,
    on_progress: Channel<ToolsProgress>,
) -> AppResult<ToolsStatus> {
    if !accept_terms {
        return Err(AppError::new(
            "terms_not_accepted",
            "Para instalar as ferramentas, confirme que leu e aceita os termos.",
        ));
    }
    let _busy = BusyGuard::acquire()?;
    let dir = tools_dir(&app)?;
    let staging = dir.with_extension("new");
    remove_dir(&staging)?;
    std::fs::create_dir_all(&staging)?;
    let client = http_client()?;
    let progress = |p: ToolsProgress| {
        let _ = on_progress.send(p);
    };
    let mut result = Ok(());
    for t in &PINNED {
        result = download(&client, t, &staging.join(t.file_name), &progress).await;
        if result.is_err() {
            break;
        }
    }
    let result = match result {
        // Hashing ~140 MB and unzipping: off the async workers.
        Ok(()) => {
            let (app, staging, dir) = (app.clone(), staging.clone(), dir.clone());
            blocking(move || {
                let state = app.state::<AppState>();
                let mut conn = lock(state.db()?);
                finish_install(&mut conn, &PINNED, &staging, &dir)
            })
            .await
        }
        Err(e) => Err(e),
    };
    let _ = remove_dir(&staging);
    result?;
    status(&lock(app.state::<AppState>().db()?), &dir)
}

/// `yt-dlp -U`: yt-dlp's own verified self-update (YouTube changes break older versions).
#[tauri::command]
pub async fn update_yt_dlp(app: AppHandle) -> AppResult<ToolsStatus> {
    let _busy = BusyGuard::acquire()?;
    let tools = installed(&app)?;
    blocking(move || {
        let cancel = AtomicBool::new(false);
        let fail = |e: ProcError| {
            log::warn!("yt-dlp -U failed: {e:?}");
            AppError::new(
                "download_failed",
                "Não foi possível atualizar o yt-dlp. Verifique a conexão e tente de novo.",
            )
        };
        // Explicit channel (M2). yt-dlp checks the SHA2-256SUMS of that same release only (no
        // signature), so the resulting hash is recorded below for traceability.
        let mut cmd = command(&tools.yt_dlp);
        cmd.args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--update-to",
            "stable",
        ]);
        run(cmd, Duration::from_secs(180), &cancel, None, read_to_end).map_err(fail)?;
        let mut cmd = command(&tools.yt_dlp);
        cmd.args(["--ignore-config", "--no-plugin-dirs", "--version"]);
        let out = run(cmd, Duration::from_secs(30), &cancel, None, read_to_end).map_err(fail)?;
        let version = String::from_utf8_lossy(&out).trim().to_owned();
        if version.is_empty()
            || version.len() > 40
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.')
        {
            log::warn!("unexpected yt-dlp version output: {version:?}");
            return Err(fail(ProcError::Failed("bad version".into())));
        }
        let state = app.state::<AppState>();
        let mut conn = lock(state.db()?);
        let mut current = settings::load(&conn)?
            .youtube_tools
            .ok_or_else(not_installed)?;
        let sha = song_analysis::sha256_file(&tools.yt_dlp)?;
        log::info!("yt-dlp updated to {version} (sha256 {sha})");
        current.yt_dlp_version = version;
        current.yt_dlp_sha256 = Some(sha);
        write_setting(&mut conn, Some(&current))?;
        status(&conn, &tools_dir(&app)?)
    })
    .await
}

#[tauri::command]
pub async fn remove_tools(app: AppHandle) -> AppResult<()> {
    let _busy = BusyGuard::acquire()?;
    remove_in(&tools_dir(&app)?)?;
    write_setting(&mut lock(app.state::<AppState>().db()?), None)
}

/// Local HTTP for download/LRCLIB tests (no network).
#[cfg(test)]
pub mod test_http {
    use std::io::{BufRead, BufReader, Write};

    /// Serves `files` (request target → (status, body)) on 127.0.0.1 for `requests`
    /// requests (HTTP/1.1, one per connection). Unknown targets get 404. Returns the base URL.
    pub fn serve_status(files: Vec<(String, u16, Vec<u8>)>, requests: usize) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(requests).flatten() {
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                let target = line.split_whitespace().nth(1).unwrap_or("").to_owned();
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                    header.clear();
                }
                let (status, body) = files
                    .iter()
                    .find(|(t, ..)| *t == target)
                    .map_or((404, Vec::new()), |(_, s, b)| (*s, b.clone()));
                let mut stream = reader.into_inner();
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(&body);
            }
        });
        format!("http://127.0.0.1:{port}")
    }

    /// `serve_status` with 200 for every listed path.
    pub fn serve(files: Vec<(&'static str, Vec<u8>)>, requests: usize) -> String {
        let files = files
            .into_iter()
            .map(|(p, b)| (p.to_owned(), 200, b))
            .collect();
        serve_status(files, requests)
    }

    /// Plain-HTTP client for the local server (production uses `http_client`, HTTPS only).
    pub fn client() -> reqwest::Client {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
        reqwest::Client::builder().build().unwrap()
    }
}

// ---------- processes ----------

#[derive(Debug)]
pub enum ProcError {
    Cancelled,
    TimedOut,
    /// Non-zero exit; the tail of stderr (for the log).
    Failed(String),
    Io(std::io::Error),
}

/// `exe` with no window, stdin closed, stdout/stderr piped.
pub fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn read_to_end(out: &mut ChildStdout) -> std::io::Result<Vec<u8>> {
    let mut v = Vec::new();
    out.read_to_end(&mut v)?;
    Ok(v)
}

type Feed<'a> = &'a (dyn Fn(&mut ChildStdin) -> std::io::Result<()> + Sync);

/// Runs `cmd`, handing its stdout to `consume` on this thread (so it may borrow non-Send
/// callbacks) while `feed` writes stdin on another. The process is killed on `cancel`, on
/// `timeout`, or when `consume` fails.
/// The whole process tree (yt-dlp → ffmpeg) lives in a kill-on-close Job Object: killed on
/// cancel/timeout, and by Windows when this run ends or the app exits.
pub fn run<T>(
    mut cmd: Command,
    timeout: Duration,
    cancel: &AtomicBool,
    feed: Option<Feed>,
    consume: impl FnOnce(&mut ChildStdout) -> std::io::Result<T>,
) -> Result<T, ProcError> {
    if feed.is_some() {
        cmd.stdin(Stdio::piped());
    }
    let mut child = cmd.spawn().map_err(ProcError::Io)?;
    let tree = ProcessTree::new(&child);
    let stdin = child.stdin.take();
    let stderr = child.stderr.take();
    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(ProcError::Io(std::io::Error::other("stdout not piped")));
    };
    let child = Mutex::new(child);
    let done = AtomicBool::new(false);
    let stop = AtomicU8::new(0); // 1 = cancelled, 2 = timed out
    let started = Instant::now();
    std::thread::scope(|s| {
        let err_tail = s.spawn(|| stderr.map(stderr_tail).unwrap_or_default());
        if let (Some(feed), Some(mut stdin)) = (feed, stdin) {
            // Errors (broken pipe when the tool fails) show up in its exit status.
            s.spawn(move || drop(feed(&mut stdin)));
        }
        s.spawn(|| {
            while !done.load(Ordering::Acquire) {
                let why = if cancel.load(Ordering::Relaxed) {
                    1
                } else if started.elapsed() > timeout {
                    2
                } else {
                    0
                };
                if why != 0 {
                    stop.store(why, Ordering::Release);
                    tree.kill();
                    let _ = lock(&child).kill();
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        });
        let consumed = consume(&mut stdout);
        drop(stdout);
        if consumed.is_err() {
            tree.kill();
            let _ = lock(&child).kill();
        }
        let status = loop {
            match lock(&child).try_wait() {
                Ok(Some(st)) => break Ok(st),
                Ok(None) => {}
                Err(e) => break Err(e),
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        done.store(true, Ordering::Release);
        let tail = err_tail.join().unwrap_or_default();
        match stop.load(Ordering::Acquire) {
            1 => return Err(ProcError::Cancelled),
            2 => return Err(ProcError::TimedOut),
            _ => {}
        }
        let status = status.map_err(ProcError::Io)?;
        let value = consumed.map_err(ProcError::Io)?;
        if !status.success() {
            return Err(ProcError::Failed(tail));
        }
        Ok(value)
    })
}

/// Kill-on-close Job Object holding one tool process and everything it starts.
#[cfg(windows)]
struct ProcessTree(Option<windows_sys::Win32::Foundation::HANDLE>);

#[cfg(windows)]
impl ProcessTree {
    fn new(child: &std::process::Child) -> Self {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            SetInformationJobObject,
        };
        // SAFETY: plain Win32 calls on a handle we own; `info` outlives the call. A failure
        // leaves the child without a job (killed alone, as before), never unsafe.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                log::warn!("CreateJobObjectW failed");
                return Self(None);
            }
            let tree = Self(Some(job));
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of_val(&info) as u32,
            ) != 0
                && AssignProcessToJobObject(job, child.as_raw_handle()) != 0;
            if !ok {
                log::warn!("tool process not placed in a job object");
            }
            tree
        }
    }

    fn kill(&self) {
        if let Some(job) = self.0 {
            // SAFETY: `job` is open until drop.
            unsafe { windows_sys::Win32::System::JobObjects::TerminateJobObject(job, 1) };
        }
    }
}

#[cfg(windows)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            // SAFETY: closing our own handle; kill-on-close ends what is still running.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(job) };
        }
    }
}

// SAFETY: a job handle may be used from any thread.
#[cfg(windows)]
unsafe impl Sync for ProcessTree {}

#[cfg(not(windows))]
struct ProcessTree;

#[cfg(not(windows))]
impl ProcessTree {
    fn new(_: &std::process::Child) -> Self {
        Self
    }
    fn kill(&self) {}
}

/// Last ~4 KB of a stream, lossy UTF-8.
fn stderr_tail(mut r: impl Read) -> String {
    const KEEP: usize = 4096;
    let mut tail = Vec::new();
    let mut buf = [0u8; 8192];
    while let Ok(n) = r.read(&mut buf) {
        if n == 0 {
            break;
        }
        tail.extend_from_slice(&buf[..n]);
        if tail.len() > 2 * KEEP {
            tail.drain(..tail.len() - KEEP);
        }
    }
    let start = tail.len().saturating_sub(KEEP);
    String::from_utf8_lossy(&tail[start..]).into_owned()
}

// ---------- ffmpeg helpers (PCM only by pipe; nothing written but `out`) ----------

const SAMPLE_RATE: usize = 44_100;
/// Same ceiling as manual generation (analysis.rs).
const MAX_FRAMES: usize = 20 * 60 * SAMPLE_RATE;
const FFMPEG_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// yt-dlp and ffmpeg only say "disk full" in their stderr.
pub fn out_of_space(tail: &str) -> bool {
    [
        "No space left on device",
        "Errno 28",
        "There is not enough space on the disk",
    ]
    .iter()
    .any(|p| tail.contains(p))
}

fn analysis_failed(what: &str, e: &ProcError) -> AppError {
    log::warn!("ffmpeg {what} failed: {e:?}");
    match e {
        ProcError::Cancelled => AppError::new("cancelled", "Operação cancelada."),
        ProcError::Failed(tail) if out_of_space(tail) => {
            AppError::new("disk_full", crate::error::DISK_FULL)
        }
        ProcError::Io(io) if io.kind() == std::io::ErrorKind::StorageFull => {
            AppError::new("disk_full", crate::error::DISK_FULL)
        }
        ProcError::Io(io) if io.kind() == std::io::ErrorKind::FileTooLarge => AppError::new(
            "analysis_failed",
            "A música passa de 20 minutos; o preparo automático aceita até 20.",
        ),
        _ => AppError::new(
            "analysis_failed",
            "Não foi possível processar o áudio deste vídeo.",
        ),
    }
}

/// B3: a downloaded file is read as a local file only, by the demuxer of its extension (an
/// "mp4" that is really an HLS/concat playlist cannot pull in other files or the network).
/// Only the containers yt-dlp gives us are accepted.
fn file_input(cmd: &mut Command, media: &Path) -> AppResult<()> {
    let ext = media
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let demuxer = match ext.as_deref() {
        Some("mp4" | "m4a" | "mov") => "mp4",
        Some("webm" | "mkv") => "matroska",
        _ => {
            log::warn!("ffmpeg input refused: {}", media.display());
            return Err(AppError::new(
                "analysis_failed",
                "Formato de arquivo não suportado para o preparo.",
            ));
        }
    };
    cmd.args(["-protocol_whitelist", "file", "-f", demuxer]);
    let mut url = std::ffi::OsString::from("file:");
    url.push(media);
    cmd.arg("-i").arg(url);
    Ok(())
}

/// Decodes the audio of `media` to stereo f32 at 44.1 kHz (L, R). Err analysis_failed/cancelled.
pub fn decode_stereo_44k(
    tools: &Tools,
    media: &Path,
    cancel: &AtomicBool,
) -> AppResult<(Vec<f32>, Vec<f32>)> {
    let mut cmd = command(&tools.ffmpeg);
    cmd.args(["-nostdin", "-v", "error"]);
    file_input(&mut cmd, media)?;
    cmd.args(["-vn", "-ac", "2", "-ar", "44100", "-f", "f32le", "pipe:1"]);
    run(cmd, FFMPEG_TIMEOUT, cancel, None, |out| {
        deinterleave(BufReader::with_capacity(1 << 20, out), MAX_FRAMES)
    })
    .map_err(|e| analysis_failed("decode", &e))
}

fn deinterleave(mut r: impl Read, max_frames: usize) -> std::io::Result<(Vec<f32>, Vec<f32>)> {
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut frame = [0u8; 8];
    loop {
        match r.read_exact(&mut frame) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }
        if left.len() == max_frames {
            return Err(std::io::ErrorKind::FileTooLarge.into());
        }
        let [a, b] = frame.as_chunks::<4>().0 else {
            unreachable!("8 bytes = 2 samples")
        };
        left.push(f32::from_le_bytes(*a));
        right.push(f32::from_le_bytes(*b));
    }
    Ok((left, right))
}

fn interleave(left: &[f32], right: &[f32], out: &mut impl Write) -> std::io::Result<()> {
    const BLOCK: usize = 1 << 14;
    let mut buf = Vec::with_capacity(BLOCK * 8);
    for (l, r) in left.chunks(BLOCK).zip(right.chunks(BLOCK)) {
        buf.clear();
        for (a, b) in l.iter().zip(r) {
            buf.extend_from_slice(&a.to_le_bytes());
            buf.extend_from_slice(&b.to_le_bytes());
        }
        out.write_all(&buf)?;
    }
    Ok(())
}

/// Copies the video stream of `video` and replaces its audio with L/R (AAC) into `out` (mp4).
pub fn remux_audio(
    tools: &Tools,
    video: &Path,
    left: &[f32],
    right: &[f32],
    out: &Path,
) -> AppResult<()> {
    if left.len() != right.len() || left.is_empty() {
        return Err(AppError::invalid_input("Áudio inválido para o remux."));
    }
    let mut cmd = command(&tools.ffmpeg);
    cmd.args(["-nostdin", "-v", "error", "-y"]);
    file_input(&mut cmd, video)?;
    cmd.args([
        "-protocol_whitelist",
        "pipe",
        "-f",
        "f32le",
        "-ar",
        "44100",
        "-ac",
        "2",
    ])
    .args(["-i", "pipe:0"])
    .args(["-map", "0:v:0", "-map", "1:a:0", "-c:v", "copy"])
    .args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"])
    .arg(out);
    let feed = |stdin: &mut ChildStdin| interleave(left, right, stdin);
    run(
        cmd,
        FFMPEG_TIMEOUT,
        &AtomicBool::new(false),
        Some(&feed),
        read_to_end,
    )
    .map(drop)
    .map_err(|e| {
        let _ = std::fs::remove_file(out);
        analysis_failed("remux", &e)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accepted() -> InstalledTools {
        InstalledTools {
            yt_dlp_version: "2026.10.26".into(),
            ffmpeg_version: "9.1".into(),
            accepted_ms: 1,
            yt_dlp_sha256: None,
        }
    }

    #[test]
    fn a_full_disk_during_a_download_says_so() {
        struct Full(usize);
        impl Write for Full {
            fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
                if self.0 < b.len() {
                    return Err(std::io::Error::from(std::io::ErrorKind::StorageFull));
                }
                self.0 -= b.len();
                Ok(b.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let body = vec![7u8; 64 * 1024];
        let base = test_http::serve(vec![("/f", body.clone())], 1);
        let err = tauri::async_runtime::block_on(async {
            let resp = test_http::client()
                .get(format!("{base}/f"))
                .send()
                .await
                .unwrap();
            write_capped(resp, "f", body.len() as u64, &mut Full(1000), &|_| {}).await
        })
        .unwrap_err();
        assert_eq!(
            (err.code, err.message.as_str()),
            ("disk_full", crate::error::DISK_FULL)
        );
    }

    #[test]
    fn ffmpeg_out_of_space_is_a_full_disk() {
        let full = analysis_failed(
            "remux",
            &ProcError::Failed("av_interleaved_write_frame(): No space left on device".into()),
        );
        assert_eq!(full.code, "disk_full");
        let windows = analysis_failed(
            "decode",
            &ProcError::Failed(
                "Error writing trailer: There is not enough space on the disk.".into(),
            ),
        );
        assert_eq!(windows.code, "disk_full");
        let other = analysis_failed("decode", &ProcError::Failed("Invalid data found".into()));
        assert_eq!(other.code, "analysis_failed");
    }

    #[test]
    fn remove_takes_the_leftovers_of_cut_installs() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("tools");
        // tools.new: closed during the download; tools.old: closed (or locked) during the swap.
        for d in [
            dir.clone(),
            dir.with_extension("new"),
            dir.with_extension("old"),
        ] {
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("ffmpeg.exe"), b"x").unwrap();
        }
        remove_in(&dir).unwrap();
        let left: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert!(left.is_empty(), "{left:?}");
        remove_in(&dir).unwrap(); // nothing installed: still fine
    }

    #[test]
    fn installed_needs_acceptance_and_both_files() {
        let dir = tempfile::tempdir().unwrap();
        let accepted = accepted();
        let code = |a| installed_in(dir.path(), a).unwrap_err().code;
        assert_eq!(code(Some(&accepted)), "tools_not_installed");
        std::fs::write(dir.path().join("yt-dlp.exe"), b"x").unwrap();
        std::fs::write(dir.path().join("ffmpeg.exe"), b"x").unwrap();
        assert_eq!(
            code(None),
            "tools_not_installed",
            "files without acceptance"
        );
        let t = installed_in(dir.path(), Some(&accepted)).unwrap();
        assert_eq!(t.ffmpeg, dir.path().join("ffmpeg.exe"));
        std::fs::remove_file(dir.path().join("ffmpeg.exe")).unwrap();
        assert_eq!(code(Some(&accepted)), "tools_not_installed", "one missing");
    }

    fn sha(bytes: &[u8]) -> String {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f");
        std::fs::write(&p, bytes).unwrap();
        song_analysis::sha256_file(&p).unwrap()
    }

    fn zip_with(entry: &str, content: &[u8]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        w.start_file(entry, opts).unwrap();
        w.write_all(content).unwrap();
        w.finish().unwrap().into_inner()
    }

    /// Synthetic pins: a plain exe and a zipped one, hashes of local bytes.
    fn fake_pins(exe: &[u8], zip: &[u8]) -> [Pinned; 2] {
        let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
        [
            Pinned {
                sha256: leak(sha(exe)),
                size: exe.len() as u64,
                ..PINNED[0]
            },
            Pinned {
                sha256: leak(sha(zip)),
                size: zip.len() as u64,
                zip_entry: Some("pkg/bin/ffmpeg.exe"),
                ..PINNED[1]
            },
        ]
    }

    #[test]
    fn installs_verified_downloads_and_records_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(&tmp.path().join("t.db")).unwrap();
        let (dir, staging) = (tmp.path().join("tools"), tmp.path().join("tools.new"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("old.txt"), b"previous install").unwrap();
        let zip = zip_with("pkg/bin/ffmpeg.exe", b"ffmpeg-bytes");
        let pins = fake_pins(b"yt-bytes", &zip);
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::write(staging.join(pins[0].file_name), b"yt-bytes").unwrap();
        std::fs::write(staging.join(pins[1].file_name), &zip).unwrap();

        let got = finish_install(&mut conn, &pins, &staging, &dir).unwrap();
        assert_eq!(
            (got.yt_dlp_version.as_str(), got.ffmpeg_version.as_str()),
            ("2026.10.26", "9.1")
        );
        assert_eq!(std::fs::read(dir.join("yt-dlp.exe")).unwrap(), b"yt-bytes");
        assert_eq!(
            std::fs::read(dir.join("ffmpeg.exe")).unwrap(),
            b"ffmpeg-bytes"
        );
        assert!(!dir.join("old.txt").exists() && !staging.exists());
        assert!(!dir.join(pins[1].file_name).exists(), "archive removed");
        assert_eq!(settings::load(&conn).unwrap().youtube_tools, Some(got));
        let s = status(&conn, &dir).unwrap();
        assert!(s.installed.is_some());
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["known"][0]["name"], "ytDlp");
        assert_eq!(json["known"][1]["sizeBytes"], 119_467_219);
        assert!(json["installed"]["acceptedMs"].is_i64());
    }

    #[test]
    fn tampered_download_installs_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = crate::db::open(&tmp.path().join("t.db")).unwrap();
        let (dir, staging) = (tmp.path().join("tools"), tmp.path().join("tools.new"));
        let zip = zip_with("pkg/bin/ffmpeg.exe", b"ffmpeg-bytes");
        let pins = fake_pins(b"yt-bytes", &zip);
        let mut tampered = zip.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 1; // same size, different hash
        for (yt, ff) in [
            (b"yt-bytes".to_vec(), tampered),
            (b"yt-bytez".to_vec(), zip.clone()),
            (b"yt-bytes!".to_vec(), zip.clone()), // wrong size
        ] {
            std::fs::create_dir_all(&staging).unwrap();
            std::fs::write(staging.join(pins[0].file_name), yt).unwrap();
            std::fs::write(staging.join(pins[1].file_name), ff).unwrap();
            let err = finish_install(&mut conn, &pins, &staging, &dir).unwrap_err();
            assert_eq!(err.code, "tool_checksum_mismatch");
            assert!(err.message.contains("com defeito"));
            assert!(!dir.exists(), "nothing installed");
            assert_eq!(settings::load(&conn).unwrap().youtube_tools, None);
            std::fs::remove_dir_all(&staging).unwrap();
        }
    }

    #[test]
    fn pinned_table_is_consistent() {
        for p in PINNED {
            assert_eq!(p.sha256.len(), 64);
            assert!(
                p.sha256
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            );
            assert!(p.url.starts_with("https://github.com/") && p.url.contains(p.version));
            assert!(p.page_url.starts_with("https://github.com/"));
        }
    }

    #[test]
    fn pcm_interleave_roundtrip() {
        let left: Vec<f32> = (0..40_000).map(|i| i as f32 / 40_000.0).collect();
        let right: Vec<f32> = left.iter().map(|x| -x).collect();
        let mut bytes = Vec::new();
        interleave(&left, &right, &mut bytes).unwrap();
        assert_eq!(bytes.len(), left.len() * 8);
        bytes.push(7); // trailing partial frame is dropped
        let (l, r) = deinterleave(&bytes[..], usize::MAX).unwrap();
        assert_eq!((l, r), (left.clone(), right));
        let err = deinterleave(&bytes[..], 10).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::FileTooLarge);
    }

    #[test]
    fn busy_guard_is_exclusive() {
        let g = BusyGuard::acquire().unwrap();
        assert_eq!(BusyGuard::acquire().err().unwrap().code, "busy");
        assert!(
            ToolsInUse::acquire()
                .err()
                .unwrap()
                .message
                .contains("instaladas")
        );
        drop(g);
        // B1: install/update/remove wait for searches and jobs.
        let (a, b) = (
            ToolsInUse::acquire().unwrap(),
            ToolsInUse::acquire().unwrap(),
        );
        assert!(
            BusyGuard::acquire()
                .err()
                .unwrap()
                .message
                .contains("em uso")
        );
        drop(a);
        assert_eq!(BusyGuard::acquire().err().unwrap().code, "busy");
        drop(b);
        drop(BusyGuard::acquire().unwrap());
    }

    /// cmd.exe → ffmpeg (a grandchild, like yt-dlp → ffmpeg): cancel must stop both.
    #[test]
    #[ignore = "needs ffmpeg.exe in MON_TOOLS_DIR"]
    fn cancel_kills_grandchildren() {
        let dir = PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"));
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path().join("g.wav");
        let mut cmd = command(Path::new("cmd.exe"));
        // cmd.exe reads "/" as a switch: backslashes only.
        let ffmpeg = dir.join("ffmpeg.exe").to_string_lossy().replace('/', "\\");
        cmd.arg("/c")
            .arg(ffmpeg)
            .args(["-nostdin", "-v", "error", "-re", "-f", "lavfi", "-i"])
            .args(["sine=duration=60", "-y"])
            .arg(&out);
        let cancel = AtomicBool::new(false);
        let started = Instant::now();
        let r = std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_secs(4));
                cancel.store(true, Ordering::Relaxed);
            });
            run(cmd, Duration::from_secs(120), &cancel, None, read_to_end)
        });
        assert!(matches!(r, Err(ProcError::Cancelled)), "{r:?}");
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "returned promptly"
        );
        std::thread::sleep(Duration::from_millis(500));
        let size = || std::fs::metadata(&out).map_or(0, |m| m.len());
        let a = size();
        std::thread::sleep(Duration::from_millis(1500));
        assert!(a > 0, "ffmpeg ran");
        assert_eq!(size(), a, "ffmpeg stopped writing");
    }

    /// Network: downloads the pinned yt-dlp (23 MB) over HTTPS and verifies it.
    #[test]
    #[ignore = "downloads from github.com"]
    fn real_download_matches_pin() {
        let tmp = tempfile::tempdir().unwrap();
        let dest = tmp.path().join("yt");
        let calls = Mutex::new(Vec::new());
        let progress = |p: ToolsProgress| lock(&calls).push(p.fraction);
        tauri::async_runtime::block_on(async {
            download(&http_client().unwrap(), &PINNED[0], &dest, &progress).await
        })
        .unwrap();
        verify(&dest, &PINNED[0]).unwrap();
        let calls = calls.into_inner().unwrap();
        assert!(calls.len() > 10 && calls.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(calls.last(), Some(&1.0));
    }

    /// Real tools. Set MON_TOOLS_DIR to a folder with the pinned yt-dlp.exe and
    /// ffmpeg-9.1-essentials_build.zip. Media is synthetic (ffmpeg lavfi), never committed.
    #[test]
    #[ignore = "needs the real pinned downloads in MON_TOOLS_DIR"]
    fn real_tools_verify_decode_and_remux() {
        let src = PathBuf::from(std::env::var("MON_TOOLS_DIR").expect("MON_TOOLS_DIR"));
        let tmp = tempfile::tempdir().unwrap();
        let staging = tmp.path().join("staging");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::copy(src.join("yt-dlp.exe"), staging.join(PINNED[0].file_name)).unwrap();
        std::fs::copy(
            src.join("ffmpeg-9.1-essentials_build.zip"),
            staging.join(PINNED[1].file_name),
        )
        .unwrap();
        let mut conn = crate::db::open(&tmp.path().join("t.db")).unwrap();
        let dir = tmp.path().join("tools");
        finish_install(&mut conn, &PINNED, &staging, &dir).unwrap();
        let tools = installed_in(&dir, Some(&accepted())).unwrap();
        let cancel = AtomicBool::new(false);

        let mut cmd = command(&tools.yt_dlp);
        cmd.args(["--ignore-config", "--version"]);
        let v = run(cmd, Duration::from_secs(60), &cancel, None, read_to_end).unwrap();
        assert_eq!(String::from_utf8_lossy(&v).trim(), "2026.10.26");

        // 3 s synthetic clip: test pattern + 440 Hz left / 660 Hz right.
        let clip = tmp.path().join("clip.mp4");
        let mut cmd = command(&tools.ffmpeg);
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc=duration=3:size=320x240:rate=25",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:duration=3:sample_rate=48000",
        ])
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=660:duration=3:sample_rate=48000",
        ])
        .args([
            "-filter_complex",
            "[1:a][2:a]join=inputs=2:channel_layout=stereo[a]",
        ])
        .args([
            "-map",
            "0:v",
            "-map",
            "[a]",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&clip);
        run(cmd, Duration::from_secs(120), &cancel, None, read_to_end).unwrap();

        let (l, r) = decode_stereo_44k(&tools, &clip, &cancel).unwrap();
        assert!((l.len() as i64 - 3 * 44_100).abs() < 4_410, "{}", l.len());
        let energy = |x: &[f32]| x.iter().map(|s| s * s).sum::<f32>() / x.len() as f32;
        assert!(energy(&l) > 1e-3 && energy(&r) > 1e-3);

        let out = tmp.path().join("out.mp4");
        let silent = vec![0f32; l.len()];
        remux_audio(&tools, &clip, &silent, &r, &out).unwrap();
        let (l2, r2) = decode_stereo_44k(&tools, &out, &cancel).unwrap();
        assert!(energy(&l2) < 1e-6, "left replaced by silence");
        assert!(energy(&r2) > 1e-3);

        // B3: an "mp4" that is really a playlist pointing at a local file is not followed.
        let secret = tmp.path().join("secret.wav");
        std::fs::copy(&out, &secret).unwrap();
        let fake = tmp.path().join("fake.mp4");
        let playlist = format!(
            "#EXTM3U
#EXT-X-TARGETDURATION:5
#EXTINF:5,
file:{}
#EXT-X-ENDLIST
",
            secret.display()
        );
        std::fs::write(&fake, playlist).unwrap();
        assert_eq!(
            decode_stereo_44k(&tools, &fake, &cancel).unwrap_err().code,
            "analysis_failed"
        );
        let fake_m3u = tmp.path().join("fake.m3u8");
        std::fs::copy(&fake, &fake_m3u).unwrap();
        assert!(
            decode_stereo_44k(&tools, &fake_m3u, &cancel).is_err(),
            "unknown extension: file protocol only, no hls"
        );

        // Cancel kills the process.
        cancel.store(true, Ordering::Relaxed);
        let err = decode_stereo_44k(&tools, &clip, &cancel).unwrap_err();
        assert_eq!(err.code, "cancelled");
    }
}
