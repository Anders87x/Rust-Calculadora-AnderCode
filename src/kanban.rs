//! Persistencia SQLite y API REST del tablero Kanban.
use std::{path::PathBuf, time::Duration};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::{get, patch, put},
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};

const HTML: &str = include_str!("../web/kanban.html");
const CSS: &str = include_str!("../web/kanban.css");
const JS: &str = include_str!("../web/kanban.js");

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS kanban_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 120),
    description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 2000),
    priority TEXT NOT NULL DEFAULT 'medium' CHECK (priority IN ('low','medium','high')),
    status TEXT NOT NULL DEFAULT 'todo' CHECK (status IN ('todo','doing','done')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now'))
);
CREATE INDEX IF NOT EXISTS idx_kanban_tasks_status ON kanban_tasks(status);
";

const TASK_FIELDS: &str = "id, title, description, priority, status, created_at, updated_at";

#[derive(Clone)]
pub struct Database {
    path: PathBuf,
}

impl Database {
    pub fn initialize(path: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent)?;
        }

        let database = Self { path };
        let connection = database.connect()?;
        connection.execute_batch("PRAGMA journal_mode = WAL;")?;
        connection.execute_batch(SCHEMA)?;
        Ok(database)
    }

    fn connect(&self) -> rusqlite::Result<Connection> {
        let connection = Connection::open(&self.path)?;
        connection.busy_timeout(Duration::from_secs(5))?;
        Ok(connection)
    }
}

/// Tarea guardada en SQLite.
#[derive(Debug, Serialize, ToSchema)]
struct Task {
    /// Identificador único generado al crear la tarea.
    #[schema(example = 1)]
    id: i64,
    #[schema(example = "Aprender Rust")]
    title: String,
    #[schema(example = "Crear una API REST con Axum")]
    description: String,
    /// Prioridad: low, medium o high.
    #[schema(example = "medium", pattern = "^(low|medium|high)$")]
    priority: String,
    /// Columna Kanban: todo, doing o done.
    #[schema(example = "todo", pattern = "^(todo|doing|done)$")]
    status: String,
    /// Fecha de creación en UTC (ISO 8601).
    #[schema(example = "2026-12-18T15:00:00.000Z")]
    created_at: String,
    /// Última actualización en UTC (ISO 8601).
    #[schema(example = "2026-12-18T15:00:00.000Z")]
    updated_at: String,
}

/// Datos necesarios para crear o editar una tarea.
#[derive(Deserialize, ToSchema)]
struct TaskInput {
    /// El título se recorta antes de validarse y no puede estar vacío.
    #[schema(min_length = 1, max_length = 120, example = "Aprender Rust")]
    title: String,
    /// Descripción opcional (máximo 2000 caracteres).
    #[serde(default)]
    #[schema(max_length = 2000, example = "Crear una API REST con Axum")]
    description: String,
    /// Valores permitidos: low (baja), medium (media), high (alta).
    #[schema(pattern = "^(low|medium|high)$", example = "medium")]
    priority: String,
    /// Valores permitidos: todo (pendiente), doing (en progreso), done (completado).
    #[schema(pattern = "^(todo|doing|done)$", example = "todo")]
    status: String,
}

/// Cambiar únicamente la columna de una tarea.
#[derive(Deserialize, ToSchema)]
struct StatusInput {
    /// Valores permitidos: todo, doing, done.
    #[schema(pattern = "^(todo|doing|done)$", example = "doing")]
    status: String,
}

#[derive(Debug)]
struct ApiError {
    status: StatusCode,
    message: &'static str,
}

/// Error de validación, búsqueda o acceso a SQLite.
#[derive(Serialize, ToSchema)]
struct ErrorBody {
    #[schema(example = "La tarea ya no existe.")]
    error: &'static str,
}

impl ApiError {
    fn invalid(message: &'static str) -> Self {
        Self { status: StatusCode::BAD_REQUEST, message }
    }

    fn not_found() -> Self {
        Self { status: StatusCode::NOT_FOUND, message: "La tarea ya no existe." }
    }

