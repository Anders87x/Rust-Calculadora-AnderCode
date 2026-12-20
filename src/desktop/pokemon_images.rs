//! Estado de carga, diagnóstico y reintento de imágenes remotas en egui.

use std::{collections::HashMap, time::{Duration, Instant}};
use eframe::egui::{self, Align2, Color32, FontId, Rect};
use super::theme::{DANGER, MUTED};

const IMAGE_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
enum Status {
    Loading(Instant),
    Ready,
    Failed,
}

#[derive(Default)]
pub(super) struct PokemonImages {
    states: HashMap<String, Status>,
}

impl PokemonImages {
    pub(super) fn retry(&mut self, ctx: &egui::Context, uri: &str) {
        self.states.remove(uri);
        ctx.forget_image(uri);
        log::debug!("Reintento de imagen {uri}");
        ctx.request_repaint();
    }

    pub(super) fn paint(&mut self, ui: &egui::Ui, uri: &str, rect: Rect) {
        if matches!(self.states.get(uri), Some(Status::Failed)) {
            placeholder(ui, rect, "Sin imagen", DANGER);
            return;
        }
        let now = Instant::now();
        let previous = self.states.get(uri).copied();
        if previous.is_none() {
            log::debug!("Cargando imagen {uri}");
            self.states.insert(uri.to_owned(), Status::Loading(now));
        }

        // El cargador HTTP de egui_extras es asíncrono; consultar su estado no bloquea la UI.
        let image = egui::Image::new(uri.to_owned()).fit_to_exact_size(rect.size());
        match image.load_for_size(ui.ctx(), rect.size()) {
            Ok(egui::load::TexturePoll::Ready { texture }) => {
                if !matches!(previous, Some(Status::Ready)) {
                    log::debug!("Imagen lista: {uri}");
                }
                self.states.insert(uri.to_owned(), Status::Ready);
                if texture.size.x > 0.0 && texture.size.y > 0.0 {
                    let scale = (rect.width() / texture.size.x).min(rect.height() / texture.size.y);
                    let fitted = Rect::from_center_size(rect.center(), texture.size * scale);
                    ui.painter_at(rect).image(texture.id, fitted, Rect::from_min_max(
                        egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)
                    ), Color32::WHITE);
                }
            }
            Ok(egui::load::TexturePoll::Pending { .. }) => {
                let started = match previous {
                    Some(Status::Loading(started)) => started,
                    _ => now,
                };
                if now.duration_since(started) >= IMAGE_TIMEOUT {
                    self.states.insert(uri.to_owned(), Status::Failed);
                    log::warn!("Tiempo de espera agotado (20 s) para imagen {uri}");
                    placeholder(ui, rect, "Sin imagen", DANGER);
                } else {
                    self.states.insert(uri.to_owned(), Status::Loading(started));
                    placeholder(ui, rect, "Cargando...", MUTED);
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                }
            }
            Err(error) => {
                self.states.insert(uri.to_owned(), Status::Failed);
                log::warn!("No se pudo cargar imagen {uri}: {error:?}");
                placeholder(ui, rect, "Sin imagen", DANGER);
            }
        }
    }
}

fn placeholder(ui: &egui::Ui, rect: Rect, text: &str, color: Color32) {
    ui.painter_at(rect).text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retry_removes_cached_failure() {
        let mut images = PokemonImages::default();
        let ctx = egui::Context::default();
        let uri = "https://example.invalid/1.png";
        images.states.insert(uri.to_owned(), Status::Failed);
        images.retry(&ctx, uri);
        assert!(!images.states.contains_key(uri));
    }
}
