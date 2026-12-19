//! Punto único de composición de rutas. Cada módulo registra sus propias rutas.

use axum::{Router, extract::DefaultBodyLimit};

use super::{
    docs,
    modules::{calculator, kanban, portal},
    shared::database::Database,
};

pub(super) fn router(database: Database) -> Router {
    Router::new()
        .merge(portal::router())
        .merge(calculator::router())
        .merge(kanban::router(database))
        .merge(docs::router())
        .layer(DefaultBodyLimit::max(16 * 1024))
}