    fn internal() -> Self {
        Self { status: StatusCode::INTERNAL_SERVER_ERROR, message: "No se pudo acceder a la base de datos." }
    }
}

impl From<rusqlite::Error> for ApiError {
    fn from(error: rusqlite::Error) -> Self {
        eprintln!("Error SQLite (Kanban): {error}");
        Self::internal()
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(ErrorBody { error: self.message })).into_response()
    }
}

fn validate_status(status: &str) -> Result<(), ApiError> {
    if matches!(status, "todo" | "doing" | "done") {
        Ok(())
    } else {
        Err(ApiError::invalid("Estado de tarea no válido."))
    }
}

fn validate_task(mut input: TaskInput) -> Result<TaskInput, ApiError> {
    input.title = input.title.trim().to_owned();
    input.description = input.description.trim().to_owned();

    if input.title.is_empty() || input.title.chars().count() > 120 {
        return Err(ApiError::invalid("El título debe tener entre 1 y 120 caracteres."));
    }
    if input.description.chars().count() > 2000 {
        return Err(ApiError::invalid("La descripción admite hasta 2000 caracteres."));
    }
    if !matches!(input.priority.as_str(), "low" | "medium" | "high") {
        return Err(ApiError::invalid("Prioridad no válida."));
    }

    validate_status(&input.status)?;
    Ok(input)
}

