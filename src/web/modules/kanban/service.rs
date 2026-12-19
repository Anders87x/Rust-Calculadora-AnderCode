//! Casos de uso y reglas de negocio del Kanban, sin extractores ni controladores HTTP.

use crate::web::shared::{database::{Database, with_db}, error::ApiError};
use super::{models::{Task, TaskInput}, repository};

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

pub(super) async fn list(database: Database) -> Result<Vec<Task>, ApiError> {
    with_db(database, |connection| repository::list_tasks(connection)).await
}

pub(super) async fn create(database: Database, input: TaskInput) -> Result<Task, ApiError> {
    let input = validate_task(input)?;
    with_db(database, move |connection| repository::insert_task(connection, input)).await
}

pub(super) async fn edit(database: Database, id: i64, input: TaskInput) -> Result<Task, ApiError> {
    let input = validate_task(input)?;
    with_db(database, move |connection| repository::update_task(connection, id, input)).await
}

pub(super) async fn change_status(database: Database, id: i64, status: String) -> Result<Task, ApiError> {
    validate_status(&status)?;
    with_db(database, move |connection| repository::move_task(connection, id, status)).await
}

pub(super) async fn delete(database: Database, id: i64) -> Result<(), ApiError> {
    with_db(database, move |connection| repository::remove_task(connection, id)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;

    fn input(title: &str) -> TaskInput {
        TaskInput {
            title: title.to_owned(),
            description: "  Aprender Rust con SQLite  ".to_owned(),
            priority: "medium".to_owned(),
            status: "todo".to_owned(),
        }
    }

    #[test]
    fn validates_and_normalizes_input() {
        assert_eq!(validate_task(input("  ")).unwrap_err().status, StatusCode::BAD_REQUEST);
        let mut invalid = input("Tarea");
        invalid.priority = "urgent".to_owned();
        assert!(validate_task(invalid).is_err());
        assert!(validate_status("unknown").is_err());

        let normalized = validate_task(input(" Tarea válida ")).unwrap();
        assert_eq!(normalized.title, "Tarea válida");
        assert_eq!(normalized.description, "Aprender Rust con SQLite");
    }

    #[test]
    fn validates_length_limits() {
        assert!(validate_task(input(&"a".repeat(121))).is_err());
        let mut invalid = input("Tarea");
        invalid.description = "a".repeat(2001);
        assert!(validate_task(invalid).is_err());
        assert!(validate_status("todo").is_ok());
        assert!(validate_status("doing").is_ok());
        assert!(validate_status("done").is_ok());
    }
}
