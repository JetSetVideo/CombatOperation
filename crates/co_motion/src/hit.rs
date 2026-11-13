//! Hit reactions: additive, decaying joint springs (character-local offsets).
//!
//! `apply_hit(part, dir, energy)` injects velocity into the springs of the joints near the
//! hit part (head snap, shoulder/torso twist, knee buckle). Each spring is a damped
//! oscillator x'' = -w^2 x - 2 z w x' (w = 15 rad/s, z = 0.45) so a hit flicks and settles in
//! ~0.5 s. Impulse speed = clamp(sqrt(E) * 0.025, 0, 1.6) m/s — game-tuned, not real physics.
use co_body::Joint;
use co_core::BodyPart;
use glam::Vec3;

pub const HIT_OMEGA: f32 = 15.0;
pub const HIT_ZETA: f32 = 0.45;
pub const MAX_OFFSET: f32 = 0.14;

#[derive(Clone, Debug, PartialEq)]
pub struct HitReactions {
    pub off: [Vec3; Joint::COUNT],
    pub vel: [Vec3; Joint::COUNT],
    /// Upper-body twist around the spine (radians) and its rate.
    pub twist: f32,
    pub twist_v: f32,
    /// Pending pelvis drop velocity (knee buckle), consumed by the pelvis spring.
    pub buckle_v: f32,
    /// 0..1 how staggered the body is (balance penalty), decays at 1.4/s.
    pub stagger: f32,
    /// Whole-body push (character-local, horizontal): the pelvis and everything above it is
    /// shoved along the shot while the planted feet stay locked (legs IK absorb it).
    /// Spring w = PUSH_OMEGA, zeta = PUSH_ZETA, |push| <= MAX_PUSH.
    pub push: Vec3,
    pub push_v: Vec3,
    /// MOTION3 flinch: 0..~1.3 critically damped envelope (peak FLINCH_OMEGA^-1 = 71 ms after the
    /// hit, ~94 % at 100 ms, gone by ~0.4 s) driving torso pitch/roll along the shot, weapon dip
    /// and a knee dip. `flinch_dir` = character-local horizontal shot direction of the last hit.
    pub flinch: f32,
    pub flinch_v: f32,
    pub flinch_dir: Vec3,
    /// Head snap (radians) along `snap_dir` (headshots 0.35-0.8 rad, body hits a small nod).
    pub snap: f32,
    pub snap_v: f32,
    pub snap_dir: Vec3,
    /// Catch step requested by a heavy hit (character-local offset, consumed by locomotion).
    pub step_req: Option<Vec3>,
    /// Seconds since the last hit (large = never).
    pub since_hit: f32,
}

/// MOTION4: 14 -> 9 rad/s (peak 111 ms, ~60 % left at 0.3 s): the reaction lasts long enough to be
/// seen in the main view (J18), still >= 0.3 within 100 ms (amp >= 0.4).
pub const FLINCH_OMEGA: f32 = 9.0;
pub const SNAP_OMEGA: f32 = 20.0;
/// Hit impulse speed (m/s) above which the body takes a catch step back.
pub const CATCH_STEP_V: f32 = 0.6;

pub const PUSH_OMEGA: f32 = 8.0;
pub const PUSH_ZETA: f32 = 0.55;
pub const MAX_PUSH: f32 = 0.16;
/// Push velocity per m/s of hit impulse speed (torso hit; other regions weighted).
pub const PUSH_GAIN: f32 = 1.0;

impl Default for HitReactions {
    fn default() -> Self {
        Self {
            off: [Vec3::ZERO; Joint::COUNT],
            vel: [Vec3::ZERO; Joint::COUNT],
            twist: 0.0,
            twist_v: 0.0,
            buckle_v: 0.0,
            stagger: 0.0,
            push: Vec3::ZERO,
            push_v: Vec3::ZERO,
            flinch: 0.0,
            flinch_v: 0.0,
            flinch_dir: Vec3::Z,
            snap: 0.0,
            snap_v: 0.0,
            snap_dir: Vec3::Z,
            step_req: None,
            since_hit: 1e3,
        }
    }
}

