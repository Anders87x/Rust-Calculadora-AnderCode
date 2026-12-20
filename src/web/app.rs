//! Punto único de composición de rutas. Cada módulo registra sus propias rutas.

use axum::{Router, extract::DefaultBodyLimit};

use super::{
    docs,
    modules::{calculator, juego, kanban, pokemon, portal},
    shared::database::Database,
};

pub(super) fn router(database: Database, pokemon_service: pokemon::PokemonService) -> Router {
    Router::new()
        .merge(portal::router())
        .merge(calculator::router())
        .merge(kanban::router(database))
        .merge(pokemon::router(pokemon_service))
        .merge(juego::router())
        .merge(docs::router())
        .layer(DefaultBodyLimit::max(16 * 1024))
}
