//! Pantalla nativa de Chispa: entrada del teclado, HUD, menú y ciclo de juego.

use std::time::Duration;
use eframe::egui::{self, Color32, Key, RichText, Vec2};
use crate::game::{level_one, engine::{Game, Input, Mode, State, STEP, VIEW_H, VIEW_W}};
use super::{game_art, theme::*};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Ready,
    Playing,
    Paused,
    Won,
    Lost,
}

#[derive(Default)]
pub(super) struct GameView {
    game: Option<Game>,
    mode: Mode,
    phase: Phase,
    accumulator: f64,
    jump_queued: bool,
    records: [u32;2],
}

fn fit_stage(width: f32, height: f32) -> Vec2 {
    let scale=(width.max(1.0)/VIEW_W as f32).min(height.max(1.0)/VIEW_H as f32);
    egui::vec2(VIEW_W as f32*scale,VIEW_H as f32*scale)
}

impl GameView {
    fn record_index(&self) -> usize { if self.mode==Mode::Classic {0} else {1} }

    fn ensure_game(&mut self) {
        if self.game.is_none() { self.game=Some(Game::new(level_one(),self.mode)); }
    }

    fn ready(&mut self, mode: Mode) {
        self.mode=mode;
        self.phase=Phase::Ready;
        self.game=Some(Game::new(level_one(),mode));
        self.clear_clock();
    }

    fn clear_clock(&mut self) {
        self.accumulator=0.0;
        self.jump_queued=false;
    }

    fn start(&mut self) {
        self.game=Some(Game::new(level_one(),self.mode));
        self.phase=Phase::Playing;
        self.clear_clock();
        log::info!("Chispa: partida iniciada, modo={}",self.mode.label());
    }

    pub(super) fn pause_for_navigation(&mut self) {
        if self.phase==Phase::Playing {
            self.phase=Phase::Paused;
            self.clear_clock();
            log::debug!("Chispa: partida pausada");
        }
    }

    fn toggle_pause(&mut self) {
        match self.phase {
            Phase::Playing => self.pause_for_navigation(),
            Phase::Paused => {
                self.phase=Phase::Playing;
                self.clear_clock();
                log::debug!("Chispa: partida reanudada");
            }
            _ => {}
        }
    }

    fn advance(&mut self, dt: f64, input: Input) {
        if self.phase!=Phase::Playing { return; }
        self.accumulator+=dt.clamp(0.0,0.1);
        self.jump_queued|=input.jump_pressed;
        let Some(game)=self.game.as_mut() else { return; };
        let lives=game.lives;
        let checkpoint=game.checkpoint;
        while self.accumulator>=STEP && game.state==State::Playing {
            game.step(Input { jump_pressed:self.jump_queued,..input });
            self.jump_queued=false;
            self.accumulator-=STEP;
        }
        if game.lives!=lives { log::info!("Chispa: energía restante {}/3",game.lives); }
        if game.checkpoint && !checkpoint { log::info!("Chispa: punto de control activado"); }
        let (score, state)=(game.score,game.state);
        let index=self.record_index();
        self.records[index]=self.records[index].max(score);
        if state!=State::Playing {
            self.phase=if state==State::Won{Phase::Won}else{Phase::Lost};
            self.clear_clock();
            log::info!("Chispa: partida terminada ({state:?}), puntos={score}");
        }
    }

    fn keyboard(&mut self,ctx:&egui::Context) {
        // Es posible que egui ejecute varias pasadas de layout por frame.
        // Solo la primera avanza el reloj y procesa eventos.
        if ctx.current_pass_index()!=0 { return; }
        let (focused,dt,input,pause,restart)=ctx.input(|i| {
            let pressed=|keys:&[Key]|i.events.iter().any(|event| matches!(event,
                egui::Event::Key{key,pressed:true,repeat:false,modifiers,..}
                if keys.contains(key) && !modifiers.command && !modifiers.alt));
            (
                i.focused,f64::from(i.stable_dt),
                Input { left:i.key_down(Key::ArrowLeft)||i.key_down(Key::A),
                    right:i.key_down(Key::ArrowRight)||i.key_down(Key::D),
                    jump_pressed:pressed(&[Key::Space,Key::ArrowUp,Key::W]) },
                pressed(&[Key::P,Key::Escape]),
                pressed(&[Key::R]),
            )
        });
        if !focused { self.pause_for_navigation(); return; }
        // Evitar que Espacio/Flechas activen simultáneamente un botón de egui.
        if self.phase==Phase::Playing || self.phase==Phase::Paused {
            ctx.input_mut(|i| {
                for key in [Key::ArrowLeft,Key::ArrowRight,Key::ArrowUp,Key::Space,Key::A,Key::D,Key::W,Key::P,Key::Escape,Key::R] {
                    i.consume_key(egui::Modifiers::NONE,key);
                }
            });
        }
        if restart { self.start(); return; }
        if pause { self.toggle_pause(); return; }
        self.advance(dt,input);
    }

