//! Speech recognition model, downloaded by the app with consent (SPEC-019 R2, ADR-0007).
//!
//! Same pattern as the YouTube tools: pinned URL + size + SHA-256 per file, HTTPS, staging
//! folder, atomic swap into `app_data/models/speech/<id>/`, then `settings.speechModel`.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use serde::Serialize;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use crate::commands::AppState;
use crate::db::now_ms;
use crate::error::{AppError, AppResult};
use crate::library::lock;
use crate::settings::{self, InstalledSpeechModel};
use crate::tools;

/// Same shape as `speech::KnownSpeechModel` (contracts.md §2.10).
#[derive(Debug, Clone, Copy)]
pub struct KnownSpeechModel {
    /// SHA-256 hex of the package.
    pub id: &'static str,
    pub name: &'static str,
    /// (file name, url, bytes, sha256)
    pub files: &'static [(&'static str, &'static str, u64, &'static str)],
    pub page_url: &'static str,
    pub license: &'static str,
    pub languages: &'static [&'static str],
}

/// Pinned revision of the Hugging Face repo + file path.
macro_rules! whisper_base {
    ($path:literal) => {
        concat!(
            "https://huggingface.co/onnx-community/whisper-base/resolve/27a07b4b52b3a4c5886134bb4320e93e1a4bbc7c/",
            $path
        )
    };
}

// ponytail: local copy of the list Agent 2 measured (T-019-01, provisional until the sung-voice
// check); replaced by `speech::known_speech_models()` when crates/speech is in main.
const KNOWN: &[KnownSpeechModel] = &[KnownSpeechModel {
    // Package id = SHA-256 of "name:sha256\n" per file, sorted by name (coordinator): any
    // file change makes a new id and folder. Recomputed by `package_id_matches_the_files`.
    id: "e627386cf16b3a06e088be650c030be5b17ba5391250ed5fcbebc018226a8824",
    name: "Whisper base (multilíngue)",
    files: &[
        (
            "encoder_model_quantized.onnx",
            whisper_base!("onnx/encoder_model_quantized.onnx"),
            23_201_314,
            "5862993336bf33acd23736071aae2b32261d3b1b2f37780194460d4ef974dd46",
        ),
        (
            "decoder_model_merged.onnx",
            whisper_base!("onnx/decoder_model_merged.onnx"),
            208_521_528,
            "514903744bb1b45803ec571af99b31110491c6f77b0a154825866995fb124b73",
        ),
        (
            "config.json",
            whisper_base!("config.json"),
            2_243,
            "f4d0608f7d918166da7edb3e188de5ef1bfe70d9802e785d271fd88111e9cf4b",
        ),
        (
            "generation_config.json",
            whisper_base!("generation_config.json"),
            3_832,
            "61070cf8de25b1e9256e8e102ded49d8d24a8369ed36ef84fdf21549e68125a0",
        ),
        (
            "vocab.json",
            whisper_base!("vocab.json"),
            1_036_584,
            "50d6a919f0a0601d56a04eb583c780d18553aa388254ba3158eb6a00f13e2c1a",
        ),
    ],
    page_url: "https://huggingface.co/onnx-community/whisper-base",
    license: "MIT (pesos do OpenAI Whisper)",
    languages: &["pt", "en"],
}];

fn known() -> &'static [KnownSpeechModel] {
    KNOWN
}

/// Mirrors `KnownSpeechModel` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KnownSpeechModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub size_bytes: u64,
    pub license: &'static str,
    pub page_url: &'static str,
    pub languages: &'static [&'static str],
}

/// Mirrors `SpeechModelStatus` in ipc.ts.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechModelStatus {
    pub known: Vec<KnownSpeechModelInfo>,
    pub installed: Option<InstalledSpeechModel>,
}

fn speech_root(app: &AppHandle) -> AppResult<PathBuf> {
    app.path()
        .app_data_dir()
        .map(|d| d.join("models").join("speech"))
        .map_err(|e| AppError::new("io", format!("Pasta de dados indisponível: {e}")))
}

/// The installed model's folder, when the setting and every file are there. For the
/// recognizer (live.rs / analysis.rs / jobs.rs) to load it.
#[allow(dead_code)] // ponytail: used once crates/speech lands (Agents 2 and 4); then drop.
pub fn installed_dir(app: &AppHandle) -> AppResult<Option<(PathBuf, InstalledSpeechModel)>> {
    let installed = settings::load(&lock(app.state::<AppState>().db()?))?.speech_model;
    Ok(installed_in(&speech_root(app)?, installed, known()))
}

