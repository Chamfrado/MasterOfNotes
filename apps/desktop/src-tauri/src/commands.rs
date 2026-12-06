//! Tauri commands for settings and library. Names match `apps/desktop/src/lib/ipc.ts` 1:1.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use notify_debouncer_full::notify::{EventKind, RecursiveMode};
use notify_debouncer_full::{DebounceEventResult, Debouncer, RecommendedCache, new_debouncer};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Emitter, Manager, Runtime, State};

use crate::error::{AppError, AppResult};
use crate::library::{self, ScanSummary, Song, SongPatch, lock};
use crate::settings::{self, AppSettings};

type Watcher = Debouncer<notify_debouncer_full::notify::RecommendedWatcher, RecommendedCache>;

pub struct AppState {
    /// Err when the database could not be opened/migrated (SPEC-001 R4): every command
    /// returns that error so the UI can show the file path. Nothing is deleted.
    db: Result<Mutex<Connection>, AppError>,
    /// One scan at a time (watcher, rescan and folder change can overlap).
    scan_lock: Mutex<()>,
    watcher: Mutex<Option<Watcher>>,
    /// The watcher reported an error (e.g. its volume vanished): the rearm check replaces it.
    watcher_failed: AtomicBool,
}

impl AppState {
    pub fn new(db: AppResult<Connection>) -> Self {
        Self {
            db: db.map(Mutex::new),
            scan_lock: Mutex::new(()),
            watcher: Mutex::new(None),
            watcher_failed: AtomicBool::new(false),
        }
    }

    pub fn db(&self) -> AppResult<&Mutex<Connection>> {
        self.db.as_ref().map_err(Clone::clone)
    }
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    settings::load(&lock(state.db()?))
}

#[tauri::command]
pub async fn update_settings(
    window: tauri::Window,
    state: State<'_, AppState>,
    patch: Map<String, Value>,
) -> AppResult<AppSettings> {
    if window.label() == crate::tv_window::LABEL {
        crate::tv_window::check_tv_settings(&patch)?;
    }
    settings::update(&mut lock(state.db()?), patch)
}

#[tauri::command]
pub async fn set_library_folder(
    app: AppHandle,
    path: String,
    recursive: bool,
) -> AppResult<ScanSummary> {
    blocking(move || {
        let root = PathBuf::from(&path);
        if !root.is_absolute() {
            return Err(AppError::invalid_input("Caminho de pasta inválido."));
        }
        if !root.is_dir() {
            return Err(AppError::new(
                "library_folder_not_found",
                format!("A pasta {path} não foi encontrada ou não está acessível."),
            ));
        }
        // B6 (security review): never index (and serve) a whole drive.
        if root.parent().is_none() {
            return Err(AppError::invalid_input(
                "Escolha uma pasta de músicas, não a unidade inteira.",
            ));
        }
        // Scan, setting and watcher under one scan_lock: a rearm or a late watcher event of
        // the previous folder re-reads the setting under it (scan_configured) and steps aside.
        let state = app.state::<AppState>();
        let _scan = lock(&state.scan_lock);
        let summary = scan_held(&app, &root, recursive)?;
        settings::write(
            &mut lock(state.db()?),
            json!({"libraryFolder": path, "recursiveScan": recursive})
                .as_object()
                .cloned()
                .unwrap_or_default(),
        )?;
        start_watcher(&app, &root, recursive);
        Ok(summary)
    })
    .await
}

#[tauri::command]
pub async fn rescan_library(app: AppHandle) -> AppResult<ScanSummary> {
    blocking(move || {
        scan_configured(&app, None, false)?.ok_or_else(|| {
            AppError::new(
                "no_library_folder",
                "Nenhuma pasta de biblioteca foi escolhida.",
            )
        })
    })
    .await
}

#[tauri::command]
pub async fn list_songs(state: State<'_, AppState>) -> AppResult<Vec<Song>> {
    library::list_songs(&lock(state.db()?))
}

