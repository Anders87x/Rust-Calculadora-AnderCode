//! Chat educativo con Ollama en la misma máquina que el servidor Rust.
//! El navegador no puede cambiar el destino, el modelo ni las opciones.
use std::{sync::Arc, time::{Duration, Instant}};
use axum::{Json, Router, extract::State, http::{HeaderMap, header}, response::Html, routing::{get, post}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use utoipa::{OpenApi, ToSchema};
use crate::web::shared::error::{ApiError, ErrorBody};

const HTML: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/index.html"));
const CSS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/styles.css"));
const JS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/web/ollama/app.js"));
const OLLAMA_URL: &str = "http://127.0.0.1:11434";
const MODEL: &str = "qwen3:4b";
// Se añade desde Rust a todas las peticiones, incluso si el navegador usa Swagger.
const SYSTEM_PROMPT: &str = r#"Eres Qwen, el asistente de inteligencia artificial de AnderCode.
Responde en español natural, claro y amable, aunque la pregunta esté en otro idioma.
Si el usuario pide traducir texto, usa el idioma solicitado para la traducción, pero explica en español.
Da directamente la respuesta final al usuario, sin narrar tus razonamientos, traducciones internas, planes ni análisis.
Para una pregunta sencilla, basta una respuesta breve. En programación, conserva los nombres de funciones y el código.
Devuelve exclusivamente un objeto JSON de la forma {"respuesta":"Texto final en español"}. No escribas nada fuera del objeto.
En "respuesta" incluye solo la respuesta que debe leer el usuario; no repitas la pregunta ni expliques cómo decidiste responder.
Ejemplo: si te preguntan "¿Cómo te llamas?", devuelve {"respuesta":"¡Hola! Me llamo Qwen. ¿En qué puedo ayudarte?"}.
/no_think"#;
const USER_SUFFIX: &str = "\n/no_think";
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
    messages: &'a [ProviderMessage],
    format: Value,
    stream: bool,
    think: bool,
    keep_alive: &'static str,
    options: ChatOptions,
}

// Tipos internos del proveedor. El rol system nunca forma parte del JSON público del navegador.
#[derive(Serialize)]
struct ProviderMessage {
    role: &'static str,
    content: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FinalAnswer {
    respuesta: String,
}

#[derive(Debug, Serialize, ToSchema)]
struct ChatOptions {
    num_ctx: u32,
    num_predict: u32,
    temperature: f64,
}

/// Configuración educativa de solo lectura, sin historial ni secretos.
#[derive(Debug, Serialize, ToSchema)]
struct ChatConfiguration {
    model: &'static str,
    system_prompt: &'static str,
    user_suffix: &'static str,
    stream: bool,
    think: bool,
    keep_alive: &'static str,
    options: ChatOptions,
    #[schema(value_type = Object)]
    format: Value,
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

fn provider_messages(input: &ChatInput) -> Vec<ProviderMessage> {
    let mut messages = vec![ProviderMessage { role: "system", content: SYSTEM_PROMPT.into() }];
    // Reutiliza solo las respuestas visibles como ejemplos del formato, no razonamiento interno.
    for (index, message) in input.messages.iter().enumerate() {
        let (role, content) = match message.role {
            ChatRole::User if index + 1 == input.messages.len() => ("user", format!("{}{}", message.content, USER_SUFFIX)),
            ChatRole::User => ("user", message.content.clone()),
            ChatRole::Assistant => ("assistant", json!({"respuesta": message.content}).to_string()),
        };
        messages.push(ProviderMessage { role, content });
    }
    messages
}

fn final_answer_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "respuesta": {
                "type": "string",
                "description": "Respuesta final en español natural para el usuario; sin razonamiento, análisis ni etiquetas think."
            }
        },
        "required": ["respuesta"],
        "additionalProperties": false
    })
}

