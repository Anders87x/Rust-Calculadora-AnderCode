//! Página de presentación y API informativa.

use axum::{Json, Router, http::header, response::Html, routing::get};
use serde::Serialize;
use utoipa::{OpenApi, ToSchema};

const INDEX: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/portal/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/portal/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/portal/app.js"));
const RUST_LOGO: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/portal/assets/rust-logo.svg"));
const CHISPA_PREVIEW: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/portal/assets/chispa-preview.webp"));

/// Datos generales y disponibilidad del servidor AnderCode.
#[derive(Serialize, ToSchema)]
struct ProjectInfo {
    #[schema(example = "AnderCode · Calculadora Rust")]
    name: &'static str,
    #[schema(example = "0.1.0")]
    version: &'static str,
    #[schema(example = "Rust")]
    language: &'static str,
    #[schema(example = "online")]
    status: &'static str,
}

/// Consultar la información y disponibilidad del proyecto.
#[utoipa::path(
    get, path = "/api/proyecto", tag = "Proyecto", operation_id = "informacionProyecto",
    responses((status = 200, description = "Servidor disponible", body = ProjectInfo))
)]
async fn project_info() -> Json<ProjectInfo> {
    Json(ProjectInfo {
        name: "AnderCode · Calculadora Rust",
        version: env!("CARGO_PKG_VERSION"),
        language: "Rust",
        status: "online",
    })
}

#[derive(OpenApi)]
#[openapi(paths(project_info), components(schemas(ProjectInfo)))]
pub(crate) struct PortalApi;

pub(crate) fn router() -> Router {
    Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/styles.css", get(|| async {
            ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS)
        }))
        .route("/app.js", get(|| async {
            ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS)
        }))
        .route("/portal/rust-logo.svg", get(|| async {
            ([(header::CONTENT_TYPE, "image/svg+xml")], RUST_LOGO)
        }))
        .route("/portal/chispa-preview.webp", get(|| async {
            ([(header::CONTENT_TYPE, "image/webp")], CHISPA_PREVIEW)
        }))
        .route("/api/proyecto", get(project_info))
}
