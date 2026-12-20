//! Paleta visual común de las aplicaciones AnderCode.

use eframe::egui::{self, Color32, Stroke};

pub(super) const BG: Color32 = Color32::from_rgb(16, 23, 32);
pub(super) const PANEL: Color32 = Color32::from_rgb(23, 32, 44);
pub(super) const SURFACE: Color32 = Color32::from_rgb(32, 43, 56);
pub(super) const BORDER: Color32 = Color32::from_rgb(49, 64, 81);
pub(super) const TEXT: Color32 = Color32::from_rgb(237, 242, 247);
pub(super) const MUTED: Color32 = Color32::from_rgb(152, 169, 186);
pub(super) const ACCENT: Color32 = Color32::from_rgb(241, 148, 82);
pub(super) const DANGER: Color32 = Color32::from_rgb(248, 125, 125);

pub(super) fn install(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.override_text_color = Some(TEXT);
    ctx.set_visuals(visuals);
}

pub(super) fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .corner_radius(12u8)
        .inner_margin(12i8)
}