#[tauri::command]
pub async fn update_song(
    state: State<'_, AppState>,
    id: String,
    patch: SongPatch,
) -> AppResult<Song> {
    library::update_song(&lock(state.db()?), &id, patch)
}

/// Startup (SPEC-002 R11): the saved catalog is served immediately; scope, rescan and
/// watcher are restored in the background.
pub fn restore_library(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut seen: Seen = None;
        let result = (|| -> AppResult<()> {
            let s = settings::load(&lock(app.state::<AppState>().db()?))?;
            let Some(folder) = s.library_folder else {
                return Ok(());
            };
            let root = PathBuf::from(folder);
            seen = Some((root.clone(), root.is_dir()));
            allow_library_files(&app)?; // saved catalog playable before the rescan ends
            scan_configured(&app, Some(&root), true)?;
            Ok(())
        })();
        if let Err(e) = result {
            log::warn!("library restore failed: {e}");
        }
        loop {
            std::thread::sleep(REARM_EVERY);
            if let Err(e) = rearm_tick(&app, &mut seen) {
                log::warn!("library rearm failed: {e}");
            }
        }
    });
}

/// The library folder the rearm check saw last, and whether it was there.
type Seen = Option<(PathBuf, bool)>;

const REARM_EVERY: Duration = Duration::from_secs(5);

/// Rearms the library when its folder comes back (external drive reconnected): a folder
/// missing at startup never got a watcher, and the watcher of a vanished volume never fires
/// again. ponytail: polls `is_dir` every 5 s; device-change notifications if that ever matters.
fn rearm_tick<R: Runtime>(app: &AppHandle<R>, seen: &mut Seen) -> AppResult<()> {
    let s = settings::load(&lock(app.state::<AppState>().db()?))?;
    let Some(folder) = s.library_folder else {
        *seen = None;
        return Ok(());
    };
    let root = PathBuf::from(folder);
    let there = root.is_dir();
    // A return of the folder, or a watcher that is gone or failed while the folder stayed (a
    // watch that could not start, a volume that vanished and came back between two ticks and
    // made the watcher report an error). A new folder chosen meanwhile was set up by
    // set_library_folder: scan_configured re-reads the setting under the lock.
    let came_back = matches!(seen, Some((r, false)) if *r == root);
    let state = app.state::<AppState>();
    let unwatched = lock(&state.watcher).is_none() || state.watcher_failed.load(Ordering::Relaxed);
    *seen = Some((root.clone(), there));
    if there && (came_back || unwatched) {
        log::info!("library folder {}: rescan and watch", root.display());
        // ponytail: a folder that can never be watched is rescanned every tick (cheap:
        // unchanged files are not re-hashed); back off if that ever shows up.
        scan_configured(app, Some(&root), true)?;
    }
    Ok(())
}

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| {
        log::error!("background task failed: {e}");
        AppError::new("internal", "Falha interna ao processar a biblioteca. Feche e abra o app de novo. Se continuar, veja Solução de problemas no guia.")
    })?
}

/// Law 09: the asset protocol serves only the indexed video files (scanner output: supported
/// extensions inside the library folder), never the whole folder. Tauri's runtime scope API
/// escapes patterns, so files are allowed one by one; patterns live in a set (no duplicates).
// ponytail: one pattern per song, linear match per request; fine for thousands of songs.
fn allow_library_files<R: Runtime>(app: &AppHandle<R>) -> AppResult<()> {
    let state = app.state::<AppState>();
    let paths: Vec<String> = {
        let conn = lock(state.db()?);
        let mut stmt = conn.prepare("SELECT path FROM songs WHERE available = 1")?;
        stmt.query_map([], |r| r.get(0))?
            .collect::<Result<_, _>>()?
    };
    let scope = app.asset_protocol_scope();
    for p in &paths {
        if let Err(e) = scope.allow_file(p) {
            log::warn!("asset scope for {p}: {e}");
        }
    }
    Ok(())
}

