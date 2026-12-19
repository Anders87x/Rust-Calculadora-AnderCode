use axum::{
    Json, Router,
    extract::DefaultBodyLimit,
    http::{StatusCode, header},
    response::Html,
    routing::{get, post},
};
use hola_rust::{calculator::Calculator, kanban};
use std::path::PathBuf;
use serde::{Deserialize, Serialize};

const INDEX: &str = include_str!("../../web/index.html");
const CSS: &str = include_str!("../../web/styles.css");
const JS: &str = include_str!("../../web/app.js");
const MAX_KEYS: usize = 256;

#[derive(Serialize)]
struct ProjectInfo {
    name: &'static str,
    version: &'static str,
    language: &'static str,
    status: &'static str,
}

#[derive(Deserialize)]
struct CalculateRequest {
    keys: Vec<String>,
}

#[derive(Debug, Serialize)]
struct CalculateResponse {
    display: String,
    expression: String,
    error: Option<&'static str>,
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
        .layer(DefaultBodyLimit::max(16 * 1024))
}

async fn project_info() -> Json<ProjectInfo> {
    Json(ProjectInfo {
        name: "AnderCode · Calculadora Rust",
        version: env!("CARGO_PKG_VERSION"),
        language: "Rust",
        status: "online",
    })
}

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
    axum::serve(listener, app(database)).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
