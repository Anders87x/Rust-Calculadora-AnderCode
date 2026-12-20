//! Módulo Pokédex: catálogo y detalle de los primeros 150 Pokémon.

mod controller;
mod models;
mod service;

use axum::{Router, http::header, response::Html, routing::get};
pub(crate) use controller::PokemonApi;
pub(crate) use service::PokemonService;

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/pokemon/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/pokemon/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/pokemon/app.js"));

pub(crate) fn router(service: PokemonService) -> Router {
    controller::routes()
        .route("/pokemon", get(|| async { Html(HTML) }))
        .route("/pokemon.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }))
        .route("/pokemon.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS) }))
        .with_state(service)
}
