//! Endpoints HTTP de solo lectura y documentación OpenAPI.

use axum::{Json, Router, extract::{Path, Query, State}, routing::get};
use utoipa::OpenApi;

use crate::web::shared::error::{ApiError, ErrorBody};
use super::{models::{ListQuery, PokemonAbility, PokemonDetail, PokemonStat, PokemonSummary}, service::PokemonService};

/// Listar los Pokémon del #001 al #150; permite combinar búsqueda y tipo.
#[utoipa::path(
    get, path = "/api/pokemon", tag = "Pokédex", operation_id = "listarPokemon",
    params(
        ("q" = Option<String>, Query, description = "Nombre parcial o número exacto, por ejemplo pikachu o 025"),
        ("tipo" = Option<String>, Query, description = "Tipo en inglés, por ejemplo electric, water o fire")
    ),
    responses(
        (status = 200, description = "Pokémon ordenados por número", body = [PokemonSummary]),
        (status = 400, description = "Filtro no válido", body = ErrorBody),
        (status = 502, description = "PokéAPI no disponible", body = ErrorBody)
    )
)]
async fn list(State(service): State<PokemonService>, Query(query): Query<ListQuery>) -> Result<Json<Vec<PokemonSummary>>, ApiError> {
    service.list(query).await.map(Json)
}

/// Obtener la ficha de un Pokémon, con tipos, medidas, habilidades y estadísticas.
#[utoipa::path(
    get, path = "/api/pokemon/{id}", tag = "Pokédex", operation_id = "detallePokemon",
    params(("id" = u16, Path, description = "Número del 1 al 150")),
    responses(
        (status = 200, description = "Detalle del Pokémon", body = PokemonDetail),
        (status = 400, description = "El ID no es un entero válido", body = String, content_type = "text/plain"),
        (status = 404, description = "Número fuera del catálogo", body = ErrorBody),
        (status = 502, description = "PokéAPI no disponible", body = ErrorBody)
    )
)]
async fn detail(State(service): State<PokemonService>, Path(id): Path<u16>) -> Result<Json<PokemonDetail>, ApiError> {
    service.detail(id).await.map(Json)
}

#[derive(OpenApi)]
#[openapi(
    paths(list, detail),
    components(schemas(PokemonSummary, PokemonDetail, PokemonStat, PokemonAbility, ErrorBody)),
    tags((name = "Pokédex", description = "Consumo de PokéAPI a través del servidor Rust. Recursos solo de lectura; caché en memoria."))
)]
pub(crate) struct PokemonApi;

pub(super) fn routes() -> Router<PokemonService> {
    Router::new()
        .route("/api/pokemon", get(list))
        .route("/api/pokemon/{id}", get(detail))
}