fn task_from_row(row: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        priority: row.get(3)?,
        status: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn get_task(connection: &Connection, id: i64) -> Result<Task, ApiError> {
    let sql = format!("SELECT {TASK_FIELDS} FROM kanban_tasks WHERE id = ?1");
    connection
        .query_row(&sql, params![id], task_from_row)
        .optional()?
        .ok_or_else(ApiError::not_found)
}

fn list_tasks(connection: &Connection) -> Result<Vec<Task>, ApiError> {
    let sql = format!("SELECT {TASK_FIELDS} FROM kanban_tasks ORDER BY updated_at DESC, id DESC");
    let mut statement = connection.prepare(&sql)?;
    let tasks = statement.query_map([], task_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(tasks)
}

fn insert_task(connection: &mut Connection, input: TaskInput) -> Result<Task, ApiError> {
    let input = validate_task(input)?;
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT INTO kanban_tasks (title, description, priority, status) VALUES (?1, ?2, ?3, ?4)",
        params![input.title, input.description, input.priority, input.status],
    )?;
    let task = get_task(&transaction, transaction.last_insert_rowid())?;
    transaction.commit()?;
    Ok(task)
}

fn update_task(connection: &mut Connection, id: i64, input: TaskInput) -> Result<Task, ApiError> {
    let input = validate_task(input)?;
    let transaction = connection.transaction()?;
    let changed = transaction.execute(
        "UPDATE kanban_tasks SET title = ?1, description = ?2, priority = ?3, status = ?4,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?5",
        params![input.title, input.description, input.priority, input.status, id],
    )?;
    if changed == 0 {
        return Err(ApiError::not_found());
    }
    let task = get_task(&transaction, id)?;
    transaction.commit()?;
    Ok(task)
}

fn move_task(connection: &mut Connection, id: i64, status: String) -> Result<Task, ApiError> {
    validate_status(&status)?;
    let transaction = connection.transaction()?;
    let changed = transaction.execute(
        "UPDATE kanban_tasks SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![status, id],
    )?;
    if changed == 0 {
        return Err(ApiError::not_found());
    }
    let task = get_task(&transaction, id)?;
    transaction.commit()?;
    Ok(task)
}

fn remove_task(connection: &Connection, id: i64) -> Result<(), ApiError> {
    let changed = connection.execute("DELETE FROM kanban_tasks WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(ApiError::not_found());
    }
    Ok(())
}

// rusqlite es síncrono. Ejecutamos la E/S en hilos de bloqueo, no en el
// ejecutor asíncrono de Tokio. Cada petición obtiene su propia conexión.
async fn with_db<T, F>(database: Database, action: F) -> Result<T, ApiError>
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

/// Listar todas las tareas del Kanban.
#[utoipa::path(
    get, path = "/api/kanban/tareas", tag = "Kanban", operation_id = "listarTareas",
    responses(
        (status = 200, description = "Tareas ordenadas por última actualización", body = [Task]),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn list(State(database): State<Database>) -> Result<Json<Vec<Task>>, ApiError> {
    with_db(database, |connection| list_tasks(connection)).await.map(Json)
}

/// Crear una tarea y guardarla en SQLite.
#[utoipa::path(
    post, path = "/api/kanban/tareas", tag = "Kanban", operation_id = "crearTarea",
    request_body = TaskInput,
    responses(
        (status = 201, description = "Tarea creada", body = Task),
        (status = 400, description = "Datos inválidos o JSON malformado", content((ErrorBody = "application/json"), (String = "text/plain"))),
        (status = 413, description = "Cuerpo de solicitud superior a 16 KiB", body = String, content_type = "text/plain"),
        (status = 415, description = "Content-Type debe ser application/json", body = String, content_type = "text/plain"),
        (status = 422, description = "JSON con campos faltantes o tipos inválidos", body = String, content_type = "text/plain"),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn create(
    State(database): State<Database>,
    Json(input): Json<TaskInput>,
) -> Result<(StatusCode, Json<Task>), ApiError> {
    let task = with_db(database, move |connection| insert_task(connection, input)).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

/// Editar los datos completos de una tarea existente.
#[utoipa::path(
    put, path = "/api/kanban/tareas/{id}", tag = "Kanban", operation_id = "editarTarea",
    params(("id" = i64, Path, description = "ID de una tarea existente")),
    request_body = TaskInput,
    responses(
        (status = 200, description = "Tarea actualizada", body = Task),
        (status = 400, description = "Datos inválidos o JSON malformado", content((ErrorBody = "application/json"), (String = "text/plain"))),
        (status = 404, description = "No existe la tarea con ese ID", body = ErrorBody),
        (status = 413, description = "Cuerpo de solicitud superior a 16 KiB", body = String, content_type = "text/plain"),
        (status = 415, description = "Content-Type debe ser application/json", body = String, content_type = "text/plain"),
        (status = 422, description = "JSON con campos faltantes o tipos inválidos", body = String, content_type = "text/plain"),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn edit(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(input): Json<TaskInput>,
) -> Result<Json<Task>, ApiError> {
    with_db(database, move |connection| update_task(connection, id, input)).await.map(Json)
}

/// Mover una tarea a otra columna.
#[utoipa::path(
    patch, path = "/api/kanban/tareas/{id}/estado", tag = "Kanban", operation_id = "moverTarea",
    params(("id" = i64, Path, description = "ID de una tarea existente")),
    request_body = StatusInput,
    responses(
        (status = 200, description = "Estado actualizado", body = Task),
        (status = 400, description = "Datos inválidos o JSON malformado", content((ErrorBody = "application/json"), (String = "text/plain"))),
        (status = 404, description = "No existe la tarea con ese ID", body = ErrorBody),
        (status = 413, description = "Cuerpo de solicitud superior a 16 KiB", body = String, content_type = "text/plain"),
        (status = 415, description = "Content-Type debe ser application/json", body = String, content_type = "text/plain"),
        (status = 422, description = "JSON con campos faltantes o tipos inválidos", body = String, content_type = "text/plain"),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn change_status(
    State(database): State<Database>,
    Path(id): Path<i64>,
    Json(input): Json<StatusInput>,
) -> Result<Json<Task>, ApiError> {
    with_db(database, move |connection| move_task(connection, id, input.status)).await.map(Json)
}

/// Eliminar permanentemente una tarea de SQLite.
#[utoipa::path(
    delete, path = "/api/kanban/tareas/{id}", tag = "Kanban", operation_id = "eliminarTarea",
    params(("id" = i64, Path, description = "ID de una tarea existente")),
    responses(
        (status = 204, description = "Tarea eliminada; no hay cuerpo de respuesta"),
        (status = 400, description = "El ID no es un entero válido", body = String, content_type = "text/plain"),
        (status = 404, description = "No existe la tarea con ese ID", body = ErrorBody),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn delete_task(
    State(database): State<Database>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    with_db(database, move |connection| remove_task(connection, id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// OpenAPI del módulo Kanban, generado a partir de sus propios modelos y rutas.
#[derive(OpenApi)]
#[openapi(
    paths(list, create, edit, change_status, delete_task),
    components(schemas(Task, TaskInput, StatusInput, ErrorBody)),
    tags((name = "Kanban", description = "CRUD de tareas guardadas en SQLite. Las operaciones de escritura modifican datos reales."))
)]
pub struct KanbanApi;

pub fn router(database: Database) -> Router {
    Router::new()
        .route("/kanban", get(|| async { Html(HTML) }))
        .route("/kanban.css", get(|| async {
            ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS)
        }))
        .route("/kanban.js", get(|| async {
            ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS)
        }))
        .route("/api/kanban/tareas", get(list).post(create))
        .route("/api/kanban/tareas/{id}", put(edit).delete(delete_task))
        .route("/api/kanban/tareas/{id}/estado", patch(change_status))
        .with_state(database)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn input(title: &str) -> TaskInput {
        TaskInput {
            title: title.to_owned(),
            description: "Aprender Rust con SQLite".to_owned(),
            priority: "medium".to_owned(),
            status: "todo".to_owned(),
        }
    }

    fn memory_db() -> Connection {
        let connection = Connection::open_in_memory().unwrap();
        connection.execute_batch(SCHEMA).unwrap();
        connection
    }

    #[test]
    fn create_read_update_move_delete() {
        let mut connection = memory_db();
        let task = insert_task(&mut connection, input("Primera tarea")).unwrap();
        assert_eq!(task.status, "todo");
        assert_eq!(list_tasks(&connection).unwrap().len(), 1);

        let mut changed = input(" Tarea modificada ");
        changed.priority = "high".to_owned();
        let task = update_task(&mut connection, task.id, changed).unwrap();
        assert_eq!(task.title, "Tarea modificada");
        assert_eq!(task.priority, "high");

        let task = move_task(&mut connection, task.id, "doing".to_owned()).unwrap();
        assert_eq!(task.status, "doing");
        let task = move_task(&mut connection, task.id, "done".to_owned()).unwrap();
        assert_eq!(task.status, "done");

        remove_task(&connection, task.id).unwrap();
        assert!(list_tasks(&connection).unwrap().is_empty());
        assert_eq!(get_task(&connection, task.id).unwrap_err().status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn validates_input() {
        let mut connection = memory_db();
        assert_eq!(insert_task(&mut connection, input("  ")).unwrap_err().status, StatusCode::BAD_REQUEST);
        let mut invalid = input("Tarea");
        invalid.priority = "urgent".to_owned();
        assert!(insert_task(&mut connection, invalid).is_err());
        assert!(move_task(&mut connection, 100, "unknown".to_owned()).is_err());
        assert!(list_tasks(&connection).unwrap().is_empty());
    }

    #[test]
    fn parameterized_sql_preserves_literal_text() {
        let mut connection = memory_db();
        let literal = "'); DROP TABLE kanban_tasks; --";
        let task = insert_task(&mut connection, input(literal)).unwrap();
        assert_eq!(task.title, literal);
        assert_eq!(list_tasks(&connection).unwrap().len(), 1);
    }

    #[test]
    fn data_survives_reopening_database() {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let directory = std::env::temp_dir().join(format!("andercode-kanban-{}-{stamp}", std::process::id()));
        let path = directory.join("board.sqlite3");
        let db = Database::initialize(path.clone()).unwrap();
        let id = {
            let mut connection = db.connect().unwrap();
            let task = insert_task(&mut connection, input("Persistente")).unwrap();
            move_task(&mut connection, task.id, "done".to_owned()).unwrap().id
        };

        let reopened = Database::initialize(path).unwrap();
        {
            let connection = reopened.connect().unwrap();
            let task = get_task(&connection, id).unwrap();
            assert_eq!(task.title, "Persistente");
            assert_eq!(task.status, "done");
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
}
