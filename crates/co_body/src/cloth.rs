//! Verlet chains for secondary motion: coat tails, scarf, tie, ponytail and
//! hair strands. World-space simulation with a pinned root, gravity, damping,
//! bend stiffness toward a rest direction, length constraints and collision
//! against body capsules. Fixed internal sub-step => deterministic for a given
//! sequence of `step` calls; no allocation in `step`.
use co_core::Capsule;
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Internal fixed sub-step (seconds).
pub const CLOTH_DT: f32 = 1.0 / 120.0;
/// Hard cap on sub-steps per `step` call (a 100 ms hitch never spirals).
pub const MAX_SUBSTEPS: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainParams {
    /// Gravity multiplier (1 = 9.81 m/s^2 down; light fabric < 1).
    pub gravity: f32,
    /// Fraction of velocity removed per second (air drag), 0..~10.
    pub damping: f32,
    /// 0..1 per-60Hz-frame pull toward the rest direction (bend stiffness).
    pub stiffness: f32,
    /// Constraint solver iterations per sub-step.
    pub iterations: u32,
    /// Collision radius of each node (cloth thickness).
    pub node_radius: f32,
    /// Max node speed (m/s); keeps ragdoll impulses from exploding the chain.
    pub max_speed: f32,
}

impl ChainParams {
    pub const COAT: ChainParams = ChainParams { gravity: 1.0, damping: 2.5, stiffness: 0.10, iterations: 6, node_radius: 0.03, max_speed: 18.0 };
    pub const SCARF: ChainParams = ChainParams { gravity: 0.8, damping: 1.6, stiffness: 0.04, iterations: 6, node_radius: 0.02, max_speed: 18.0 };
    pub const TIE: ChainParams = ChainParams { gravity: 1.0, damping: 3.0, stiffness: 0.08, iterations: 5, node_radius: 0.012, max_speed: 15.0 };
    pub const PONYTAIL: ChainParams = ChainParams { gravity: 1.0, damping: 2.0, stiffness: 0.18, iterations: 5, node_radius: 0.025, max_speed: 18.0 };
    pub const HAIR: ChainParams = ChainParams { gravity: 0.9, damping: 2.2, stiffness: 0.30, iterations: 4, node_radius: 0.015, max_speed: 18.0 };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chain {
    pub pos: Vec<Vec3>,
    pub prev: Vec<Vec3>,
    /// Rest length of every segment.
    pub seg: f32,
    pub params: ChainParams,
    acc: f32,
}

impl Chain {
    /// `nodes` >= 2 nodes hanging from `anchor` along `dir`.
    pub fn new(anchor: Vec3, dir: Vec3, nodes: usize, seg: f32, params: ChainParams) -> Self {
        let n = nodes.max(2);
        let d = dir.normalize_or(Vec3::NEG_Y);
        let pos: Vec<Vec3> = (0..n).map(|i| anchor + d * seg * i as f32).collect();
        Self { prev: pos.clone(), pos, seg, params, acc: 0.0 }
    }

    pub fn len(&self) -> usize {
        self.pos.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pos.is_empty()
    }
    pub fn rest_length(&self) -> f32 {
        self.seg * (self.pos.len() - 1) as f32
    }

    /// Largest relative segment length error (0.01 = 1%).
    pub fn max_length_error(&self) -> f32 {
        self.pos.windows(2).map(|w| ((w[1] - w[0]).length() - self.seg).abs() / self.seg).fold(0.0, f32::max)
    }

    /// Re-hang the chain from `anchor` along `dir` with zero velocity.
    pub fn reset(&mut self, anchor: Vec3, dir: Vec3) {
        let d = dir.normalize_or(Vec3::NEG_Y);
        for i in 0..self.pos.len() {
            self.pos[i] = anchor + d * self.seg * i as f32;
            self.prev[i] = self.pos[i];
        }
        self.acc = 0.0;
    }

    /// Advance by `dt` seconds of real time (fixed sub-steps). The root follows
    /// `anchor`; `rest_dir` is the direction the chain hangs/points when still
    /// (world space, e.g. down the back for a coat tail). Returns sub-steps run.
    pub fn step(&mut self, dt: f32, anchor: Vec3, rest_dir: Vec3, colliders: &[Capsule]) -> u32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        if !anchor.is_finite() {
            return 0;
        }
        self.acc = (self.acc + dt).min(CLOTH_DT * MAX_SUBSTEPS as f32);
        let steps = ((self.acc / CLOTH_DT) as u32).min(MAX_SUBSTEPS);
        if steps == 0 {
            // Between sub-steps: carry the whole chain rigidly with the root
            // (keeps segment lengths exact; velocity is unchanged).
            let delta = anchor - self.pos[0];
            for i in 0..self.pos.len() {
                self.pos[i] += delta;
                self.prev[i] += delta;
            }
            return 0;
        }
        let start = self.pos[0];
        let rest = rest_dir.normalize_or(Vec3::NEG_Y);
        for k in 0..steps {
            // Interpolate the root across sub-steps so fast motion stays smooth.
            let t = (k + 1) as f32 / steps as f32;
            self.substep(start.lerp(anchor, t), rest, colliders);
        }
        self.acc -= steps as f32 * CLOTH_DT;
        if self.pos.iter().any(|p| !p.is_finite()) {
            self.reset(anchor, rest);
        }
        steps
    }

