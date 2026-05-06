//! Port of the explosion particle system in `src/slingshot/particle.py` and
//! the spawning rules in `game.update_particles` (game.py:533-544).

use macroquad::prelude::*;

use crate::assets::Assets;
use crate::planet::{Body, BodyKind};
use crate::settings::{
    G, N_PARTICLES_10, N_PARTICLES_5, PARTICLE_10_MAXSPEED, PARTICLE_10_MINSPEED,
    PARTICLE_5_MAXSPEED, PARTICLE_5_MINSPEED, SCREEN_H, SCREEN_W,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParticleSize {
    Small = 5,
    Big = 10,
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub pos: Vec2,
    pub last_pos: Vec2,
    pub v: Vec2,
    pub flight: i32,
    pub size: ParticleSize,
    pub impact_pos: Vec2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParticleResult {
    Alive,
    /// Particle died inside the playing area on a planet collision; if
    /// it's a Big particle, the caller should spawn 20 small children at
    /// `impact`. If Small, just discard.
    HitPlanetInArea { impact: Vec2 },
    /// Removed by timeout, blackhole, or out-of-bounds. No children.
    Done,
}

impl Particle {
    /// Spawn `count` particles radiating outward from `pos`.
    pub fn explosion(pos: Vec2, count: u32, size: ParticleSize, max_flight: i32) -> Vec<Particle> {
        let (smin, smax) = match size {
            ParticleSize::Small => (PARTICLE_5_MINSPEED, PARTICLE_5_MAXSPEED),
            ParticleSize::Big => (PARTICLE_10_MINSPEED, PARTICLE_10_MAXSPEED),
        };
        (0..count)
            .map(|_| {
                let angle_deg: f32 = quad_rand::gen_range(0_i32, 360) as f32;
                let speed = quad_rand::gen_range(smin, smax + 1) as f32;
                // Pygame uses `(0.1 * speed * sin(angle), -0.1 * speed * cos(angle))`
                // BUT - note - pygame's `sin/cos` here take RADIANS (math.sin),
                // and the angle was sampled in degrees but passed unchanged.
                // That's actually a bug in the original code; the particles
                // therefore have a quasi-random direction, not uniformly
                // angular. We replicate the bug for visual parity.
                let radians_used_as_radians = angle_deg; // bug-for-bug
                let v = vec2(
                    0.1 * speed * radians_used_as_radians.sin(),
                    -0.1 * speed * radians_used_as_radians.cos(),
                );
                Particle {
                    pos,
                    last_pos: pos,
                    v,
                    flight: max_flight,
                    size,
                    impact_pos: pos,
                }
            })
            .collect()
    }

    pub fn tick(&mut self, bodies: &[Body]) -> ParticleResult {
        self.flight -= 1;
        self.last_pos = self.pos;

        // Same gravity integration as Missile (particle.py:78-95).
        for b in bodies {
            let delta = self.pos - b.pos;
            let d_sq = delta.length_squared();
            let a = if d_sq < 1e-6 {
                vec2(10000.0, 10000.0)
            } else {
                let d_cubed = d_sq * d_sq.sqrt();
                vec2(G * b.mass * delta.x / d_cubed, G * b.mass * delta.y / d_cubed)
            };
            self.v -= a;
        }
        self.pos += self.v;

        let in_extended_range = self.pos.x >= -SCREEN_W
            && self.pos.x <= 2.0 * SCREEN_W
            && self.pos.y >= -SCREEN_H
            && self.pos.y <= 2.0 * SCREEN_H;
        if !in_extended_range {
            return ParticleResult::Done;
        }

        for b in bodies {
            let delta = self.pos - b.pos;
            let d_sq = delta.length_squared();
            match b.kind {
                BodyKind::Blackhole => {
                    if d_sq <= b.mass {
                        self.impact_pos = b.pos;
                        self.pos = b.pos;
                        return ParticleResult::Done;
                    }
                }
                BodyKind::Planet => {
                    if d_sq <= b.radius * b.radius {
                        self.impact_pos = b.pos;
                        self.pos = b.pos;
                        let in_screen = self.pos.x >= 0.0
                            && self.pos.x <= SCREEN_W
                            && self.pos.y >= 0.0
                            && self.pos.y <= SCREEN_H;
                        if self.flight >= 0 && in_screen {
                            return ParticleResult::HitPlanetInArea { impact: b.pos };
                        }
                        return ParticleResult::Done;
                    }
                }
            }
        }

        if self.flight < 0 {
            return ParticleResult::Done;
        }
        ParticleResult::Alive
    }

    pub fn draw(&self, assets: &Assets) {
        let tex = match self.size {
            ParticleSize::Small => &assets.explosion_5,
            ParticleSize::Big => &assets.explosion_10,
        };
        // Texture is centred on pos.
        let half = match self.size {
            ParticleSize::Small => 2.5,
            ParticleSize::Big => 5.0,
        };
        draw_texture_ex(
            tex,
            self.pos.x - half,
            self.pos.y - half,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(half * 2.0, half * 2.0)),
                ..Default::default()
            },
        );
    }
}

/// Convenience: handles the `bounce` halving of counts (game.py:351-354).
pub fn explosion_count_big(bounce: bool) -> u32 {
    if bounce {
        N_PARTICLES_10 / 2
    } else {
        N_PARTICLES_10
    }
}

pub fn explosion_count_small(bounce: bool) -> u32 {
    if bounce {
        N_PARTICLES_5 / 2
    } else {
        N_PARTICLES_5
    }
}
