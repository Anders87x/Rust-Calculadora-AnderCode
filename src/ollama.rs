//! Cliente y configuración de Ollama compartidos por escritorio y servidor web.
use std::{sync::Arc, time::{Duration, Instant}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

pub(crate) const OLLAMA_URL: &str = "http://127.0.0.1:11434";
pub(crate) const MODEL: &str = "qwen3:4b";
// Se añade desde Rust a todas las peticiones, incluso si el navegador usa Swagger.
pub(crate) const SYSTEM_PROMPT: &str = r#"Eres Qwen, el asistente de inteligencia artificial de AnderCode.
Responde en español natural, claro y amable, aunque la pregunta esté en otro idioma.
Si el usuario pide traducir texto, usa el idioma solicitado para la traducción, pero explica en español.
Da directamente la respuesta final al usuario, sin narrar tus razonamientos, traducciones internas, planes ni análisis.
Para una pregunta sencilla, basta una respuesta breve. En programación, conserva los nombres de funciones y el código.
Devuelve exclusivamente un objeto JSON de la forma {"respuesta":"Texto final en español"}. No escribas nada fuera del objeto.
En "respuesta" incluye solo la respuesta que debe leer el usuario; no repitas la pregunta ni expliques cómo decidiste responder.
Ejemplo: si te preguntan "¿Cómo te llamas?", devuelve {"respuesta":"¡Hola! Me llamo Qwen. ¿En qué puedo ayudarte?"}.
/no_think"#;
pub(crate) const USER_SUFFIX: &str = "\n/no_think";
const MAX_MESSAGES: usize = 11;
const MAX_MESSAGE_BYTES: usize = 6 * 1024;
const MAX_HISTORY_BYTES: usize = 12 * 1024;
const MAX_RESPONSE_BYTES: usize = 256 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum OllamaError {
    Invalid(&'static str),
    Busy,
    BadGateway(&'static str),
    Unavailable(&'static str),
    Timeout(&'static str),
}

impl std::fmt::Display for OllamaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(message) | Self::BadGateway(message) | Self::Unavailable(message) | Self::Timeout(message) => f.write_str(message),
            Self::Busy => f.write_str("Ya hay una consulta en curso. Espera un momento."),
        }
    }
}
impl std::error::Error for OllamaError {}

#[derive(Clone)]
pub(crate) struct OllamaService {
    client: reqwest::Client,
    base_url: String,
    slot: Arc<Semaphore>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub(crate) enum ChatRole { User, Assistant }

#[derive(Debug, Clone, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct ChatMessage {
    pub(crate) role: ChatRole,
    #[cfg_attr(feature = "web", schema(example = "Explícame qué es Rust."))]
    pub(crate) content: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
#[serde(deny_unknown_fields)]
pub(crate) struct ChatInput {
    pub(crate) messages: Vec<ChatMessage>,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct OllamaStatus {
    pub(crate) online: bool,
    pub(crate) model: &'static str,
    pub(crate) model_available: bool,
}

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct ChatOutput {
    pub(crate) model: &'static str,
    pub(crate) reply: String,
    pub(crate) duration_ms: u64,
    pub(crate) tokens: Option<u64>,
    pub(crate) truncated: bool,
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

#[derive(Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct ChatOptions {
    pub(crate) num_ctx: u32,
    pub(crate) num_predict: u32,
    pub(crate) temperature: f64,
}

/// Configuración educativa de solo lectura, sin historial ni secretos.
#[derive(Debug, Serialize)]
#[cfg_attr(feature = "web", derive(utoipa::ToSchema))]
pub(crate) struct ChatConfiguration {
    pub(crate) model: &'static str,
    pub(crate) system_prompt: &'static str,
    pub(crate) user_suffix: &'static str,
    pub(crate) stream: bool,
    pub(crate) think: bool,
    pub(crate) keep_alive: &'static str,
    pub(crate) options: ChatOptions,
    #[cfg_attr(feature = "web", schema(value_type = Object))]
    pub(crate) format: Value,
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
    pub(crate) fn validate(&self) -> Result<(), OllamaError> {
        let messages = &self.messages;
        if messages.is_empty() || messages.len() > MAX_MESSAGES || messages.len() % 2 == 0 {
            return Err(OllamaError::Invalid("Envía entre 1 y 11 mensajes, terminando con un mensaje de usuario."));
        }
        let mut bytes = 0;
        for (index, message) in messages.iter().enumerate() {
            let expected = if index % 2 == 0 { ChatRole::User } else { ChatRole::Assistant };
            if message.role != expected {
                return Err(OllamaError::Invalid("El historial debe alternar usuario y asistente."));
            }
            if message.content.trim().is_empty() || message.content.len() > MAX_MESSAGE_BYTES {
                return Err(OllamaError::Invalid("Cada mensaje debe tener entre 1 y 6144 bytes."));
            }
            bytes += message.content.len();
        }
        if bytes > MAX_HISTORY_BYTES {
            return Err(OllamaError::Invalid("El historial supera los 12 KiB. Inicia un nuevo chat."));
        }
        Ok(())
    }
}

#[cfg(feature = "desktop")]
pub(crate) const MAX_PROMPT_BYTES: usize = 4096;

/// Conserva hasta cinco intercambios completos recientes más la pregunta actual.
#[cfg(feature = "desktop")]
pub(crate) fn build_history(previous: &[ChatMessage], draft: &str) -> Result<ChatInput, OllamaError> {
    let content = draft.trim();
    if content.is_empty() || content.len() > MAX_PROMPT_BYTES {
        return Err(OllamaError::Invalid("Escribe un mensaje de 1 a 4096 bytes."));
    }
    let mut messages = vec![ChatMessage { role: ChatRole::User, content: content.to_owned() }];
    for pair in previous.rchunks_exact(2).take(5) {
        if pair[0].role != ChatRole::User || pair[1].role != ChatRole::Assistant {
            break;
        }
        let mut candidate = pair.to_vec();
        candidate.extend(messages.iter().cloned());
        let candidate = ChatInput { messages: candidate };
        if candidate.validate().is_err() || serde_json::to_vec(&candidate).map_or(true, |bytes| bytes.len() > 16 * 1024) {
            break;
        }
        messages = candidate.messages;
    }
    let input = ChatInput { messages };
    input.validate()?;
    if serde_json::to_vec(&input).map_or(true, |bytes| bytes.len() > 16 * 1024) {
        return Err(OllamaError::Invalid("Reduce el tamaño de tu mensaje."));
    }
    Ok(input)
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
pub(crate) fn chat_configuration() -> ChatConfiguration {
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
    pub(crate) fn new() -> Result<Self, reqwest::Error> {
        Ok(Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(3))
                .timeout(Duration::from_secs(180))
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()?,
            base_url: OLLAMA_URL.into(),
            slot: Arc::new(Semaphore::new(1)),
        })
    }

    #[cfg(all(test, feature = "web"))]
    pub(crate) fn set_test_endpoint(&mut self, base_url: String) {
        self.base_url = base_url;
    }

    pub(crate) async fn status(&self) -> Result<OllamaStatus, OllamaError> {
        let response = self.client.get(format!("{}/api/tags", self.base_url))
            .timeout(Duration::from_secs(5)).send().await.map_err(transport_error)?;
        let tags: ModelList = read_json(response).await?;
        Ok(OllamaStatus {
            online: true,
            model: MODEL,
            model_available: tags.models.iter().any(|entry| entry.name == MODEL),
        })
    }

    pub(crate) async fn chat(&self, input: ChatInput) -> Result<ChatOutput, OllamaError> {
        input.validate()?;
        let _permit = self.slot.try_acquire().map_err(|_| OllamaError::Busy)?;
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
            return Err(OllamaError::Unavailable("No se encontró qwen3:4b. Ejecuta ollama pull qwen3:4b en tu PC."));
        }
        let reply: OllamaReply = read_json(response).await?;
        if !reply.done || reply.model != MODEL || reply.message.role != "assistant" || reply.message.content.trim().is_empty() {
            return Err(OllamaError::BadGateway("Ollama no devolvió una respuesta completa. Comprueba que Qwen3 esté actualizado y vuelve a intentarlo."));
        }
        let answer = match final_answer(&reply.message.content) {
            Some(answer) => answer,
            None if reply.done_reason.as_deref() == Some("length") => {
                return Err(OllamaError::BadGateway("La respuesta superó el límite de generación. Intenta con una pregunta más corta."));
            }
            None => {
                log::warn!("Ollama local: no se recibió el formato de respuesta final esperado");
                return Err(OllamaError::BadGateway("Ollama no devolvió una respuesta final válida. Inicia un nuevo chat o actualiza Ollama si el problema persiste."));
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

fn transport_error(error: reqwest::Error) -> OllamaError {
    if error.is_timeout() {
        log::warn!("Ollama local: tiempo de espera agotado");
        OllamaError::Timeout("Ollama tardó demasiado. Comprueba que el modelo esté disponible e inténtalo con una pregunta corta.")
    } else {
        log::warn!("Ollama local: no se pudo conectar o leer la respuesta");
        OllamaError::Unavailable("No se pudo conectar a Ollama en 127.0.0.1:11434. Abre Ollama o ejecuta ollama serve.")
    }
}

async fn read_json<T: DeserializeOwned>(mut response: reqwest::Response) -> Result<T, OllamaError> {
    if !response.status().is_success() {
        log::warn!("Ollama local: HTTP {}", response.status());
        return Err(OllamaError::BadGateway("Ollama devolvió un error. Revisa su consola o logs en tu PC."));
    }
    if response.content_length().is_some_and(|n| n > MAX_RESPONSE_BYTES as u64) {
        return Err(OllamaError::BadGateway("La respuesta de Ollama supera el límite permitido."));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(transport_error)? {
        if chunk.len() > MAX_RESPONSE_BYTES.saturating_sub(bytes.len()) {
            return Err(OllamaError::BadGateway("La respuesta de Ollama supera el límite permitido."));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| OllamaError::BadGateway("Ollama devolvió una respuesta no válida. Comprueba su versión."))
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[cfg(feature = "desktop")]
    #[test]
    fn history_keeps_recent_pairs_and_validates_limits() {
        let previous: Vec<_> = (0..8).flat_map(|i| [
            ChatMessage { role: ChatRole::User, content: format!("Pregunta {i}") },
            ChatMessage { role: ChatRole::Assistant, content: format!("Respuesta {i}") },
        ]).collect();
        let input = build_history(&previous, "  Hola  ").unwrap();
        assert_eq!(input.messages.len(), 11);
        assert_eq!(input.messages[0].content, "Pregunta 3");
        assert_eq!(input.messages.last().unwrap().content, "Hola");
        assert!(build_history(&[], " ").is_err());
        assert!(build_history(&[], &"á".repeat(2049)).is_err());
        let oversized = vec![
            ChatMessage { role: ChatRole::User, content: "x".repeat(6000) },
            ChatMessage { role: ChatRole::Assistant, content: "a".repeat(6000) },
        ];
        assert_eq!(build_history(&oversized, &"x".repeat(1000)).unwrap().messages.len(), 1);
    }

    #[tokio::test]
    async fn busy_request_does_not_call_upstream() {
        let client = OllamaService::new().unwrap();
        let _permit = client.slot.acquire().await.unwrap();
        let input = ChatInput { messages: vec![ChatMessage { role: ChatRole::User, content: "Hola".into() }] };
        assert_eq!(client.chat(input).await.unwrap_err(), OllamaError::Busy);
    }
}
