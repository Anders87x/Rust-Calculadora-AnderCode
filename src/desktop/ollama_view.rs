//! Chat nativo que reutiliza el cliente Ollama sin depender de Axum ni bloquear egui.
use std::{future::Future, sync::mpsc::{self, Receiver, TryRecvError}};
use eframe::egui::{self, Align, Layout, RichText, Stroke};
use tokio::{runtime::{Builder, Runtime}, task::JoinHandle};
use crate::ollama::{build_history, chat_configuration, ChatInput, ChatMessage, ChatOutput, ChatRole, OllamaError, OllamaService, OllamaStatus, MAX_PROMPT_BYTES, MODEL, OLLAMA_URL};
use super::theme::*;

const GREEN: egui::Color32 = egui::Color32::from_rgb(119, 213, 163);
const USER_BG: egui::Color32 = egui::Color32::from_rgb(65, 46, 35);

struct Job<T> {
    receiver: Receiver<Result<T, String>>,
    task: JoinHandle<()>,
}

impl<T> Job<T> {
    fn poll(&self) -> Option<Result<T, String>> {
        match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("La consulta se interrumpió. Inténtalo de nuevo.".into())),
        }
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

struct Worker {
    runtime: Runtime,
    client: OllamaService,
}

impl Worker {
    fn new() -> Result<Self, String> {
        Ok(Self {
            runtime: Builder::new_multi_thread().worker_threads(1).enable_all().build()
                .map_err(|error| format!("No se pudo iniciar Tokio: {error}"))?,
            client: OllamaService::new().map_err(|error| format!("No se pudo iniciar el cliente Ollama: {error}"))?,
        })
    }

