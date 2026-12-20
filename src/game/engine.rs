//! Simulación determinista del nivel, independiente de egui, HTTP y el reloj del sistema.
//! Se usa el mismo mapa y las mismas unidades/constantes que la versión Canvas.

use super::{Block, Level};

pub(crate) const VIEW_W: f64 = 960.0;
pub(crate) const VIEW_H: f64 = 480.0;
pub(crate) const STEP: f64 = 1.0 / 120.0;
const GRAVITY: f64 = 1660.0;
const JUMP: f64 = 650.0;
const MANUAL_SPEED: f64 = 286.0;
const RUN_SPEED: f64 = 302.0;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Classic,
    Runner,
}
impl Mode {
    pub(crate) fn label(self) -> &'static str {
        match self { Self::Classic => "Exploración", Self::Runner => "Carrera automática" }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State { Playing, Won, Lost }

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Input {
    pub(crate) left: bool,
    pub(crate) right: bool,
    pub(crate) jump_pressed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Bounds {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) w: f64,
    pub(crate) h: f64,
}
impl Bounds {
    fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.w && self.x + self.w > other.x
            && self.y < other.y + other.h && self.y + self.h > other.y
    }
}
impl From<&Block> for Bounds {
    fn from(b: &Block) -> Self {
        Self { x: f64::from(b.x), y: f64::from(b.y), w: f64::from(b.w), h: f64::from(b.h) }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Player {
    pub(crate) bounds: Bounds,
    pub(crate) vx: f64,
    pub(crate) vy: f64,
    pub(crate) grounded: bool,
    pub(crate) facing: f64,
    pub(crate) invincible: f64,
    coyote: f64,
    jump_buffer: f64,
}

#[derive(Debug, Clone)]
pub(crate) struct Crystal {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) collected: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Enemy {
    pub(crate) bounds: Bounds,
    min_x: f64,
    max_x: f64,
    pub(crate) dir: f64,
    pub(crate) alive: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct Game {
    pub(crate) level: Level,
    pub(crate) mode: Mode,
    pub(crate) player: Player,
    pub(crate) crystals: Vec<Crystal>,
    pub(crate) enemies: Vec<Enemy>,
    pub(crate) score: u32,
    pub(crate) lives: u8,
    pub(crate) checkpoint: bool,
    pub(crate) state: State,
    pub(crate) time: f64,
    pub(crate) camera: f64,
    pub(crate) notice: &'static str,
    pub(crate) notice_time: f64,
}

impl Game {
    pub(crate) fn new(level: Level, mode: Mode) -> Self {
        let player = Player {
            bounds: Bounds { x: f64::from(level.spawn.x), y: f64::from(level.spawn.y), w: 32.0, h: 40.0 },
            vx: 0.0, vy: 0.0, grounded: false, facing: 1.0, invincible: 0.0, coyote: 0.0, jump_buffer: 0.0,
        };
        let crystals = level.crystals.iter().map(|c| Crystal {
            x: f64::from(c.x), y: f64::from(c.y), collected: false,
        }).collect();
        let enemies = level.enemies.iter().enumerate().map(|(i, e)| Enemy {
            bounds: Bounds { x: f64::from(e.x), y: f64::from(e.y), w: 32.0, h: 30.0 },
            min_x: f64::from(e.min_x), max_x: f64::from(e.max_x),
            dir: if i % 2 == 0 { 1.0 } else { -1.0 }, alive: true,
        }).collect();
        Self { level, mode, player, crystals, enemies, score: 0, lives: 3, checkpoint: false,
            state: State::Playing, time: 0.0, camera: 0.0, notice: "", notice_time: 0.0 }
    }

    pub(crate) fn collected(&self) -> usize {
        self.crystals.iter().filter(|c| c.collected).count()
    }

    pub(crate) fn progress(&self) -> u32 {
        if self.state == State::Won { 100 } else {
            ((self.player.bounds.x / f64::from(self.level.finish) * 100.0).floor() as u32).min(99)
        }
    }

    fn respawn(&mut self) {
        let p = &mut self.player;
        p.bounds.x = if self.checkpoint { f64::from(self.level.checkpoint) + 12.0 } else { f64::from(self.level.spawn.x) };
        p.bounds.y = f64::from(self.level.spawn.y);
        p.vx = 0.0; p.vy = 0.0; p.grounded = false;
        p.coyote = 0.0; p.jump_buffer = 0.0; p.invincible = 1.25;
        self.camera = (p.bounds.x - 230.0).clamp(0.0, f64::from(self.level.width) - VIEW_W);
    }

    fn hurt(&mut self, fall: bool) {
        if self.state != State::Playing || (!fall && self.player.invincible > 0.0) { return; }
        self.lives -= 1;
        if self.lives == 0 { self.state = State::Lost; self.notice = ""; return; }
        self.respawn();
        self.notice = if self.checkpoint { "Regreso al punto de control" } else { "Energía perdida · vuelve a intentarlo" };
        self.notice_time = 2.0;
    }

    pub(crate) fn step(&mut self, input: Input) {
        if self.state != State::Playing { return; }
        let dt = STEP;
        self.time += dt;
        self.notice_time = (self.notice_time - dt).max(0.0);
        let level = &self.level;
        let p = &mut self.player;
        p.invincible = (p.invincible - dt).max(0.0);
        p.coyote = if p.grounded { 0.10 } else { (p.coyote - dt).max(0.0) };
        p.jump_buffer = if input.jump_pressed { 0.13 } else { (p.jump_buffer - dt).max(0.0) };
        if p.jump_buffer > 0.0 && p.coyote > 0.0 {
            p.vy = -JUMP; p.grounded = false; p.coyote = 0.0; p.jump_buffer = 0.0;
        }

        let direction = if self.mode == Mode::Runner { 1.0 } else {
            (input.right as u8) as f64 - (input.left as u8) as f64
        };
        p.vx = direction * if self.mode == Mode::Runner { RUN_SPEED } else { MANUAL_SPEED };
        if direction != 0.0 { p.facing = direction; }
        p.bounds.x += p.vx * dt;
        for block in &level.platforms {
            let b = Bounds::from(block);
            if p.bounds.overlaps(b) {
                if p.vx > 0.0 { p.bounds.x = b.x - p.bounds.w; }
                else if p.vx < 0.0 { p.bounds.x = b.x + b.w; }
                p.vx = 0.0;
            }
        }
        p.bounds.x = p.bounds.x.clamp(0.0, f64::from(level.width) - p.bounds.w);
        let old_bottom = p.bounds.y + p.bounds.h;
        p.vy = (p.vy + GRAVITY * dt).min(950.0);
        p.bounds.y += p.vy * dt;
        p.grounded = false;
        for block in &level.platforms {
            let b = Bounds::from(block);
            if p.bounds.overlaps(b) {
                if p.vy >= 0.0 { p.bounds.y = b.y - p.bounds.h; p.grounded = true; }
                else { p.bounds.y = b.y + b.h; }
                p.vy = 0.0;
            }
        }
        if p.bounds.y > f64::from(level.height) + 60.0 { self.hurt(true); return; }

        for e in &mut self.enemies {
            if !e.alive { continue; }
            e.bounds.x += e.dir * 72.0 * dt;
            if e.bounds.x > e.max_x { e.bounds.x = e.max_x; e.dir = -1.0; }
            else if e.bounds.x < e.min_x { e.bounds.x = e.min_x; e.dir = 1.0; }
            if p.bounds.overlaps(e.bounds) {
                if p.vy > 0.0 && old_bottom <= e.bounds.y + 9.0 {
                    e.alive = false; p.bounds.y = e.bounds.y - p.bounds.h; p.vy = -370.0; self.score += 100;
                } else if p.invincible <= 0.0 { self.hurt(false); return; }
            }
        }
        if p.invincible <= 0.0 && level.hazards.iter().any(|b| {
            let b = Bounds::from(b);
            p.bounds.overlaps(Bounds { x: b.x + 5.0, y: b.y + 6.0, w: b.w - 10.0, h: b.h - 6.0 })
        }) { self.hurt(false); return; }

        for c in &mut self.crystals {
            if !c.collected && p.bounds.overlaps(Bounds { x: c.x - 10.0, y: c.y - 13.0, w: 20.0, h: 26.0 }) {
                c.collected = true;
                self.score += 50;
            }
        }
        if !self.checkpoint && p.bounds.x + p.bounds.w / 2.0 >= f64::from(level.checkpoint) && p.grounded {
            self.checkpoint = true; self.notice = "Punto de control activado"; self.notice_time = 2.4;
        }
        if p.bounds.x + p.bounds.w / 2.0 >= f64::from(level.finish) && p.grounded {
            self.score += 500; self.state = State::Won; return;
        }
        let target = (p.bounds.x - 240.0).clamp(0.0, f64::from(level.width) - VIEW_W);
        self.camera += (target - self.camera) * (dt * 8.0).min(1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::level_one;

    fn ticks(game: &mut Game, n: usize, input: Input) {
        for _ in 0..n { game.step(input); }
    }

    #[test]
    fn manual_and_auto_movement_jump_and_land() {
        let mut game = Game::new(level_one(), Mode::Classic);
        assert_eq!(game.mode.label(), "Exploración");
        assert_eq!(VIEW_H, f64::from(game.level.height));
        ticks(&mut game, 3, Input::default());
        assert!(game.player.grounded);
        let x = game.player.bounds.x;
        ticks(&mut game, 30, Input { right: true, ..Default::default() });
        assert!(game.player.bounds.x > x + 65.0);
        let y = game.player.bounds.y;
        game.step(Input { jump_pressed: true, ..Default::default() });
        ticks(&mut game, 20, Input::default());
        assert!(game.player.bounds.y < y - 55.0);
        ticks(&mut game, 100, Input::default());
        assert!(game.player.grounded);
        assert_eq!(game.player.bounds.y, 362.0);
        let mut runner = Game::new(level_one(), Mode::Runner);
        ticks(&mut runner, 60, Input::default());
        assert!(runner.player.bounds.x > 200.0);
    }

    #[test]
    fn crystals_damage_respawn_and_game_over() {
        let mut game = Game::new(level_one(), Mode::Classic);
        game.player.bounds.x = 164.0; game.player.bounds.y = 350.0;
        ticks(&mut game, 2, Input::default());
        assert_eq!(game.collected(), 1);
        assert_eq!(game.score, 50);
        ticks(&mut game, 5, Input::default());
        assert_eq!(game.score, 50);
        game.player.bounds.x = 510.0; game.player.bounds.y = 362.0;
        game.step(Input::default());
        assert_eq!(game.lives, 2);
        game.player.bounds.y = 600.0;
        game.step(Input::default());
        assert_eq!(game.lives, 1);
        game.hurt(true);
        assert_eq!(game.state, State::Lost);
        game.step(Input { right: true, ..Default::default() });
        assert_eq!(game.lives, 0);
    }

    #[test]
    fn drone_checkpoint_and_final_beacon() {
        let mut game = Game::new(level_one(), Mode::Classic);
        let e = game.enemies[0].bounds;
        game.player.bounds.x = e.x; game.player.bounds.y = e.y - game.player.bounds.h - 1.0;
        game.player.vy = 300.0;
        game.step(Input::default());
        assert!(!game.enemies[0].alive);
        assert!(game.player.vy < 0.0);
        assert_eq!(game.score, 100);
        game.player.bounds.x = f64::from(game.level.checkpoint);
        game.player.bounds.y = 362.0; game.player.vy = 0.0;
        game.step(Input::default());
        assert!(game.checkpoint);
        game.hurt(true);
        assert_eq!(game.player.bounds.x, f64::from(game.level.checkpoint) + 12.0);
        game.player.bounds.x = f64::from(game.level.finish);
        game.player.bounds.y = 362.0; game.player.invincible = 1.0;
        game.step(Input::default());
        assert_eq!(game.state, State::Won);
        assert_eq!(game.score, 600);
        assert_eq!(game.progress(), 100);
    }

    #[test]
    fn the_web_jump_sequences_also_complete_the_native_game() {
        let classic = [20,32,44,68,79,91,114,130,142,152,169,186,198,214];
        let runner = [20,33,53,74,86,109,123,135,145,160,176,187,203];
        for (mode, jumps) in [(Mode::Classic, &classic[..]), (Mode::Runner, &runner[..])] {
            let mut game = Game::new(level_one(), mode);
            for frame in 0..430 {
                for tick in 0..8 {
                    game.step(Input { right: mode == Mode::Classic, left: false,
                        jump_pressed: tick == 0 && jumps.contains(&frame) });
                }
                if game.state != State::Playing { break; }
            }
            assert_eq!(game.state, State::Won, "{mode:?}");
            assert_eq!(game.lives, 3, "{mode:?}");
            assert!(game.checkpoint, "{mode:?}");
            assert!(game.score >= 500, "{mode:?}");
        }
    }
}