/// Joints that react to a hit on `part`, with weights.
pub fn reaction_set(part: BodyPart) -> &'static [(Joint, f32)] {
    use BodyPart as B;
    use Joint::*;
    match part {
        B::Head => &[(Head, 1.0), (HeadTop, 1.4), (Neck, 0.35), (Chest, 0.1)],
        B::Neck => &[(Head, 0.8), (HeadTop, 1.0), (Neck, 0.7), (Chest, 0.2)],
        B::Chest | B::Heart | B::UpperBack => {
            &[(Chest, 1.0), (SpineMid, 0.6), (Neck, 0.8), (Head, 0.7), (HeadTop, 0.7), (ClavicleL, 0.8), (ClavicleR, 0.8), (ShoulderL, 0.8), (ShoulderR, 0.8)]
        }
        B::Abdomen | B::MiddleBack | B::LowerBack => &[(SpineMid, 1.0), (SpineLower, 0.7), (Chest, 0.7), (Neck, 0.5), (Head, 0.4), (HeadTop, 0.4)],
        B::Hips | B::Groin | B::Buttocks => &[(Pelvis, 0.8), (SpineLower, 0.6), (HipL, 0.7), (HipR, 0.7)],
        B::ShoulderL | B::UpperArmL => &[(ShoulderL, 1.0), (ClavicleL, 0.6), (ElbowL, 1.1), (WristL, 0.8), (FingerTipL, 0.8), (Chest, 0.25)],
        B::ShoulderR | B::UpperArmR => &[(ShoulderR, 1.0), (ClavicleR, 0.6), (ElbowR, 1.1), (WristR, 0.8), (FingerTipR, 0.8), (Chest, 0.25)],
        B::ElbowL | B::LowerArmL | B::HandL | B::FingersL => &[(ElbowL, 0.8), (WristL, 1.2), (FingerTipL, 1.3)],
        B::ElbowR | B::LowerArmR | B::HandR | B::FingersR => &[(ElbowR, 0.8), (WristR, 1.2), (FingerTipR, 1.3)],
        B::UpperLegFrontL | B::UpperLegBackL | B::KneeL => &[(KneeL, 1.0), (HipL, 0.3)],
        B::UpperLegFrontR | B::UpperLegBackR | B::KneeR => &[(KneeR, 1.0), (HipR, 0.3)],
        B::LowerLegFrontL | B::LowerLegBackL | B::AnkleL | B::FootL | B::ToesL => &[(KneeL, 0.8), (AnkleL, 0.3)],
        B::LowerLegFrontR | B::LowerLegBackR | B::AnkleR | B::FootR | B::ToesR => &[(KneeR, 0.8), (AnkleR, 0.3)],
    }
}

pub fn impulse_speed(energy_j: f32) -> f32 {
    (energy_j.max(0.0).sqrt() * 0.025).min(1.6)
}