    fn spawn<T: Send + 'static>(&self, ctx: &egui::Context, future: impl Future<Output = Result<T, OllamaError>> + Send + 'static) -> Job<T> {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let task = self.runtime.spawn(async move {
            let result = future.await.map_err(|error| error.to_string());
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        Job { receiver, task }
    }

    fn status(&self, ctx: &egui::Context) -> Job<OllamaStatus> {
        let client = self.client.clone();
        self.spawn(ctx, async move { client.status().await })
    }

    fn chat(&self, ctx: &egui::Context, input: ChatInput) -> Job<ChatOutput> {
        let client = self.client.clone();
        self.spawn(ctx, async move { client.chat(input).await })
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
enum Connection {
    #[default]
    Idle,
    Checking,
    Ready,
    Missing,
    Offline(String),
}

struct Exchange {
    question: String,
    response: ChatOutput,
}

// Los trabajos se declaran antes del runtime para cancelar primero las tareas al cerrar.
#[derive(Default)]
pub(super) struct OllamaView {
    status_job: Option<Job<OllamaStatus>>,
    chat_job: Option<Job<ChatOutput>>,
    worker: Option<Worker>,
    connection: Connection,
    exchanges: Vec<Exchange>,
    draft: String,
    pending_question: Option<String>,
    error: Option<String>,
    config_open: bool,
}

impl OllamaView {
    fn worker(&mut self) -> Result<&Worker, String> {
        if self.worker.is_none() {
            self.worker = Some(Worker::new()?);
        }
        Ok(self.worker.as_ref().expect("worker inicializado"))
    }

    fn check(&mut self, ctx: &egui::Context) {
        if self.status_job.is_some() || self.chat_job.is_some() {
            return;
        }
        self.connection = Connection::Checking;
        self.error = None;
        match self.worker().map(|worker| worker.status(ctx)) {
            Ok(job) => self.status_job = Some(job),
            Err(error) => self.connection = Connection::Offline(error),
        }
    }

    fn poll(&mut self) {
        if let Some(result) = self.status_job.as_ref().and_then(Job::poll) {
            self.status_job = None;
            self.connection = match result {
                Ok(status) if status.online && status.model_available => Connection::Ready,
                Ok(_) => Connection::Missing,
                Err(error) => Connection::Offline(error),
            };
        }
        if let Some(result) = self.chat_job.as_ref().and_then(Job::poll) {
            self.chat_job = None;
            self.complete(result);
        }
    }

    fn can_send(&self) -> bool {
        self.connection == Connection::Ready
            && self.chat_job.is_none()
            && self.pending_question.is_none()
            && !self.draft.trim().is_empty()
            && self.draft.len() <= MAX_PROMPT_BYTES
    }

    fn previous_messages(&self) -> Vec<ChatMessage> {
        // Solo se necesitan los últimos cinco pares; el resto continúa visible.
        self.exchanges.iter().skip(self.exchanges.len().saturating_sub(5)).flat_map(|exchange| [
            ChatMessage { role: ChatRole::User, content: exchange.question.clone() },
            ChatMessage { role: ChatRole::Assistant, content: exchange.response.reply.clone() },
        ]).collect()
    }

    fn submit(&mut self, ctx: &egui::Context) {
        if !self.can_send() {
            return;
        }
        let input = match build_history(&self.previous_messages(), &self.draft) {
            Ok(input) => input,
            Err(error) => { self.error = Some(error.to_string()); return; }
        };
        let question = self.draft.trim().to_owned();
        match self.worker().map(|worker| worker.chat(ctx, input)) {
            Ok(job) => {
                self.pending_question = Some(question);
                self.draft.clear();
                self.error = None;
                self.chat_job = Some(job);
            }
            Err(error) => { self.error = Some(error); }
        }
    }

    fn complete(&mut self, result: Result<ChatOutput, String>) {
        if let Some(question) = self.pending_question.take() {
            match result {
                Ok(response) => {
                    self.exchanges.push(Exchange { question, response });
                    self.error = None;
                }
                Err(error) => {
                    self.draft = question;
                    self.error = Some(error);
                }
            }
        }
    }

    fn new_chat(&mut self) {
        if self.chat_job.is_some() || self.pending_question.is_some() {
            return;
        }
        self.exchanges.clear();
        self.draft.clear();
        self.error = None;
    }

    pub(super) fn show(&mut self, ctx: &egui::Context) {
        if self.connection == Connection::Idle {
            self.check(ctx);
        }
        self.poll();

        // El panel inferior reserva espacio antes del área de mensajes.
        egui::TopBottomPanel::bottom("ollama_composer")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(12i8))
            .show(ctx, |ui| {
                if let Some(error) = &self.error {
                    ui.add(egui::Label::new(RichText::new(error).color(DANGER).size(13.0)).wrap());
                    ui.add_space(5.0);
                }
                let editing = self.chat_job.is_none();
                let editor = ui.add_enabled(editing, egui::TextEdit::multiline(&mut self.draft)
                    .id_salt("ollama_draft")
                    .hint_text("Pregunta a Qwen3…")
                    .desired_rows(2)
                    .desired_width(f32::INFINITY));
                let shortcut = editor.has_focus() && ui.input(|input| input.modifiers.ctrl && input.key_pressed(egui::Key::Enter));
                let mut send = false;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{} / {MAX_PROMPT_BYTES} bytes", self.draft.len())).size(12.0)
                        .color(if self.draft.len() > MAX_PROMPT_BYTES { DANGER } else { MUTED }));
                    ui.label(RichText::new("Ctrl + Enter para enviar").size(12.0).color(MUTED));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        send = ui.add_enabled(self.can_send(), egui::Button::new(RichText::new("Enviar").strong().color(BG))
                            .min_size(egui::vec2(98.0, 34.0)).fill(ACCENT).corner_radius(7u8)).clicked();
                    });
                });
                if send || shortcut {
                    self.submit(ctx);
                }
                ui.label(RichText::new("Conversación en memoria de esta ventana · Las respuestas pueden contener errores.").size(11.0).color(MUTED));
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(14i8))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("IA local con Ollama").size(25.0).strong().color(TEXT));
                    ui.add_space(8.0);
                    if ui.button("Ver prompt y parámetros").clicked() {
                        self.config_open = true;
                    }
                    if ui.add_enabled(self.chat_job.is_none(), egui::Button::new("+ Nuevo chat")).clicked() {
                        self.new_chat();
                    }
                });
                ui.label(RichText::new(format!("{MODEL} · Español · {OLLAMA_URL}")).size(13.0).color(MUTED));
                ui.add_space(7.0);
                card().show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let (label, color) = match self.connection {
                            Connection::Idle | Connection::Checking => ("Comprobando conexión…", MUTED),
                            Connection::Ready => ("Listo para conversar", GREEN),
                            Connection::Missing => ("Modelo no disponible", ACCENT),
                            Connection::Offline(_) => ("Ollama no disponible", DANGER),
                        };
                        ui.label(RichText::new(label).color(color).strong());
                        if self.status_job.is_some() {
                            ui.spinner();
                        }
                        if ui.add_enabled(self.status_job.is_none() && self.chat_job.is_none(), egui::Button::new("Comprobar conexión")).clicked() {
                            self.check(ctx);
                        }
                    });
                    match &self.connection {
                        Connection::Ready => { ui.label(RichText::new("Servidor y modelo disponibles. No se necesita el portal web.").size(12.0).color(MUTED)); }
                        Connection::Missing => { ui.label(RichText::new("Ejecuta: ollama pull qwen3:4b").monospace().color(ACCENT)); }
                        Connection::Offline(error) => { ui.add(egui::Label::new(RichText::new(error).size(12.0).color(MUTED)).wrap()); }
                        _ => {}
                    }
                });
                ui.add_space(9.0);

                egui::ScrollArea::vertical().id_salt("ollama_native_messages")
                    .auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
                        if self.exchanges.is_empty() && self.pending_question.is_none() {
                            ui.add_space(12.0);
                            ui.label(RichText::new("¿Qué quieres aprender hoy?").size(21.0).strong().color(TEXT));
                            ui.label(RichText::new("Conversa con el modelo de tu computadora.").color(MUTED));
                            ui.add_space(7.0);
                            ui.horizontal_wrapped(|ui| {
                                for (text, question) in [
                                    ("Aprender Rust", "Explícame qué es Rust en palabras sencillas."),
                                    ("Ejemplo de código", "Dame un ejemplo de un bucle for en Rust."),
                                    ("Ideas de proyectos", "Dame tres ideas de proyectos iniciales con Rust."),
                                ] {
                                    if ui.button(text).clicked() {
                                        self.draft = question.to_owned();
                                    }
                                }
                            });
                        }
                        for exchange in &self.exchanges {
                            message(ui, "Tú", &exchange.question, None);
                            message(ui, "Qwen3", &exchange.response.reply, Some(&exchange.response));
                        }
                        if let Some(question) = &self.pending_question {
                            message(ui, "Tú", question, None);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(RichText::new("Qwen3 está generando una respuesta…").color(MUTED).size(13.0));
                            });
                        }
                    });
            });

        self.show_configuration(ctx);
        if self.status_job.is_some() || self.chat_job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(150));
        }
    }

    fn show_configuration(&mut self, ctx: &egui::Context) {
        if !self.config_open { return; }
        let config = chat_configuration();
        let parameters = serde_json::json!({
            "model": config.model, "stream": config.stream, "think": config.think,
            "keep_alive": config.keep_alive, "options": config.options, "format": config.format
        });
        let formatted = serde_json::to_string_pretty(&parameters).unwrap_or_default();
        egui::Window::new("Prompt del sistema y parámetros de Qwen3")
            .open(&mut self.config_open)
            .default_size([650.0, 420.0])
            .resizable(true)
            .show(ctx, |ui| {
                ui.label(RichText::new("Solo lectura · Configuración compartida con la versión web.").size(12.0).color(MUTED));
                egui::ScrollArea::vertical().id_salt("ollama_native_config").show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("System prompt").strong().color(ACCENT));
                        if ui.button("Copiar prompt").clicked() { ui.ctx().copy_text(config.system_prompt.to_owned()); }
                    });
                    ui.add(egui::Label::new(RichText::new(config.system_prompt).monospace().size(13.0)).wrap().selectable(true));
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Parámetros de generación").strong().color(ACCENT));
                        if ui.button("Copiar JSON").clicked() { ui.ctx().copy_text(formatted.clone()); }
                    });
                    ui.add(egui::Label::new(RichText::new(&formatted).monospace().size(12.0)).wrap().selectable(true));
                    ui.label(RichText::new(format!("Sufijo de la última pregunta: {:?}", config.user_suffix)).color(MUTED).size(12.0));
                });
            });
    }

    #[cfg(test)]
    pub(super) fn is_not_started(&self) -> bool {
        self.worker.is_none() && self.connection == Connection::Idle
    }
}

