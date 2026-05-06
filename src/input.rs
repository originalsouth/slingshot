//! Modifier-aware angle/power deltas + manual key-repeat tracking. Mirrors
//! game.py:833-857 and the `pygame.key.set_repeat(KEY_DELAY, KEY_REPEAT)`
//! semantics.

use macroquad::prelude::*;
use std::collections::HashMap;

use crate::settings::{KEY_DELAY_MS, KEY_REPEAT_MS};

/// Returns (angle_step_deg, power_step) for the current modifier state.
/// Order matches pygame: Ctrl wins, then Shift, then Alt, else default.
pub fn current_step() -> (f32, f32) {
    if is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl) {
        (0.25, 1.0)
    } else if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
        (5.0, 25.0)
    } else if is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt) {
        (0.05, 0.2)
    } else {
        (2.0, 10.0)
    }
}

/// Tracks per-key initial-press time + last-repeat time so we can
/// fire a "repeat" pulse with the same delay/cadence as pygame.
pub struct KeyRepeat {
    state: HashMap<KeyCode, KeyState>,
    enabled: bool,
}

#[derive(Clone, Copy)]
struct KeyState {
    pressed_at: f64,
    last_repeat_at: f64,
}

impl KeyRepeat {
    pub fn new() -> Self {
        Self {
            state: HashMap::new(),
            enabled: true,
        }
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.state.clear();
        }
    }

    /// Whether `key` should "fire" this frame: either it was just pressed,
    /// or it's still held and enough time has elapsed for a repeat pulse.
    pub fn fired(&mut self, key: KeyCode) -> bool {
        let now = get_time();
        if is_key_pressed(key) {
            self.state.insert(
                key,
                KeyState {
                    pressed_at: now,
                    last_repeat_at: now,
                },
            );
            return true;
        }
        if !self.enabled {
            return false;
        }
        if !is_key_down(key) {
            self.state.remove(&key);
            return false;
        }
        let s = match self.state.get_mut(&key) {
            Some(s) => s,
            None => return false,
        };
        let delay = KEY_DELAY_MS as f64 / 1000.0;
        let repeat = KEY_REPEAT_MS as f64 / 1000.0;
        if now - s.pressed_at < delay {
            return false;
        }
        if now - s.last_repeat_at < repeat {
            return false;
        }
        s.last_repeat_at = now;
        true
    }
}
