//! Juego de plataformas: recursos locales y definición del nivel en Rust/JSON.

use axum::{Json, Router, http::header, response::Html, routing::get};
use utoipa::OpenApi;
use crate::game::{Level, Point, Block, Patrol, level_one};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/app.js"));
/// Obtener la geometría y entidades del nivel original Ruta del Cobre.
#[utoipa::path(
    get, path = "/api/juego/nivel", tag = "Juego", operation_id = "obtenerNivel",
    responses((status = 200, description = "Nivel de plataformas", body = Level))
)]
async fn level() -> Json<Level> {
    log::debug!("Entregando el nivel 1 de Chispa");
    Json(level_one())
}

#[derive(OpenApi)]
#[openapi(paths(level), components(schemas(Level, Point, Block, Patrol)),
    tags((name = "Juego", description = "Configuración de un nivel de plataformas, solo lectura.")))]
pub(crate) struct GameApi;

pub(crate) fn router() -> Router {
    Router::new()
        .route("/juego", get(|| async { Html(HTML) }))
        .route("/juego.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }))
        .route("/juego.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS) }))
        .route("/api/juego/nivel", get(level))
}
