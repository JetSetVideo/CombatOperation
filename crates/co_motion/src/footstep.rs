//! Footfalls -> audible noise (MOTION2, wave 1b).
//!
//! `step()` records every foot plant in `MotionState::footfalls` (cleared each frame). The
//! client turns each one into `GameEvent::Noise { kind: Footstep | Landing }` with
//! [`step_loudness`] / [`landing_loudness`] — same loudness scale as `CaliberProps::loudness`
//! (gunshot ~1.0) and the AI hearing table (`co_ai::footstep_loudness`: sneak 0.04, walk 0.15,
//! run 0.30, sprint 0.42 on concrete, unloaded). Game-tuned numbers.
//!
//!   L_step = base(speed) x stance x (0.8 if sneaking) x (1 + 0.5 load) x material x kind
//!   base   = piecewise-linear over (0, top_sneak, top_walk, top_run, top_sprint)
//!            -> (0.02, 0.04, 0.15, 0.30, 0.42)
//!   stance = 1 stand, 0.8 crouch, 0.6 prone;  kind = 1 step, 0.5 idle shuffle, 0.6 crawl
//!   L_land = min(1, landing_speed / 8 x (1 + 0.6 load) x material)
use crate::gait::MotionParams;
use co_core::MaterialId;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FootfallKind {
    /// Gait step (heel/ball strike while walking/running).
    Step,
    /// Idle corrective step (turn in place, re-centering).
    Shuffle,
    /// Both feet hit the ground after being airborne.
    Landing,
    /// Prone crawl knee/elbow drag (half crawl cycle).
    Crawl,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footfall {
    /// 0 = left, 1 = right (Landing: 0).
    pub foot: usize,
    /// World-space contact point (ball of the foot, or root for Landing).
    pub pos: Vec3,
    /// Horizontal body speed (Step/Shuffle/Crawl) or vertical impact speed (Landing), m/s.
    pub speed: f32,
    pub kind: FootfallKind,
}

/// How loud a footfall on this surface is, relative to concrete (1.0).
pub fn material_factor(m: MaterialId) -> f32 {
    use MaterialId::*;
    match m {
        Steel | SheetMetal => 1.6,
        Wood | Plywood => 1.25,
        Glass => 1.35,
        Ice => 1.1,
        Concrete | ReinforcedConcrete | Brick | Plaster | Drywall => 1.0,
        Dirt => 0.75,
        Sand => 0.55,
        Fabric | Rubber | Flesh | Kevlar => 0.5,
        Bone => 0.9,
        // Splash: louder than any dry surface.
        Water => 1.8,
        Air => 0.0,
    }
}

fn lerp_pts(t: &[(f32, f32)], x: f32) -> f32 {
    if x <= t[0].0 {
        return t[0].1;
    }
    for w in t.windows(2) {
        if x <= w[1].0 {
            let u = (x - w[0].0) / (w[1].0 - w[0].0).max(1e-4);
            return w[0].1 + (w[1].1 - w[0].1) * u;
        }
    }
    t[t.len() - 1].1
}

/// Loudness of one gait footfall.
/// `crouch` / `prone` are the 0..1 stance blends, `sneak` the sneak flag.
pub fn step_loudness(prm: &MotionParams, speed: f32, sneak: bool, crouch: f32, prone: f32, m: MaterialId, kind: FootfallKind) -> f32 {
    let base = lerp_pts(&[(0.0, 0.02), (prm.top_sneak, 0.04), (prm.top_walk, 0.15), (prm.top_run, 0.30), (prm.top_sprint, 0.42)], speed);
    let stance = if prone > 0.5 {
        0.6
    } else {
        1.0 - 0.2 * crouch.clamp(0.0, 1.0)
    };
    let sneak_k = if sneak { 0.8 } else { 1.0 };
    let kind_k = match kind {
        FootfallKind::Step => 1.0,
        FootfallKind::Shuffle => 0.5,
        FootfallKind::Crawl => 0.6,
        FootfallKind::Landing => 1.0,
    };
    (base * stance * sneak_k * (1.0 + 0.5 * prm.load) * material_factor(m) * kind_k).clamp(0.0, 0.9)
}

/// Loudness of a landing (impact speed m/s).
pub fn landing_loudness(landing_speed: f32, load: f32, m: MaterialId) -> f32 {
    (landing_speed.max(0.0) / 8.0 * (1.0 + 0.6 * load) * material_factor(m)).min(1.0)
}

/// Short lowercase name for telemetry keys (`footsteps.<name>`).
pub fn material_name(m: MaterialId) -> &'static str {
    use MaterialId::*;
    match m {
        Air => "air",
        Wood => "wood",
        Plywood => "plywood",
        Drywall => "drywall",
        Plaster => "plaster",
        Brick => "brick",
        Concrete => "concrete",
        ReinforcedConcrete => "concrete",
        Steel => "metal",
        SheetMetal => "metal",
        Glass => "glass",
        Sand => "sand",
        Dirt => "dirt",
        Water => "water",
        Fabric => "fabric",
        Rubber => "rubber",
        Flesh => "flesh",
        Bone => "bone",
        Kevlar => "kevlar",
        Ice => "ice",
    }
}