    fn substep(&mut self, anchor: Vec3, rest: Vec3, colliders: &[Capsule]) {
        let h = CLOTH_DT;
        let p = self.params;
        let keep = (1.0 - p.damping * h).clamp(0.0, 1.0);
        let vmax = p.max_speed * h;
        let g = co_core::GRAVITY * p.gravity * h * h;
        // Stiffness is specified per 60 Hz frame; convert to this sub-step.
        let k = 1.0 - (1.0 - p.stiffness.clamp(0.0, 0.999)).powf(h * 60.0);
        self.prev[0] = self.pos[0];
        self.pos[0] = anchor;
        let n = self.pos.len();
        // Integrate.
        for i in 1..n {
            let mut v = (self.pos[i] - self.prev[i]) * keep;
            let vl = v.length();
            if vl > vmax {
                v *= vmax / vl;
            }
            self.prev[i] = self.pos[i];
            self.pos[i] += v + g;
        }
        // Bend stiffness: pull each node toward parent + rest_dir * seg.
        if k > 0.0 {
            for i in 1..n {
                let target = self.pos[i - 1] + rest * self.seg;
                let cur = self.pos[i];
                self.pos[i] = cur + (target - cur) * k;
            }
        }
        // Constraints + collisions.
        for _ in 0..p.iterations.max(1) {
            for i in 0..n - 1 {
                let d = self.pos[i + 1] - self.pos[i];
                let l = d.length();
                if l < 1e-9 {
                    let base = self.pos[i];
                    self.pos[i + 1] = base + rest * self.seg;
                    continue;
                }
                let err = (l - self.seg) / l;
                if i == 0 {
                    self.pos[1] -= d * err;
                } else {
                    self.pos[i] += d * (0.5 * err);
                    self.pos[i + 1] -= d * (0.5 * err);
                }
            }
            for i in 1..n {
                self.pos[i] = push_out(self.pos[i], p.node_radius, colliders);
            }
        }
        // Exact length: follow-the-leader projection from the root.
        for i in 1..n {
            let d = self.pos[i] - self.pos[i - 1];
            self.pos[i] = self.pos[i - 1] + d.normalize_or(rest) * self.seg;
        }
    }
}

