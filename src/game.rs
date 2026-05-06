//! Game state machine - port of `Game` from `src/slingshot/game.py`. Owns
//! every transient round-state, plus the menu stack. Drives input → physics
//! → render once per frame.

use macroquad::prelude::*;

use crate::assets::Assets;
use crate::input::{current_step, KeyRepeat};
use crate::menu::{Menu, MenuHit};
use crate::missile::{Missile, TickResult};
use crate::particle::{
    explosion_count_big, explosion_count_small, Particle, ParticleResult, ParticleSize,
};
use crate::persistence;
use crate::planet::{spawn_bodies, Body};
use crate::player::{Player, Side};
use crate::settings::{
    Config, FPS, HITSCORE, MAXPOWER, MENU_LINEFEED, PENALTY_FACTOR, QUICKSCORE1, QUICKSCORE2,
    QUICKSCORE3, SCREEN_H, SCREEN_W, SELFHIT,
};

/// Fixed physics timestep (in seconds) - matches the original game's 30 FPS.
const TICK_DT: f32 = 1.0 / FPS;

// Top-right hamburger button - the touch equivalent of pressing Esc to open
// the menu mid-game. Same rect used for hit-testing and rendering.
const MENU_BTN_W: f32 = 32.0;
const MENU_BTN_H: f32 = 32.0;
const MENU_BTN_X: f32 = SCREEN_W - MENU_BTN_W - 6.0;
const MENU_BTN_Y: f32 = 28.0;

/// Per-round summary shown when the round ends.
#[derive(Debug, Clone)]
pub struct EndRoundInfo {
    pub message: String,
    pub killed_self: bool,
    pub bonus: i32,
    pub power_penalty: i32,
    pub score_delta: i32,
    pub final_round: bool,
    pub winner: Option<u8>, // 0/1, or None for tie, only when final_round
}

pub struct Game {
    pub assets: Assets,
    pub cfg: Config,

    pub players: [Player; 2],
    pub missile: Missile,
    pub bodies: Vec<Body>,
    pub particles: Vec<Particle>,

    pub round: u32,
    pub current: u8, // 0/1; matches "self.player - 1"
    pub last_fired: u8,
    pub firing: bool,
    pub round_over: bool,
    pub game_over: bool,
    pub end_msg: Option<EndRoundInfo>,

    pub started: bool,
    pub quit: bool,

    // Menu stack (only one menu visible at a time, but we remember which
    // standard menu we built - we rebuild on each transition).
    pub menu: Option<Menu>,

    // Animations
    pub bounce_count: i32,
    pub bounce_count_inc: i32,
    pub show_round: f32,
    pub show_planets: f32,

    // Input.
    pub keys: KeyRepeat,
    pub physics_accum: f32,
}

impl Game {
    pub fn new(assets: Assets) -> Self {
        let cfg = persistence::load();
        let players = [
            Player::new(Side::P1, cfg.fixed_power),
            Player::new(Side::P2, cfg.fixed_power),
        ];
        let mut g = Self {
            assets,
            cfg,
            players,
            missile: Missile::new(),
            bodies: Vec::new(),
            particles: Vec::new(),
            round: 0,
            current: 0,
            last_fired: 0,
            firing: false,
            round_over: false,
            game_over: false,
            end_msg: None,
            started: false,
            quit: false,
            menu: Some(Menu::welcome()),
            bounce_count: 255,
            bounce_count_inc: 7,
            show_round: 100.0,
            show_planets: 0.0,
            keys: KeyRepeat::new(),
            physics_accum: 0.0,
        };
        g.start_match();
        g
    }

    /// Reset both players' scores, place new bodies, prepare round 1.
    pub fn start_match(&mut self) {
        self.players[0].reset_score();
        self.players[1].reset_score();
        self.round = 0;
        self.game_over = false;
        // Pick starting player at random (game.py:248).
        self.current = quad_rand::gen_range(0_u8, 2);
        self.start_round();
    }

    pub fn start_round(&mut self) {
        if self.cfg.max_rounds > 0 && self.round == self.cfg.max_rounds {
            // game.py:258-259 - wraps back into start_match if final.
            self.start_match();
            return;
        }
        if self.cfg.random {
            // RANDOM mode randomises modes per round.
            self.cfg.bounce = quad_rand::gen_range(0_u32, 2) == 0;
            self.cfg.fixed_power = quad_rand::gen_range(0_u32, 2) == 0;
            self.cfg.invisible = quad_rand::gen_range(0_u32, 2) == 0;
        }
        self.round_over = false;
        self.firing = false;
        self.players[0].respawn(None, self.cfg.fixed_power);
        self.players[1].respawn(None, self.cfg.fixed_power);
        self.particles.clear();
        self.missile = Missile::new();
        self.bodies = spawn_bodies(self.cfg.max_planets, self.cfg.max_blackholes);
        self.round += 1;
        // Lower-scoring player goes first (game.py:291-294).
        if self.players[0].score < self.players[1].score {
            self.current = 0;
        } else if self.players[1].score < self.players[0].score {
            self.current = 1;
        }
        self.show_round = 100.0;
        self.show_planets = if self.cfg.invisible { 100.0 } else { 0.0 };
        self.end_msg = None;
    }