impl HitReactions {
    /// `dir_local`: projectile direction in character-local space (unit or zero).
    pub fn apply(&mut self, part: BodyPart, dir_local: Vec3, energy_j: f32) {
        let v = impulse_speed(energy_j);
        let d = dir_local.normalize_or_zero();
        for &(j, w) in reaction_set(part) {
            self.vel[j.index()] += d * v * w;
        }
        let region = part.region();
        // Torso/arm hits twist the upper body: lateral side of the hit x push direction.
        let lateral = match part.side() {
            co_core::body::Side::Left => -1.0,
            co_core::body::Side::Right => 1.0,
            _ => 0.0,
        };
        // Pushing a right-side part backward (+Z) turns the chest to the right (negative yaw).
        let twist_imp = -lateral * d.z * v * 1.6 + d.x * v * 0.4 * if region == co_core::BodyRegion::Head { 0.0 } else { 1.0 };
        self.twist_v += twist_imp;
        // Whole-body push along the horizontal shot direction.
        let push_w = match region {
            co_core::BodyRegion::Head => 0.5,
            co_core::BodyRegion::Arm => 0.4,
            co_core::BodyRegion::Leg => 0.5,
            co_core::BodyRegion::Pelvis => 0.9,
            _ => 1.0,
        };
        self.push_v += Vec3::new(d.x, 0.0, d.z) * v * PUSH_GAIN * push_w;
        // MOTION3 flinch envelope: every hit reads (>= 0.35), heavier rounds flinch harder.
        let dh = Vec3::new(d.x, 0.0, d.z).normalize_or(Vec3::Z);
        let region_w = match region {
            co_core::BodyRegion::Arm => 0.6,
            co_core::BodyRegion::Leg => 0.8,
            _ => 1.0,
        };
        let amp = (v / 1.0).clamp(0.42, 1.3) * region_w;
        self.flinch_v += crate::react::crit_kick(amp, FLINCH_OMEGA);
        self.flinch_dir = dh;
        // Head snap: headshots throw the head along the shot; body hits only nod it.
        let snap = match part {
            BodyPart::Head => 0.35 + 0.35 * (v / 1.0).min(1.3),
            BodyPart::Neck => 0.25 + 0.2 * (v / 1.0).min(1.3),
            _ => 0.10 * amp,
        };
        self.snap_v += crate::react::crit_kick(snap, SNAP_OMEGA);
        self.snap_dir = d.normalize_or(dh);
        if v >= CATCH_STEP_V && region != co_core::BodyRegion::Arm {
            self.step_req = Some(dh * (0.12 + 0.10 * (v / 1.6).min(1.0)));
        }
        self.since_hit = 0.0;
        match region {
            co_core::BodyRegion::Leg => {
                self.buckle_v -= v * 0.9;
                self.stagger = (self.stagger + v * 0.7).min(1.0);
            }
            co_core::BodyRegion::Pelvis => {
                self.buckle_v -= v * 0.5;
                self.stagger = (self.stagger + v * 0.5).min(1.0);
            }
            co_core::BodyRegion::Head => self.stagger = (self.stagger + v * 0.6).min(1.0),
            _ => self.stagger = (self.stagger + v * 0.35).min(1.0),
        }
    }

    pub fn step(&mut self, dt: f32) {
        let w2 = HIT_OMEGA * HIT_OMEGA;
        let c = 2.0 * HIT_ZETA * HIT_OMEGA;
        for i in 0..Joint::COUNT {
            let a = -self.off[i] * w2 - self.vel[i] * c;
            self.vel[i] += a * dt;
            self.off[i] += self.vel[i] * dt;
            let l = self.off[i].length();
            if l > MAX_OFFSET {
                self.off[i] *= MAX_OFFSET / l;
            }
        }
        let a = -self.twist * w2 * 0.6 - self.twist_v * c * 0.8;
        self.twist_v += a * dt;
        self.twist = (self.twist + self.twist_v * dt).clamp(-0.6, 0.6);
        self.stagger = (self.stagger - 1.4 * dt).max(0.0);
        let pw2 = PUSH_OMEGA * PUSH_OMEGA;
        let pc = 2.0 * PUSH_ZETA * PUSH_OMEGA;
        let a = -self.push * pw2 - self.push_v * pc;
        self.push_v += a * dt;
        self.push += self.push_v * dt;
        let l = self.push.length();
        if l > MAX_PUSH {
            self.push *= MAX_PUSH / l;
        }
        crate::react::crit_step(&mut self.flinch, &mut self.flinch_v, FLINCH_OMEGA, dt);
        crate::react::crit_step(&mut self.snap, &mut self.snap_v, SNAP_OMEGA, dt);
        self.flinch = self.flinch.clamp(0.0, 2.0);
        self.snap = self.snap.clamp(0.0, 1.0);
        self.since_hit = (self.since_hit + dt).min(1e3);
    }

    /// Total reaction magnitude (for telemetry/tests).
    pub fn magnitude(&self) -> f32 {
        self.off.iter().map(|o| o.length()).fold(0.0, f32::max) + self.twist.abs() * 0.2
    }
}
