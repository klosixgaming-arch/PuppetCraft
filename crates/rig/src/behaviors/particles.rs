use puppetcraft_geom::{SplitMix64, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EmitterMode {
    #[default]
    Cannon,
    Snowfall,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ParticleParams {
    pub mode: EmitterMode,
    pub spawn_per_sec: f32,
    pub speed: f32,
    pub spread_rad: f32,
    pub direction_rad: f32,
    pub gravity: f32,
    pub wind: f32,
    pub lifetime_secs: f32,
    pub max_particles: usize,
}

impl Default for ParticleParams {
    fn default() -> Self {
        Self {
            mode: EmitterMode::Cannon,
            spawn_per_sec: 20.0,
            speed: 180.0,
            spread_rad: 0.4,
            direction_rad: -std::f32::consts::FRAC_PI_2,
            gravity: 240.0,
            wind: 0.0,
            lifetime_secs: 2.0,
            max_particles: 256,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Particle {
    pub position: Vec2,
    pub velocity: Vec2,
    pub age: f32,
    pub lifetime: f32,
    pub alpha: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParticleSystem {
    pub particles: Vec<Particle>,
    rng: SplitMix64,
    spawn_accumulator: f32,
}

impl ParticleSystem {
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { particles: Vec::new(), rng: SplitMix64::new(seed), spawn_accumulator: 0.0 }
    }

    pub fn step(&mut self, origin: Vec2, dt: f32, emitting: bool, params: ParticleParams) {
        if !dt.is_finite() || dt <= 0.0 || !origin.x.is_finite() || !origin.y.is_finite() {
            return;
        }
        let dt = dt.min(0.1);
        let cap = params.max_particles.clamp(1, 2048);

        if emitting && params.spawn_per_sec.is_finite() && params.spawn_per_sec > 0.0 {
            self.spawn_accumulator += params.spawn_per_sec.min(500.0) * dt;
            let to_spawn = self.spawn_accumulator.floor() as usize;
            self.spawn_accumulator -= to_spawn as f32;
            for _ in 0..to_spawn {
                if self.particles.len() >= cap {
                    break;
                }
                let angle = match params.mode {
                    EmitterMode::Cannon => params.direction_rad + self.rng.next_f32_signed() * params.spread_rad * 0.5,
                    EmitterMode::Snowfall => std::f32::consts::FRAC_PI_2 + self.rng.next_f32_signed() * 0.25,
                };
                let speed = params.speed.max(0.0) * (0.7 + 0.6 * self.rng.next_f32_unit());
                let (sin, cos) = angle.sin_cos();
                let pos = match params.mode {
                    EmitterMode::Cannon => origin,
                    EmitterMode::Snowfall => origin + Vec2::new(self.rng.next_f32_signed() * 200.0, 0.0),
                };
                self.particles.push(Particle {
                    position: pos,
                    velocity: Vec2::new(cos * speed, sin * speed),
                    age: 0.0,
                    lifetime: params.lifetime_secs.clamp(0.1, 30.0),
                    alpha: 1.0,
                });
            }
        }

        for p in &mut self.particles {
            p.age += dt;
            p.velocity.x += params.wind * dt;
            p.velocity.y += params.gravity * dt;
            p.position = p.position + p.velocity.scale(dt);
            p.alpha = (1.0 - p.age / p.lifetime).clamp(0.0, 1.0);
        }
        self.particles.retain(|p| p.age < p.lifetime);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn particle_system_is_deterministic_and_capped() {
        let params = ParticleParams { max_particles: 32, spawn_per_sec: 100.0, ..ParticleParams::default() };
        let mut a = ParticleSystem::new(11);
        let mut b = ParticleSystem::new(11);
        for _ in 0..60 {
            a.step(Vec2::ZERO, 1.0 / 30.0, true, params);
            b.step(Vec2::ZERO, 1.0 / 30.0, true, params);
            assert!(a.particles.len() <= 32);
        }
        assert_eq!(a.particles, b.particles);
        assert!(!a.particles.is_empty());
    }
}
