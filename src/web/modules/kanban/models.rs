//! Entidades y DTO de entrada/salida del Kanban.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Tarea guardada en SQLite.
#[derive(Debug, Serialize, ToSchema)]
pub(super) struct Task {
    /// Identificador único generado al crear la tarea.
    #[schema(example = 1)]
    pub(super) id: i64,
    #[schema(example = "Aprender Rust")]
    pub(super) title: String,
    #[schema(example = "Crear una API REST con Axum")]
    pub(super) description: String,
    /// Prioridad: low, medium o high.
    #[schema(example = "medium", pattern = "^(low|medium|high)$")]
    pub(super) priority: String,
    /// Columna Kanban: todo, doing o done.
    #[schema(example = "todo", pattern = "^(todo|doing|done)$")]
    pub(super) status: String,
    /// Fecha de creación en UTC (ISO 8601).
    #[schema(example = "2026-12-18T15:00:00.000Z")]
    pub(super) created_at: String,
    /// Última actualización en UTC (ISO 8601).
    #[schema(example = "2026-12-18T15:00:00.000Z")]
    pub(super) updated_at: String,
}

/// Datos necesarios para crear o editar una tarea.
#[derive(Debug, Deserialize, ToSchema)]
pub(super) struct TaskInput {
    /// El título se recorta antes de validarse y no puede estar vacío.
    #[schema(min_length = 1, max_length = 120, example = "Aprender Rust")]
    pub(super) title: String,
    /// Descripción opcional (máximo 2000 caracteres).
    #[serde(default)]
    #[schema(max_length = 2000, example = "Crear una API REST con Axum")]
    pub(super) description: String,
    /// Valores permitidos: low (baja), medium (media), high (alta).
    #[schema(pattern = "^(low|medium|high)$", example = "medium")]
    pub(super) priority: String,
    /// Valores permitidos: todo (pendiente), doing (en progreso), done (completado).
    #[schema(pattern = "^(todo|doing|done)$", example = "todo")]
    pub(super) status: String,
}

/// Cambiar únicamente la columna de una tarea.
#[derive(Deserialize, ToSchema)]
pub(super) struct StatusInput {
    /// Valores permitidos: todo, doing, done.
    #[schema(pattern = "^(todo|doing|done)$", example = "doing")]
    pub(super) status: String,
}
