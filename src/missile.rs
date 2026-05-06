//! Port of `src/slingshot/particle.py` (Particle + Missile) - gravitational
//! integration plus collision against planets/blackholes. Behaviour-critical:
//! constants and step shape must match the Python original exactly.

use macroquad::prelude::*;

use crate::planet::{Body, BodyKind};
use crate::player::{angle_to_dir, Player};
use crate::settings::{G, PENALTY_FACTOR, SCREEN_H, SCREEN_W};

/// Outcome of a single physics tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TickResult {
    /// Missile is still in flight.
    InFlight,
    /// Missile left the playing area (out-of-range bounding box).
    OutOfRange,
    /// Missile collided with a planet at `impact`. Trigger explosion.
    HitPlanet { impact: Vec2 },
    /// Missile fell into a blackhole. No explosion (game.py:665-668).
    HitBlackhole { impact: Vec2 },
    /// MAX_FLIGHT countdown reached zero.
    TimedOut,
}

#[derive(Debug, Clone)]
pub struct Missile {
    pub pos: Vec2,
    pub last_pos: Vec2,
    pub v: Vec2,
    pub flight: i32,
    /// Power penalty score: -PENALTY_FACTOR * launch_speed.
    pub score_penalty: i32,
    pub trail_color: Color,
    /// Pixel positions of every per-tick segment endpoint, drawn as
    /// connected aalines so the trajectory persists during the round.
    pub trail: Vec<Vec2>,
}

impl Missile {
    pub fn new() -> Self {
        Self {
            pos: vec2(0.0, 0.0),
            last_pos: vec2(0.0, 0.0),
            v: vec2(0.0, 0.0),
            flight: 0,
            score_penalty: 0,
            trail_color: WHITE,
            trail: Vec::new(),
        }
    }

    /// Launch from the given player. Resets the trail.
    pub fn launch(&mut self, player: &Player, max_flight: i32) {
        let speed = player.power;
        let dir = angle_to_dir(player.angle);
        self.pos = player.launchpoint();
        self.last_pos = self.pos;
        // Pygame's `(0.1 * speed * sin, -0.1 * speed * cos)` is exactly
        // `0.1 * speed * angle_to_dir(angle)`.
        self.v = dir * (0.1 * speed);
        self.flight = max_flight;
        self.score_penalty = -(PENALTY_FACTOR * speed) as i32;
        self.trail_color = player.color();
        self.trail.clear();
        self.trail.push(self.pos);
    }

    pub fn visible(&self) -> bool {
        self.pos.x >= 0.0 && self.pos.x <= SCREEN_W && self.pos.y >= 0.0 && self.pos.y <= SCREEN_H
    }

    fn in_range(&self) -> bool {
        // Pygame: pygame.Rect(-800, -600, 2400, 1800).collidepoint(self.pos)
        self.pos.x >= -SCREEN_W
            && self.pos.x <= 2.0 * SCREEN_W
            && self.pos.y >= -SCREEN_H
            && self.pos.y <= 2.0 * SCREEN_H
    }

