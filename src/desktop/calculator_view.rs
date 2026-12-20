//! Interfaz de la calculadora de escritorio.

use crate::calculator::Calculator;
use eframe::egui::{self, Align, Layout, RichText, Stroke};

use super::theme::{ACCENT, BG, BORDER, DANGER, MUTED, PANEL, SURFACE, TEXT};

#[derive(Default)]
pub(super) struct CalculatorView {
    calculator: Calculator,
}

impl CalculatorView {
    // Los eventos de teclado reutilizan exactamente la lógica de los botones.
    fn handle_keyboard(&mut self, ctx: &egui::Context) -> bool {
        // egui puede realizar más de una pasada de layout en un mismo frame.
        if ctx.current_pass_index() != 0 {
            return false;
        }
        let events = ctx.input(|input| input.events.clone());
        let mut handled = false;

        for event in events {
            match event {
                egui::Event::Text(text) => {
                    for key in text.chars() {
                        if "0123456789.,+-*/%=".contains(key) {
                            self.calculator.press(&key.to_string());
                            handled = true;
                        }
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.alt => {
                    let action = match key {
                        egui::Key::Enter => Some("="),
                        egui::Key::Escape | egui::Key::Delete => Some("C"),
                        egui::Key::Backspace => Some("DEL"),
                        _ => None,
                    };
                    if let Some(action) = action {
                        self.calculator.press(action);
                        handled = true;
                    }
                }
                _ => {}
            }
        }

        handled
    }

    fn show_display(&self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(PANEL)
            .stroke(Stroke::new(1.0_f32, BORDER))
            .corner_radius(12u8)
            .inner_margin(14i8)
            .show(ui, |ui| {
                let width = ui.available_width();
                let expression = if self.calculator.expression.is_empty() {
                    " ".to_owned()
                } else {
                    self.calculator.expression.clone()
                };

                ui.allocate_ui_with_layout(
                    egui::vec2(width, 20.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.label(RichText::new(expression).size(14.0).color(MUTED));
                    },
                );

                let count = self.calculator.display.chars().count().max(1);
                let size = (width / (count as f32 * 0.65)).clamp(16.0, 38.0);
                let color = if self.calculator.error.is_some() {
                    DANGER
                } else {
                    TEXT
                };

                ui.allocate_ui_with_layout(
                    egui::vec2(width, 52.0),
                    Layout::right_to_left(Align::Center),
                    |ui| {
                        ui.label(
                            RichText::new(&self.calculator.display)
                                .size(size)
                                .strong()
                                .color(color),
                        );
                    },
                );

                ui.add_space(3.0);
                ui.label(
                    RichText::new(self.calculator.error.unwrap_or(" "))
                        .size(12.0)
                        .color(DANGER),
                );
            });
    }

    fn show_keypad(&mut self, ui: &mut egui::Ui, keyboard_handled: bool) {
        let keys = [
            ["C", "DEL", "%", "÷"],
            ["7", "8", "9", "×"],
            ["4", "5", "6", "−"],
            ["1", "2", "3", "+"],
            ["±", "0", ".", "="],
        ];

        let spacing = 8.0;
        let width = ((ui.available_width() - spacing * 3.0) / 4.0).floor();
        egui::Grid::new("calculator_keypad")
            .num_columns(4)
            .spacing([spacing, spacing])
            .show(ui, |ui| {
                for row in keys {
                    for key in row {
                        let (fill, color) = match key {
                            "=" => (ACCENT, BG),
                            "+" | "−" | "×" | "÷" => (PANEL, ACCENT),
                            "C" => (PANEL, DANGER),
                            "DEL" | "%" | "±" => (PANEL, MUTED),
                            _ => (SURFACE, TEXT),
                        };

                        let button = egui::Button::new(
                            RichText::new(key)
                                .size(if key == "DEL" { 17.0 } else { 23.0 })
                                .strong()
                                .color(color),
                        )
                        .fill(fill)
                        .stroke(Stroke::new(1.0_f32, BORDER))
                        .corner_radius(9u8);

                        if ui.add_sized([width, 52.0], button).clicked() && !keyboard_handled {
                            self.calculator.press(key);
                        }
                    }
                    ui.end_row();
                }
            });
    }

    fn show_history(&mut self, ui: &mut egui::Ui, keyboard_handled: bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Historial").size(20.0).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add_enabled(!self.calculator.history.is_empty(), egui::Button::new("Limpiar"))
                    .clicked() && !keyboard_handled
                {
                    self.calculator.clear_history();
                }
            });
        });
        ui.label(RichText::new("Operaciones de esta sesión").size(12.0).color(MUTED));
        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);

        if self.calculator.history.is_empty() {
            ui.add_space(30.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Sin operaciones").strong().color(MUTED));
                ui.label(
                    RichText::new("Tus resultados aparecerán aquí.")
                        .size(12.0)
                        .color(MUTED),
                );
            });
            return;
        }

        let mut selected = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in self.calculator.history.iter().rev() {
                    egui::Frame::new()
                        .fill(SURFACE)
                        .corner_radius(8u8)
                        .inner_margin(10i8)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.label(RichText::new(&entry.expression).size(13.0).color(MUTED));
                            let result = ui.add(
                                egui::Button::new(
                                    RichText::new(&entry.result).size(19.0).strong().color(TEXT),
                                )
                                .frame(false),
                            );
                            if result.on_hover_text("Usar este resultado").clicked()
                                && !keyboard_handled
                            {
                                selected = Some(entry.result.clone());
                            }
                        });
                    ui.add_space(7.0);
                }
            });

        if let Some(value) = selected {
            self.calculator.recall(&value);
        }
    }
}

impl CalculatorView {
    pub(super) fn show(&mut self, ctx: &egui::Context) {
        let keyboard_handled = self.handle_keyboard(ctx);

        egui::SidePanel::right("history")
            .exact_width(242.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(15i8),
            )
            .show(ctx, |ui| self.show_history(ui, keyboard_handled));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BG).inner_margin(17i8))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().id_salt("calculator_content").auto_shrink([false, false]).show(ui, |ui| {
                ui.label(RichText::new("AnderCode").size(13.0).strong().color(ACCENT));
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Calculadora").size(25.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.calculator.error.is_none(),
                                egui::Button::new("Copiar"),
                            )
                            .clicked() && !keyboard_handled
                        {
                            ctx.copy_text(self.calculator.display.clone());
                        }
                    });
                });
                ui.add_space(10.0);
                self.show_display(ui);
                ui.add_space(12.0);
                self.show_keypad(ui, keyboard_handled);
                ui.add_space(10.0);
                ui.label(
                    RichText::new("Enter = calcular   ·   Esc = limpiar   ·   Backspace = borrar")
                        .size(11.0)
                        .color(MUTED),
                );
                });
            });
    }
}
