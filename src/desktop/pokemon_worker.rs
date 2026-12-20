//! Ejecución asíncrona de consultas sin bloquear el hilo gráfico de egui.

use std::{future::Future, sync::mpsc::{self, Receiver, TryRecvError}};
use eframe::egui;
use tokio::{runtime::{Builder, Runtime}, task::JoinHandle};

use crate::pokemon::{ListQuery, PokemonDetail, PokemonError, PokemonService, PokemonSummary};

pub(super) struct PokemonClient {
    runtime: Runtime,
    service: PokemonService,
}

impl PokemonClient {
    pub(super) fn new() -> Result<Self, String> {
        let runtime = Builder::new_multi_thread().worker_threads(2).enable_all().build()
            .map_err(|error| format!("No se pudo iniciar Tokio: {error}"))?;
        let service = PokemonService::new().map_err(|error| format!("No se pudo iniciar el cliente HTTP: {error}"))?;
        log::debug!("Runtime Tokio iniciado con dos hilos");
        Ok(Self { runtime, service })
    }

    pub(super) fn list(&self, ctx: &egui::Context, kind: String) -> Request<Vec<PokemonSummary>> {
        let service = self.service.clone();
        self.spawn(ctx, async move {
            let result = service.list(ListQuery { q: String::new(), tipo: kind.clone() }).await;
            match &result {
                Ok(items) => log::info!("Catálogo recibido: {} Pokémon, tipo={}", items.len(), if kind.is_empty() { "todos" } else { &kind }),
                Err(error) => log::error!("Error al cargar catálogo: {error}"),
            }
            result
        })
    }

    pub(super) fn detail(&self, ctx: &egui::Context, id: u16) -> Request<PokemonDetail> {
        let service = self.service.clone();
        self.spawn(ctx, async move {
            let result = service.detail(id).await;
            match &result {
                Ok(item) => log::info!("Ficha recibida: #{} {}", item.id, item.name),
                Err(error) => log::error!("Error al cargar ficha #{id}: {error}"),
            }
            result
        })
    }

    fn spawn<T: Send + 'static>(
        &self,
        ctx: &egui::Context,
        future: impl Future<Output = Result<T, PokemonError>> + Send + 'static,
    ) -> Request<T> {
        let (sender, receiver) = mpsc::channel();
        let ctx = ctx.clone();
        let task = self.runtime.spawn(async move {
            let result = future.await.map_err(|error| error.to_string());
            let _ = sender.send(result);
            ctx.request_repaint();
        });
        Request::Loading(Job { receiver, task })
    }
}

pub(super) struct Job<T> {
    receiver: Receiver<Result<T, String>>,
    task: JoinHandle<()>,
}

// Al cambiar de tipo o salir del detalle, una respuesta vieja no reemplaza la nueva.
impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) enum Request<T> {
    Idle,
    Loading(Job<T>),
    Ready(T),
    Failed(String),
}

impl<T> Default for Request<T> {
    fn default() -> Self {
        Self::Idle
    }
}

impl<T> Request<T> {
    pub(super) fn poll(&mut self) {
        let result = match self {
            Self::Loading(job) => job.receiver.try_recv(),
            _ => return,
        };
        match result {
            Ok(Ok(value)) => *self = Self::Ready(value),
            Ok(Err(error)) => *self = Self::Failed(error),
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                log::warn!("El canal de resultados se desconectó");
                *self = Self::Failed("La consulta se interrumpió. Inténtalo de nuevo.".to_owned());
            }
        }
    }

    pub(super) fn is_idle(&self) -> bool {
        matches!(self, Self::Idle)
    }
}
