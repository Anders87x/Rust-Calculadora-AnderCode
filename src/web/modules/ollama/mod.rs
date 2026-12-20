//! Chat educativo con Ollama en la misma máquina que el servidor Rust.
//! El navegador no puede cambiar el destino, el modelo ni las opciones.
use std::{sync::Arc, time::{Duration, Instant}};
use axum::{Json, Router, extract::State, http::{HeaderMap, header}, response::Html, routing::{get, post}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::sync::Semaphore;
use utoipa::{OpenApi, ToSchema};
use crate::web::shared::error::{ApiError, ErrorBody};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/app.js"));
const OLLAMA_URL: &str = "http://127.0.0.1:11434";
const MODEL: &str = "qwen3:4b";
const MAX_MESSAGES: usize = 11;
const MAX_MESSAGE_BYTES: usize = 6 * 1024;
const MAX_HISTORY_BYTES: usize = 12 * 1024;
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

#[derive(Clone)]
pub(crate) struct OllamaService {
    client: reqwest::Client,
    base_url: String,
    enabled: bool,
    slot: Arc<Semaphore>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
enum ChatRole { User, Assistant }

#[derive(Debug, Deserialize, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ChatMessage {
    role: ChatRole,
    #[schema(example = "Explícame qué es Rust.")]
    content: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
struct ChatInput {
    messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize, ToSchema)]
struct OllamaStatus {
    online: bool,
    model: &'static str,
    model_available: bool,
}

#[derive(Debug, Serialize, ToSchema)]
struct ChatOutput {
    model: &'static str,
    reply: String,
    duration_ms: u64,
    tokens: Option<u64>,
    truncated: bool,
}

#[derive(Deserialize)]
struct ModelList { models: Vec<ModelTag> }
#[derive(Deserialize)]
struct ModelTag { name: String }

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'static str,
    messages: &'a [ChatMessage],
    stream: bool,
    think: bool,
    keep_alive: &'static str,
    options: ChatOptions,
}

#[derive(Serialize)]
struct ChatOptions {
    num_ctx: u32,
    num_predict: u32,
}

#[derive(Deserialize)]
struct OllamaReply {
    model: String,
    message: ReplyMessage,
    done: bool,
    done_reason: Option<String>,
    eval_count: Option<u64>,
}

#[derive(Deserialize)]
struct ReplyMessage {
    role: String,
    content: String,
}

impl ChatInput {
    fn validate(&self) -> Result<(), ApiError> {
        let messages = &self.messages;
        if messages.is_empty() || messages.len() > MAX_MESSAGES || messages.len() % 2 == 0 {
            return Err(ApiError::invalid("Envía entre 1 y 11 mensajes, terminando con un mensaje de usuario."));
        }
        let mut bytes = 0;
        for (index, message) in messages.iter().enumerate() {
            let expected = if index % 2 == 0 { ChatRole::User } else { ChatRole::Assistant };
            if message.role != expected {
                return Err(ApiError::invalid("El historial debe alternar usuario y asistente."));
            }
            if message.content.trim().is_empty() || message.content.len() > MAX_MESSAGE_BYTES {
                return Err(ApiError::invalid("Cada mensaje debe tener entre 1 y 6144 bytes."));
            }
            bytes += message.content.len();
        }
        if bytes > MAX_HISTORY_BYTES {
            return Err(ApiError::invalid("El historial supera los 12 KiB. Inicia un nuevo chat."));
        }
        Ok(())
    }
}

