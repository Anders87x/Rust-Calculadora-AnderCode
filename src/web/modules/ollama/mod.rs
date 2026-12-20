//! Chat educativo con Ollama en la misma máquina que el servidor Rust.
//! El navegador no puede cambiar el destino, el modelo ni las opciones.
use axum::{Json, Router, extract::State, http::{HeaderMap, header}, response::Html, routing::{get, post}};
use utoipa::OpenApi;
use crate::ollama::{self, ChatConfiguration, ChatInput, ChatMessage, ChatOptions, ChatOutput, ChatRole, OllamaError, OllamaStatus, chat_configuration};
use crate::web::shared::error::{ApiError, ErrorBody};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/app.js"));
// El control de acceso HTTP es exclusivo del adaptador web.
#[derive(Clone)]
pub(crate) struct OllamaService {
    client: ollama::OllamaService,
    enabled: bool,
}

impl From<OllamaError> for ApiError {
    fn from(error: OllamaError) -> Self {
        match error {
            OllamaError::Invalid(message) => Self::invalid(message),
            OllamaError::Busy => Self::busy(),
            OllamaError::BadGateway(message) => Self::bad_gateway(message),
            OllamaError::Unavailable(message) => Self::unavailable(message),
            OllamaError::Timeout(message) => Self::gateway_timeout(message),
        }
    }
}

impl OllamaService {
    pub(crate) fn new(enabled: bool) -> Result<Self, reqwest::Error> {
        Ok(Self { client: ollama::OllamaService::new()?, enabled })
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
        self.client.status().await.map_err(Into::into)
    }

    async fn chat(&self, input: ChatInput) -> Result<ChatOutput, ApiError> {
        self.client.chat(input).await.map_err(Into::into)
    }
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

/// Consulta el prompt y los parámetros públicos del ejemplo sin contactar a Ollama.
#[utoipa::path(get, path = "/api/ollama/configuracion", tag = "Ollama", operation_id = "configuracionOllama",
    responses((status = 200, description = "Configuración de solo lectura del chat local", body = ChatConfiguration)))]
async fn configuration() -> Json<ChatConfiguration> {
    Json(chat_configuration())
}

/// Envía el historial reciente a qwen3:4b y solicita únicamente la respuesta final en español.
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
#[openapi(paths(status, chat, configuration), components(schemas(ChatRole, ChatMessage, ChatInput, OllamaStatus, ChatOutput, ChatConfiguration, ChatOptions)),
    tags((name = "Ollama", description = "Chat en español con qwen3:4b en la misma máquina. No requiere API key ni un servicio cloud.")))]
pub(crate) struct OllamaApi;

pub(crate) fn router(service: OllamaService) -> Router {
    Router::new()
        .route("/ollama", get(|| async { Html(HTML) }))
        .route("/ollama.css", get(|| async { ([(header::CONTENT_TYPE, "text/css; charset=utf-8")], CSS) }))
        .route("/ollama.js", get(|| async { ([(header::CONTENT_TYPE, "text/javascript; charset=utf-8")], JS) }))
        .route("/api/ollama/estado", get(status))
        .route("/api/ollama/configuracion", get(configuration))
        .route("/api/ollama/chat", post(chat))
        .with_state(service)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use crate::ollama::{MODEL, SYSTEM_PROMPT, USER_SUFFIX};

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
                    assert_eq!(body["messages"][0]["role"], "system");
                    assert_eq!(body["messages"][0]["content"], SYSTEM_PROMPT);
                    assert_eq!(body["messages"][1]["role"], "user");
                    assert_eq!(body["messages"][1]["content"], "Hola\n/no_think");
                    assert_eq!(body["format"]["required"], json!(["respuesta"]));
                    assert_eq!(body["format"]["additionalProperties"], false);
                    assert_eq!(body["options"]["num_ctx"], 4096);
                    assert_eq!(body["options"]["num_predict"], 512);
                    assert!((body["options"]["temperature"].as_f64().unwrap() - 0.2).abs() < 0.0001);
                    let config = serde_json::to_value(chat_configuration()).unwrap();
                    for key in ["model", "format", "stream", "think", "keep_alive", "options"] {
                        assert_eq!(body[key], config[key], "Configuración diferente para {key}");
                    }
                    assert_eq!(body["messages"][0]["content"], config["system_prompt"]);
                    assert!(body["messages"][1]["content"].as_str().unwrap().ends_with(config["user_suffix"].as_str().unwrap()));
                    Json(reply)
                }
            }));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let mut service = OllamaService::new(true).unwrap();
        service.client.set_test_endpoint(base_url);
        (service, task)
    }
    #[tokio::test]
    async fn lists_model_and_returns_real_reply_from_provider() {
        let (service, task) = mock(json!({"models":[{"name":"qwen3:4b"}]}),
            json!({"model":MODEL,"message":{"role":"assistant","content":json!({"respuesta":"¡Hola!"}).to_string(),"thinking":"No se expone"},"done":true,"eval_count":5,"done_reason":"stop"})).await;
        let status = service.status().await.unwrap();
        assert!(status.online && status.model_available);
        let result = service.chat(input()).await.unwrap();
        assert_eq!(result.reply, "¡Hola!");
        assert_eq!(result.tokens, Some(5));
        assert!(!result.truncated);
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
            json!({"model":MODEL,"message":{"role":"assistant","content":json!({"respuesta":"Hola desde el modelo"}).to_string()},"done":true,"done_reason":"length"})).await;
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

    #[tokio::test]
    async fn configuration_is_read_only_and_available_without_ollama() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        // Chat deshabilitado y sin ninguna instancia de Ollama.
        let service = OllamaService::new(false).unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, router(service)).await.unwrap() });
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let response = client.get(format!("{base}/api/ollama/configuracion")).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let config: Value = response.json().await.unwrap();
        assert_eq!(config, serde_json::to_value(chat_configuration()).unwrap());
        assert_eq!(config["system_prompt"], SYSTEM_PROMPT);
        assert_eq!(config["user_suffix"], USER_SUFFIX);
        let write = client.post(format!("{base}/api/ollama/configuracion")).json(&json!({"system_prompt":"cambiar"})).send().await.unwrap();
        assert_eq!(write.status(), StatusCode::METHOD_NOT_ALLOWED);
        server.abort();
    }

    #[tokio::test]
    async fn provider_reasoning_without_json_returns_spanish_error() {
        let (service, task) = mock(json!({"models":[{"name":MODEL}]}),
            json!({"model":MODEL,"message":{"role":"assistant","content":"Okay, the user asked ..."},"done":true,"done_reason":"stop"})).await;
        assert_eq!(service.chat(input()).await.unwrap_err().status, StatusCode::BAD_GATEWAY);
        task.abort();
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
            assert_eq!(ApiError::from(invalid.validate().unwrap_err()).status, StatusCode::BAD_REQUEST);
        }
    }
}