/// Scans the configured library folder with `scan_lock` held, reading the setting under it: a
/// scan for a folder that is no longer the library (`expected`, from a late watcher event or a
/// rearm) is skipped, so it never replaces the catalog of a folder chosen meanwhile. `rewatch`
/// restarts the watcher under the same lock. None: no folder, or not the expected one.
fn scan_configured<R: Runtime>(
    app: &AppHandle<R>,
    expected: Option<&Path>,
    rewatch: bool,
) -> AppResult<Option<ScanSummary>> {
    let state = app.state::<AppState>();
    let _scan = lock(&state.scan_lock);
    let s = settings::load(&lock(state.db()?))?;
    let Some(folder) = s.library_folder.map(PathBuf::from) else {
        return Ok(None);
    };
    if expected.is_some_and(|e| e != folder) {
        log::info!(
            "scan of {} skipped: no longer the library",
            folder.display()
        );
        return Ok(None);
    }
    let summary = scan_held(app, &folder, s.recursive_scan)?;
    if rewatch {
        start_watcher(app, &folder, s.recursive_scan);
    }
    Ok(Some(summary))
}

/// The scan itself; the caller holds `scan_lock` (one scan at a time).
fn scan_held<R: Runtime>(
    app: &AppHandle<R>,
    root: &Path,
    recursive: bool,
) -> AppResult<ScanSummary> {
    let state = app.state::<AppState>();
    let (summary, change) = library::scan(state.db()?, root, recursive)?;
    allow_library_files(app)?;
    if !change.is_empty()
        && let Err(e) = app.emit("library://changed", &change)
    {
        log::warn!("emit library://changed: {e}");
    }
    Ok(summary)
}

