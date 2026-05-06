//! Port of `src/slingshot/player.py`. Player ship - sprite, angle, power,
//! score. Input handling lives in `input.rs`; this module only owns state
//! and rendering.

use macroquad::prelude::*;

use crate::assets::Assets;
use crate::settings::{self, MAXPOWER};

const SHIP_W: f32 = 40.0;
const SHIP_H: f32 = 33.0;

/// Convert angle (degrees, 0=up, clockwise) to a unit (sin, -cos) vector
/// matching pygame's reference frame in `player.get_launchpoint()`.
pub fn angle_to_dir(angle_deg: f32) -> Vec2 {
    let rad = angle_deg.to_radians();
    vec2(rad.sin(), -rad.cos())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    P1,
    P2,
}

#[derive(Debug, Clone)]
pub struct Player {
    pub side: Side,
    pub angle: f32,
    pub power: f32,
    pub score: i32,
    pub attempts: u32,
    pub shot: bool,
    pub explosion_frame: u32,
    pub pos: Vec2,
    /// Distance from ship center to gun-tip along its facing direction.
    /// Pygame computed `rect.right - rect.centerx + 2` for P1 (= +22) and
    /// the symmetric `+3` for P2 (= +23). Using a single value here.
    pub barrel_offset: f32,
}

impl Player {
    pub fn new(side: Side, fixed_power: bool) -> Self {
        let mut p = Self {
            side,
            angle: 0.0,
            power: 100.0,
            score: 0,
            attempts: 0,
            shot: false,
            explosion_frame: 0,
            pos: vec2(0.0, 0.0),
            barrel_offset: 22.0,
        };
        p.respawn(None, fixed_power);
        p
    }

    /// Place the ship at its starting position for a new round and reset
    /// per-round state (see `Player.init` in player.py:40).
    pub fn respawn(&mut self, y: Option<f32>, fixed_power: bool) {
        self.power = if fixed_power {
            settings::POWER_FIXED
        } else {
            100.0
        };
        self.shot = false;
        self.attempts = 0;
        self.explosion_frame = 0;

        let y = y.unwrap_or_else(|| quad_rand::gen_range(100.0_f32, 501.0));
        match self.side {
            Side::P1 => {
                self.angle = 90.0;
                self.pos = vec2(20.0 + SHIP_W / 2.0, y);
                self.barrel_offset = 22.0;
            }
            Side::P2 => {
                self.angle = 270.0;
                self.pos = vec2(780.0 - SHIP_W / 2.0, y);
                self.barrel_offset = 23.0;
            }
        }
    }

    pub fn reset_score(&mut self) {
        self.score = 0;
    }

    pub fn add_score(&mut self, delta: i32) {
        self.score += delta;
    }

    pub fn change_angle(&mut self, delta: f32) {
        self.angle = (self.angle + delta).rem_euclid(360.0);
    }

    pub fn change_power(&mut self, delta: f32, fixed_power: bool) {
        if fixed_power {
            return;
        }
        self.power = (self.power + delta).clamp(0.0, MAXPOWER);
    }

    pub fn launchpoint(&self) -> Vec2 {
        self.pos + angle_to_dir(self.angle) * self.barrel_offset
    }

    pub fn color(&self) -> Color {
        match self.side {
            Side::P1 => Color::from_rgba(209, 170, 133, 255),
            Side::P2 => Color::from_rgba(132, 152, 192, 255),
        }
    }

    /// Draw the ship sprite rotated to face `self.angle`. First-cut: use
    /// frame 0 of the sprite sheet only; pygame's between-frame blending
    /// (player.py:106-139) is omitted - we let macroquad's GPU rotation
    /// handle smoothness. Add the blend back if rotation looks janky.
    pub fn draw(&self, assets: &Assets) {
        if self.shot {
            self.draw_explosion(assets);
            return;
        }
        let sheet = match self.side {
            Side::P1 => &assets.red_ship,
            Side::P2 => &assets.blue_ship,
        };
        // Frame 0 of the 8-frame sheet is the rest pose. Pygame's frame 0
        // shows the ship pointing at its initial angle (P1: 90°, P2: 270°).
        // We rotate by (angle - initial_angle), in macroquad clockwise rads.
        let initial = match self.side {
            Side::P1 => 90.0,
            Side::P2 => 270.0,
        };
        let rotation = (self.angle - initial).to_radians();

        draw_texture_ex(
            sheet,
            self.pos.x - SHIP_W / 2.0,
            self.pos.y - SHIP_H / 2.0,
            WHITE,
            DrawTextureParams {
                source: Some(Rect::new(0.0, 0.0, SHIP_W, SHIP_H)),
                dest_size: Some(vec2(SHIP_W, SHIP_H)),
                rotation,
                pivot: Some(self.pos),
                ..Default::default()
            },
        );
    }

    fn draw_explosion(&self, assets: &Assets) {
        // Pygame: s = e * (6 - e) * 100 / 9 (player.py:195) - peaks at e=3.
        let e = self.explosion_frame as f32;
        let s = (e * (6.0 - e) * 100.0 / 9.0).max(0.0);
        if s <= 0.0 {
            return;
        }
        draw_texture_ex(
            &assets.explosion,
            self.pos.x - s / 2.0,
            self.pos.y - s / 2.0,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(s, s)),
                ..Default::default()
            },
        );
    }

    pub fn step_explosion(&mut self) {
        self.explosion_frame += 1;
    }

    pub fn draw_aim_line(&self) {
        let from = self.launchpoint();
        let to = from + angle_to_dir(self.angle) * self.power;
        draw_line(from.x, from.y, to.x, to.y, 1.0, self.color());
    }

    pub fn draw_status_bar(&self, assets: &Assets) {
        let label = format!("Player {}  --  {}", self.side as u8 + 1, self.score);
        let params = TextParams {
            font: Some(&assets.font),
            font_size: 14,
            color: self.color(),
            ..Default::default()
        };
        let pos = match self.side {
            Side::P1 => vec2(5.0, 18.0),
            Side::P2 => {
                let dims = measure_text(&label, Some(&assets.font), 14, 1.0);
                vec2(795.0 - dims.width, 18.0)
            }
        };
        draw_text_ex(&label, pos.x, pos.y, params);
    }

    pub fn draw_aim_info(&self, assets: &Assets) {
        let params = TextParams {
            font: Some(&assets.font),
            font_size: 14,
            color: WHITE,
            ..Default::default()
        };
        draw_text_ex(
            &format!("Angle: {:.2}", self.angle),
            290.0,
            18.0,
            params.clone(),
        );
        draw_text_ex(&format!("Power: {:.1}", self.power), 403.0, 18.0, params);
    }

    /// Hit-test against the ship's bounding box (pixel-accurate test from
    /// pygame's `image.get_at` is left as a future refinement; rectangle
    /// collision is good enough for the gameplay feel).
    pub fn hit(&self, p: Vec2) -> bool {
        let half = vec2(SHIP_W / 2.0, SHIP_H / 2.0);
        p.x >= self.pos.x - half.x
            && p.x <= self.pos.x + half.x
            && p.y >= self.pos.y - half.y
            && p.y <= self.pos.y + half.y
    }
}
