//! Configuración del servidor y de la base de datos.

use std::path::PathBuf;

pub(super) struct Config {
    pub(super) address: String,
    pub(super) database_path: PathBuf,
}

impl Config {
    pub(super) fn from_env() -> Self {
        Self {
            address: std::env::var("ANDERCODE_WEB_ADDR")
                .unwrap_or_else(|_| "127.0.0.1:3000".to_owned()),
            database_path: std::env::var_os("ANDERCODE_KANBAN_DB")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("data/kanban.sqlite3")),
        }
    }
}