/// Replaces the current watcher. Any non-access event under the folder triggers a rescan
/// (cheap: unchanged files are not re-hashed), which emits `library://changed`.
fn start_watcher<R: Runtime>(app: &AppHandle<R>, root: &Path, recursive: bool) {
    let handle = app.clone();
    let scan_root = root.to_path_buf();
    let debouncer = new_debouncer(
        Duration::from_millis(1500),
        None,
        move |res: DebounceEventResult| match res {
            Ok(events)
                if events
                    .iter()
                    .any(|e| !matches!(e.kind, EventKind::Access(_))) =>
            {
                if let Err(e) = scan_configured(&handle, Some(&scan_root), false) {
                    log::warn!("watcher rescan failed: {e}");
                }
            }
            Ok(_) => {}
            Err(errors) => {
                log::warn!("watcher errors: {errors:?}");
                handle
                    .state::<AppState>()
                    .watcher_failed
                    .store(true, Ordering::Relaxed);
            }
        },
    );
    let mode = if recursive {
        RecursiveMode::Recursive
    } else {
        RecursiveMode::NonRecursive
    };
    let watcher = debouncer.and_then(|mut d| d.watch(root, mode).map(|_| d));
    let state = app.state::<AppState>();
    let mut slot = lock(&state.watcher);
    match watcher {
        Ok(w) => {
            *slot = Some(w);
            state.watcher_failed.store(false, Ordering::Relaxed);
        }
        Err(e) => {
            *slot = None;
            log::warn!("cannot watch {}: {e}", root.display());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_library_rearms_when_its_folder_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("drive").join("Karaoke");
        let app = tauri::test::mock_app();
        app.manage(AppState::new(crate::db::open(&dir.path().join("t.db"))));
        let state = app.state::<AppState>();
        let mut patch = Map::new();
        patch.insert("libraryFolder".into(), json!(lib.to_string_lossy()));
        settings::write(&mut lock(state.db().unwrap()), patch).unwrap();
        let songs = || {
            library::list_songs(&lock(state.db().unwrap()))
                .unwrap()
                .len()
        };
        let watching = || lock(&state.watcher).is_some();

        // Drive unplugged at startup: nothing to scan or watch.
        let mut seen: Seen = Some((lib.clone(), false));
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert!(!watching());
        // Plugged in, with a song added elsewhere meanwhile: scanned and watched.
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("a.mp4"), b"a").unwrap();
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert_eq!((songs(), watching()), (1, true));
        // Still there: no rescan each tick.
        std::fs::write(lib.join("b.mp4"), b"b").unwrap();
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert_eq!(seen, Some((lib.clone(), true)));
        // Unplugged and plugged again: rescanned (the old watcher saw nothing). A real unplug
        // kills the watch handle; here it is dropped so Windows lets the folder be renamed.
        *lock(&state.watcher) = None;
        std::fs::rename(dir.path().join("drive"), dir.path().join("away")).unwrap();
        rearm_tick(app.handle(), &mut seen).unwrap();
        std::fs::rename(dir.path().join("away"), dir.path().join("drive")).unwrap();
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert_eq!((songs(), watching()), (2, true));
    }

    /// A mock app with its database and the library folder set to `lib`.
    fn app_with_library(dir: &Path, lib: &Path) -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_app();
        app.manage(AppState::new(crate::db::open(&dir.join("t.db"))));
        let mut patch = Map::new();
        patch.insert("libraryFolder".into(), json!(lib.to_string_lossy()));
        settings::write(&mut lock(app.state::<AppState>().db().unwrap()), patch).unwrap();
        app
    }

    #[test]
    fn the_rearm_arms_a_missing_watcher_when_the_folder_is_there() {
        // T-022-33 (2): a watch that failed, or a watcher that died, while the folder stayed.
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("Karaoke");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("a.mp4"), b"a").unwrap();
        let app = app_with_library(dir.path(), &lib);
        let state = app.state::<AppState>();
        let mut seen: Seen = Some((lib.clone(), true));
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert!(lock(&state.watcher).is_some(), "watcher armed");
        assert_eq!(
            library::list_songs(&lock(state.db().unwrap()))
                .unwrap()
                .len(),
            1
        );
        // A watcher that reported an error (its volume vanished) is replaced, with a rescan.
        // The live one is swapped for a watcher of another folder so it cannot scan b.mp4.
        let other = dir.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        start_watcher(app.handle(), &other, false);
        state.watcher_failed.store(true, Ordering::Relaxed);
        std::fs::write(lib.join("b.mp4"), b"b").unwrap();
        rearm_tick(app.handle(), &mut seen).unwrap();
        assert!(
            !state.watcher_failed.load(Ordering::Relaxed),
            "flag cleared"
        );
        let songs = library::list_songs(&lock(state.db().unwrap())).unwrap();
        assert_eq!(songs.len(), 2, "rescanned");
    }

    #[test]
    fn a_stale_watcher_does_not_scan_a_folder_that_is_no_longer_the_library() {
        // T-022-33 (1): the watcher (or rearm) of folder Y fires after the user chose X.
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("Y"), dir.path().join("X"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        let app = app_with_library(dir.path(), &new);
        start_watcher(app.handle(), &old, false);
        std::fs::write(old.join("from-y.mp4"), b"y").unwrap();
        std::thread::sleep(Duration::from_secs(4)); // debounce 1.5 s + a scan
        let state = app.state::<AppState>();
        let songs = library::list_songs(&lock(state.db().unwrap())).unwrap();
        assert!(songs.is_empty(), "catalog took the old folder: {songs:?}");
    }

    #[test]
    fn asset_scope_allows_only_indexed_videos() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("song.mp4"), b"video").unwrap();
        std::fs::write(lib.join("secret.txt"), b"x").unwrap();
        let app = tauri::test::mock_app();
        app.manage(AppState::new(crate::db::open(&dir.path().join("t.db"))));
        scan_held(app.handle(), &lib, true).unwrap();
        let scope = app.asset_protocol_scope();
        assert!(scope.is_allowed(lib.join("song.mp4")));
        assert!(!scope.is_allowed(lib.join("secret.txt")));
        assert!(!scope.is_allowed(&lib));
    }
}