fn message(ui: &mut egui::Ui, author: &str, text: &str, response: Option<&ChatOutput>) {
    let assistant = response.is_some();
    let fill = if assistant { PANEL } else { USER_BG };
    egui::Frame::new().fill(fill).stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(10u8).inner_margin(11i8).show(ui, |ui| {
            ui.set_min_width((ui.available_width() - 8.0).max(0.0));
            ui.label(RichText::new(author).strong().size(12.0).color(if assistant { GREEN } else { ACCENT }));
            ui.add(egui::Label::new(RichText::new(text).size(14.0).color(TEXT)).wrap().selectable(true));
            if let Some(response) = response {
                ui.horizontal_wrapped(|ui| {
                    let tokens = response.tokens.map(|tokens| format!(" · {tokens} tokens")).unwrap_or_default();
                    let limit = if response.truncated { " · Límite de respuesta alcanzado" } else { "" };
                    ui.label(RichText::new(format!("{:.1} s{tokens}{limit}", response.duration_ms as f64 / 1000.0)).size(11.0).color(MUTED));
                    if ui.small_button("Copiar respuesta").clicked() { ui.ctx().copy_text(text.to_owned()); }
                });
            }
        });
    ui.add_space(8.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_renders_headlessly_without_starting_ollama_and_keeps_history() {
        let ctx = egui::Context::default();
        let mut view = OllamaView::default();
        assert!(view.is_not_started());
        // Prueba la interfaz sin enviar ninguna consulta real.
        view.connection = Connection::Ready;
        view.draft = "Hola".into();
        assert!(view.can_send());
        view.pending_question = Some("Hola".into());
        view.draft.clear();
        view.complete(Ok(ChatOutput { model: MODEL, reply: "¡Hola!".into(), duration_ms: 100, tokens: Some(3), truncated: false }));
        assert_eq!(view.previous_messages().len(), 2);
        assert_eq!(view.previous_messages()[1].content, "¡Hola!");
        view.config_open = true;
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(780.0, 560.0)));
        let _ = ctx.run(input, |ctx| view.show(ctx));
        assert!(view.worker.is_none());
        view.new_chat();
        assert!(view.exchanges.is_empty());
        assert!(view.draft.is_empty());
    }

    #[test]
    fn failed_chat_restores_question_and_does_not_store_failed_exchange() {
        let mut view = OllamaView::default();
        view.connection = Connection::Ready;
        view.pending_question = Some("Reintentar esta pregunta".into());
        view.new_chat(); // Protegido mientras existe una consulta pendiente.
        assert!(view.pending_question.is_some());
        view.complete(Err("Ollama no respondió".into()));
        assert_eq!(view.draft, "Reintentar esta pregunta");
        assert!(view.exchanges.is_empty());
        assert!(view.error.is_some());
        assert!(view.can_send());
    }
}
