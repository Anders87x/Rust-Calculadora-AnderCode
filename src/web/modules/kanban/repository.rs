//! Consultas SQL y persistencia del Kanban; no maneja peticiones HTTP.

use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::web::shared::{database::Database, error::ApiError};
use super::models::{Task, TaskInput};

const SCHEMA: &str = include_str!("schema.sql");

pub(super) fn initialize(database: &Database) -> rusqlite::Result<()> {
    database.connect()?.execute_batch(SCHEMA)
}

const TASK_FIELDS: &str = "id, title, description, priority, status, created_at, updated_at";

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
        .ok_or_else(|| ApiError::not_found("La tarea ya no existe."))
}

pub(super) fn list_tasks(connection: &Connection) -> Result<Vec<Task>, ApiError> {
    let sql = format!("SELECT {TASK_FIELDS} FROM kanban_tasks ORDER BY updated_at DESC, id DESC");
    let mut statement = connection.prepare(&sql)?;
    let tasks = statement.query_map([], task_from_row)?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(tasks)
}

pub(super) fn insert_task(connection: &mut Connection, input: TaskInput) -> Result<Task, ApiError> {
    let transaction = connection.transaction()?;
    transaction.execute(
        "INSERT INTO kanban_tasks (title, description, priority, status) VALUES (?1, ?2, ?3, ?4)",
        params![input.title, input.description, input.priority, input.status],
    )?;
    let task = get_task(&transaction, transaction.last_insert_rowid())?;
    transaction.commit()?;
    Ok(task)
}

pub(super) fn update_task(connection: &mut Connection, id: i64, input: TaskInput) -> Result<Task, ApiError> {
    let transaction = connection.transaction()?;
    let changed = transaction.execute(
        "UPDATE kanban_tasks SET title = ?1, description = ?2, priority = ?3, status = ?4,
         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?5",
        params![input.title, input.description, input.priority, input.status, id],
    )?;
    if changed == 0 {
        return Err(ApiError::not_found("La tarea ya no existe."));
    }
    let task = get_task(&transaction, id)?;
    transaction.commit()?;
    Ok(task)
}

pub(super) fn move_task(connection: &mut Connection, id: i64, status: String) -> Result<Task, ApiError> {
    let transaction = connection.transaction()?;
    let changed = transaction.execute(
        "UPDATE kanban_tasks SET status = ?1, updated_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') WHERE id = ?2",
        params![status, id],
    )?;
    if changed == 0 {
        return Err(ApiError::not_found("La tarea ya no existe."));
    }
    let task = get_task(&transaction, id)?;
    transaction.commit()?;
    Ok(task)
}

pub(super) fn remove_task(connection: &Connection, id: i64) -> Result<(), ApiError> {
    let changed = connection.execute("DELETE FROM kanban_tasks WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(ApiError::not_found("La tarea ya no existe."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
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

        let mut changed = input("Tarea modificada");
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
        initialize(&db).unwrap();
        let id = {
            let mut connection = db.connect().unwrap();
            let task = insert_task(&mut connection, input("Persistente")).unwrap();
            move_task(&mut connection, task.id, "done".to_owned()).unwrap().id
        };

        let reopened = Database::initialize(path).unwrap();
        initialize(&reopened).unwrap();
        {
            let connection = reopened.connect().unwrap();
            let task = get_task(&connection, id).unwrap();
            assert_eq!(task.title, "Persistente");
            assert_eq!(task.status, "done");
        }
        std::fs::remove_dir_all(directory).unwrap();
    }
}
