//! Ventana principal: navegación entre ejemplos sin reiniciar su estado.

use eframe::egui::{self, Align, Layout, RichText, Stroke};

use super::{calculator_view::CalculatorView, pokemon_view::PokemonView, theme::*};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    Home,
    Calculator,
    Pokemon,
}

#[derive(Default)]
struct DesktopApp {
    screen: Screen,
    calculator: CalculatorView,
    pokemon: PokemonView,
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1070.0, 720.0])
            .with_min_inner_size([780.0, 560.0]),
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "AnderCode | Aplicaciones Rust",
        options,
        Box::new(|cc| {
            install(&cc.egui_ctx);
            egui_extras::install_image_loaders(&cc.egui_ctx);
            Ok(Box::new(DesktopApp::default()))
        }),
    )
}

impl DesktopApp {
    fn navigate(&mut self, screen: Screen) {
        if self.screen != screen {
            log::info!("Navegación: {:?} -> {:?}", self.screen, screen);
            self.screen = screen;
        }
    }

    fn render(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("desktop_navigation")
            .frame(egui::Frame::new().fill(PANEL).inner_margin(10i8))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("AnderCode").size(22.0).strong().color(ACCENT));
                    ui.add_space(20.0);
                    for (screen, name) in [
                        (Screen::Home, "Inicio"),
                        (Screen::Calculator, "Calculadora"),
                        (Screen::Pokemon, "Pokédex"),
                    ] {
                        let selected = self.screen == screen;
                        let fill = if selected { SURFACE } else { PANEL };
                        let color = if selected { ACCENT } else { TEXT };
                        let button = egui::Button::new(RichText::new(name).size(13.5).strong().color(color))
                            .fill(fill).corner_radius(7u8).stroke(Stroke::new(1.0_f32, BORDER));
                        if ui.add_sized([108.0, 35.0], button).clicked() {
                            self.navigate(screen);
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("Rust · Escritorio").size(12.0).color(MUTED));
                    });
                });
            });

        match self.screen {
            Screen::Home => self.show_home(ctx),
            Screen::Calculator => self.calculator.show(ctx),
            Screen::Pokemon => self.pokemon.show(ctx),
        }
    }

    fn show_home(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(24i8))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(12.0);
                    ui.label(RichText::new("APLICACIONES DE ESCRITORIO").size(12.0).strong().color(ACCENT));
                    ui.label(RichText::new("Bienvenido a AnderCode").size(32.0).strong());
                    ui.label(RichText::new("Elige un ejemplo para explorar el desarrollo nativo con Rust.").size(15.0).color(MUTED));
                    ui.add_space(28.0);
                    ui.columns(2, |columns| {
                        if module_card(
                            &mut columns[0], "Calculadora", "12 × 7 = 84",
                            "Realiza operaciones, usa el teclado y consulta el historial de la sesión.",
                            "Abrir calculadora", false,
                        ) {
                            self.navigate(Screen::Calculator);
                        }
                        if module_card(
                            &mut columns[1], "Pokédex", "150 Pokémon",
                            "Explora el catálogo, filtra por tipo y consulta estadísticas y habilidades desde PokéAPI.",
                            "Abrir Pokédex", true,
                        ) {
                            self.navigate(Screen::Pokemon);
                        }
                    });
                    ui.add_space(22.0);
                    ui.separator();
                    ui.label(RichText::new("La calculadora funciona sin Internet. La Pokédex consulta datos e imágenes en línea.").color(MUTED).size(12.0));
                });
            });
    }
}

fn module_card(ui: &mut egui::Ui, title: &str, highlight: &str, description: &str, action: &str, online: bool) -> bool {
    let width = (ui.available_width() - 24.0).max(100.0);
    card().show(ui, |ui| {
        ui.set_width(width);
        ui.label(RichText::new(if online { "API externa" } else { "Sin conexión" }).size(12.0).color(MUTED));
        ui.add_space(12.0);
        ui.label(RichText::new(highlight).size(26.0).strong().color(ACCENT));
        ui.add_space(18.0);
        ui.label(RichText::new(title).size(23.0).strong());
        ui.add_space(6.0);
        ui.allocate_ui(egui::vec2(width, 66.0), |ui| {
            ui.label(RichText::new(description).size(14.0).color(MUTED));
        });
        ui.add_space(10.0);
        ui.add_sized([width, 44.0], egui::Button::new(RichText::new(action).strong().color(BG))
            .fill(ACCENT).corner_radius(8u8)).clicked()
    }).inner
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_home_and_calculator_headlessly() {
        let ctx = egui::Context::default();
        let mut app = DesktopApp::default();
        assert_eq!(app.screen, Screen::Home);
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
        app.screen = Screen::Calculator;
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
        app.screen = Screen::Home;
        let _ = ctx.run(egui::RawInput::default(), |ctx| app.render(ctx));
        // No se consulta PokéAPI al abrir el menú o la calculadora.
        assert!(app.pokemon.is_not_started());
    }
}