    pub fn fire(&mut self) {
        if self.round_over {
            self.start_round();
            return;
        }
        if !self.firing {
            self.missile
                .launch(&self.players[self.current as usize], self.cfg.timeout as i32);
            self.players[self.current as usize].attempts += 1;
            self.last_fired = self.current;
            self.firing = true;
        }
    }

    pub fn toggle_menu(&mut self) {
        // ESC behaviour: cycle parent menus.
        let next = match self.menu.as_ref().map(|m| m.title_lines[0].clone()) {
            None => Some(self.build_main_menu()),
            Some(t) if t == "Menu" => None,
            Some(t)
                if t == "Particle"
                    || t == "Full Screen"
                    || t == "Maximum number of planets"
                    || t == "Maximum number of black holes"
                    || t == "Number of rounds"
                    || t == "Shot timeout" =>
            {
                Some(self.build_mode_menu())
            }
            Some(t) if t == "Game style" || t == "Game options" || t == "Graphics" => {
                Some(self.build_settings_menu())
            }
            _ => Some(self.build_main_menu()),
        };
        self.menu = next;
        if self.menu.is_some() {
            self.keys.set_enabled(false);
        } else {
            self.keys.set_enabled(true);
            self.started = true;
        }
    }

    fn build_main_menu(&self) -> Menu {
        let mut m = Menu::standard("Menu", true);
        m.add("Back to game");
        m.add("New game");
        m.add("Settings");
        m.add("Help");
        m.add("Quit");
        m
    }

    fn build_settings_menu(&self) -> Menu {
        let mut m = Menu::standard("Settings", false);
        m.add("Back");
        m.add("Game style");
        m.add("Game options");
        m.add("Apply settings");
        m.add("Graphics");
        m
    }

    fn build_style_menu(&self) -> Menu {
        let mut m = Menu::standard("Game style", false);
        m.add("Back");
        m.add_option("Random", self.cfg.random, true);
        m.add_option("Fixed power", self.cfg.fixed_power, !self.cfg.random);
        m.add_option("Bounce", self.cfg.bounce, !self.cfg.random);
        m.add_option("Invisible planets", self.cfg.invisible, !self.cfg.random);
        m
    }

    fn build_mode_menu(&self) -> Menu {
        let mut m = Menu::standard("Game options", false);
        m.add("Back");
        m.add("Max number of planets");
        m.add("Max number of black holes");
        m.add("Number of rounds");
        m.add("Shot timeout");
        m
    }

    fn build_graphics_menu(&self) -> Menu {
        let mut m = Menu::standard("Graphics", false);
        m.add("Back");
        m.add("Particles");
        m.add("Full Screen");
        m
    }

    fn build_particles_menu(&self) -> Menu {
        let mut m = Menu::standard("Particle", false);
        m.add("Back");
        m.add("On");
        m.add("Off");
        m
    }

    fn build_fullscreen_menu(&self) -> Menu {
        let mut m = Menu::standard("Full Screen", false);
        m.add("Back");
        m.add("On");
        m.add("Off");
        m
    }

    /// Whether `cfg` has changed from a baseline that requires restarting
    /// the match. Stripped-down version of game.py:223-226.
    fn settings_changed(&self) -> bool {
        // First-cut: always treat as changed if any pending edit.
        // We don't track pending separately yet; the menu mutates cfg
        // directly, so this stays true when any mutation has happened.
        false
    }

    pub fn update(&mut self, dt: f32) {
        // Menu input / dispatch.
        if self.menu.is_some() {
            self.handle_menu_input();
        } else {
            self.handle_play_input();
        }

        // Physics ticks at fixed 30 Hz.
        self.physics_accum += dt;
        let mut steps = 0;
        // Cap iterations so we don't enter a death-spiral if the tab was
        // backgrounded. 4 ticks ≈ 130ms of physics caught up at most.
        while self.physics_accum >= TICK_DT && steps < 4 {
            self.physics_tick();
            self.physics_accum -= TICK_DT;
            steps += 1;
        }
        if steps == 4 {
            self.physics_accum = 0.0;
        }
    }

