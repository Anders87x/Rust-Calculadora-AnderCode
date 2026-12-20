//! Laboratorio de Rust: código educativo y ejecución remota, nunca en el host.
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};
use axum::{Json, Router, extract::State, http::header, response::Html, routing::{get, post}};
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;
use utoipa::{OpenApi, ToSchema};
use crate::web::shared::error::{ApiError, ErrorBody};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/laboratorio/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/laboratorio/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/laboratorio/app.js"));
const LESSONS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/laboratorio/lessons.json"));
const ENDPOINT: &str = "https://play.rust-lang.org/execute";
const MAX_CODE: usize = 8 * 1024;
const MAX_RESPONSE: usize = 128 * 1024;

#[derive(Clone)]
pub(crate) struct Playground {
    client: reqwest::Client,
    endpoint: String,
    slots: Arc<Semaphore>,
    last_request: Arc<Mutex<Option<Instant>>>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ExecuteInput {
    #[schema(example = "fn main() { println!(\"Hola, Rust\"); }")]
    code: String,
}

#[derive(Debug, Deserialize, Serialize, ToSchema)]
struct ExecuteOutput {
    success: bool,
    stdout: String,
    stderr: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaygroundRequest<'a> {
    channel: &'static str,
    mode: &'static str,
    edition: &'static str,
    crate_type: &'static str,
    tests: bool,
    backtrace: bool,
    code: &'a str,
}

impl Playground {
    pub(crate) fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(Duration::from_secs(40))
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
            endpoint: ENDPOINT.into(),
            slots: Arc::new(Semaphore::new(2)),
            last_request: Arc::new(Mutex::new(None)),
        })
    }

    async fn execute(&self, code: &str) -> Result<ExecuteOutput, ApiError> {
        if code.trim().is_empty() || code.len() > MAX_CODE {
            return Err(ApiError::invalid("Escribe código Rust de entre 1 y 8192 bytes."));
        }
        let _permit = self.slots.try_acquire().map_err(|_| ApiError::busy())?;
        {
            let mut last = self.last_request.lock().map_err(|_| ApiError::busy())?;
            let now = Instant::now();
            if last.is_some_and(|previous| now.duration_since(previous) < Duration::from_secs(1)) {
                return Err(ApiError::busy());
            }
            *last = Some(now);
        }
        let request = PlaygroundRequest {
            channel: "stable", mode: "debug", edition: "2024", crate_type: "bin",
            tests: false, backtrace: false, code,
        };
        let mut response = self.client.post(&self.endpoint).json(&request).send().await
            .map_err(|err| {
                log::warn!("Laboratorio: proveedor no disponible (timeout: {})", err.is_timeout());
                ApiError::bad_gateway("Rust Playground no respondió. Comprueba tu conexión o inténtalo más tarde.")
            })?;
        if !response.status().is_success() {
            log::warn!("Laboratorio: proveedor HTTP {}", response.status());
            return Err(ApiError::bad_gateway("Rust Playground no pudo procesar la solicitud. Inténtalo más tarde."));
        }
        if response.content_length().is_some_and(|n| n > MAX_RESPONSE as u64) {
            return Err(ApiError::bad_gateway("La salida supera el límite del laboratorio."));
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| ApiError::bad_gateway("No se pudo leer la respuesta de Rust Playground."))? {
            if chunk.len() > MAX_RESPONSE.saturating_sub(body.len()) {
                return Err(ApiError::bad_gateway("La salida supera el límite del laboratorio."));
            }
            body.extend_from_slice(&chunk);
        }
        let result: ExecuteOutput = serde_json::from_slice(&body)
            .map_err(|_| ApiError::bad_gateway("Rust Playground devolvió una respuesta no válida."))?;
        log::debug!("Laboratorio: ejecución remota finalizada (éxito: {})", result.success);
        Ok(result)
    }
}