impl OllamaService {
    pub(crate) fn new(enabled: bool) -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(180))
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()?,
            base_url: OLLAMA_URL.into(),
            enabled,
            slot: Arc::new(Semaphore::new(1)),
        })
    }

    // Solo se admite la instancia local de AnderCode, no una publicación en LAN/Internet.
    fn authorize(&self, headers: &HeaderMap) -> Result<(), ApiError> {
        if !self.enabled {
            return Err(ApiError::forbidden("El chat local solo está habilitado cuando AnderCode escucha en una dirección de loopback."));
        }
        // Protege también contra hosts ajenos que intenten resolver a loopback (DNS rebinding).
        let host = headers.get(header::HOST).and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<axum::http::uri::Authority>().ok());
        let local_host = host.as_ref().is_some_and(|authority| {
            matches!(authority.host(), "127.0.0.1" | "localhost" | "[::1]" | "::1")
        });
        if !local_host {
            return Err(ApiError::forbidden("Abre el portal usando localhost o 127.0.0.1."));
        }
        if let Some(origin) = headers.get(header::ORIGIN) {
            let expected = format!("http://{}", host.as_ref().unwrap());
            if origin.to_str().ok() != Some(expected.as_str()) {
                return Err(ApiError::forbidden("La solicitud debe proceder del portal local de AnderCode."));
            }
        }
        Ok(())
    }

    async fn status(&self) -> Result<OllamaStatus, ApiError> {
        let response = self.client.get(format!("{}/api/tags", self.base_url))
            .timeout(Duration::from_secs(5)).send().await.map_err(transport_error)?;
        let tags: ModelList = read_json(response).await?;
        Ok(OllamaStatus {
            online: true,
            model: MODEL,
            model_available: tags.models.iter().any(|entry| entry.name == MODEL),
        })
    }

    async fn chat(&self, input: ChatInput) -> Result<ChatOutput, ApiError> {
        input.validate()?;
        let _permit = self.slot.try_acquire().map_err(|_| ApiError::busy())?;
        let start = Instant::now();
        let request = ChatRequest {
            model: MODEL,
            messages: &input.messages,
            stream: false,
            think: false,
            keep_alive: "2m",
            options: ChatOptions { num_ctx: 4096, num_predict: 512 },
        };
        let response = self.client.post(format!("{}/api/chat", self.base_url))
            .json(&request).send().await.map_err(transport_error)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ApiError::unavailable("No se encontró qwen3:4b. Ejecuta ollama pull qwen3:4b en tu PC."));
        }
        let reply: OllamaReply = read_json(response).await?;
        if !reply.done || reply.model != MODEL || reply.message.role != "assistant" || reply.message.content.trim().is_empty() {
            return Err(ApiError::bad_gateway("Ollama no devolvió una respuesta completa. Comprueba que Qwen3 esté actualizado y vuelve a intentarlo."));
        }
        let duration_ms = start.elapsed().as_millis() as u64;
        log::debug!("Ollama local: respuesta completada en {duration_ms} ms");
        Ok(ChatOutput {
            model: MODEL,
            reply: reply.message.content,
            duration_ms,
            tokens: reply.eval_count,
            truncated: reply.done_reason.as_deref() == Some("length"),
        })
    }
}

fn transport_error(error: reqwest::Error) -> ApiError {
    if error.is_timeout() {
        log::warn!("Ollama local: tiempo de espera agotado");
        ApiError::gateway_timeout("Ollama tardó demasiado. Comprueba que el modelo esté disponible e inténtalo con una pregunta corta.")
    } else {
        log::warn!("Ollama local: no se pudo conectar o leer la respuesta");
        ApiError::unavailable("No se pudo conectar a Ollama en 127.0.0.1:11434. Abre Ollama o ejecuta ollama serve.")
    }
}

async fn read_json<T: DeserializeOwned>(mut response: reqwest::Response) -> Result<T, ApiError> {
    if !response.status().is_success() {
        log::warn!("Ollama local: HTTP {}", response.status());
        return Err(ApiError::bad_gateway("Ollama devolvió un error. Revisa su consola o logs en tu PC."));
    }
    if response.content_length().is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        return Err(ApiError::bad_gateway("La respuesta de Ollama supera el límite permitido."));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if chunk.len() > MAX_RESPONSE_BYTES.saturating_sub(bytes.len()) {
            return Err(ApiError::bad_gateway("La respuesta de Ollama supera el límite permitido."));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| ApiError::bad_gateway("Ollama devolvió una respuesta no válida. Comprueba su versión."))
}

