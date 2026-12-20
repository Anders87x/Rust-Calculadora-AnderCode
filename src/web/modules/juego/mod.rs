//! Juego de plataformas: recursos locales y definición del nivel en Rust/JSON.

use axum::{Json, Router, http::header, response::Html, routing::get};
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/app.js"));
const LEVEL: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/juego/level.json"));

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
struct Point {
    x: u32,
    y: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
struct Block {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
struct Patrol {
    x: u32,
    y: u32,
    min_x: u32,
    max_x: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, ToSchema)]
struct Level {
    id: u32,
    name: String,
    width: u32,
    height: u32,
    spawn: Point,
    finish: u32,
    checkpoint: u32,
    platforms: Vec<Block>,
    hazards: Vec<Block>,
    crystals: Vec<Point>,
    enemies: Vec<Patrol>,
}

fn level_one() -> Level {
    // El JSON es parte del ejecutable, no una ruta ni contenido enviado por usuarios.
    serde_json::from_str(LEVEL).expect("Definición del nivel incorporado inválida")
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_level_is_valid() {
        let level = level_one();
        assert_eq!(level.id, 1);
        assert_eq!(level.height, 480);
        assert!(level.spawn.x < level.checkpoint && level.checkpoint < level.finish && level.finish < level.width);
        assert!(!level.crystals.is_empty() && !level.enemies.is_empty());
        for rect in level.platforms.iter().chain(level.hazards.iter()) {
            assert!(rect.w > 0 && rect.h > 0 && rect.x + rect.w <= level.width && rect.y + rect.h <= level.height);
        }
        for point in &level.crystals {
            assert!(point.x < level.width && point.y < level.height);
        }
        for patrol in &level.enemies {
            assert!(patrol.min_x <= patrol.x && patrol.x <= patrol.max_x && patrol.max_x + 32 <= level.width);
        }
        for x in [level.spawn.x, level.checkpoint, level.finish] {
            assert!(level.platforms.iter().any(|p| p.y == 402 && p.x <= x && p.x + p.w >= x + 32));
        }
    }
}