/// Compila y ejecuta código educativo en Rust Playground (servicio externo).
/// Los errores del compilador se devuelven en stderr con success=false.
#[utoipa::path(
    post, path = "/api/laboratorio/ejecutar", tag = "Laboratorio", operation_id = "ejecutarRust",
    request_body = ExecuteInput,
    responses(
        (status = 200, description = "Resultado real del compilador/programa", body = ExecuteOutput),
        (status = 400, description = "Código vacío o demasiado largo", body = ErrorBody),
        (status = 413, description = "Solicitud demasiado grande"),
        (status = 422, description = "JSON con campos no válidos"),
        (status = 429, description = "Laboratorio ocupado o solicitudes demasiado frecuentes", body = ErrorBody),
        (status = 502, description = "Servicio remoto no disponible", body = ErrorBody)
    )
)]
async fn execute(State(playground): State<Playground>, Json(input): Json<ExecuteInput>) -> Result<Json<ExecuteOutput>, ApiError> {
    playground.execute(&input.code).await.map(Json)
}

#[derive(OpenApi)]
#[openapi(paths(execute), components(schemas(ExecuteInput, ExecuteOutput)),
    tags((name = "Laboratorio", description = "Ejecución remota de Rust estable, edición 2024. El código se envía a play.rust-lang.org; no introducir secretos.")))]
pub(crate) struct LaboratorioApi;

pub(crate) fn router(playground: Playground) -> Router {
    Router::new()
        .route("/laboratorio", get(|| async { Html(HTML) }))
        .route("/laboratorio.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }))
        .route("/laboratorio.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS) }))
        .route("/laboratorio/lecciones.json", get(|| async { ([(header::CONTENT_TYPE, "application/json; charset=utf-8")], LESSONS) }))
        .route("/api/laboratorio/ejecutar", post(execute))
        .with_state(playground)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use axum::http::StatusCode;

    async fn mock_playground(reply: Value) -> (Playground, tokio::task::JoinHandle<()>) {
        let service = Router::new().route("/execute", post(move |Json(body): Json<Value>| {
            let reply = reply.clone();
            async move {
                assert_eq!(body["channel"], "stable");
                assert_eq!(body["edition"], "2024");
                assert_eq!(body["crateType"], "bin");
                assert_eq!(body["mode"], "debug");
                assert_eq!(body["tests"], false);
                assert_eq!(body["backtrace"], false);
                assert_eq!(body["code"], "fn main() {}");
                Json(reply)
            }
        }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}/execute", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        let mut client = Playground::new().unwrap();
        client.endpoint = endpoint;
        (client, task)
    }

    #[tokio::test]
    async fn valid_and_compile_failure_are_real_results() {
        for success in [true, false] {
            let (client, task) = mock_playground(json!({"success": success, "stdout": "salida", "stderr": "diagnóstico", "exitDetail": "exit"})).await;
            let result = client.execute("fn main() {}").await.unwrap();
            assert_eq!(result.success, success);
            assert_eq!(result.stdout, "salida");
            assert_eq!(result.stderr, "diagnóstico");
            assert_eq!(client.execute("fn main() {}").await.unwrap_err().status, StatusCode::TOO_MANY_REQUESTS);
            task.abort();
        }
    }

    #[tokio::test]
    async fn rejects_invalid_and_busy_before_network() {
        let client = Playground::new().unwrap();
        assert_eq!(client.execute(" ").await.unwrap_err().status, StatusCode::BAD_REQUEST);
        assert_eq!(client.execute(&"x".repeat(MAX_CODE + 1)).await.unwrap_err().status, StatusCode::BAD_REQUEST);
        let _slots = client.slots.acquire_many(2).await.unwrap();
        assert_eq!(client.execute("fn main() {}").await.unwrap_err().status, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn rejects_unexpected_or_huge_responses() {
        for reply in [json!({"error":"oops"}), json!({"success": true, "stdout": "x".repeat(MAX_RESPONSE), "stderr": ""})] {
            let (client, task) = mock_playground(reply).await;
            assert_eq!(client.execute("fn main() {}").await.unwrap_err().status, StatusCode::BAD_GATEWAY);
            task.abort();
        }
    }

    #[test]
    fn catalogue_contains_thirteen_topics() {
        let topics: Value = serde_json::from_str(LESSONS).unwrap();
        assert_eq!(topics.as_array().unwrap().len(), 13);
    }
}
