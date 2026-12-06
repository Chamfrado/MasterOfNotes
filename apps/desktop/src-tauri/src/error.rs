//! IPC error shape: `{ code, message }`, message in pt-BR ready for the user (contracts.md §4).

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppError {
    pub code: &'static str,
    pub message: String,
}

impl AppError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_setting(message: impl Into<String>) -> Self {
        Self::new("invalid_setting", message)
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new("invalid_input", message)
    }
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

pub const DISK_FULL: &str = "O disco está cheio. Libere espaço e tente de novo.";

/// Exit for errors the user cannot fix from the screen (MSG-10).
const RESTART: &str =
    "Feche e abra o app de novo. Se continuar, veja Solução de problemas no guia.";

// Internal details go to the log; the user gets a short pt-BR message (Law 13).
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        log::error!("database error: {e}");
        match e.sqlite_error_code() {
            // SQLite rolls the statement back: nothing is left half written.
            Some(rusqlite::ErrorCode::DiskFull) => Self::new("disk_full", DISK_FULL),
            _ => Self::new(
                "database",
                format!("Erro ao acessar o banco de dados local. {RESTART}"),
            ),
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        use std::io::ErrorKind;
        log::error!("io error: {e}");
        match e.kind() {
            ErrorKind::StorageFull => Self::new("disk_full", DISK_FULL),
            ErrorKind::PermissionDenied => Self::new(
                "io",
                "O Windows não deixou o app usar um arquivo. Feche outros programas que possam estar com ele aberto e tente de novo.",
            ),
            ErrorKind::NotFound => Self::new("io", "Um arquivo do app sumiu. Tente de novo."),
            _ => Self::new(
                "io",
                "Não foi possível ler ou gravar um arquivo. Tente de novo.",
            ),
        }
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        log::error!("json error: {e}");
        Self::new("internal", format!("Dado interno corrompido. {RESTART}"))
    }
}

/// `app_data_dir()` failed (MSG-03): one text everywhere, the detail in the log.
pub fn data_dir_err(e: tauri::Error) -> AppError {
    log::error!("app data dir: {e}");
    AppError::new(
        "io",
        "Não foi possível usar a pasta de dados do app. Confira se há espaço no disco e tente de novo.",
    )
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Error, ErrorKind};

    #[test]
    fn file_errors_are_explained_without_the_windows_text() {
        let of = |k: ErrorKind| AppError::from(Error::new(k, "Acesso negado. (os error 5)"));
        let full = of(ErrorKind::StorageFull);
        assert_eq!(full.code, "disk_full");
        assert_eq!(full.message, DISK_FULL);
        assert!(
            of(ErrorKind::PermissionDenied)
                .message
                .starts_with("O Windows não deixou")
        );
        assert_eq!(
            of(ErrorKind::NotFound).message,
            "Um arquivo do app sumiu. Tente de novo."
        );
        for k in [
            ErrorKind::PermissionDenied,
            ErrorKind::NotFound,
            ErrorKind::Other,
        ] {
            assert!(!of(k).message.contains("os error"), "{k:?}");
        }
        // Windows' own disk-full codes reach the same text.
        assert_eq!(
            AppError::from(Error::from_raw_os_error(112)).code,
            "disk_full"
        );
    }

    #[test]
    fn a_full_database_says_so_and_keeps_its_data() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE t (v TEXT); INSERT INTO t VALUES ('kept');")
            .unwrap();
        let pages: i64 = conn
            .query_row("PRAGMA page_count", [], |r| r.get(0))
            .unwrap();
        conn.pragma_update(None, "max_page_count", pages).unwrap();
        let big = "x".repeat(1 << 20);
        let e: AppError = conn
            .execute("INSERT INTO t VALUES (?1)", [&big])
            .unwrap_err()
            .into();
        assert_eq!((e.code, e.message.as_str()), ("disk_full", DISK_FULL));
        let n: i64 = conn
            .query_row("SELECT count(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "nothing half written");
    }

    #[test]
    fn internal_errors_say_what_to_do() {
        let db = AppError::from(rusqlite::Error::InvalidQuery);
        let json = AppError::from(serde_json::from_str::<u8>("x").unwrap_err());
        for e in [db, json] {
            assert!(e.message.contains("Feche e abra o app de novo"), "{e}");
        }
    }
}