fn installed_in(
    root: &Path,
    installed: Option<InstalledSpeechModel>,
    known: &[KnownSpeechModel],
) -> Option<(PathBuf, InstalledSpeechModel)> {
    let installed = installed?;
    let model = known.iter().find(|m| m.id == installed.id)?;
    let dir = root.join(model.id);
    model
        .files
        .iter()
        .all(|(name, ..)| dir.join(name).is_file())
        .then_some((dir, installed))
}

fn status(
    conn: &Connection,
    root: &Path,
    known: &[KnownSpeechModel],
) -> AppResult<SpeechModelStatus> {
    let installed = settings::load(conn)?.speech_model;
    Ok(SpeechModelStatus {
        known: known
            .iter()
            .map(|m| KnownSpeechModelInfo {
                id: m.id,
                name: m.name,
                size_bytes: m.files.iter().map(|f| f.2).sum(),
                license: m.license,
                page_url: m.page_url,
                languages: m.languages,
            })
            .collect(),
        installed: installed_in(root, installed, known).map(|(_, m)| m),
    })
}

/// One install/remove at a time.
static BUSY: AtomicBool = AtomicBool::new(false);

struct BusyGuard;

impl BusyGuard {
    fn acquire() -> AppResult<Self> {
        BUSY.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self)
            .map_err(|_| {
                AppError::new(
                    "busy",
                    "O modelo de fala já está sendo instalado ou removido.",
                )
            })
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::Release);
    }
}

fn remove_dir(path: &Path) -> AppResult<()> {
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            log::warn!("speech model in use: {e}");
            Err(AppError::new(
                "busy",
                "O modelo de fala está em uso por uma análise. Espere terminar e tente de novo.",
            ))
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

/// A pinned file name is a plain name: never a path (defense in depth).
fn plain_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['/', '\\', ':']) && name != "." && name != ".."
}

/// Downloads every file of `model` into `<root>/<id>.new`, verifies size + SHA-256, swaps
/// it into `<root>/<id>` and records it. Any failure leaves nothing installed.
async fn install_into(
    client: &reqwest::Client,
    db: &std::sync::Mutex<Connection>,
    root: &Path,
    model: &KnownSpeechModel,
    progress: &(dyn Fn(f32) + Sync),
) -> AppResult<InstalledSpeechModel> {
    if model.files.is_empty()
        || !model.files.iter().all(|f| plain_name(f.0))
        || !plain_name(model.id)
    {
        log::error!("bad pinned speech model {}", model.id);
        return Err(AppError::new(
            "internal",
            "Modelo de fala inválido nesta versão.",
        ));
    }
    let staging = root.join(format!("{}.new", model.id));
    let _ = remove_dir(&staging);
    std::fs::create_dir_all(&staging)?;
    let result = download_all(client, &staging, model, progress).await;
    let result = match result {
        Ok(()) => swap_in(&staging, &root.join(model.id)),
        Err(e) => Err(e),
    };
    let _ = remove_dir(&staging);
    result?;

    let mut conn = lock(db);
    let previous = settings::load(&conn)?.speech_model;
    let installed = InstalledSpeechModel {
        id: model.id.to_owned(),
        name: model.name.to_owned(),
        accepted_ms: now_ms(),
    };
    write_setting(&mut conn, Some(&installed))?;
    drop(conn);
    if let Some(old) = previous.filter(|o| o.id != installed.id && plain_name(&o.id)) {
        let _ = remove_dir(&root.join(old.id));
    }
    log::info!("speech model installed: {}", model.name);
    Ok(installed)
}

async fn download_all(
    client: &reqwest::Client,
    staging: &Path,
    model: &KnownSpeechModel,
    progress: &(dyn Fn(f32) + Sync),
) -> AppResult<()> {
    let total: u64 = model.files.iter().map(|f| f.2).sum::<u64>().max(1);
    let mut done = 0u64;
    for &(name, url, size, sha256) in model.files {
        let dest = staging.join(name);
        let before = done;
        tools::download_capped(client, url, size, &dest, &|f| {
            progress((before as f32 + f * size as f32) / total as f32)
        })
        .await?;
        tools::verify_file(&dest, size, sha256)?;
        done += size;
    }
    Ok(())
}

fn swap_in(staging: &Path, dir: &Path) -> AppResult<()> {
    let old = dir.with_extension("old");
    let _ = remove_dir(&old);
    if dir.exists() {
        std::fs::rename(dir, &old)?;
    }
    if let Err(e) = std::fs::rename(staging, dir) {
        let _ = std::fs::rename(&old, dir);
        return Err(e.into());
    }
    let _ = remove_dir(&old);
    Ok(())
}