    fn physics_tick(&mut self) {
        // Bounce edge animation pulse.
        self.bounce_count += self.bounce_count_inc;
        if self.bounce_count > 255 || self.bounce_count < 125 {
            self.bounce_count_inc *= -1;
            self.bounce_count += 2 * self.bounce_count_inc;
        }

        // Round splash decay.
        if self.show_round > 30.0 {
            self.show_round /= 1.04;
        }

        if self.firing {
            let result = self.missile.tick(&self.bodies, self.cfg.bounce);
            match result {
                TickResult::InFlight => {}
                TickResult::OutOfRange | TickResult::TimedOut => {
                    self.firing = false;
                    // Don't spawn explosion if missile died offscreen / timed out
                    // (matches "Don't create any particles…" in game.py:660).
                    self.end_shot();
                }
                TickResult::HitPlanet { impact } => {
                    self.firing = false;
                    if self.cfg.particles {
                        self.spawn_explosion(impact, ParticleSize::Big);
                    }
                    self.end_shot();
                }
                TickResult::HitBlackhole { .. } => {
                    self.firing = false;
                    // No particles for blackhole (game.py:665-668).
                    self.end_shot();
                }
            }
            // Did the missile hit a player along the way?
            // Pygame's Missile.update_players (missile lives in particle.py).
            // Implement here as a post-step check: was the missile inside a
            // ship's bbox during this tick?
            if self.firing {
                // missile might still be flying, check players
                self.check_player_hit();
            } else {
                // Already exploded above; still check player hit at impact.
                self.check_player_hit();
            }
        }

        // Particles: tick each, spawn children for big particles that hit
        // planets in-area.
        let bodies = self.bodies.clone();
        let mut to_spawn: Vec<Vec2> = Vec::new();
        self.particles.retain_mut(|p| {
            let r = p.tick(&bodies);
            match r {
                ParticleResult::Alive => true,
                ParticleResult::HitPlanetInArea { impact } => {
                    if matches!(p.size, ParticleSize::Big) {
                        to_spawn.push(impact);
                    }
                    false
                }
                ParticleResult::Done => false,
            }
        });
        for impact in to_spawn {
            self.spawn_explosion(impact, ParticleSize::Small);
        }

        // Player explosion animation if shot.
        for p in &mut self.players {
            if p.shot {
                p.step_explosion();
            }
        }
    }

    fn check_player_hit(&mut self) {
        let pos = self.missile.pos;
        for i in 0..self.players.len() {
            if !self.players[i].hit(pos) {
                continue;
            }
            self.players[i].shot = true;
            self.firing = false;
            if !self.round_over {
                self.round_over = true;
                self.compute_end_round(i as u8);
            }
        }
    }

    fn end_shot(&mut self) {
        self.last_fired = self.current;
        self.current = 1 - self.last_fired;
    }

    fn spawn_explosion(&mut self, pos: Vec2, size: ParticleSize) {
        let count = match size {
            ParticleSize::Big => explosion_count_big(self.cfg.bounce),
            ParticleSize::Small => explosion_count_small(self.cfg.bounce),
        };
        let timeout = self.cfg.timeout as i32;
        let mut new_particles = Particle::explosion(pos, count, size, timeout);
        self.particles.append(&mut new_particles);
    }

    fn compute_end_round(&mut self, killed_idx: u8) {
        // Mirrors game.py:692-818, simplified.
        let killed = killed_idx as usize;
        let shooter = self.last_fired as usize;
        let killed_self = killed == shooter;
        let power_penalty = -PENALTY_FACTOR as i32 * (self.players[shooter].power as i32);
        let info: EndRoundInfo;
        if killed_self {
            self.players[shooter].add_score(-SELFHIT);
            info = EndRoundInfo {
                message: format!("Player {} killed self", killed + 1),
                killed_self: true,
                bonus: 0,
                power_penalty: 0,
                score_delta: -SELFHIT,
                final_round: self.cfg.max_rounds > 0 && self.round == self.cfg.max_rounds,
                winner: None,
            };
        } else {
            let attempts = self.players[shooter].attempts;
            let bonus = match attempts {
                1 => QUICKSCORE1,
                2 => QUICKSCORE2,
                3 => QUICKSCORE3,
                _ => 0,
            };
            let delta = HITSCORE + bonus + power_penalty;
            self.players[shooter].add_score(delta);
            info = EndRoundInfo {
                message: format!("Player {} killed player {}", shooter + 1, killed + 1),
                killed_self: false,
                bonus,
                power_penalty,
                score_delta: delta,
                final_round: self.cfg.max_rounds > 0 && self.round == self.cfg.max_rounds,
                winner: None,
            };
        }
        let mut info = info;
        if info.final_round {
            self.show_round = 100.0;
            self.game_over = true;
            info.winner = if self.players[0].score > self.players[1].score {
                Some(0)
            } else if self.players[1].score > self.players[0].score {
                Some(1)
            } else {
                None
            };
        }
        self.end_msg = Some(info);
    }

