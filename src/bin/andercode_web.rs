use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{StatusCode, header},
    response::{Html, Redirect},
    routing::{get, post},
};
use hola_rust::{calculator::Calculator, kanban};
use std::path::PathBuf;
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};
use utoipa_swagger_ui::{Config, SwaggerUi};

const INDEX: &str = include_str!("../../web/index.html");
const CSS: &str = include_str!("../../web/styles.css");
const JS: &str = include_str!("../../web/app.js");
const MAX_KEYS: usize = 256;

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

/// Secuencia de teclas procesadas por el motor de cálculo.
#[derive(Deserialize, ToSchema)]
struct CalculateRequest {
    /// Se admiten números, operadores, decimal, porcentaje, cambio de signo, C y DEL.
    #[schema(max_items = 256, example = json!(["1", "2", "*", "7", "="]))]
    keys: Vec<String>,
}

/// Resultado de ejecutar toda la secuencia de teclas.
#[derive(Debug, Serialize, ToSchema)]
struct CalculateResponse {
    #[schema(example = "84")]
    display: String,
    #[schema(example = "12 × 7 =")]
    expression: String,
    /// Mensaje de error de cálculo, o null cuando no hay error.
    error: Option<&'static str>,
}

#[derive(OpenApi)]
#[openapi(
    info(
        title = "AnderCode API REST",
        description = "Documentación interactiva del proyecto Rust.\n\n**Kanban:** las operaciones POST, PUT, PATCH y DELETE modifican las tareas reales de SQLite. Usa datos de prueba. El tablero actual es local y no incorpora autenticación.\n\n[Volver al portal AnderCode](/) · [Abrir Kanban](/kanban)"
    ),
    servers((url = "/", description = "Servidor actual")),
    paths(project_info, calculate),
    components(schemas(ProjectInfo, CalculateRequest, CalculateResponse)),
    tags(
        (name = "Proyecto", description = "Información del servidor"),
        (name = "Calculadora", description = "Motor de cálculo compartido en Rust")
    )
)]
struct ApiDoc;

fn api_doc() -> utoipa::openapi::OpenApi {
    let mut documentation = ApiDoc::openapi();
    documentation.merge(kanban::KanbanApi::openapi());
    documentation
}

fn app(database: kanban::Database) -> Router {
    Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route(
            "/styles.css",
            get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }),
        )
        .route(
            "/app.js",
            get(|| async {
                ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS)
            }),
        )
        .route("/api/proyecto", get(project_info))
        .route("/api/calcular", post(calculate))
        .merge(kanban::router(database))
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
        .layer(DefaultBodyLimit::max(16 * 1024))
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

/// Ejecutar operaciones matemáticas en Rust.
#[utoipa::path(
    post, path = "/api/calcular", tag = "Calculadora", operation_id = "calcular",
    request_body = CalculateRequest,
    responses(
        (status = 200, description = "Resultado del cálculo; los errores matemáticos se indican en error", body = CalculateResponse),
        (status = 400, description = "Tecla inválida, demasiadas teclas o JSON malformado", body = String, content_type = "text/plain"),
        (status = 413, description = "Cuerpo de solicitud superior a 16 KiB", body = String, content_type = "text/plain"),
        (status = 415, description = "Content-Type debe ser application/json", body = String, content_type = "text/plain"),
        (status = 422, description = "JSON con campos faltantes o tipos inválidos", body = String, content_type = "text/plain")
    )
)]
async fn calculate(
    Json(request): Json<CalculateRequest>,
) -> Result<Json<CalculateResponse>, (StatusCode, &'static str)> {
    evaluate(&request.keys).map(Json)
}

// Una calculadora nueva por petición: no se comparte estado entre visitantes.
// Se reutiliza la misma lógica que utiliza la aplicación de escritorio.
fn evaluate(keys: &[String]) -> Result<CalculateResponse, (StatusCode, &'static str)> {
    if keys.len() > MAX_KEYS {
        return Err((StatusCode::BAD_REQUEST, "Demasiadas teclas; limpia la operación."));
    }

    let mut calculator = Calculator::default();
    for key in keys {
        if !matches!(
            key.as_str(),
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9"
                | "C" | "DEL" | "." | "," | "±" | "%" | "+" | "-" | "−" | "*" | "×"
                | "/" | "÷" | "="
        ) {
            return Err((StatusCode::BAD_REQUEST, "Tecla no válida."));
        }
        calculator.press(key);
    }

    Ok(CalculateResponse {
        display: calculator.display,
        expression: calculator.expression,
        error: calculator.error,
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Por defecto escucha solo en el equipo local.
    let address = std::env::var("ANDERCODE_WEB_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:3000".to_owned());
    let database_path = std::env::var_os("ANDERCODE_KANBAN_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("data/kanban.sqlite3"));
    let database = kanban::Database::initialize(database_path.clone())?;
    let listener = tokio::net::TcpListener::bind(&address).await?;
    println!("AnderCode Web disponible en http://{}", listener.local_addr()?);
    println!("Base de datos Kanban: {}", database_path.display());
    println!("Swagger UI: http://{}/swagger-ui/", listener.local_addr()?);
    axum::serve(listener, app(database)).await?;
    Ok(())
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
        ] {
            let operation = &doc["paths"][path][method];
            assert!(operation.is_object(), "Falta {method} {path}");
            assert!(operation["responses"][success].is_object());
        }

        for name in ["Task", "TaskInput", "StatusInput", "ErrorBody", "CalculateRequest"] {
            assert!(doc["components"]["schemas"][name].is_object(), "Falta esquema {name}");
        }
        assert!(doc["paths"]["/api/kanban/tareas"]["post"]["requestBody"]["content"]["application/json"].is_object());
    }

    fn keys(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn reuses_desktop_calculation() {
        let result = evaluate(&keys(&["1", "2", "×", "7", "="])).unwrap();
        assert_eq!(result.display, "84");
        assert!(result.error.is_none());
    }

    #[test]
    fn division_by_zero() {
        let result = evaluate(&keys(&["8", "÷", "0", "="])).unwrap();
        assert_eq!(result.display, "Error");
        assert!(result.error.is_some());
    }

    #[test]
    fn rejects_unknown_keys() {
        assert!(evaluate(&keys(&["not-a-key"])).is_err());
    }

    #[test]
    fn rejects_excessive_input() {
        assert!(evaluate(&vec!["1".to_owned(); MAX_KEYS + 1]).is_err());
    }

    #[test]
    fn requests_have_independent_state() {
        let _ = evaluate(&keys(&["9", "+", "2", "="])).unwrap();
        assert_eq!(evaluate(&[]).unwrap().display, "0");
    }
}