/// Comprueba el servidor local y la disponibilidad de qwen3:4b.
#[utoipa::path(get, path = "/api/ollama/estado", tag = "Ollama", operation_id = "estadoOllama",
    responses(
        (status = 200, description = "Estado de Ollama y del modelo", body = OllamaStatus),
        (status = 403, description = "Acceso no local", body = ErrorBody),
        (status = 502, description = "Respuesta de Ollama inválida", body = ErrorBody),
        (status = 503, description = "Ollama no disponible", body = ErrorBody),
        (status = 504, description = "Tiempo de espera agotado", body = ErrorBody)
    ))]
async fn status(State(service): State<OllamaService>, headers: HeaderMap) -> Result<Json<OllamaStatus>, ApiError> {
    service.authorize(&headers)?;
    service.status().await.map(Json)
}

/// Envía el historial reciente a qwen3:4b mediante Ollama local.
#[utoipa::path(post, path = "/api/ollama/chat", tag = "Ollama", operation_id = "chatOllama",
    request_body = ChatInput,
    responses(
        (status = 200, description = "Respuesta del modelo", body = ChatOutput),
        (status = 400, description = "Historial inválido", body = ErrorBody),
        (status = 403, description = "Acceso no local", body = ErrorBody),
        (status = 413, description = "Solicitud demasiado grande"),
        (status = 422, description = "JSON inválido"),
        (status = 429, description = "Ya existe una consulta en curso", body = ErrorBody),
        (status = 502, description = "Error de Ollama", body = ErrorBody),
        (status = 503, description = "Ollama o modelo no disponible", body = ErrorBody),
        (status = 504, description = "Tiempo de espera agotado", body = ErrorBody)
    ))]
async fn chat(State(service): State<OllamaService>, headers: HeaderMap, Json(input): Json<ChatInput>) -> Result<Json<ChatOutput>, ApiError> {
    service.authorize(&headers)?;
    service.chat(input).await.map(Json)
}

#[derive(OpenApi)]
#[openapi(paths(status, chat), components(schemas(ChatRole, ChatMessage, ChatInput, OllamaStatus, ChatOutput)),
    tags((name = "Ollama", description = "Chat con qwen3:4b en la misma máquina. No requiere API key ni un servicio cloud.")))]
pub(crate) struct OllamaApi;