    fn handle_menu_input(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            self.toggle_menu();
            return;
        }
        // Compute mouse-logical before taking the &mut borrow on self.menu -
        // mouse_logical() borrows &self and would conflict otherwise.
        let mouse_release_at = if is_mouse_button_released(MouseButton::Left) {
            Some(self.mouse_logical())
        } else {
            None
        };
        // Scope the &mut borrow of self.menu so dispatch can re-borrow self.
        let choice = {
            let m = match self.menu.as_mut() {
                Some(m) => m,
                None => return,
            };
            if let Some(p) = mouse_release_at {
                match m.hit_test(p) {
                    MenuHit::None => {}
                    MenuHit::Item(i) => {
                        m.selected = i;
                        m.select();
                    }
                    MenuHit::NumDec => m.down(),
                    MenuHit::NumInc => m.up(),
                    MenuHit::NumConfirm | MenuHit::Splash => m.select(),
                }
            }
            if is_key_pressed(KeyCode::Up) {
                m.up();
            }
            if is_key_pressed(KeyCode::Down) {
                m.down();
            }
            if is_key_pressed(KeyCode::Left) {
                m.left();
            }
            if is_key_pressed(KeyCode::Right) {
                m.right();
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                m.select();
            }
            match m.take_choice() {
                Some(c) => c,
                None => return,
            }
        };
        self.dispatch_menu_choice(&choice);
    }

    fn dispatch_menu_choice(&mut self, choice: &str) {
        match choice {
            "Quit" => self.quit = true,
            "Back" => self.toggle_menu(),
            "Back to game" => {
                self.menu = None;
                self.keys.set_enabled(true);
                self.started = true;
            }
            "Start" => {
                self.menu = None;
                self.keys.set_enabled(true);
                self.started = true;
            }
            "New game" => {
                self.menu = Some(if self.settings_changed() {
                    Menu::confirm(&[
                        "Starting a new game",
                        "will apply new settings",
                        "and reset the scores",
                    ])
                } else {
                    Menu::confirm(&["Starting a new game", "will reset the scores", ""])
                });
            }
            "Apply settings" => {
                self.menu = Some(Menu::confirm(&[
                    "This will start a",
                    "new game and reset",
                    "the scores",
                ]));
            }
            "Yes" => {
                persistence::save(&self.cfg);
                self.start_match();
                self.menu = None;
                self.keys.set_enabled(true);
                self.started = true;
            }
            "No" => self.toggle_menu(),
            "Help" => self.menu = Some(Menu::help()),
            "Settings" => self.menu = Some(self.build_settings_menu()),
            "Game style" => self.menu = Some(self.build_style_menu()),
            "Game options" => self.menu = Some(self.build_mode_menu()),
            "Graphics" => self.menu = Some(self.build_graphics_menu()),
            "Random" => {
                self.cfg.random = !self.cfg.random;
                if let Some(m) = self.menu.as_mut() {
                    m.set_option_active("Bounce", !self.cfg.random);
                    m.set_option_active("Invisible planets", !self.cfg.random);
                    m.set_option_active("Fixed power", !self.cfg.random);
                }
            }
            "Bounce" => self.cfg.bounce = !self.cfg.bounce,
            "Fixed power" => self.cfg.fixed_power = !self.cfg.fixed_power,
            "Invisible planets" => self.cfg.invisible = !self.cfg.invisible,
            "Max number of planets" => {
                self.menu = Some(Menu::numeric(
                    "Maximum number of planets",
                    self.cfg.max_planets as i32,
                    1,
                    8,
                    2,
                    "0",
                ));
            }
            "Max number of black holes" => {
                self.menu = Some(Menu::numeric(
                    "Maximum number of black holes",
                    self.cfg.max_blackholes as i32,
                    1,
                    3,
                    0,
                    "0",
                ));
            }
            "Number of rounds" => {
                self.menu = Some(Menu::numeric(
                    "Number of rounds",
                    self.cfg.max_rounds as i32,
                    1,
                    100,
                    0,
                    "Infinite",
                ));
            }
            "Shot timeout" => {
                self.menu = Some(Menu::numeric(
                    "Shot timeout",
                    self.cfg.timeout as i32,
                    250,
                    2000,
                    500,
                    "0",
                ));
            }
            "Particles" => self.menu = Some(self.build_particles_menu()),
            "Full Screen" => self.menu = Some(self.build_fullscreen_menu()),
            "On" => {
                let title = self
                    .menu
                    .as_ref()
                    .map(|m| m.title_lines[0].clone())
                    .unwrap_or_default();
                if title == "Particle" {
                    self.cfg.particles = true;
                } else if title == "Full Screen" {
                    self.cfg.fullscreen = true;
                    set_fullscreen(true);
                }
                self.toggle_menu();
            }
            "Off" => {
                let title = self
                    .menu
                    .as_ref()
                    .map(|m| m.title_lines[0].clone())
                    .unwrap_or_default();
                if title == "Particle" {
                    self.cfg.particles = false;
                } else if title == "Full Screen" {
                    self.cfg.fullscreen = false;
                    set_fullscreen(false);
                }
                self.toggle_menu();
            }
            other => {
                // Numeric choice - string holds the integer value.
                if let Ok(v) = other.parse::<i32>() {
                    let title = self
                        .menu
                        .as_ref()
                        .map(|m| m.title_lines[0].clone())
                        .unwrap_or_default();
                    match title.as_str() {
                        "Maximum number of planets" => self.cfg.max_planets = v as u32,
                        "Maximum number of black holes" => self.cfg.max_blackholes = v as u32,
                        "Number of rounds" => self.cfg.max_rounds = v as u32,
                        "Shot timeout" => self.cfg.timeout = v as u32,
                        _ => {}
                    }
                    self.toggle_menu();
                }
            }
        }
    }

    fn handle_play_input(&mut self) {
        if is_key_pressed(KeyCode::Escape) {
            self.toggle_menu();
            return;
        }
        // Top-right hamburger: tap on press-edge to open the menu. Press-edge
        // (rather than release) so accidental drag-aim that ends near the
        // button doesn't trigger it - only an explicit tap on the button does.
        if is_mouse_button_pressed(MouseButton::Left) {
            let mp = self.mouse_logical();
            if mp.x >= MENU_BTN_X
                && mp.x <= MENU_BTN_X + MENU_BTN_W
                && mp.y >= MENU_BTN_Y
                && mp.y <= MENU_BTN_Y + MENU_BTN_H
            {
                self.toggle_menu();
                return;
            }
        }
        if self.round_over {
            // Any fire input advances to the next round. Mouse uses *release*
            // to mirror the active-turn convention below (release = fire).
            if is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Enter)
                || is_mouse_button_released(MouseButton::Left)
            {
                self.fire();
            }
            return;
        }

        // Mouse / touch aim. While the primary button is held, the active
        // ship aims toward the cursor (azimuthal) and powers up by cursor
        // distance from the ship (radial, 1:1 with pixels). Releasing fires.
        // Subtracting `barrel_offset` makes the aim line tip land exactly
        // at the cursor instead of overshooting by the barrel length.
        if is_mouse_button_down(MouseButton::Left) {
            let mp = self.mouse_logical();
            let player = &mut self.players[self.current as usize];
            let delta = mp - player.pos;
            let dist = delta.length();
            if dist > 1.0 {
                // Game frame: 0° = up, increasing clockwise.
                player.angle = delta.x.atan2(-delta.y).to_degrees().rem_euclid(360.0);
                if !self.cfg.fixed_power {
                    player.power = (dist - player.barrel_offset).clamp(0.0, MAXPOWER);
                }
            }
        }

        let (a_step, p_step) = current_step();
        if self.keys.fired(KeyCode::Up) {
            self.players[self.current as usize].change_power(p_step, self.cfg.fixed_power);
        }
        if self.keys.fired(KeyCode::Down) {
            self.players[self.current as usize].change_power(-p_step, self.cfg.fixed_power);
        }
        if self.keys.fired(KeyCode::Left) {
            self.players[self.current as usize].change_angle(-a_step);
        }
        if self.keys.fired(KeyCode::Right) {
            self.players[self.current as usize].change_angle(a_step);
        }
        if is_key_pressed(KeyCode::Space)
            || is_key_pressed(KeyCode::Enter)
            || is_mouse_button_released(MouseButton::Left)
        {
            self.fire();
        }
    }

    /// Letterbox rect (top-left origin, in physical screen pixels) that fits
    /// the 800×600 logical area into the current canvas with preserved aspect.
    fn compute_viewport(&self) -> (f32, f32, f32, f32) {
        let sw = screen_width();
        let sh = screen_height();
        let target_aspect = SCREEN_W / SCREEN_H;
        if sw / sh > target_aspect {
            let vw = sh * target_aspect;
            ((sw - vw) / 2.0, 0.0, vw, sh)
        } else {
            let vh = sw / target_aspect;
            (0.0, (sh - vh) / 2.0, sw, vh)
        }
    }

    /// Camera that maps logical 800×600 onto the letterbox viewport.
    ///
    /// Note: we don't use `Camera2D::from_display_rect` because it sets
    /// `zoom.y` negative - and macroquad's `Camera::matrix` also applies
    /// `invert_y = -1` when rendering to the screen (no render target), so the
    /// double negation produces an upside-down image. With positive zoom here,
    /// `invert_y` does the single flip we want, matching the default-camera
    /// convention (world y=0 at the top of the screen).
    fn camera(&self) -> Camera2D {
        let (vx, vy, vw, vh) = self.compute_viewport();
        // OpenGL viewport origin is bottom-left; convert from our top-left vy.
        let gl_y = screen_height() - vy - vh;
        // `screen_*` returns CSS pixels but glViewport takes framebuffer
        // pixels. Without this scale, on any DPR>1 display the GL viewport
        // is a fraction of the canvas and the game renders into a corner.
        let dpi = miniquad::window::dpi_scale();
        Camera2D {
            target: vec2(SCREEN_W / 2.0, SCREEN_H / 2.0),
            zoom: vec2(2.0 / SCREEN_W, 2.0 / SCREEN_H),
            offset: vec2(0.0, 0.0),
            rotation: 0.0,
            render_target: None,
            viewport: Some((
                (vx * dpi) as i32,
                (gl_y * dpi) as i32,
                (vw * dpi) as i32,
                (vh * dpi) as i32,
            )),
        }
    }

    /// Mouse position in logical 800×600 coords. Coords fall outside the
    /// 0..SCREEN_W × 0..SCREEN_H box when the cursor is in the letterbox bars.
    /// `Camera2D::screen_to_world` in macroquad 0.4 normalises against
    /// `screen_width/height` rather than the camera's viewport, so we do this
    /// conversion ourselves.
    fn mouse_logical(&self) -> Vec2 {
        let (vx, vy, vw, vh) = self.compute_viewport();
        let (mx, my) = mouse_position();
        vec2((mx - vx) / vw * SCREEN_W, (my - vy) / vh * SCREEN_H)
    }

    pub fn draw(&mut self) {
        // Clear the whole framebuffer first (default camera, no scissor) so
        // the letterbox bars stay black; then install our letterbox camera.
        set_default_camera();
        clear_background(BLACK);
        set_camera(&self.camera());
        // Backdrop fills the canvas.
        draw_texture_ex(
            &self.assets.backdrop,
            0.0,
            0.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(SCREEN_W, SCREEN_H)),
                ..Default::default()
            },
        );

        // Bounce edge pulse.
        if self.cfg.bounce {
            draw_rectangle_lines(
                0.0,
                0.0,
                SCREEN_W,
                SCREEN_H,
                1.0,
                Color::from_rgba(self.bounce_count.clamp(0, 255) as u8, 0, 0, 255),
            );
        }

        // Planets.
        let show_planets = if self.cfg.invisible {
            self.round_over && self.show_planets > 0.0
        } else {
            true
        };
        if show_planets {
            for b in &self.bodies {
                let mut tinted = b.clone();
                tinted.fade = if self.cfg.invisible && self.round_over {
                    self.show_planets
                } else {
                    0.0
                };
                tinted.draw(&self.assets);
            }
            if self.cfg.invisible && self.round_over && self.show_planets > 0.0 {
                self.show_planets -= 1.0;
            }
        }

        // Trail.
        self.missile.draw_trail();

        // Players.
        for p in &self.players {
            p.draw(&self.assets);
        }

        // Particles.
        if self.cfg.particles {
            for p in &self.particles {
                p.draw(&self.assets);
            }
        }

        // Missile sprite - normal in-frame draw, or zoom panel if it
        // wandered off the playfield. Mirrors game.py:454-460.
        if self.firing {
            if self.missile.visible() {
                draw_texture_ex(
                    &self.assets.shot,
                    self.missile.pos.x - 4.0,
                    self.missile.pos.y - 4.0,
                    WHITE,
                    Default::default(),
                );
            } else {
                self.draw_zoom_panel();
            }
        }

        // Status bars.
        self.players[0].draw_status_bar(&self.assets);
        self.players[1].draw_status_bar(&self.assets);
        if !self.round_over {
            self.players[self.current as usize].draw_aim_info(&self.assets);
            self.players[self.current as usize].draw_aim_line();
        }

        // Hamburger menu button (touch users' Esc).
        draw_rectangle(
            MENU_BTN_X,
            MENU_BTN_Y,
            MENU_BTN_W,
            MENU_BTN_H,
            Color::from_rgba(0, 0, 80, 90),
        );
        draw_rectangle_lines(
            MENU_BTN_X,
            MENU_BTN_Y,
            MENU_BTN_W,
            MENU_BTN_H,
            2.0,
            Color::from_rgba(0, 0, 200, 150),
        );
        // Three horizontal bars centred in the box.
        let bar_w = 18.0;
        let bar_h = 3.0;
        let bar_x = MENU_BTN_X + (MENU_BTN_W - bar_w) / 2.0;
        let bar_color = Color::from_rgba(255, 255, 255, 180);
        for i in 0..3 {
            let bar_y = MENU_BTN_Y + 9.0 + (i as f32) * 7.0;
            draw_rectangle(bar_x, bar_y, bar_w, bar_h, bar_color);
        }

        // Round counter.
        if self.started {
            let label = if self.cfg.max_rounds > 0 {
                format!("Round {} of {}", self.round, self.cfg.max_rounds)
            } else {
                format!("Round {}", self.round)
            };
            let dims = measure_text(&label, Some(&self.assets.font), 14, 1.0);
            draw_text_ex(
                &label,
                (SCREEN_W - dims.width) / 2.0,
                SCREEN_H - 6.0,
                TextParams {
                    font: Some(&self.assets.font),
                    font_size: 14,
                    color: WHITE,
                    ..Default::default()
                },
            );
        }

        // End-round info panel.
        if self.round_over {
            self.draw_end_round_panel();
        }

        // Big "Round N" splash.
        if self.started && !self.game_over && self.show_round > 30.0 {
            self.draw_round_splash();
        }

        // Menu overlay.
        if let Some(m) = self.menu.as_mut() {
            if m.dim_bg() {
                draw_rectangle(
                    0.0,
                    0.0,
                    SCREEN_W,
                    SCREEN_H,
                    Color::from_rgba(0, 0, 0, 175),
                );
            }
            m.draw(&self.assets);
        }
    }

    /// 4× zoomed-out overview shown when the missile leaves the visible
    /// 800×600 area while still in flight. Port of `Game.draw_zoom`
    /// (game.py:399-425).
    fn draw_zoom_panel(&self) {
        // Panel dims: 600×450 placed at screen (100, 75). The inner 200×150
        // region at panel-local (200, 150) is the actual game area.
        const PANEL_X: f32 = 100.0;
        const PANEL_Y: f32 = 75.0;
        const PANEL_W: f32 = 600.0;
        const PANEL_H: f32 = 450.0;
        const INNER_OFFSET_X: f32 = 200.0;
        const INNER_OFFSET_Y: f32 = 150.0;
        const INNER_W: f32 = 200.0;
        const INNER_H: f32 = 150.0;

        // Map a world point into screen coordinates inside the zoom panel.
        let to_zoom = |p: Vec2| -> Vec2 {
            vec2(
                PANEL_X + INNER_OFFSET_X + p.x / 4.0,
                PANEL_Y + INNER_OFFSET_Y + p.y / 4.0,
            )
        };

        // Dim the underlying scene a bit.
        draw_rectangle(
            0.0,
            0.0,
            SCREEN_W,
            SCREEN_H,
            Color::from_rgba(0, 0, 0, 175),
        );

        // Backdrop scaled to fill the whole 600×450 panel.
        draw_texture_ex(
            &self.assets.backdrop,
            PANEL_X,
            PANEL_Y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(PANEL_W, PANEL_H)),
                ..Default::default()
            },
        );

        // Planets - scaled to /4 inside the inner game-area block.
        if !self.cfg.invisible {
            for b in &self.bodies {
                if !matches!(b.kind, crate::planet::BodyKind::Planet) {
                    continue;
                }
                let s = (2.0 * b.radius / 0.96) / 4.0;
                let center = to_zoom(b.pos);
                draw_texture_ex(
                    &self.assets.planets[b.texture_idx],
                    center.x - s / 2.0,
                    center.y - s / 2.0,
                    WHITE,
                    DrawTextureParams {
                        dest_size: Some(vec2(s, s)),
                        ..Default::default()
                    },
                );
            }
        }

        // Ships - scaled to /4. Frame 0 only (good enough at this size).
        for p in &self.players {
            let sheet = match p.side {
                crate::player::Side::P1 => &self.assets.red_ship,
                crate::player::Side::P2 => &self.assets.blue_ship,
            };
            let initial = match p.side {
                crate::player::Side::P1 => 90.0,
                crate::player::Side::P2 => 270.0,
            };
            let center = to_zoom(p.pos);
            let w = 40.0 / 4.0;
            let h = 33.0 / 4.0;
            draw_texture_ex(
                sheet,
                center.x - w / 2.0,
                center.y - h / 2.0,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(0.0, 0.0, 40.0, 33.0)),
                    dest_size: Some(vec2(w, h)),
                    rotation: (p.angle - initial).to_radians(),
                    pivot: Some(center),
                    ..Default::default()
                },
            );
        }

        // Missile - pygame scales the sprite to 1/3 size.
        let missile_w = self.assets.shot.width() / 3.0;
        let missile_h = self.assets.shot.height() / 3.0;
        let mp = to_zoom(self.missile.pos);
        draw_texture_ex(
            &self.assets.shot,
            mp.x - missile_w / 2.0,
            mp.y - missile_h / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(missile_w, missile_h)),
                ..Default::default()
            },
        );

        // Outer panel border (white) + inner game-area border (gray).
        draw_rectangle_lines(PANEL_X, PANEL_Y, PANEL_W, PANEL_H, 1.0, WHITE);
        draw_rectangle_lines(
            PANEL_X + INNER_OFFSET_X,
            PANEL_Y + INNER_OFFSET_Y,
            INNER_W,
            INNER_H,
            1.0,
            Color::from_rgba(150, 150, 150, 255),
        );
    }

    fn draw_round_splash(&self) {
        let label = format!("Round {}", self.round);
        let alpha = ((2.0 * self.show_round - 60.0) / 255.0).clamp(0.0, 1.0);
        let scale = (100.0 - self.show_round) / 25.0;
        let size = (100.0 * scale).clamp(8.0, 220.0);
        let dims = measure_text(&label, Some(&self.assets.font), size as u16, 1.0);
        draw_text_ex(
            &label,
            (SCREEN_W - dims.width) / 2.0,
            SCREEN_H / 2.0 + dims.offset_y / 2.0,
            TextParams {
                font: Some(&self.assets.font),
                font_size: size as u16,
                color: Color::new(1.0, 1.0, 1.0, alpha),
                ..Default::default()
            },
        );
    }

    fn draw_end_round_panel(&self) {
        let info = match &self.end_msg {
            Some(i) => i,
            None => return,
        };

        let panel_w = 450.0;
        let panel_h = 190.0
            + (if info.killed_self { 0.0 } else { 40.0 })
            + (if info.final_round { 90.0 } else { 0.0 });
        let panel_x = (SCREEN_W - panel_w) / 2.0;
        let panel_y = (SCREEN_H - panel_h) / 2.0;

        draw_rectangle(
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            Color::from_rgba(0, 0, 0, 175),
        );
        draw_rectangle_lines(
            panel_x,
            panel_y,
            panel_w,
            panel_h,
            1.0,
            Color::from_rgba(150, 150, 150, 255),
        );

        let mut y = panel_y + 28.0;
        let cx = panel_x + panel_w / 2.0;
        let font = &self.assets.font;

        if info.final_round {
            self.text_center("Game over", cx, y, 26, WHITE);
            y += MENU_LINEFEED;
        }

        self.text_center(&info.message, cx, y, 14, WHITE);
        y += 36.0;

        let label_left = if info.killed_self {
            "Hit self:"
        } else {
            "Hit opponent:"
        };
        let amount = if info.killed_self { -SELFHIT } else { HITSCORE };
        draw_text_ex(
            label_left,
            panel_x + 50.0,
            y,
            TextParams {
                font: Some(font),
                font_size: 14,
                color: WHITE,
                ..Default::default()
            },
        );
        let amt = format!("{}", amount);
        let dims = measure_text(&amt, Some(font), 14, 1.0);
        draw_text_ex(
            &amt,
            panel_x + 399.0 - dims.width,
            y,
            TextParams {
                font: Some(font),
                font_size: 14,
                color: WHITE,
                ..Default::default()
            },
        );
        y += 20.0;

        if !info.killed_self {
            draw_text_ex(
                "Quickhit bonus:",
                panel_x + 50.0,
                y,
                TextParams {
                    font: Some(font),
                    font_size: 14,
                    color: WHITE,
                    ..Default::default()
                },
            );
            let s = format!("{}", info.bonus);
            let dims = measure_text(&s, Some(font), 14, 1.0);
            draw_text_ex(
                &s,
                panel_x + 399.0 - dims.width,
                y,
                TextParams {
                    font: Some(font),
                    font_size: 14,
                    color: WHITE,
                    ..Default::default()
                },
            );
            y += 20.0;
            draw_text_ex(
                "Power penalty:",
                panel_x + 50.0,
                y,
                TextParams {
                    font: Some(font),
                    font_size: 14,
                    color: WHITE,
                    ..Default::default()
                },
            );
            let s = format!("{}", info.power_penalty);
            let dims = measure_text(&s, Some(font), 14, 1.0);
            draw_text_ex(
                &s,
                panel_x + 399.0 - dims.width,
                y,
                TextParams {
                    font: Some(font),
                    font_size: 14,
                    color: WHITE,
                    ..Default::default()
                },
            );
            y += 24.0;
        }

        let summary = format!(
            "{} {} score",
            info.score_delta,
            if info.score_delta < 0 {
                "deducted from"
            } else {
                "added to"
            }
        );
        self.text_center(&summary, cx, y, 14, WHITE);
        y += 30.0;

        if info.final_round {
            let line = match info.winner {
                Some(w) => format!("Player {} has won the game", w + 1),
                None => "The game has ended in a tie".to_string(),
            };
            self.text_center(&line, cx, y, 14, WHITE);
            y += 24.0;
        }

        let prompt = if self.round < 10 {
            "Press fire for a new round or escape for the menu"
        } else {
            "Press fire for a new game or escape for the menu"
        };
        self.text_center(prompt, cx, y, 14, WHITE);
    }

    fn text_center(&self, s: &str, cx: f32, y: f32, size: u16, color: Color) {
        let dims = measure_text(s, Some(&self.assets.font), size, 1.0);
        draw_text_ex(
            s,
            cx - dims.width / 2.0,
            y,
            TextParams {
                font: Some(&self.assets.font),
                font_size: size,
                color,
                ..Default::default()
            },
        );
    }
}
