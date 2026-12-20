//! Documentación OpenAPI agregada de todos los módulos web.

use axum::{Router, response::Redirect, routing::get};
use utoipa::OpenApi;
use utoipa_swagger_ui::{Config, SwaggerUi};

use super::modules::{calculator::CalculatorApi, juego::GameApi, kanban::KanbanApi, laboratorio::LaboratorioApi, ollama::OllamaApi, pokemon::PokemonApi, portal::PortalApi};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "AnderCode API REST",
        description = "Documentación interactiva del proyecto Rust.\n\n**Kanban:** las operaciones POST, PUT, PATCH y DELETE modifican las tareas reales de SQLite. Usa datos de prueba. El tablero actual es local y no incorpora autenticación.\n\n[Volver al portal AnderCode](/) · [Abrir Kanban](/kanban) · [Abrir Pokédex](/pokemon) · [Abrir juego](/juego) · [Laboratorio Rust](/laboratorio) · [Chat Ollama](/ollama)"
    ),
    servers((url = "/", description = "Servidor actual")),
    tags(
        (name = "Proyecto", description = "Información del servidor"),
        (name = "Calculadora", description = "Motor de cálculo compartido en Rust")
    )
)]
struct ApiDoc;

fn api_doc() -> utoipa::openapi::OpenApi {
    let mut documentation = ApiDoc::openapi();
    documentation.merge(PortalApi::openapi());
    documentation.merge(CalculatorApi::openapi());
    documentation.merge(KanbanApi::openapi());
    documentation.merge(PokemonApi::openapi());
    documentation.merge(GameApi::openapi());
    documentation.merge(LaboratorioApi::openapi());
    documentation.merge(OllamaApi::openapi());
    documentation
}

pub(super) fn router() -> Router {
    Router::new()
        .route("/swagger", get(|| async { Redirect::permanent("/swagger-ui/") }))
        .merge(
            SwaggerUi::new("/swagger-ui")
                .url("/api-docs/openapi.json", api_doc())
                .config(
                    Config::new(["/api-docs/openapi.json"])
                        .validator_url("none")
                        .filter(true)
                        .display_request_duration(true)
                        .deep_linking(true),
                ),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openapi_documents_all_api_operations() {
        let doc = serde_json::to_value(api_doc()).unwrap();
        assert_eq!(doc["info"]["title"], "AnderCode API REST");
        assert_eq!(doc["servers"][0]["url"], "/");

        for (path, method, success) in [
            ("/api/proyecto", "get", "200"),
            ("/api/calcular", "post", "200"),
            ("/api/kanban/tareas", "get", "200"),
            ("/api/kanban/tareas", "post", "201"),
            ("/api/kanban/tareas/{id}", "put", "200"),
            ("/api/kanban/tareas/{id}", "delete", "204"),
            ("/api/kanban/tareas/{id}/estado", "patch", "200"),
            ("/api/pokemon", "get", "200"),
            ("/api/pokemon/{id}", "get", "200"),
            ("/api/juego/nivel", "get", "200"),
            ("/api/laboratorio/ejecutar", "post", "200"),
            ("/api/ollama/estado", "get", "200"),
            ("/api/ollama/chat", "post", "200"),
            ("/api/ollama/configuracion", "get", "200"),
        ] {
            let operation = &doc["paths"][path][method];
            assert!(operation.is_object(), "Falta {method} {path}");
            assert!(operation["responses"][success].is_object());
        }

        for name in ["Task", "TaskInput", "StatusInput", "ErrorBody", "CalculateRequest", "PokemonSummary", "PokemonDetail", "Level", "Point", "Block", "Patrol", "ExecuteInput", "ExecuteOutput", "OllamaStatus", "ChatInput", "ChatMessage", "ChatRole", "ChatOutput", "ChatConfiguration", "ChatOptions"] {
            assert!(doc["components"]["schemas"][name].is_object(), "Falta esquema {name}");
        }
        assert!(doc["paths"]["/api/kanban/tareas"]["post"]["requestBody"]["content"]["application/json"].is_object());
    }
}