pub(crate) fn router(service: OllamaService) -> Router {
    Router::new()
        .route("/ollama", get(|| async { Html(HTML) }))
        .route("/ollama.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }))
        .route("/ollama.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS) }))
        .route("/api/ollama/estado", get(status))
        .route("/api/ollama/chat", post(chat))
        .with_state(service)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use serde_json::{Value, json};

    fn input() -> ChatInput { serde_json::from_value(json!({"messages":[{"role":"user","content":"Hola"}]})).unwrap() }
    fn headers(host: &'static str, origin: Option<&'static str>) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, host.parse().unwrap());
        if let Some(origin) = origin { headers.insert(header::ORIGIN, origin.parse().unwrap()); }
        headers
    }
    async fn mock(tags: Value, reply: Value) -> (OllamaService, tokio::task::JoinHandle<()>) {
        let router = Router::new()
            .route("/api/tags", get(move || { let tags = tags.clone(); async move { Json(tags) }}))
            .route("/api/chat", post(move |Json(body): Json<Value>| {
                let reply = reply.clone();
                async move {
                    assert_eq!(body["model"], MODEL);
                    assert_eq!(body["stream"], false);
                    assert_eq!(body["think"], false);
                    assert_eq!(body["messages"][0]["content"], "Hola");
                    assert_eq!(body["options"]["num_ctx"], 4096);
                    assert_eq!(body["options"]["num_predict"], 512);
                    Json(reply)
                }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let mut service = OllamaService::new(true).unwrap();
        service.base_url = base_url;
        (service, task)
    }
    #[tokio::test]
    async fn lists_model_and_returns_real_reply_from_provider() {
        let (service, task) = mock(json!({"models":[{"name":"qwen3:4b"}]}),
            json!({"model":MODEL,"message":{"role":"assistant","content":"¡Hola!","thinking":"No se expone"},"done":true,"eval_count":5,"done_reason":"stop"})).await;
        let status = service.status().await.unwrap();
        assert!(status.online && status.model_available);
        let result = service.chat(input()).await.unwrap();
        assert_eq!(result.reply, "¡Hola!");
        assert_eq!(result.tokens, Some(5));
        assert!(!result.truncated);
        let _permit = service.slot.acquire().await.unwrap();
        assert_eq!(service.chat(input()).await.unwrap_err().status, StatusCode::TOO_MANY_REQUESTS);
        task.abort();
    }
    #[tokio::test]
    async fn missing_model_and_invalid_response() {
        let (service, task) = mock(json!({"models":[{"name":"otro:1b"}]}), json!({"error":"malformed"})).await;
        assert!(!service.status().await.unwrap().model_available);
        assert_eq!(service.chat(input()).await.unwrap_err().status, StatusCode::BAD_GATEWAY);
        task.abort();
    }
    #[tokio::test]
    async fn router_connects_to_mock_ollama_and_blocks_foreign_origin() {
        let (service, upstream) = mock(json!({"models":[{"name":MODEL}]}),
            json!({"model":MODEL,"message":{"role":"assistant","content":"Hola desde el modelo"},"done":true,"done_reason":"length"})).await;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move { axum::serve(listener, router(service)).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let status: Value = client.get(format!("{base}/api/ollama/estado")).send().await.unwrap().json().await.unwrap();
        assert_eq!(status["model_available"], true);
        let response = client.post(format!("{base}/api/ollama/chat"))
            .header(header::ORIGIN, base.as_str())
            .json(&json!({"messages":[{"role":"user","content":"Hola"}]})).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let reply: Value = response.json().await.unwrap();
        assert_eq!(reply["reply"], "Hola desde el modelo");
        assert_eq!(reply["truncated"], true);
        let message = client.post(format!("{base}/api/ollama/chat"))
            .header(header::ORIGIN, "https://other.example")
            .json(&json!({"messages":[{"role":"user","content":"Hola"}]})).send().await.unwrap();
        assert_eq!(message.status(), StatusCode::FORBIDDEN);
        server.abort();
        upstream.abort();
    }

    #[test]
    fn validates_history_and_only_trusted_hosts() {
        let service = OllamaService::new(true).unwrap();
        assert!(service.authorize(&headers("127.0.0.1:3000", Some("http://127.0.0.1:3000"))).is_ok());
        assert!(service.authorize(&headers("localhost:3000", None)).is_ok());
        assert!(service.authorize(&headers("evil.example", None)).is_err());
        assert!(service.authorize(&headers("localhost:3000", Some("https://evil.example"))).is_err());
        assert!(OllamaService::new(false).unwrap().authorize(&headers("localhost:3000", None)).is_err());
        assert!(input().validate().is_ok());
        for messages in [
            json!([]),
            json!([{"role":"assistant","content":"x"}]),
            json!([{"role":"user","content":" "}]),
            json!([{"role":"user","content":"x".repeat(MAX_MESSAGE_BYTES+1)}]),
            json!([{"role":"user","content":"x"},{"role":"user","content":"y"},{"role":"user","content":"z"}]),
        ] {
            let invalid: ChatInput = serde_json::from_value(json!({"messages":messages})).unwrap();
            assert_eq!(invalid.validate().unwrap_err().status, StatusCode::BAD_REQUEST);
        }
    }
}
