//! API web de la calculadora. El motor de cálculo vive en crate::calculator.

use axum::{Json, Router, http::StatusCode, routing::post};
use crate::calculator::Calculator;
use serde::{Deserialize, Serialize};
use utoipa::{OpenApi, ToSchema};

const MAX_KEYS: usize = 256;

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

#[derive(OpenApi)]
#[openapi(paths(calculate), components(schemas(CalculateRequest, CalculateResponse)))]
pub(crate) struct CalculatorApi;

pub(crate) fn router() -> Router {
    Router::new().route("/api/calcular", post(calculate))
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
