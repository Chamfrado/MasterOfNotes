//! yt-dlp + ffmpeg, downloaded on demand into `app_data/tools` (SPEC-015, ADR-0005).

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::commands::AppState;
use crate::error::{AppError, AppResult};
use crate::library::lock;
use crate::settings::{self, InstalledTools};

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
        .map_err(|e| AppError::new("io", format!("Pasta de dados indisponível: {e}")))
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
        yt_dlp: dir.join("yt-dlp.exe"),
        ffmpeg: dir.join("ffmpeg.exe"),
    };
    if accepted.is_none() || !tools.yt_dlp.is_file() || !tools.ffmpeg.is_file() {
        return Err(not_installed());
    }
    Ok(tools)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_needs_acceptance_and_both_files() {
        let dir = tempfile::tempdir().unwrap();
        let accepted = InstalledTools {
            yt_dlp_version: "2026.10.26".into(),
            ffmpeg_version: "9.1".into(),
            accepted_ms: 1,
        };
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
}
