//! Port of `src/slingshot/planet.py`. Both Planets (visible, mass 8..512)
//! and Blackholes (invisible, mass 600..700, radius 1, collision uses
//! squared-distance ≤ mass - see particle.py:107-112).

use macroquad::prelude::*;

use crate::assets::Assets;
use crate::settings::{PLANET_EDGE_DISTANCE, PLANET_SHIP_DISTANCE, SCREEN_H, SCREEN_W};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Planet,
    Blackhole,
}

#[derive(Debug, Clone)]
pub struct Body {
    pub kind: BodyKind,
    pub mass: f32,
    pub radius: f32,
    pub pos: Vec2,
    /// Index 0..7 into `Assets.planets`. Unused for blackholes.
    pub texture_idx: usize,
    /// Reveal alpha for INVISIBLE mode at round end. 0..100, drawn at
    /// (255 - fade*2.55) alpha.
    pub fade: f32,
}

impl Body {
    /// Try to place a new planet that doesn't overlap any of `existing`.
    /// Mirrors `Planet.__init__` (planet.py:36-105).
    pub fn random_planet(existing: &[Body]) -> Body {
        // Pick a unique texture index (planet_1..8 in the original).
        let mut texture_idx;
        loop {
            texture_idx = quad_rand::gen_range(0_usize, 8);
            if !existing
                .iter()
                .any(|b| b.kind == BodyKind::Planet && b.texture_idx == texture_idx)
            {
                break;
            }
        }

        loop {
            let mass = quad_rand::gen_range(8.0_f32, 513.0);
            let radius = mass.cbrt() * 12.5;
            let pos = vec2(
                quad_rand::gen_range(
                    PLANET_SHIP_DISTANCE as f32 + radius,
                    SCREEN_W - PLANET_SHIP_DISTANCE as f32 - radius + 1.0,
                ),
                quad_rand::gen_range(
                    PLANET_EDGE_DISTANCE as f32 + radius,
                    SCREEN_H - PLANET_EDGE_DISTANCE as f32 - radius + 1.0,
                ),
            );
            let body = Body {
                kind: BodyKind::Planet,
                mass,
                radius,
                pos,
                texture_idx,
                fade: 0.0,
            };
            if !body.overlaps_any(existing) {
                return body;
            }
        }
    }

    /// Place a new blackhole avoiding `existing`. Mirrors `Blackhole.__init__`
    /// (planet.py:132-184). Wider margins (3× ship/edge distance) since the
    /// gravity field is huge.
    pub fn random_blackhole(existing: &[Body]) -> Body {
        loop {
            let mass = quad_rand::gen_range(600.0_f32, 701.0);
            let radius = 1.0;
            let pos = vec2(
                quad_rand::gen_range(
                    3.0 * PLANET_SHIP_DISTANCE as f32 + radius,
                    SCREEN_W - 3.0 * PLANET_SHIP_DISTANCE as f32 - radius + 1.0,
                ),
                quad_rand::gen_range(
                    3.0 * PLANET_EDGE_DISTANCE as f32 + radius,
                    SCREEN_H - 3.0 * PLANET_EDGE_DISTANCE as f32 - radius + 1.0,
                ),
            );
            let body = Body {
                kind: BodyKind::Blackhole,
                mass,
                radius,
                pos,
                texture_idx: 0,
                fade: 0.0,
            };
            if !body.overlaps_any(existing) {
                return body;
            }
        }
    }

    /// Pygame's overlap rejection rule (planet.py:84-86 / 174-176):
    /// distance < (r1 + r2) * 1.5 + 0.1 * (m1 + m2).
    fn overlaps_any(&self, others: &[Body]) -> bool {
        others.iter().any(|p| {
            let d = (self.pos - p.pos).length();
            d < (self.radius + p.radius) * 1.5 + 0.1 * (self.mass + p.mass)
        })
    }

    pub fn draw(&self, assets: &Assets) {
        if self.kind != BodyKind::Planet {
            return;
        }
        // Pygame scales to (2*r / 0.96) - the planet textures have a small
        // transparent border, so the drawn size is slightly bigger than 2r.
        let s = (2.0 * self.radius / 0.96).round();
        let alpha = ((255.0 - self.fade * 2.55) / 255.0).clamp(0.0, 1.0);
        let tint = Color::new(1.0, 1.0, 1.0, alpha);
        draw_texture_ex(
            &assets.planets[self.texture_idx],
            self.pos.x - s / 2.0,
            self.pos.y - s / 2.0,
            tint,
            DrawTextureParams {
                dest_size: Some(vec2(s, s)),
                ..Default::default()
            },
        );
    }
}

/// Generate a fresh set of bodies for a round, matching `Game.create_planets`
/// (game.py:358-380): if blackholes are enabled, spawn 1..=max_blackholes
/// blackholes; otherwise spawn 2..=max_planets planets.
pub fn spawn_bodies(max_planets: u32, max_blackholes: u32) -> Vec<Body> {
    let mut bodies = Vec::new();
    if max_blackholes > 0 {
        let n = quad_rand::gen_range(1_u32, max_blackholes.max(1) + 1);
        for _ in 0..n {
            let b = Body::random_blackhole(&bodies);
            bodies.push(b);
        }
    } else {
        let n = quad_rand::gen_range(2_u32, max_planets.max(2) + 1);
        for _ in 0..n {
            let b = Body::random_planet(&bodies);
            bodies.push(b);
        }
    }
    bodies
}