fn write_setting(conn: &mut Connection, value: Option<&InstalledSpeechModel>) -> AppResult<()> {
    let mut patch = serde_json::Map::new();
    patch.insert("speechModel".into(), serde_json::to_value(value)?);
    settings::write(conn, patch)?;
    Ok(())
}

fn remove_from(db: &std::sync::Mutex<Connection>, root: &Path) -> AppResult<()> {
    let installed = settings::load(&lock(db))?.speech_model;
    if let Some(m) = installed.filter(|m| plain_name(&m.id)) {
        remove_dir(&root.join(m.id))?;
    }
    write_setting(&mut lock(db), None)
}

#[tauri::command]
pub async fn get_speech_model_status(app: AppHandle) -> AppResult<SpeechModelStatus> {
    let root = speech_root(&app)?;
    status(&lock(app.state::<AppState>().db()?), &root, known())
}

/// Installs the recommended (first) known model.
#[tauri::command]
pub async fn install_speech_model(
    app: AppHandle,
    accept_terms: bool,
    on_progress: Channel<f32>,
) -> AppResult<InstalledSpeechModel> {
    if !accept_terms {
        return Err(AppError::new(
            "terms_not_accepted",
            "Para instalar o modelo de fala, confirme que leu e aceita os termos da fonte.",
        ));
    }
    let model = known().first().ok_or_else(|| {
        AppError::new(
            "not_found",
            "Nenhum modelo de reconhecimento de fala está disponível nesta versão.",
        )
    })?;
    let _busy = BusyGuard::acquire()?;
    let root = speech_root(&app)?;
    let client = tools::http_client()?;
    let state = app.state::<AppState>();
    let progress = |f: f32| {
        let _ = on_progress.send(f);
    };
    install_into(&client, state.db()?, &root, model, &progress).await
}

