//! Game-wide constants ported from `src/slingshot/settings.py`, plus the
//! mutable runtime `Config` (the bits the player can toggle from the menu and
//! we persist to localStorage).

use serde::{Deserialize, Serialize};

// ----- Physics & gameplay constants (do not change at runtime) -----

pub const VERSION: &str = "0.9";

/// Gravity scaling factor. Pygame integrates per-tick at 30 FPS.
pub const G: f32 = 120.0;
pub const MAXPOWER: f32 = 350.0;
pub const PLANET_SHIP_DISTANCE: i32 = 75;
pub const PLANET_EDGE_DISTANCE: i32 = 50;

pub const PARTICLE_5_MINSPEED: i32 = 100;
pub const PARTICLE_5_MAXSPEED: i32 = 200;
pub const PARTICLE_10_MINSPEED: i32 = 150;
pub const PARTICLE_10_MAXSPEED: i32 = 250;
pub const N_PARTICLES_5: u32 = 20;
pub const N_PARTICLES_10: u32 = 30;

pub const POWER_FIXED: f32 = 200.0;

// Scoring
pub const HITSCORE: i32 = 1500;
pub const SELFHIT: i32 = 2000;
pub const QUICKSCORE1: i32 = 500;
pub const QUICKSCORE2: i32 = 200;
pub const QUICKSCORE3: i32 = 100;
pub const PENALTY_FACTOR: f32 = 5.0;

// Frame pacing - the original game ran at 30 FPS. Macroquad runs at vsync
// (~60 FPS); physics is scaled by `dt * FPS` so the per-tick integration
// stays equivalent regardless of refresh rate.
pub const FPS: f32 = 30.0;

// Key repeat timing (ms). Matches `pygame.key.set_repeat(KEY_DELAY, KEY_REPEAT)`.
pub const KEY_DELAY_MS: u64 = 250;
pub const KEY_REPEAT_MS: u64 = 30;

// Menu rendering
pub const MENU_FONT_SIZE: u16 = 26;
pub const MENU_LINEFEED: f32 = 36.0;

// Logical screen size. Pygame used (800, 600); we stick to it as the
// authoritative coordinate system, regardless of canvas DPI.
pub const SCREEN_W: f32 = 800.0;
pub const SCREEN_H: f32 = 600.0;

// ----- Mutable user-controlled settings -----

/// Settings the player can change from the menu. Persisted to localStorage
/// using the same JSON keys as the Python `persistence.py` browser path.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    #[serde(rename = "Bounce", default)]
    pub bounce: bool,
    #[serde(rename = "Fixed_Power", default)]
    pub fixed_power: bool,
    #[serde(rename = "Invisible", default)]
    pub invisible: bool,
    #[serde(rename = "Random", default)]
    pub random: bool,
    #[serde(rename = "Particles", default = "default_particles")]
    pub particles: bool,
    #[serde(rename = "Fullscreen", default)]
    pub fullscreen: bool,
    #[serde(rename = "Max_Planets", default = "default_max_planets")]
    pub max_planets: u32,
    #[serde(rename = "Max_Blackholes", default)]
    pub max_blackholes: u32,
    #[serde(rename = "Timeout", default = "default_timeout")]
    pub timeout: u32,
    #[serde(rename = "Rounds", default)]
    pub max_rounds: u32,
}

fn default_particles() -> bool {
    true
}
fn default_max_planets() -> u32 {
    4
}
fn default_timeout() -> u32 {
    750
}

impl Default for Config {
    fn default() -> Self {
        Self {
            bounce: false,
            fixed_power: false,
            invisible: false,
            random: false,
            particles: true,
            fullscreen: false,
            max_planets: 4,
            max_blackholes: 0,
            timeout: 750,
            max_rounds: 0,
        }
    }
}
