//! Controladores HTTP y documentación OpenAPI del módulo.

use axum::{Json, Router, extract::{Path, State}, http::StatusCode, routing::{get, patch, put}};
use utoipa::OpenApi;

use crate::web::shared::{database::Database, error::{ApiError, ErrorBody}};
use super::{models::{StatusInput, Task, TaskInput}, service};

/// Listar todas las tareas del Kanban.
#[utoipa::path(
    get, path = "/api/kanban/tareas", tag = "Kanban", operation_id = "listarTareas",
    responses(
        (status = 200, description = "Tareas ordenadas por última actualización", body = [Task]),
        (status = 500, description = "Error al acceder a SQLite", body = ErrorBody)
    )
)]
async fn list(State(database): State<Database>) -> Result<Json<Vec<Task>>, ApiError> {
    service::list(database).await.map(Json)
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
    let task = service::create(database, input).await?;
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
    service::edit(database, id, input).await.map(Json)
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
    service::change_status(database, id, input.status).await.map(Json)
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
    service::delete(database, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// OpenAPI del módulo Kanban, generado a partir de sus propios modelos y rutas.
#[derive(OpenApi)]
#[openapi(
    paths(list, create, edit, change_status, delete_task),
    components(schemas(Task, TaskInput, StatusInput, ErrorBody)),
    tags((name = "Kanban", description = "CRUD de tareas guardadas en SQLite. Las operaciones de escritura modifican datos reales."))
)]
pub(crate) struct KanbanApi;

pub(super) fn routes() -> Router<Database> {
    Router::new()
        .route("/api/kanban/tareas", get(list).post(create))
        .route("/api/kanban/tareas/{id}", put(edit).delete(delete_task))
        .route("/api/kanban/tareas/{id}/estado", patch(change_status))
}