#[tauri::command]
pub async fn remove_speech_model(app: AppHandle) -> AppResult<()> {
    let _busy = BusyGuard::acquire()?;
    let root = speech_root(&app)?;
    remove_from(app.state::<AppState>().db()?, &root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    fn sha(bytes: &[u8]) -> &'static str {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f");
        std::fs::write(&p, bytes).unwrap();
        leak(song_analysis::sha256_file(&p).unwrap())
    }

    use crate::tools::test_http::{client, serve};

    const ENCODER: &[u8] = b"synthetic encoder weights";
    const DECODER: &[u8] = b"synthetic decoder weights, a bit longer";

    fn model(base: &str, decoder_sha: &'static str, id: &'static str) -> KnownSpeechModel {
        let files: &'static [(&str, &str, u64, &str)] = Box::leak(Box::new([
            (
                "encoder.onnx",
                leak(format!("{base}/enc")),
                ENCODER.len() as u64,
                sha(ENCODER),
            ),
            (
                "decoder.onnx",
                leak(format!("{base}/dec")),
                DECODER.len() as u64,
                decoder_sha,
            ),
        ]));
        KnownSpeechModel {
            id,
            name: "Modelo sintético",
            files,
            page_url: "https://example.invalid/model",
            license: "MIT",
            languages: &["pt", "en"],
        }
    }

    fn db() -> (tempfile::TempDir, Mutex<Connection>) {
        let dir = tempfile::tempdir().unwrap();
        let conn = crate::db::open(&dir.path().join("t.db")).unwrap();
        (dir, Mutex::new(conn))
    }

    #[test]
    fn installs_verified_files_and_removes_them() {
        let (tmp, db) = db();
        let root = tmp.path().join("speech");
        let base = serve(
            vec![("/enc", ENCODER.to_vec()), ("/dec", DECODER.to_vec())],
            2,
        );
        let m = model(&base, sha(DECODER), "aaaa1111");
        let seen = Mutex::new(Vec::new());
        let progress = |f: f32| seen.lock().unwrap().push(f);
        let got =
            tauri::async_runtime::block_on(install_into(&client(), &db, &root, &m, &progress))
                .unwrap();
        assert_eq!(
            (got.id.as_str(), got.name.as_str()),
            ("aaaa1111", "Modelo sintético")
        );
        assert_eq!(
            std::fs::read(root.join("aaaa1111/decoder.onnx")).unwrap(),
            DECODER
        );
        assert!(!root.join("aaaa1111.new").exists(), "staging gone");
        let seen = seen.into_inner().unwrap();
        assert!(
            seen.windows(2).all(|w| w[0] <= w[1]) && seen.last() == Some(&1.0),
            "{seen:?}"
        );

        let known = [m];
        let s = status(&lock(&db), &root, &known).unwrap();
        assert_eq!(s.installed, Some(got));
        assert_eq!(
            s.known[0].size_bytes,
            (ENCODER.len() + DECODER.len()) as u64
        );
        let json = serde_json::to_value(&s).unwrap();
        assert_eq!(json["known"][0]["pageUrl"], "https://example.invalid/model");
        assert_eq!(json["installed"]["id"], "aaaa1111");
        assert!(
            installed_in(
                &root,
                settings::load(&lock(&db)).unwrap().speech_model,
                &known
            )
            .is_some()
        );

        // A missing file → not installed.
        std::fs::remove_file(root.join("aaaa1111/encoder.onnx")).unwrap();
        assert!(
            status(&lock(&db), &root, &known)
                .unwrap()
                .installed
                .is_none()
        );

        remove_from(&db, &root).unwrap();
        assert!(!root.join("aaaa1111").exists());
        assert_eq!(settings::load(&lock(&db)).unwrap().speech_model, None);
    }

    #[test]
    fn wrong_hash_installs_nothing() {
        let (tmp, db) = db();
        let root = tmp.path().join("speech");
        // The server sends a decoder that does not match the pinned hash (same size).
        let mut tampered = DECODER.to_vec();
        tampered[0] ^= 1;
        let base = serve(vec![("/enc", ENCODER.to_vec()), ("/dec", tampered)], 2);
        let m = model(&base, sha(DECODER), "bbbb2222");
        let err = tauri::async_runtime::block_on(install_into(&client(), &db, &root, &m, &|_| {}))
            .unwrap_err();
        assert_eq!(err.code, "tool_checksum_mismatch");
        assert!(!root.join("bbbb2222").exists() && !root.join("bbbb2222.new").exists());
        assert_eq!(settings::load(&lock(&db)).unwrap().speech_model, None);

        // Unreachable file → download_failed, nothing installed either.
        let base = serve(vec![("/enc", ENCODER.to_vec())], 2);
        let m = model(&base, sha(DECODER), "cccc3333");
        let err = tauri::async_runtime::block_on(install_into(&client(), &db, &root, &m, &|_| {}))
            .unwrap_err();
        assert_eq!(err.code, "download_failed");
        assert!(!root.join("cccc3333").exists());
    }

    #[test]
    fn pinned_names_are_plain() {
        for bad in ["", ".", "..", "a/b", "a\\b", "C:x"] {
            assert!(!plain_name(bad), "{bad}");
        }
        assert!(plain_name("decoder_model_merged.onnx"));
        for m in known() {
            assert!(plain_name(m.id) && m.files.iter().all(|f| plain_name(f.0)));
            assert!(
                m.files
                    .iter()
                    .all(|f| f.1.starts_with("https://") && f.3.len() == 64)
            );
        }
    }

    /// Network (~232 MB): installs the pinned model over HTTPS through the app's own path
    /// (size + SHA-256 per file, swap) into a temp folder that is deleted at the end.
    #[test]
    #[ignore = "downloads the pinned speech model (~232 MB) from huggingface.co"]
    fn real_install_pinned_model() {
        let (tmp, db) = db();
        let root = tmp.path().join("speech");
        let model = &known()[0];
        let got = tauri::async_runtime::block_on(install_into(
            &tools::http_client().unwrap(),
            &db,
            &root,
            model,
            &|_| {},
        ))
        .unwrap();
        assert_eq!(got.id, model.id);
        for (name, _, size, _) in model.files {
            assert_eq!(
                std::fs::metadata(root.join(model.id).join(name))
                    .unwrap()
                    .len(),
                *size
            );
        }
    }

    /// The same rule crates/speech uses (coordinator): SHA-256 of the sorted "name:sha256\n" list.
    fn package_id(model: &KnownSpeechModel) -> String {
        let mut entries: Vec<String> = model
            .files
            .iter()
            .map(|(name, _, _, sha)| format!("{name}:{sha}\n"))
            .collect();
        entries.sort();
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("list");
        std::fs::write(&p, entries.concat()).unwrap();
        song_analysis::sha256_file(&p).unwrap()
    }

    #[test]
    fn package_id_matches_the_files() {
        for m in known() {
            assert_eq!(m.id, package_id(m), "{}", m.name);
        }
        // Any file change → another id (and another folder).
        let mut files = known()[0].files.to_vec();
        files[0].3 = "0000000000000000000000000000000000000000000000000000000000000000";
        let changed = KnownSpeechModel {
            files: Box::leak(files.into_boxed_slice()),
            ..known()[0]
        };
        assert_ne!(package_id(&changed), known()[0].id);
    }

    #[test]
    fn busy_guard_is_exclusive() {
        let g = BusyGuard::acquire().unwrap();
        assert_eq!(BusyGuard::acquire().err().unwrap().code, "busy");
        drop(g);
        drop(BusyGuard::acquire().unwrap());
    }
}
