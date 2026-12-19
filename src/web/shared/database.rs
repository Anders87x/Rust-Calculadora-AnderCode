//! Conexión SQLite reutilizable y E/S de base de datos fuera del runtime asíncrono.

use std::{path::PathBuf, time::Duration};
use rusqlite::Connection;
use super::error::ApiError;

#[derive(Clone)]
pub(crate) struct Database {
    path: PathBuf,
}

impl Database {
    pub(crate) fn initialize(path: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }

        let database = Self { path };
        let connection = database.connect()?;
        connection.execute_batch("PRAGMA journal_mode = WAL;")?;
        Ok(database)
    }

    pub(crate) fn connect(&self) -> rusqlite::Result<Connection> {
        let connection = Connection::open(&self.path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(connection)
    }
}

// rusqlite es síncrono. Ejecutamos la E/S en hilos de bloqueo, no en el
// ejecutor asíncrono de Tokio. Cada petición obtiene su propia conexión.
pub(crate) async fn with_db<T, F>(database: Database, action: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce(&mut Connection) -> Result<T, ApiError> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        let mut connection = database.connect()?;
        action(&mut connection)
    })
    .await
    .map_err(|error| {
        eprintln!("Error de ejecución SQLite: {error}");
        ApiError::internal()
    })?
}
