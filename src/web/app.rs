//! Punto único de composición de rutas. Cada módulo registra sus propias rutas.

use axum::{Router, extract::DefaultBodyLimit};

use super::{
    docs,
    modules::{calculator, juego, kanban, laboratorio, ollama, pokemon, portal},
    shared::database::Database,
};

pub(super) fn router(database: Database, pokemon_service: pokemon::PokemonService, playground: laboratorio::Playground, ollama_service: ollama::OllamaService) -> Router {
    Router::new()
        .merge(portal::router())
        .merge(calculator::router())
        .merge(kanban::router(database))
        .merge(pokemon::router(pokemon_service))
        .merge(juego::router())
        .merge(laboratorio::router(playground))
        .merge(ollama::router(ollama_service))
        .merge(docs::router())
        .layer(DefaultBodyLimit::max(16 * 1024))
}