    /// One per-tick step. `bounce` corresponds to `Settings.BOUNCE`.
    /// Returns the outcome for this tick.
    pub fn tick(&mut self, bodies: &[Body], bounce: bool) -> TickResult {
        self.flight -= 1;
        self.last_pos = self.pos;

        // Apply gravity from every body. Pygame iterates per-body and
        // mutates v immediately (particle.py:78-95) - order matters when
        // there are multiple bodies, so preserve it.
        for b in bodies {
            let delta = self.pos - b.pos;
            let d_sq = delta.length_squared();
            // Avoid division by zero: pygame catches ZeroDivisionError and
            // assigns a huge acceleration to remove the particle.
            let a = if d_sq < 1e-6 {
                vec2(10000.0, 10000.0)
            } else {
                let d_cubed = d_sq * d_sq.sqrt();
                vec2(G * b.mass * delta.x / d_cubed, G * b.mass * delta.y / d_cubed)
            };
            self.v -= a;
        }

        self.pos += self.v;

        if !self.in_range() {
            return TickResult::OutOfRange;
        }

        // Collision: planets use radius², blackholes use mass (yes, in
        // squared-pixel units - see particle.py:107-112).
        for b in bodies {
            let delta = self.pos - b.pos;
            let d_sq = delta.length_squared();
            match b.kind {
                BodyKind::Blackhole => {
                    if d_sq <= b.mass {
                        self.pos = b.pos;
                        self.trail.push(self.pos);
                        return TickResult::HitBlackhole { impact: b.pos };
                    }
                }
                BodyKind::Planet => {
                    if d_sq <= b.radius * b.radius {
                        let impact = get_intersect(b.pos, b.radius, self.last_pos, self.pos);
                        self.pos = impact;
                        self.trail.push(self.pos);
                        return TickResult::HitPlanet { impact };
                    }
                }
            }
        }

        if bounce {
            self.apply_bounce();
        }

        self.trail.push(self.pos);

        if self.flight < 0 {
            TickResult::TimedOut
        } else {
            TickResult::InFlight
        }
    }

    /// Reflect off the four screen edges. Mirrors particle.py:119-135.
    fn apply_bounce(&mut self) {
        if self.pos.x > SCREEN_W - 1.0 {
            let dx = self.pos.x - self.last_pos.x;
            self.pos.x = SCREEN_W - 1.0;
            self.pos.y = self.last_pos.y
                + (self.pos.y - self.last_pos.y) * (SCREEN_W - 1.0 - self.last_pos.x) / dx;
            self.v.x = -self.v.x;
        }
        if self.pos.x < 0.0 {
            let dx = self.last_pos.x - self.pos.x;
            self.pos.y = self.last_pos.y
                + (self.pos.y - self.last_pos.y) * self.last_pos.x / dx;
            self.pos.x = 0.0;
            self.v.x = -self.v.x;
        }
        if self.pos.y > SCREEN_H - 1.0 {
            let dy = self.pos.y - self.last_pos.y;
            self.pos.x = self.last_pos.x
                + (self.pos.x - self.last_pos.x) * (SCREEN_H - 1.0 - self.last_pos.y) / dy;
            self.pos.y = SCREEN_H - 1.0;
            self.v.y = -self.v.y;
        }
        if self.pos.y < 0.0 {
            let dy = self.last_pos.y - self.pos.y;
            self.pos.x = self.last_pos.x
                + (self.pos.x - self.last_pos.x) * self.last_pos.y / dy;
            self.pos.y = 0.0;
            self.v.y = -self.v.y;
        }
    }

    /// Render the persistent trail with semi-transparent alpha.
    pub fn draw_trail(&self) {
        if self.trail.len() < 2 {
            return;
        }
        // Pygame applies set_alpha(125) on the trail surface ≈ 49% alpha.
        let mut color = self.trail_color;
        color.a = 0.49;
        for w in self.trail.windows(2) {
            draw_line(w[0].x, w[0].y, w[1].x, w[1].y, 1.0, color);
        }
    }
}

/// Port of `general.get_intersect`. Returns the intersection of segment
/// `(p1, p2)` with the circle `(center, r)`, slightly biased outward.
fn get_intersect(center: Vec2, r: f32, p1: Vec2, p2: Vec2) -> Vec2 {
    let d = p2 - p1;
    let pp = p1;
    let cc = center;
    let a = d.x * d.x + d.y * d.y;
    let b = 2.0 * (d.x * pp.x - d.x * cc.x + d.y * pp.y - d.y * cc.y);
    let c = -2.0 * cc.x * pp.x - 2.0 * cc.y * pp.y
        + pp.x * pp.x
        + pp.y * pp.y
        + cc.x * cc.x
        + cc.y * cc.y
        - r * r;
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return vec2(4000.0, 3000.0);
    }
    let mut alpha = (-b + disc.sqrt()) / (2.0 * a);
    if alpha > 1.0 {
        alpha = (-b - disc.sqrt()) / (2.0 * a);
    }
    alpha -= 0.05;
    p1 + d * alpha
}
