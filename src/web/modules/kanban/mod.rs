//! Módulo Kanban: composición de su interfaz, API y persistencia.

mod controller;
mod models;
mod repository;
mod service;

use axum::{Router, http::header, response::Html, routing::get};
use crate::web::shared::database::Database;

pub(crate) use controller::KanbanApi;

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/kanban/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/kanban/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/kanban/app.js"));

pub(crate) fn initialize(database: &Database) -> rusqlite::Result<()> {
    repository::initialize(database)
}

pub(crate) fn router(database: Database) -> Router {
    controller::routes()
        .route("/kanban", get(|| async { Html(HTML) }))
        .route("/kanban.css", get(|| async {
            ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS)
        }))
        .route("/kanban.js", get(|| async {
            ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS)
        }))
        .with_state(database)
}