// Una sola fuente para los parámetros consultables y para la solicitud real.
fn chat_configuration() -> ChatConfiguration {
    ChatConfiguration {
        model: MODEL,
        system_prompt: SYSTEM_PROMPT,
        user_suffix: USER_SUFFIX,
        stream: false,
        think: false,
        keep_alive: "2m",
        options: ChatOptions { num_ctx: 4096, num_predict: 512, temperature: 0.2 },
        format: final_answer_schema(),
    }
}

/// No publica texto crudo de Ollama. Algunas versiones incluyen <think> en content;
/// se descarta únicamente un bloque inicial reconocido y se valida el JSON final.
fn final_answer(content: &str) -> Option<String> {
    let mut content = content.trim();
    if content.starts_with("<think>") || content.starts_with("</think>") {
        content = content.split_once("</think>")?.1.trim();
    }
    let parsed: FinalAnswer = serde_json::from_str(content).ok()?;
    let answer = parsed.respuesta.trim();
    if answer.is_empty() || answer.starts_with("<think>") || answer.starts_with("</think>") {
        return None;
    }
    Some(answer.to_owned())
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
        let messages = provider_messages(&input);
        let config = chat_configuration();
        let request = ChatRequest {
            model: config.model,
            messages: &messages,
            format: config.format,
            stream: config.stream,
            think: config.think,
            keep_alive: config.keep_alive,
            options: config.options,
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
        let answer = match final_answer(&reply.message.content) {
            Some(answer) => answer,
            None if reply.done_reason.as_deref() == Some("length") => {
                return Err(ApiError::bad_gateway("La respuesta superó el límite de generación. Intenta con una pregunta más corta."));
            }
            None => {
                log::warn!("Ollama local: no se recibió el formato de respuesta final esperado");
                return Err(ApiError::bad_gateway("Ollama no devolvió una respuesta final válida. Inicia un nuevo chat o actualiza Ollama si el problema persiste."));
            }
        };
        let duration_ms = start.elapsed().as_millis() as u64;
        log::debug!("Ollama local: respuesta completada en {duration_ms} ms");
        Ok(ChatOutput {
            model: MODEL,
            reply: answer,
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
        service.base_url = base_url;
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

    #[test]
    fn final_answer_does_not_publish_raw_reasoning() {
        assert_eq!(final_answer(r#"{"respuesta":"¡Hola! Me llamo Qwen."}"#).as_deref(), Some("¡Hola! Me llamo Qwen."));
        assert_eq!(final_answer(r#"<think>Okay, the user asked...</think>{"respuesta":"Hola."}"#).as_deref(), Some("Hola."));
        assert!(final_answer("Okay, the user asked a question in Spanish.").is_none());
        assert!(final_answer("<think>First, I need to respond").is_none());
        assert!(final_answer(r#"{"respuesta":" "}"#).is_none());
        assert!(final_answer(r#"{"respuesta":"Hola","thinking":"English reasoning"}"#).is_none());
        assert!(final_answer(r#"{"respuesta":"<think>English reasoning</think>Hola"}"#).is_none());
        assert!(final_answer(r#"{"respuesta":"Sin terminar"#).is_none());
    }

    #[test]
    fn every_request_has_spanish_prompt_and_history_format() {
        let input: ChatInput = serde_json::from_value(json!({
            "messages":[{"role":"user","content":"Hola"},{"role":"assistant","content":"¡Hola!"},{"role":"user","content":"¿Cómo te llamas?"}]
        })).unwrap();
        let messages = provider_messages(&input);
        assert_eq!(messages.len(), 4);
        assert_eq!(messages[0].role, "system");
        assert!(messages[0].content.contains("español"));
        assert_eq!(messages[1].content, "Hola");
        assert_eq!(messages[2].content, r#"{"respuesta":"¡Hola!"}"#);
        assert_eq!(messages[3].content, "¿Cómo te llamas?\n/no_think");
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
            assert_eq!(invalid.validate().unwrap_err().status, StatusCode::BAD_REQUEST);
        }
    }
}