/// Push point `p` (with radius `r`) out of every capsule it overlaps.
pub fn push_out(mut p: Vec3, r: f32, colliders: &[Capsule]) -> Vec3 {
    for c in colliders {
        let q = c.closest_on_segment(p);
        let d = p - q;
        let min = c.radius + r;
        let l2 = d.length_squared();
        if l2 < min * min {
            let l = l2.sqrt();
            let n = if l > 1e-6 {
                d / l
            } else {
                // Exactly on the axis: push perpendicular to the capsule.
                (c.b - c.a).normalize_or(Vec3::Y).any_orthonormal_vector()
            };
            p = q + n * min;
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn torso() -> Vec<Capsule> {
        vec![Capsule::new(Vec3::new(0.0, 1.0, 0.0), Vec3::new(0.0, 1.5, 0.0), 0.16), Capsule::new(Vec3::new(-0.1, 0.9, 0.0), Vec3::new(0.1, 0.9, 0.0), 0.14)]
    }

    /// Anchor runs around a 4 m circle at ~6 m/s, bobs, and stops/starts.
    fn anchor_at(t: f32) -> (Vec3, Vec3) {
        let w = 1.5;
        let base = Vec3::new((t * w).cos() * 4.0, 0.0, (t * w).sin() * 4.0);
        let bob = Vec3::Y * ((t * 11.0).sin() * 0.04);
        let fwd = Vec3::new(-(t * w).sin(), 0.0, (t * w).cos());
        (base + bob, fwd)
    }

    fn run(params: ChainParams, frames: usize, dt_of: impl Fn(usize) -> f32) -> (Chain, f32) {
        let (a0, f0) = anchor_at(0.0);
        let mut c = Chain::new(a0 + Vec3::new(0.0, 1.45, 0.0) - f0 * 0.17, Vec3::NEG_Y, 8, 0.09, params);
        let mut worst = 0.0f32;
        let mut t = 0.0;
        let mut cols = torso();
        for f in 0..frames {
            let dt = dt_of(f);
            t += dt;
            let (base, fwd) = anchor_at(t);
            // Body capsules follow the runner; anchor on the upper back.
            let tor = torso();
            for (dst, src) in cols.iter_mut().zip(&tor) {
                *dst = Capsule::new(src.a + base, src.b + base, src.radius);
            }
            c.step(dt, base + Vec3::new(0.0, 1.45, 0.0) - fwd * 0.17, Vec3::NEG_Y - fwd * 0.3, &cols);
            assert!(c.pos.iter().all(|p| p.is_finite()), "NaN at frame {f}");
            worst = worst.max(c.max_length_error());
        }
        (c, worst)
    }

    #[test]
    fn keeps_length_and_finite_for_10s() {
        for params in [ChainParams::COAT, ChainParams::SCARF, ChainParams::TIE, ChainParams::PONYTAIL, ChainParams::HAIR] {
            // 60 Hz, then a jittery frame-time mix with 100 ms hitches.
            let (c, worst) = run(params, 600, |_| 1.0 / 60.0);
            assert!(worst < 0.02, "{params:?} worst {worst}");
            assert!(c.pos.iter().all(|p| p.length() < 20.0));
            let (_, worst2) = run(params, 600, |f| [0.007, 0.016, 0.033, 0.1, 0.011][f % 5]);
            assert!(worst2 < 0.02, "jitter {params:?} worst {worst2}");
        }
    }

    #[test]
    fn hangs_under_gravity() {
        let mut c = Chain::new(Vec3::new(0.0, 2.0, 0.0), Vec3::X, 6, 0.1, ChainParams { stiffness: 0.0, ..ChainParams::SCARF });
        for _ in 0..300 {
            c.step(1.0 / 60.0, Vec3::new(0.0, 2.0, 0.0), Vec3::NEG_Y, &[]);
        }
        let tip = *c.pos.last().unwrap();
        assert!(tip.y < 2.0 - 0.95 * c.rest_length(), "tip {tip}");
        assert!(tip.x.abs() < 0.05);
    }

    #[test]
    fn stiffness_holds_rest_direction() {
        let mut soft = Chain::new(Vec3::ZERO, Vec3::NEG_Z, 6, 0.05, ChainParams { stiffness: 0.0, ..ChainParams::HAIR });
        let mut stiff = Chain::new(Vec3::ZERO, Vec3::NEG_Z, 6, 0.05, ChainParams { stiffness: 0.6, ..ChainParams::HAIR });
        for _ in 0..240 {
            soft.step(1.0 / 60.0, Vec3::ZERO, Vec3::NEG_Z, &[]);
            stiff.step(1.0 / 60.0, Vec3::ZERO, Vec3::NEG_Z, &[]);
        }
        let sy = soft.pos.last().unwrap().y;
        let ty = stiff.pos.last().unwrap().y;
        assert!(ty > sy + 0.1, "stiff {ty} soft {sy}");
    }

    #[test]
    fn collides_with_body() {
        // Drape over a horizontal capsule (a shoulder/bar).
        let bar = [Capsule::new(Vec3::new(-0.5, 1.0, 0.0), Vec3::new(0.5, 1.0, 0.0), 0.1)];
        let mut c = Chain::new(Vec3::new(0.0, 1.13, -0.05), Vec3::Z, 10, 0.05, ChainParams { stiffness: 0.0, ..ChainParams::SCARF });
        for _ in 0..240 {
            c.step(1.0 / 60.0, Vec3::new(0.0, 1.13, -0.05), Vec3::NEG_Y, &bar);
        }
        for p in &c.pos {
            let d = (*p - bar[0].closest_on_segment(*p)).length();
            assert!(d > bar[0].radius * 0.9, "node inside bar: d {d}");
        }
        assert!(c.max_length_error() < 0.02);
    }

    #[test]
    fn deterministic() {
        let (a, _) = run(ChainParams::COAT, 300, |f| [0.016, 0.02, 0.012][f % 3]);
        let (b, _) = run(ChainParams::COAT, 300, |f| [0.016, 0.02, 0.012][f % 3]);
        assert_eq!(a.pos, b.pos);
    }

    #[test]
    fn survives_teleport_and_bad_input() {
        let mut c = Chain::new(Vec3::ZERO, Vec3::NEG_Y, 5, 0.1, ChainParams::PONYTAIL);
        c.step(1.0 / 60.0, Vec3::new(500.0, 0.0, 0.0), Vec3::NEG_Y, &[]);
        c.step(f32::NAN, Vec3::ZERO, Vec3::NEG_Y, &[]);
        c.step(1.0 / 60.0, Vec3::splat(f32::NAN), Vec3::NEG_Y, &[]);
        for _ in 0..60 {
            c.step(1.0 / 60.0, Vec3::new(500.0, 0.0, 0.0), Vec3::NEG_Y, &[]);
        }
        assert!(c.pos.iter().all(|p| p.is_finite()));
        assert!(c.max_length_error() < 0.02);
    }
}