    fn toolbar(&mut self, ui:&mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Modo").color(MUTED));
            let mut mode=self.mode;
            ui.add_enabled_ui(matches!(self.phase,Phase::Ready|Phase::Won|Phase::Lost),|ui| {
                egui::ComboBox::from_id_salt("chispa_mode").selected_text(mode.label()).width(134.0).show_ui(ui,|ui| {
                    ui.selectable_value(&mut mode,Mode::Classic,Mode::Classic.label());
                    ui.selectable_value(&mut mode,Mode::Runner,Mode::Runner.label());
                });
            });
            if mode!=self.mode { self.ready(mode); }
            let action=match self.phase {
                Phase::Ready=>"Jugar",
                Phase::Playing=>"Pausar",
                Phase::Paused=>"Continuar",
                Phase::Won|Phase::Lost=>"Volver a jugar",
            };
            let button=egui::Button::new(RichText::new(action).strong().color(BG)).fill(ACCENT).corner_radius(6u8);
            if ui.add_sized([112.0,30.0],button).clicked() {
                match self.phase {
                    Phase::Playing|Phase::Paused=>self.toggle_pause(),
                    _=>self.start(),
                }
            }
            if ui.add_enabled(self.phase!=Phase::Ready,egui::Button::new("Reiniciar")).clicked() { self.start(); }
            ui.label(RichText::new(format!("Récord de sesión: {}",self.records[self.record_index()])).color(MUTED).size(12.0));
        });
    }

    fn hud(&self, ui:&mut egui::Ui, game:&Game) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Nivel {:02}",game.level.id)).strong().color(ACCENT));
            ui.separator();
            ui.label(RichText::new(format!("Cristales {}/{}",game.collected(),game.crystals.len())).color(Color32::from_rgb(117,220,205)).strong());
            ui.separator();
            ui.label(RichText::new(format!("Energía {}/3",game.lives)).color(if game.lives<2{DANGER}else{ACCENT}).strong());
            ui.separator();
            ui.label(RichText::new(format!("Puntos {:04}",game.score)).strong());
            ui.separator();
            ui.add(egui::ProgressBar::new(game.progress() as f32/100.0).desired_width(100.0).show_percentage());
        });
    }

    pub(super) fn show(&mut self,ctx:&egui::Context) {
        self.ensure_game();
        self.keyboard(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(14i8)).show(ctx,|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Chispa: Ruta del Cobre").size(24.0).strong());
                ui.label(RichText::new("Rust · Motor nativo").size(12.0).color(MUTED));
            });
            ui.add_space(5.0);
            self.toolbar(ui);
            ui.add_space(8.0);
            if let Some(game)=&self.game {
                card().show(ui,|ui| self.hud(ui,game));
                ui.add_space(6.0);
                let size=fit_stage(ui.available_width()-2.0,ui.available_height()-30.0);
                let summary=format!("Puntos: {} · Cristales: {}/{} · {} s",game.score,game.collected(),game.crystals.len(),game.time.round() as u64);
                let overlay=match self.phase {
                    Phase::Ready=>Some((game.level.name.as_str(),if self.mode==Mode::Runner{"Pulsa Jugar y salta para esquivar los obstáculos."}else{"Pulsa Jugar para explorar el desierto."})),
                    Phase::Playing=>None,
                    Phase::Paused=>Some(("Partida en pausa","Pulsa Continuar o P para regresar.")),
                    Phase::Won=>Some(("¡Baliza activada!",summary.as_str())),
                    Phase::Lost=>Some(("Sin energía",summary.as_str())),
                };
                ui.vertical_centered(|ui| {
                    let (rect,_)=ui.allocate_exact_size(size,egui::Sense::hover());
                    game_art::draw(ui,rect,game,overlay);
                });
            }
            ui.add_space(5.0);
            ui.label(RichText::new(if self.mode==Mode::Runner {
                "Espacio / W / Flecha arriba: saltar   ·   P: pausa   ·   R: reiniciar"
            } else {
                "A / D o Flechas: mover   ·   Espacio / W: saltar   ·   P: pausa   ·   R: reiniciar"
            }).size(11.0).color(MUTED));
        });
        if self.phase==Phase::Playing { ctx.request_repaint_after(Duration::from_millis(16)); }
    }

    #[cfg(test)]
    pub(super) fn is_not_started(&self) -> bool { self.game.is_none() }

    #[cfg(test)]
    pub(super) fn is_paused(&self) -> bool { self.phase==Phase::Paused }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_pause_resume_and_restart() {
        let mut view=GameView::default();
        assert!(view.is_not_started());
        view.start();
        view.advance(0.05,Input{right:true,..Default::default()});
        let x=view.game.as_ref().unwrap().player.bounds.x;
        assert!(x>70.0);
        view.pause_for_navigation();
        assert!(view.is_paused());
        view.advance(0.1,Input{right:true,..Default::default()});
        assert_eq!(view.game.as_ref().unwrap().player.bounds.x,x);
        view.toggle_pause();
        view.advance(0.05,Input{right:true,..Default::default()});
        assert!(view.game.as_ref().unwrap().player.bounds.x>x);
        view.start();
        assert_eq!(view.game.as_ref().unwrap().player.bounds.x,70.0);
        assert_eq!(view.game.as_ref().unwrap().score,0);
    }

    #[test]
    fn viewport_preserves_aspect_ratio_and_fits() {
        for (width,height) in [(750.0,360.0),(1000.0,550.0),(1300.0,450.0),(320.0,150.0)] {
            let size=fit_stage(width,height);
            assert!(size.x<=width+0.1 && size.y<=height+0.1);
            assert!((size.x/size.y-2.0).abs()<0.001);
        }
    }

    #[test]
    fn renders_native_game_at_minimum_window_size() {
        let ctx=egui::Context::default();
        let mut view=GameView::default();
        let input=egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(780.0,518.0))),..Default::default()};
        let _=ctx.run(input,|ctx|view.show(ctx));
        assert!(!view.is_not_started());
        assert_eq!(view.phase,Phase::Ready);
    }
}
