//! Procedural locomotion: gait cycle, world-locked foot planting, swing arcs, two-bone leg
//! IK, pelvis spring (takeoff crouch / landing compression), aim-driven upper body, prone
//! crawl, hit-reaction offsets. One call to [`step`] per frame per actor.
use crate::footstep::{Footfall, FootfallKind};
use crate::gait::*;
use crate::hit::HitReactions;
use crate::ik::two_bone;
use crate::skeleton::Skeleton;
use co_body::{Joint, Pose, Proportions};
use co_core::BodyPart;
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Everything the body needs to know this frame. World space, +Y up, yaw 0 faces -Z.
pub struct MotionInput<'a> {
    /// Root (feet level, between the feet) world position.
    pub position: Vec3,
    pub velocity: Vec3,
    pub grounded: bool,
    pub stance: Stance,
    pub gait: Gait,
    pub body_yaw: f32,
    pub aim_yaw: f32,
    pub aim_pitch: f32,
    /// 0..1 aim-down-sights blend (weapon raised to the eye line).
    pub ads: f32,
    /// -1 left .. +1 right.
    pub lean: f32,
    /// 0..1 takeoff wind-up (pre-jump crouch).
    pub jump_charge: f32,
    pub loadout_mass: f32,
    pub loadout_bulk: f32,
    /// Impact speed of the last landing, m/s (read on the landing frame).
    pub landing_speed: f32,
    /// Ground height under (x, z).
    pub ground: &'a dyn Fn(f32, f32) -> f32,
    /// Wave-1b inputs (loadout multipliers, limp, weapon grip). `Default` = wave-1 behaviour.
    pub extra: MotionExtra,
}

/// Weapon in the hands (from the client's `WeaponGrip`, GEAR lane). Distances in metres
/// along the bore from the butt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GripInput {
    /// In the hands (false while holstering / slung mid-switch).
    pub held: bool,
    pub two_handed: bool,
    pub length_m: f32,
    pub grip_from_butt: f32,
    pub foregrip_from_butt: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionExtra {
    /// COMBAT's loadout multipliers (0 = unset).
    pub mults: LoadMults,
    /// Leg-injury speed multiplier (1 healthy .. 0.55 badly hurt; 0 = unset = 1).
    pub limp: f32,
    /// None = no `WeaponGrip` on the actor -> wave-1 arm pose (low-ready rifle hold).
    pub grip: Option<GripInput>,
    /// MOTION3: non-player character (bots): idle look-around + fuller weight shift.
    pub npc: bool,
    /// MOTION7: rank of a guard (raise and hold of the challenge: speed is the driver's, tremor and beats are ours).
    pub rank: co_core::Rank,
    /// MOTION7 switch (`CO_W6_OFF=B1A`): the wave-5 spine twist without a girdle limit.
    pub old_twist: bool,
    /// MOTION7 row B1: knees, ankles, heel strike, slopes and landings by the joint table (false = wave-5 legs).
    pub joints: bool,
    /// MOTION7 row B2: seconds since a dodge roll began (`roll.rs`), None = no roll.
    pub roll: Option<f32>,
    /// MOTION7 row E5: stunned on his feet.
    pub stun: Option<crate::stun::StunIn>,
    /// Wave 8 A2: arms at a run by the weapon (`interact::carry`). false = wave 6.
    pub carry8: bool,
    /// Weight of the weapon in the hands, kg (0 = not known: not heavy).
    pub gun_kg: f32,
    /// A knife or nothing in the hands, whatever `grip` says.
    pub free_hands: bool,
    /// Wave 8 A1: what a hand works on.
    pub work: Option<crate::interact::WorkIn>,
    /// Gate 8.2: the last shot of a gun whose pump or bolt the support hand works.
    pub cycle: Option<crate::cycle::CycleIn>,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct FootState {
    pub planted: bool,
    /// World-space ball-of-foot sole point. LOCKED while planted.
    pub ball: Vec3,
    pub yaw: f32,
    /// Ground slope pitch under the foot (toe up = +).
    pub pitch: f32,
    /// Heel rise around the ball (radians).
    pub heel_up: f32,
    /// Toe bend down relative to the ground plane (radians).
    pub toe_down: f32,
    pub from: Vec3,
    pub from_yaw: f32,
    pub from_heel: f32,
    pub from_pitch: f32,
    pub progress: f32,
    /// 0..1 how much this foot constrains the pelvis (planted = 1).
    pub weight: f32,
    /// MOTION7: foot pitch to the ground at the last contact (rad, toe up = +: heel strike), height of the ball when flat,
    /// roll about the foot axis on a cross slope (rad, + = right edge up), seconds since the plant.
    pub strike: f32,
    pub base_y: f32,
    pub roll: f32,
    pub down_t: f32,
    /// MOTION7: how far the gait clock was into the swing when this foot left the ground (landing out of a run).
    pub prog0: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MotionState {
    pub props: Proportions,
    pub skel: Skeleton,
    pub params: MotionParams,
    pub phase: f32,
    pub moving: bool,
    pub feet: [FootState; 2],
    /// Pelvis spring displacement from its rest height (negative = compressed) and rate.
    pub pel_x: f32,
    pub pel_v: f32,
    /// Kinematic take-off dip (metres, <= 0) while `jump_charge` rises.
    pub dip: f32,
    pub crouch: f32,
    pub prone: f32,
    pub sneak: f32,
    pub sprint: f32,
    pub lean: f32,
    pub air_time: f32,
    /// MOTION7 (B1): landing under way (seconds since contact, impact m/s), and the smoothed slope along his way, rad.
    pub land: Option<(f32, f32)>,
    /// MOTION7: where the guard's gun stands off its plain place now, where it should (chest frame), frames to the next fit.
    pub fit_off: Vec3,
    pub fit_goal: Vec3,
    pub fit_wait: u8,
    pub hill: f32,
    pub was_grounded: bool,
    pub last_root: Vec3,
    pub last_yaw: f32,
    pub crawl_phase: f32,
    pub hits: HitReactions,
    pub initialized: bool,
    /// Outputs (read after `step`).
    pub foot_contact: f32,
    pub balance: f32,
    pub mode: GaitMode,
    pub pelvis_world: Vec3,
    /// Lowest (sole joint height - ground height) this frame, metres (negative = sunk).
    pub ground_clearance_min: f32,
    pub landing_speed: f32,
    /// Foot plants this frame (cleared at the start of every `step`). See `footstep.rs`.
    pub footfalls: Vec<Footfall>,
    /// Injured leg (0 = left, 1 = right): the last leg hit, right by default.
    pub limp_side: usize,
    /// 0..1 smoothed limp severity (from `MotionExtra::limp`).
    pub limp_sev: f32,
    /// 0..1 smoothed "weapon in the hands" blend (WeaponGrip.held).
    pub hold: f32,
    /// MOTION3: per-shot body recoil spring (see `react.rs`).
    pub recoil: crate::react::Recoil,
    /// Seconds since this actor last fired, and the 0..1 "shouldered / at the eye line" blend
    /// it drives (firing from the hip still shoulders the weapon).
    pub since_shot: f32,
    pub shoulder: f32,
    /// Weight-shifted idle clock, 0..1 blend and per-actor seed in [0, 1).
    pub idle_t: f32,
    pub idle_w: f32,
    pub idle_seed: f32,
    /// Current weight side (-1 left .. +1 right) of the idle (telemetry / tests).
    pub idle_side: f32,
    /// Catch step after a heavy hit: foot index, character-local offset and seconds left.
    pub catch_foot: usize,
    pub catch_off: Vec3,
    pub catch_t: f32,
    /// Outputs: pose-level aim blend (max(ads, shoulder) minus flinch) and the bore direction
    /// (character-local) used this frame.
    pub pose_ads: f32,
    pub bore: Vec3,
    /// Eye point (character-local) this frame.
    pub eye: Vec3,
    /// MOTION4: weapon clearance push out of the body capsules this frame (m, character-local).
    pub gun_push: Vec3,
    /// MOTION4: last `MotionExtra::npc` seen (bots stagger a half step on every body hit).
    pub npc: bool,
    /// MOTION4: flinch envelope with a slow release for bots (what the pose shows).
    pub react_hold: f32,
    /// MOTION4: body hits taken (bots alternate the shoulder spin of centre-line hits).
    pub hit_count: u32,
    /// MOTION4: GEAR's model of the weapon in the hands (set with [`MotionState::set_gun`]) and its
    /// weapon-local sample points: the clearance then tests the real stock/receiver/magazine.
    pub gun: Option<co_body::gear::GunSpec>,
    pub gun_pts: Vec<Vec3>,
    /// MOTION6: action clocks (reload / swap / pickup / kick), set by the client before `step`.
    pub action: crate::action::Driver,
    /// MOTION6: cues crossed this step with their character-local point (cleared every step).
    pub action_cues: Vec<(crate::action::Cue, Vec3)>,
    /// MOTION6: this step's action outputs (telemetry / tests).
    pub action_out: ActionOut,
    /// MOTION6: GEAR model's magazine: (centre offset from the firing palm in the bore frame x right /
    /// y up / z forward, half height), None = class defaults.
    pub mag_part: Option<(Vec3, f32)>,
    /// MOTION6: last support-palm override (smooths the jump when an action changes segment).
    pub l_prev: Option<Vec3>,
    /// MOTION7: raise and hold (bots), girdle yaw drawn this frame and the part of the aim it could not follow (rad).
    pub raise: crate::raise::Raise,
    pub girdle: f32,
    pub girdle_over: f32,
    /// MOTION7: pelvis yaw on the planted feet (rad, + = left): the hips give up to 25 deg when the spine is at its limit.
    pub pel_yaw: f32,
    /// MOTION7 output: limb rolls for the rig (`PoseTwistC`).
    pub twist: co_body::PoseTwist,
    /// MOTION7: smoothed ground slope (forward, right), rad, and the last contact kind (1 heel, 2 flat, 3 forefoot).
    pub slope: [f32; 2],
    pub contact_kind: u8,
    /// MOTION7: roll clock of the last step (noise and planting on its edges).
    pub roll_t: Option<f32>,
    /// MOTION7: the stunned man's support wrist last step: it never travels faster than [`crate::stun::HAND_M_S`].
    pub stun_wrist: Option<Vec3>,
    /// Wave 8 A2, A1: arms at a run; the thing a hand works on, and what came of it this step.
    pub carry: crate::interact::carry::CarryState,
    pub work: Option<crate::interact::WorkState>,
    pub work_out: WorkOut,
    /// Gate 8.2: pump or turn-bolt of the gun in the hands, and the support hand on its way.
    pub worked: Option<crate::cycle::Worked>,
    pub cycle: crate::cycle::CycleState,
}

/// Wave 8 A1 output of one step (character-local).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WorkOut {
    /// 0..1: how far the act has the hand.
    pub reach: f32,
    pub left: bool,
    /// The point asked for this step, and the fingertip (Flip) or palm that went there.
    pub want: Vec3,
    pub hand: Vec3,
    /// Where the palms look, character-local (left, right), and how much the act decides it.
    pub palm: [Vec3; 2],
    pub palm_w: [f32; 2],
    /// Metres the body could not make up, and 0..1 how hard it tried.
    pub miss: f32,
    pub effort: f32,
}

/// MOTION6 action outputs of one step (character-local points).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ActionOut {
    /// An action drives the support hand this step.
    pub left_active: bool,
    /// Support palm target and the palm the arm IK reached.
    pub left_target: Vec3,
    pub left_palm: Vec3,
    /// The key-frame target before smoothing (the work point itself: well, slide, port, pouch).
    pub left_key: Vec3,
    /// Firing palm (on the grip) and the magazine well point.
    pub right_palm: Vec3,
    pub mag_well: Vec3,
    /// Kick: ankle / ball of the kicking foot.
    pub kick_ankle: Vec3,
    pub kick_ball: Vec3,
    pub props: crate::action::PropState,
    pub hold_w: f32,
}

impl MotionState {
    pub fn new(props: Proportions) -> Self {
        let skel = Skeleton::new(&props);
        Self {
            props,
            skel,
            params: MotionParams::from_skeleton(&skel, 0.0, 0.0),
            phase: 0.0,
            moving: false,
            feet: [FootState::default(); 2],
            pel_x: 0.0,
            pel_v: 0.0,
            dip: 0.0,
            crouch: 0.0,
            prone: 0.0,
            sneak: 0.0,
            sprint: 0.0,
            lean: 0.0,
            air_time: 0.0,
            land: None,
            fit_off: Vec3::ZERO,
            fit_goal: Vec3::ZERO,
            fit_wait: 0,
            hill: 0.0,
            was_grounded: true,
            last_root: Vec3::ZERO,
            last_yaw: 0.0,
            crawl_phase: 0.0,
            hits: HitReactions::default(),
            initialized: false,
            foot_contact: 1.0,
            balance: 1.0,
            mode: GaitMode::Idle,
            pelvis_world: Vec3::ZERO,
            ground_clearance_min: 0.0,
            landing_speed: 0.0,
            footfalls: Vec::with_capacity(4),
            limp_side: 1,
            limp_sev: 0.0,
            hold: 1.0,
            recoil: crate::react::Recoil::default(),
            since_shot: 1e3,
            shoulder: 0.0,
            idle_t: 0.0,
            idle_w: 0.0,
            idle_seed: 0.0,
            idle_side: 0.0,
            catch_foot: 0,
            catch_off: Vec3::ZERO,
            catch_t: 0.0,
            pose_ads: 0.0,
            bore: Vec3::NEG_Z,
            eye: Vec3::ZERO,
            gun_push: Vec3::ZERO,
            npc: false,
            react_hold: 0.0,
            hit_count: 0,
            gun: None,
            gun_pts: Vec::new(),
            action: crate::action::Driver::default(),
            action_cues: Vec::with_capacity(4),
            action_out: ActionOut::default(),
            mag_part: None,
            l_prev: None,
            raise: crate::raise::Raise::default(),
            girdle: 0.0,
            girdle_over: 0.0,
            pel_yaw: 0.0,
            twist: co_body::PoseTwist::default(),
            slope: [0.0; 2],
            contact_kind: 2,
            roll_t: None,
            stun_wrist: None,
            carry: crate::interact::carry::CarryState::default(),
            work: None,
            work_out: WorkOut::default(),
            worked: None,
            cycle: Default::default(),
        }
    }

    /// MOTION4: the weapon model in the hands (None = unknown: a simplified stock is used).
    /// Cheap when unchanged (compares family + length).
    pub fn set_gun(&mut self, spec: Option<&co_body::gear::GunSpec>) {
        let same = match (&self.gun, spec) {
            (Some(a), Some(b)) => a.family == b.family && a.length == b.length && a.parts.len() == b.parts.len(),
            (None, None) => true,
            _ => false,
        };
        if !same {
            self.gun = spec.cloned();
            self.worked = spec.and_then(crate::cycle::Worked::of);
            self.gun_pts = spec.map(crate::fit::spec_points).unwrap_or_default();
            // MOTION6: the magazine part relative to the firing palm (bore frame), for the reload hands.
            self.mag_part = spec.and_then(|sp| {
                let m = sp.parts.iter().find(|p| p.tag == co_body::gear::PartTag::Magazine)?;
                let c = m.center;
                Some((Vec3::new(c.x, c.y + sp.grip_drop, -c.z - sp.grip_from_butt), m.size.y * 0.5))
            });
        }
    }

    /// MOTION3: this actor fired one shot carrying `momentum` N s (`react::shot_momentum`):
    /// body recoil kick + the weapon comes up to the shoulder / eye line for `SHOULDER_HOLD` s.
    pub fn apply_shot(&mut self, momentum: f32) {
        self.recoil.kick(momentum);
        self.since_shot = 0.0;
    }

    /// Hit reaction: `dir` is the WORLD projectile direction, `energy_j` delivered energy.
    pub fn apply_hit(&mut self, part: BodyPart, dir: Vec3, energy_j: f32) {
        let local = Quat::from_rotation_y(-self.last_yaw) * dir;
        self.hits.apply(part, local, energy_j);
        // MOTION4 (J18 "hit reactions only in the insets"): a bot hit in the body or legs staggers
        // a half step along the shot even for a light pistol round (players keep the heavy-hit rule).
        if self.npc && self.hits.step_req.is_none() && part.region() != co_core::BodyRegion::Arm {
            self.hits.step_req = Some(self.hits.flinch_dir * 0.13);
        }
        // A hit straight along the view axis (the shooter's own view) only tips the body away from
        // the camera: bots also spin the shoulders (side of the hit, else alternating) so the
        // reaction reads from the shooter's side too.
        if self.npc {
            self.hit_count = self.hit_count.wrapping_add(1);
            let side = match part.side() {
                co_core::body::Side::Left => -1.0,
                co_core::body::Side::Right => 1.0,
                _ => {
                    if local.x.abs() > 0.3 {
                        local.x.signum()
                    } else if self.hit_count % 2 == 0 {
                        1.0
                    } else {
                        -1.0
                    }
                }
            };
            self.hits.twist_v += side * 9.0;
        }
        if part.region() == co_core::BodyRegion::Leg {
            match part.side() {
                co_core::body::Side::Left => self.limp_side = 0,
                co_core::body::Side::Right => self.limp_side = 1,
                _ => {}
            }
        }
    }
}

pub fn basis(yaw: f32) -> (Vec3, Vec3) {
    let (s, c) = yaw.sin_cos();
    (Vec3::new(-s, 0.0, -c), Vec3::new(c, 0.0, -s))
}

pub fn ang_diff(a: f32, b: f32) -> f32 {
    let mut d = (a - b) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    d
}

fn smoothstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn smootherstep(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// Character-local pose -> world joints.
pub fn to_world(pose: &Pose, root: Vec3, yaw: f32) -> [Vec3; Joint::COUNT] {
    let q = Quat::from_rotation_y(yaw);
    pose.joints.map(|p| q * p + root)
}

/// (ankle, heel, ball, toe) of a foot, world space.
pub fn foot_points(sk: &Skeleton, f: &FootState) -> (Vec3, Vec3, Vec3, Vec3) {
    let (fw, rt) = basis(f.yaw);
    let fp = fw * f.pitch.cos() + Vec3::Y * f.pitch.sin();
    let up = rt.cross(fp);
    let q = Quat::from_axis_angle(rt, -f.heel_up);
    let heel = f.ball + q * (-fp * (sk.ball_fwd + sk.heel_back));
    let ankle = f.ball + q * (-fp * sk.ball_fwd + up * sk.ankle_h);
    let qt = Quat::from_axis_angle(rt, -f.toe_down);
    let toe = f.ball + qt * fp * sk.toe_len;
    (ankle, heel, f.ball, toe)
}

fn ground_deficit(sk: &Skeleton, f: &FootState, ground: &dyn Fn(f32, f32) -> f32) -> f32 {
    let (a, h, b, t) = foot_points(sk, f);
    let mut d: f32 = 0.0;
    for p in [h, b, t] {
        d = d.max(ground(p.x, p.z) + sk.sole_y * 0.8 - p.y);
    }
    d.max(ground(a.x, a.z) + sk.sole_y + 0.02 - a.y)
}

/// Ground height + slope pitch for a foot whose ball lands at `ball` (xz) with `yaw`.
fn plant_height(sk: &Skeleton, ground: &dyn Fn(f32, f32) -> f32, ball: Vec3, yaw: f32) -> (f32, f32) {
    let (fw, _) = basis(yaw);
    let back = sk.ball_fwd + sk.heel_back;
    let gb = ground(ball.x, ball.z);
    let hp = ball - fw * back;
    let tp = ball + fw * sk.toe_len;
    let gh = ground(hp.x, hp.z);
    let gt = ground(tp.x, tp.z);
    // On a slope heel, ball and toe lie on one line, on a step they do not.
    let line = gh + (gt - gh) * back / (back + sk.toe_len);
    let slope = sk.slopes && (gb - line).abs() < 0.02 && (gt - gh).abs() < 0.8 * (back + sk.toe_len);
    if slope {
        return (gb + sk.sole_y, ((gt - gh) / (back + sk.toe_len)).atan());
    }
    if (gh - gb).abs() > 0.1 || (gt - gb).abs() > 0.1 {
        // Step edge: stand flat on the highest point under the foot.
        (gb.max(gh).max(gt) + sk.sole_y, 0.0)
    } else {
        (gb + sk.sole_y, ((gt - gh) / (back + sk.toe_len)).atan().clamp(-0.4, 0.4))
    }
}

/// Roll of the sole on a cross slope, + = right edge up; an ankle gives 20 deg inward and 10 outward.
fn cross_roll(sk: &Skeleton, f: &FootState, side: f32, ground: &dyn Fn(f32, f32) -> f32) -> f32 {
    let r = basis(f.yaw).1 * (0.045 * sk.s);
    let c = ((ground(f.ball.x + r.x, f.ball.z + r.z) - ground(f.ball.x - r.x, f.ball.z - r.z)) / (0.09 * sk.s)).atan();
    if c.abs() > 0.6 {
        return 0.0; // the edge of a step
    }
    // Outer edge up = rolled out... of the left foot that is its left edge.
    let out = c * side;
    out.clamp(-0.175, 0.349) * side
}

/// Slope of a smooth floor along `d`, rad (0 on steps and edges).
fn slope_along(ground: &dyn Fn(f32, f32) -> f32, at: Vec3, d: Vec3) -> f32 {
    let g = |k: f32| ground(at.x + d.x * k, at.z + d.z * k);
    let (a, b, c, e, f) = (g(-0.3), g(-0.15), g(0.0), g(0.15), g(0.3));
    let dev = (a + f - 2.0 * c).abs().max((b + e - 2.0 * c).abs());
    if dev > 0.04 { 0.0 } else { ((f - a) / 0.6).atan() }
}

fn plant(sk: &Skeleton, f: &mut FootState, ground: &dyn Fn(f32, f32) -> f32) {
    let (y, pitch) = plant_height(sk, ground, f.ball, f.yaw);
    f.ball.y = y;
    f.pitch = pitch;
    f.heel_up = 0.0;
    f.toe_down = 0.0;
    f.planted = true;
    f.weight = 1.0;
    f.progress = 0.0;
    let d = ground_deficit(sk, f, ground);
    if d > 0.0 {
        f.ball.y += d;
    }
    (f.base_y, f.strike, f.down_t) = (f.ball.y, 0.0, 0.0);
}

/// MOTION7 (ANIM-2): foot pitch to the ground at contact, rad (toe up = +). Walk = heel first, run flat, sprint / sneak /
/// sideways / backward = ball first; on a step up the forefoot lands, down the ball reaches 22 deg.
fn contact_pitch(f: &FootState, vn: f32, sneak: bool, lat: f32, back: f32, other_y: f32) -> f32 {
    let rise = f.ball.y - other_y;
    if !f.planted && rise > 0.12 {
        return -0.06;
    }
    if !f.planted && rise < -0.12 {
        return -0.38;
    }
    if sneak {
        return -0.175;
    }
    let walk = 1.0 - smoothstep((vn - 0.8) / 0.35);
    let fast = smoothstep((vn - 1.7) / 0.5);
    let k = (1.0 - lat - 1.5 * back).clamp(0.0, 1.0);
    0.26 * walk * k - 0.14 * (1.0 - k) - 0.17 * fast * k
}

/// Planted foot rolling from its contact pitch to flat, `u` 0..1. The ball keeps its place in the plane.
fn settle_strike(sk: &Skeleton, f: &mut FootState, u: f32, ground: &dyn Fn(f32, f32) -> f32) {
    f.heel_up = -f.strike * (1.0 - smoothstep(u));
    f.toe_down = f.heel_up.min(0.0);
    f.ball.y = f.base_y;
    let d = ground_deficit(sk, f, ground);
    if d > 0.0 {
        f.ball.y += d;
    }
}

/// MOTION7: keep the ankle inside its limits by rolling the foot about the ball. A planted foot lifts its heel when the shin
/// leans too far; a swinging foot hangs from the shin and turns to its contact pitch `phi` before it lands.
#[allow(clippy::too_many_arguments)]
fn ankle_rule(sk: &Skeleton, f: &mut FootState, hip: Vec3, pole: Vec3, ground: &dyn Fn(f32, f32) -> f32, shaped: bool, moving: bool, phi: f32) {
    const UP: f32 = 24.0 * PI / 180.0;
    const DOWN: f32 = -46.0 * PI / 180.0;
    let start = f.heel_up;
    let y0 = f.ball.y;
    for _ in 0..10 {
        let (ankle_t, heel, ball, _) = foot_points(sk, f);
        let (knee, ankle) = two_bone(hip, ankle_t, sk.thigh, sk.shin, pole);
        let a = PI * 0.5 - (knee - ankle).angle_between(ball - heel);
        let mut want = f.heel_up;
        if !f.planted && shaped {
            let u = f.progress;
            let hang = a + f.heel_up + 0.05; // the foot at -3 deg to the shin
            want = start + (hang - start) * smoothstep(u / 0.35);
            if moving {
                want += (-phi - want) * smoothstep((u - 0.6) / 0.35);
            } else {
                want += (0.0 - want) * smoothstep((u - 0.5) / 0.5);
            }
        }
        if moving && shaped {
            // Push-off: the heel rises (and the knee gives) before the hip is asked to extend past its limit.
            let t = knee - hip;
            let ext = (-t.dot(Vec3::new(pole.x, 0.0, pole.z).normalize_or(Vec3::NEG_Z))).atan2(-t.y);
            want += (ext - 0.42).max(0.0) * 1.2;
        }
        // a = shin lean - heel_up (+ ground pitch): the limits as limits on heel_up.
        want = want.clamp(a + f.heel_up - UP, a + f.heel_up - DOWN);
        let step = want - f.heel_up;
        f.heel_up += step * 0.8;
        f.toe_down = if f.planted { f.heel_up.min(0.0) } else { f.heel_up };
        if !f.planted {
            f.ball.y = y0;
            let d = ground_deficit(sk, f, ground);
            if d > 0.0 {
                f.ball.y += d;
            }
        }
        if step.abs() < 0.002 {
            break;
        }
    }
}

/// A swinging foot never folds the knee past 130 deg: where a slope comes up under it, it swings a little behind. True = moved.
fn unfold(sk: &Skeleton, f: &mut FootState, hip: Vec3, behind: Vec3, ground: &dyn Fn(f32, f32) -> f32) -> bool {
    let need = sk.leg_at(130.0);
    let mut moved = false;
    for _ in 0..6 {
        let v = foot_points(sk, f).0 - hip;
        if v.length() >= need - 1e-3 {
            break;
        }
        moved = true;
        let flat = v.with_y(0.0);
        let want = (need * need - v.y * v.y).max(0.0).sqrt();
        f.ball += flat.normalize_or(behind) * (want - flat.length()).max(0.0);
        f.ball.y += ground_deficit(sk, f, ground).max(0.0);
    }
    moved
}

fn lift(f: &mut FootState) {
    f.planted = false;
    f.from = f.ball;
    f.from_yaw = f.yaw;
    f.from_heel = f.heel_up;
    f.from_pitch = f.pitch;
    f.progress = 0.0;
}

fn arc(from: Vec3, to: Vec3, u: f32, clear: f32, early: bool) -> Vec3 {
    // MOTION7: `early` leaves the ground faster, so the thigh is not left behind the hip after toe-off.
    let h = if early { 0.5 * (smoothstep(u) + u * (2.0 - u)) } else { smootherstep(u) };
    let apex = from.y.max(to.y) + clear;
    let c = 2.0 * apex - 0.5 * (from.y + to.y);
    let y = (1.0 - u) * (1.0 - u) * from.y + 2.0 * u * (1.0 - u) * c + u * u * to.y;
    Vec3::new(from.x + (to.x - from.x) * h, y, from.z + (to.z - from.z) * h)
}

fn swing_pose(f: &mut FootState, target_yaw: f32, target_pitch: f32) {
    let u = f.progress;
    f.yaw = f.from_yaw + ang_diff(target_yaw, f.from_yaw) * smoothstep(u);
    f.heel_up = f.from_heel * (1.0 - u) * (1.0 - u);
    f.toe_down = f.heel_up * (u / 0.25).min(1.0);
    f.pitch = f.from_pitch + (target_pitch - f.from_pitch) * smoothstep(u);
    f.weight = smoothstep((u - 0.7) / 0.3).max(1.0 - smoothstep(u / 0.15));
}

/// MOTION7: after two poses were mixed joint by joint, put knees and elbows back where their bones allow (the mixed knee
/// or elbow only says which way the limb bends).
pub fn bend_limbs(sk: &Skeleton, pose: &mut Pose) {
    use Joint::*;
    let up = pose.get(Neck) - pose.get(Pelvis);
    let fwd = up.cross(pose.get(HipR) - pose.get(HipL)).normalize_or(Vec3::NEG_Z);
    for (a, m, e, la, lb, fold) in [(HipL, KneeL, AnkleL, sk.thigh, sk.shin, 138f32), (HipR, KneeR, AnkleR, sk.thigh, sk.shin, 138.0), (ShoulderL, ElbowL, WristL, sk.upper_arm, sk.forearm, 142.0), (ShoulderR, ElbowR, WristR, sk.upper_arm, sk.forearm, 142.0)] {
        let (pa, pm, pe) = (pose.get(a), pose.get(m), pose.get(e));
        let dmin = (la * la + lb * lb - 2.0 * la * lb * (180.0 - fold).to_radians().cos()).sqrt();
        let v = pe - pa;
        let end = if v.length() < dmin { pa + v.normalize_or(-up.normalize_or(Vec3::Y)) * dmin } else { pe };
        let hint = pm - (pa + pe) * 0.5;
        let pole = hint.normalize_or_zero() + if m == KneeL || m == KneeR { fwd * 0.3 } else { Vec3::ZERO };
        let (mid, tip) = two_bone(pa, end, la, lb, pole);
        pose.set(m, mid);
        let moved = tip - pe;
        for j in match e {
            AnkleL => &[AnkleL, HeelL, BallL, ToeTipL][..],
            AnkleR => &[AnkleR, HeelR, BallR, ToeTipR],
            WristL => &[WristL, FingerTipL],
            _ => &[WristR, FingerTipR],
        } {
            pose.set(*j, pose.get(*j) + moved);
        }
    }
}

/// MOTION7: turn each foot about its ankle until the ankle angle is inside -46..24 deg.
pub fn limit_ankles(pose: &mut Pose) {
    use Joint::*;
    for (k, a, h, b, t) in [(KneeL, AnkleL, HeelL, BallL, ToeTipL), (KneeR, AnkleR, HeelR, BallR, ToeTipR)] {
        let (shin, foot) = (pose.get(k) - pose.get(a), pose.get(b) - pose.get(h));
        let ang = 90.0 - shin.angle_between(foot).to_degrees();
        let over = ang - ang.clamp(-46.0, 24.0);
        if over.abs() < 0.01 {
            continue;
        }
        // Toes away from the shin when the ankle is folded too far.
        let ax = shin.cross(foot).normalize_or(Vec3::X);
        let q = Quat::from_axis_angle(ax, over.to_radians());
        let pa = pose.get(a);
        for j in [h, b, t] {
            pose.set(j, pa + q * (pose.get(j) - pa));
        }
    }
}

/// Advance the body one frame and return the character-local pose.
pub fn step(st: &mut MotionState, inp: &MotionInput, dt: f32) -> Pose {
    let dt = dt.clamp(1e-4, 0.05);
    let mut sk = st.skel;
    sk.slopes = inp.extra.joints;
    let sk = sk;
    let s = sk.s;
    let prm = MotionParams::from_skeleton(&sk, inp.loadout_mass, inp.loadout_bulk).with_mults(inp.extra.mults);
    st.params = prm;
    st.footfalls.clear();
    // MOTION6: action clocks advance here (the client hands in the controller's copy rewound by the frame).
    st.action_cues.clear();
    let mut cues_now: Vec<crate::action::Cue> = Vec::new();
    st.action.advance(dt, &mut cues_now);
    let ap = st.action.sample();
    // Limp severity: limp multiplier 1.0 -> 0, 0.55 (badly hurt leg) -> 1.
    let limp_m = if inp.extra.limp > 0.0 { inp.extra.limp.clamp(0.3, 1.0) } else { 1.0 };
    let sev_t = ((1.0 - limp_m) / 0.45).clamp(0.0, 1.0);
    st.limp_sev += (sev_t - st.limp_sev) * (dt * 3.0).min(1.0);
    let ground = inp.ground;
    let root = inp.position;
    let yaw = inp.body_yaw;
    let (fwd, right) = basis(yaw);
    let hv = Vec3::new(inp.velocity.x, 0.0, inp.velocity.z);
    let speed = hv.length();
    let toe_out = |side: f32| -side * 0.06;
    let rest_ball = |side: f32| root + right * (side * sk.foot_half) + fwd * (sk.ball_fwd - 0.01 * s);

    if !st.initialized {
        st.initialized = true;
        st.last_root = root;
        st.last_yaw = yaw;
        st.was_grounded = inp.grounded;
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            let mut f = FootState { ball: rest_ball(side), yaw: yaw + toe_out(side), ..Default::default() };
            plant(&sk, &mut f, ground);
            st.feet[i] = f;
        }
    }

    // ---- smoothed stance blends --------------------------------------------------------
    let k6 = (dt * 6.0).min(1.0);
    st.crouch += ((inp.stance == Stance::Crouch) as i32 as f32 - st.crouch) * k6;
    st.prone += ((inp.stance == Stance::Prone) as i32 as f32 - st.prone) * (dt * 2.5).min(1.0);
    st.sneak += ((inp.gait == Gait::Sneak) as i32 as f32 - st.sneak) * k6;
    let sprinting = inp.gait == Gait::Sprint && speed > prm.top_run * 0.8;
    // MOTION4: out of a sprint faster (9/s): the support hand is back on the gun within ~0.3 s.
    st.sprint += (sprinting as i32 as f32 - st.sprint) * (dt * if sprinting { 5.0 } else { 9.0 }).min(1.0);
    st.lean += (inp.lean.clamp(-1.0, 1.0) - st.lean) * (dt * 8.0).min(1.0);
    let vn = prm.froude(speed);
    let sneak = st.sneak > 0.5;
    let gs = shape(vn, sneak, st.crouch);
    let rest_h = sk.stand_pelvis - 0.025 * s - st.crouch * 0.36 * sk.leg - st.sneak * 0.06 * sk.leg - 0.03 * vn.min(2.0) * s;
    // MOTION6 pickup squat (deeper than the crouch: the support hand reaches the floor) and kick dip.
    let kick_k = ap.kick.map_or(0.0, |k| k.chamber.max(k.extend));
    // MOTION7: a crouched walk rides 4 cm higher, or the swinging knee folds past 138 deg.
    let rest_h = rest_h + if inp.extra.joints { 0.05 * sk.leg * st.crouch * (speed / 0.8).min(1.0) } else { 0.0 };
    let rest_h = rest_h - PICK_SQUAT * sk.leg * ap.squat * (1.0 - st.crouch * 0.6) - 0.04 * sk.leg * kick_k;

    // ---- wave 8 A1: what the body adds so that a hand arrives ------------------------------
    let ilaw = crate::interact::InteractLaw::default();
    let armed = !inp.extra.free_hands && matches!(inp.extra.grip, Some(g) if g.held && g.length_m > 0.0) && !inp.extra.work.is_some_and(|w| w.both);
    let can_work = inp.grounded && st.prone < 0.3 && inp.extra.roll.is_none();
    crate::interact::WorkState::follow(&mut st.work, inp.extra.work.filter(|_| can_work), root, right, fwd, armed, dt);
    st.work_out = WorkOut::default();
    if let Some(w) = st.work.as_mut().filter(|w| w.inp.t01 < 0.08) {
        w.gun = st.gun_push;
    }
    let work = st.work.map(|w| {
        use crate::interact::Act;
        let q = Quat::from_rotation_y(-yaw);
        let (n, b) = (q * w.n, ilaw.beat(w.inp.act, w.inp.t01));
        let nr = n.cross(Vec3::Y).normalize_or(Vec3::X);
        let (side, at) = (if w.left { -1.0f32 } else { 1.0 }, q * (w.inp.at - root) - n * if w.inp.act == Act::Push { ilaw.skin_m } else { 0.0 });
        let on = |other: bool| at + if w.inp.act == Act::Crank { ilaw.on_wheel(b.turn, w.left, other, nr, Vec3::Y) * s } else { (nr * b.off.x + Vec3::Y * b.off.y + n * b.off.z) * s };
        // The palm from the point: a fingertip is the rest of the hand further on.
        let room = (at.with_y(0.0).length() + 0.8 * (0.95 * s - at.y).max(0.0)) / s;
        let of = |other: bool, p: Vec3| {
            let (d, look) = ilaw.hand(w.inp.act, n, nr, w.left != other, room);
            (p - d * if w.inp.act == Act::Flip { (1.0 - PALM_AT) * sk.hand } else { 0.0 }, d, look)
        };
        let main = of(false, on(false));
        let body = b.body * smoothstep(w.w);
        let stand = crate::interact::Stand { pelvis: rest_h + st.pel_x, lean: gs.lean + 0.35 * st.crouch + 0.1 * st.sneak };
        let second = w.inp.both.then(|| of(true, on(true)));
        let wrist = |x: (Vec3, Vec3, Vec3)| x.0 - x.1 * PALM_AT * sk.hand;
        // Both hands only where there are two places for them.
        let second = second.filter(|_| w.inp.act == Act::Crank);
        // The body is set for the contact and goes along with half of the stroke: planned on the moving hand it would twitch.
        let still = |other: bool| {
            let p = wrist(of(other, at + if other { ilaw.on_wheel(0.0, w.left, true, nr, Vec3::Y) * s } else { Vec3::ZERO }));
            p + (p - Vec3::Y * stand.pelvis).normalize_or(n) * w.short
        };
        let mut h = ilaw.help(&sk, stand, still(false), second.map(|_| still(true)), side, b.press * smoothstep(w.w));
        h.shift += n * (b.off.z * 0.5 * s);
        st.work_out = WorkOut { reach: b.reach * smoothstep(w.w), left: w.left, want: on(false), miss: h.miss, effort: h.effort, ..Default::default() };
        (w, b, body, h, main, second, n)
    });
    let work_w = work.map_or(0.0, |w| w.2);
    // The hand leaves the gun first, then the muzzle goes down.
    let work_gun = work.map_or(0.0, |w| smoothstep(w.1.reach * 1.25) * smoothstep(w.0.w));
    let rest_h = rest_h - work.map_or(0.0, |w| w.3.squat * w.2);
    let work_shift = work.map_or(Vec3::ZERO, |w| Quat::from_rotation_y(yaw) * w.3.shift * w.2);
    let work_step = |i: usize| work.map_or(Vec3::ZERO, |w| if (i == 0) == w.0.left { Quat::from_rotation_y(yaw) * w.3.step } else { Vec3::ZERO } * (w.2 > 0.02 && w.0.inp.t01 < 0.72) as u8 as f32);

    // ---- takeoff / landing / step-ups ---------------------------------------------------
    let landed = inp.grounded && !st.was_grounded;
    let took_off = !inp.grounded && st.was_grounded;
    if landed {
        st.landing_speed = inp.landing_speed.max(0.0);
        if inp.extra.joints {
            // The knees tell the weight (ANIM-3): the pelvis runs a curve, not the spring.
            st.land = (st.landing_speed > 0.8).then_some((0.0, st.landing_speed));
            (st.pel_x, st.pel_v) = (0.0, 0.0);
        } else {
            st.pel_v -= st.landing_speed * prm.absorb;
        }
        st.moving = false;
        for f in st.feet.iter_mut() {
            plant(&sk, f, ground);
        }
        st.footfalls.push(Footfall { foot: 0, pos: root, speed: st.landing_speed, kind: FootfallKind::Landing });
    }
    if took_off {
        st.air_time = 0.0;
        // The take-off crouch hands over to the spring: legs extend from the dip.
        st.pel_x += st.dip;
        st.pel_v += 1.5;
        st.dip = 0.0;
        for f in st.feet.iter_mut() {
            lift(f);
        }
    }
    if inp.grounded && st.was_grounded {
        let dy = root.y - st.last_root.y;
        if dy.abs() > 0.015 && dy.abs() < 0.7 {
            st.pel_x -= dy; // keep the pelvis continuous, the spring absorbs the step
        }
    }
    if !inp.grounded {
        st.air_time += dt;
    }

    // ---- pelvis spring (tension / elasticity) -------------------------------------------
    st.pel_v += st.hits.buckle_v;
    st.hits.buckle_v = 0.0;
    st.hits.step(dt);
    // MOTION3: recoil spring + "shouldered while firing" blend (fast up, slow down).
    let stun = inp.extra.stun.map(|i| crate::stun::sample(&i, dt)).unwrap_or_default();
    if let Some(off) = stun.step {
        st.hits.step_req = Some(off);
    }
    st.recoil.step(dt);
    st.since_shot = (st.since_shot + dt).min(1e3);
    let fire_t = (st.since_shot < crate::react::SHOULDER_HOLD) as i32 as f32;
    st.shoulder += (fire_t - st.shoulder) * (dt * if fire_t > st.shoulder { 14.0 } else { 3.0 }).min(1.0);
    // MOTION7: a bot's `ads` is the raise of the challenge (two beats); the player's stays a plain blend.
    let raise = if inp.extra.npc {
        st.raise.step(inp.ads, inp.extra.rank, dt);
        st.raise
    } else {
        crate::raise::Raise { aim: inp.ads.clamp(0.0, 1.0), weld: inp.ads.clamp(0.0, 1.0), ..Default::default() }
    };
    let w = prm.tension;
    let target = 0.0;
    // Take-off wind-up: a fast kinematic dip (the spring is too slow for a 0.07 s wind-up).
    if inp.grounded {
        st.dip = -0.12 * sk.leg * smoothstep(inp.jump_charge);
    }
    let a = w * w * (target - st.pel_x) - 2.0 * prm.damping * w * st.pel_v;
    st.pel_v += a * dt;
    st.pel_x += st.pel_v * dt;
    let max_c = 0.38 * sk.leg;
    if st.pel_x < -max_c {
        st.pel_x = -max_c;
        st.pel_v = st.pel_v.max(0.0);
    }
    if st.pel_x > 0.4 * sk.leg {
        st.pel_x = 0.4 * sk.leg;
        st.pel_v = st.pel_v.min(0.0);
    }

    // MOTION7: the landing curve: down to the knee angle of the table, then up again.
    let (mut land_y, mut land_lean) = (0.0f32, 0.0f32);
    if took_off {
        st.land = None;
    }
    if let Some((t, v)) = st.land.as_mut() {
        *t += dt;
        let [knee, down, up, lean] = crate::gait::landing(*v, prm.load);
        // From the height he stands at now (also a crouch) down to the knee of the table.
        // (the ankle gives 24 deg, then the heel comes up and the hips stay higher)
        let heel = sk.ball_fwd * (0.5 * knee - 24.0).max(0.0).to_radians().sin();
        let depth = (rest_h - sk.hip_drop - sk.ankle_h - sk.sole_y - heel - sk.leg_at(knee)).max(0.0);
        let k = if *t < down { 1.0 - (1.0 - *t / down).powi(2) } else { 1.0 - smoothstep((*t - down) / up) };
        (land_y, land_lean) = (-depth * k, lean.to_radians() * k);
        if *t > down + up {
            st.land = None;
        }
    }

    // ---- gait clock ----------------------------------------------------------------------
    let moving = inp.grounded && speed > 0.12 && st.prone < 0.5;
    // Sideways and backward steps are shorter (and quicker) than forward ones.
    let dir_l = if speed > 1e-3 { hv / speed } else { fwd };
    let lat = dir_l.dot(right).abs();
    let back = (-dir_l.dot(fwd)).max(0.0);
    let stride = prm.stride_length(speed.max(0.01), sneak, st.crouch) * (1.0 - 0.4 * lat - 0.15 * back);
    // MOTION7 (ANIM-2): shorter steps up and down a slope.
    let slope = if inp.extra.joints && inp.grounded { slope_along(ground, root, dir_l) } else { 0.0 };
    st.hill += (slope - st.hill) * (dt * 8.0).min(1.0);
    let steep = st.hill.to_degrees();
    let stride = stride * if steep > 0.0 { 1.0 - steep / 60.0 } else { 1.0 + steep / 45.0 }.clamp(0.45, 1.0);
    // Side-step gait: the feet never cross, so a lateral cycle can't be longer than a
    // comfortable straddle (0.7 leg at pure lateral) -> quicker, shorter shuffles.
    let stride = stride.min(sk.leg * 0.7 / lat.max(0.05)).max(0.05);
    let cadence = if moving { speed / stride } else { 0.0 };
    let duty = gs.duty;
    let period = if cadence > 1e-3 { 1.0 / cadence } else { 1.0 };
    let stance_t = duty * period;
    let swing_t = (1.0 - duty) * period;
    if moving && !st.moving {
        // Start (or land while moving): the LEADING foot begins its stance now, so one foot
        // stays planted; the trailing foot lifts when its own phase reaches toe-off.
        let dirv = hv / speed.max(1e-4);
        let ahead = |f: &FootState| (f.ball - root).dot(dirv);
        let i = if ahead(&st.feet[0]) >= ahead(&st.feet[1]) { 0 } else { 1 };
        // A foot under its hip is at mid-stance; one ahead of it is earlier in the stance.
        let lead = &st.feet[i];
        let side = if i == 0 { -1.0 } else { 1.0 };
        let off = (lead.ball - rest_ball(side)).dot(dirv);
        let nominal = prm.stride_length(speed.max(1.5), sneak, st.crouch);
        let u = (duty * 0.5 - off / nominal).clamp(0.02 * duty, 0.95 * duty);
        st.phase = (u - i as f32 * 0.5 + 2.0).fract();
    }
    if !moving && st.moving {
        for f in st.feet.iter_mut().filter(|f| !f.planted) {
            let p = f.progress;
            lift(f);
            f.from_heel *= (1.0 - p) * (1.0 - p);
        }
    }
    st.moving = moving;
    // ---- MOTION3 weight-shifted idle: pelvis over one leg, free hip drops (knee bends),
    // breathing, slow look-around (NPCs); fades out when moving, aiming, firing or staggered.
    st.idle_t += dt;
    let idle_target = if stun.w <= 0.0 && !moving && inp.grounded && st.prone < 0.3 { (1.0 - inp.ads.clamp(0.0, 1.0)) * (1.0 - st.shoulder) } else { 0.0 };
    st.idle_w += (idle_target - st.idle_w) * (dt * 1.5).min(1.0);
    let (idle_side, breath, look) = crate::react::idle_shift(st.idle_t, st.idle_seed);
    st.idle_side = idle_side;
    let iw = smoothstep(st.idle_w) * (1.0 - st.hits.stagger).max(0.0);
    let npc_k = if inp.extra.npc { 1.0 } else { 0.6 };
    let shift = idle_side * 0.045 * s * iw * npc_k;
    let hip_tilt = |side: f32| 0.025 * s * iw * npc_k * (-idle_side * side).max(0.0);
    // ---- MOTION3 catch step: a heavy hit makes one foot step along the shot, then recover.
    if let Some(off) = st.hits.step_req.take() {
        if inp.grounded && !moving && st.prone < 0.02 && st.crouch < 0.5 {
            let ow = Quat::from_rotation_y(yaw) * off;
            let along = |f: &FootState| (f.ball - root).dot(ow);
            st.catch_foot = if along(&st.feet[0]) <= along(&st.feet[1]) { 0 } else { 1 };
            st.catch_off = off * s;
            st.catch_t = 1.0;
        }
    }
    st.catch_t = (st.catch_t - dt).max(0.0);
    let (catch_foot, catch_t) = (st.catch_foot, st.catch_t);
    let catch_w = if catch_t > 0.3 { Quat::from_rotation_y(yaw) * st.catch_off } else { Vec3::ZERO };
    // Limp: the clock runs faster while the injured foot is in stance (short, painful
    // stance) and slower otherwise, so the mean cadence is unchanged:
    //   w1 = 1 + 0.9 sev during injured stance, w2 = (1 - duty) / (1 - duty / w1) elsewhere.
    let sev = st.limp_sev;
    let inj = st.limp_side.min(1);
    let (w1, w2) = if sev > 0.01 {
        let w1 = 1.0 + 0.9 * sev;
        (w1, ((1.0 - duty) / (1.0 - duty / w1).max(0.05)).max(0.2))
    } else {
        (1.0, 1.0)
    };
    let u_inj = (st.phase + inj as f32 * 0.5).fract();
    let inj_in_stance = moving && u_inj < duty;
    if moving {
        let warp = if inj_in_stance { w1 } else { w2 };
        st.phase = (st.phase + cadence * warp * dt).fract();
    }
    // Wave 8 A2: the arms follow the same clock.
    let claw = crate::interact::carry::CarryLaw::default();
    let carry = inp.extra.carry8.then(|| claw.kind(inp.extra.grip.as_ref(), inp.extra.gun_kg, inp.extra.free_hands || inp.extra.npc && matches!(inp.extra.grip, Some(g) if !g.held)));
    if let Some(kind) = carry {
        let fw = 1.0 - 0.6 * lat; // a side step swings less
        let swing = if moving { crate::interact::carry::CarryLaw::arm_phase(st.phase, duty) * fw } else { 0.0 };
        let hands = st.action.reload.is_some() || st.action.pickup.is_some();
        let (v, pace) = if st.prone > 0.3 { (0.0, 0.0) } else { (vn * (1.0 - 0.5 * st.crouch), speed / prm.top_run.max(0.1)) };
        st.carry.step(&claw, kind, v, pace, swing, inp.grounded, hands, dt);
    } else {
        st.carry = Default::default();
    }
    let gird8 = -st.carry.s * st.carry.gird;
    // Real (warped) stance / swing durations per foot, seconds.
    let ov = (2.0 * duty - 1.0).max(0.0);
    let a_sw = duty.min(0.5) - (duty - 0.5).max(0.0);
    let foot_times = |i: usize| -> (f32, f32) {
        if i == inj {
            (duty / w1 * period, (1.0 - duty) / w2 * period)
        } else {
            ((ov / w1 + (duty - ov) / w2) * period, (a_sw / w1 + (1.0 - duty - a_sw).max(0.0) / w2) * period)
        }
    };
    let _ = (stance_t, swing_t);

    // MOTION7 challenge stance: left foot ahead of the right one, set as soon as the raise starts.
    let brace = if inp.extra.npc && !moving && st.crouch < 0.5 { (inp.ads.clamp(0.0, 1.0) * 6.0).min(1.0) } else { 0.0 };
    let brace_off = |i: usize| fwd * (crate::raise::FRONT_FOOT * s * brace * if i == 0 { 0.6 } else { -0.4 });
    let joints = inp.extra.joints;
    // ---- feet ----------------------------------------------------------------------------
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let mut f = st.feet[i];
        let was_planted = f.planted;
        let other_planted = st.feet[1 - i].planted;
        let other_ball = st.feet[1 - i].ball;
        let tyaw = yaw + toe_out(side);
        let (stance_i, swing_i) = foot_times(i);
        if !inp.grounded {
            f.planted = false;
            f.weight = 0.0;
        } else if st.prone > 0.02 {
            f.ball = rest_ball(side);
            f.yaw = tyaw;
            plant(&sk, &mut f, ground);
        } else if moving {
            let u = (st.phase + i as f32 * 0.5).fract();
            let in_stance = u < duty;
            if f.planted && !in_stance {
                lift(&mut f);
                f.prog0 = if joints { ((u - duty) / (1.0 - duty)).clamp(0.0, 0.8) } else { 0.0 };
            }
            if !f.planted {
                if in_stance {
                    let phi = contact_pitch(&f, vn, sneak, lat, back, other_ball.y);
                    plant(&sk, &mut f, ground);
                    if joints {
                        f.strike = phi;
                        st.contact_kind = if phi > 0.05 { 1 } else if phi < -0.05 { 3 } else { 2 };
                        settle_strike(&sk, &mut f, 0.0, ground);
                    }
                } else {
                    let prog = ((u - duty) / (1.0 - duty)).clamp(0.0, 1.0);
                    let remaining = (1.0 - prog) * swing_i;
                    let prog = ((prog - f.prog0) / (1.0 - f.prog0)).clamp(0.0, 1.0);
                    // Stance centred under the foot's own hip line...
                    let mut tgt = rest_ball(side) + hv * (remaining + 0.5 * stance_i);
                    // ...but never across the other foot (side-step gait when strafing): the
                    // swing foot keeps >= 0.10 m (scaled) on its own side of the other ball.
                    let sep = (tgt - other_ball).dot(right) * side;
                    let min_sep = 0.10 * s;
                    if sep < min_sep {
                        tgt += right * (side * (min_sep - sep));
                    }
                    let (ty, tp) = plant_height(&sk, ground, tgt, tyaw);
                    tgt.y = ty;
                    f.progress = prog;
                    // MOTION3 sprint knee drive: the swing foot rides higher (thigh near horizontal).
                    f.ball = arc(f.from, tgt, prog, (gs.clearance + if joints { 0.08 } else { 0.14 } * st.sprint) * s, joints);
                    swing_pose(&mut f, tyaw, tp);
                }
            } else {
                let sp = (u / duty).clamp(0.0, 1.0);
                f.down_t += dt;
                let rise = gs.heel_rise * if joints { 1.0 - 0.45 * lat } else { 1.0 };
                f.heel_up = rise * smoothstep((sp - 0.45) / 0.55);
                f.toe_down = 0.0;
                if joints && sp < 0.45 {
                    let u = (f.down_t / (0.12 * period).clamp(0.05, 0.15)).min(1.0);
                    settle_strike(&sk, &mut f, u, ground);
                }
                f.weight = 1.0;
            }
        } else if f.planted {
            f.heel_up += (0.0 - f.heel_up) * (dt * 10.0).min(1.0);
            f.weight = 1.0;
            let catching = i == catch_foot && catch_t > 0.0;
            let ws = work_step(i);
            let rb = rest_ball(side) + brace_off(i) + ws + if i == catch_foot { catch_w } else { Vec3::ZERO };
            let err = Vec3::new(f.ball.x - rb.x, 0.0, f.ball.z - rb.z).length();
            let yaw_err = ang_diff(f.yaw, tyaw).abs();
            let needs = err > if catching || ws != Vec3::ZERO || (brace > 0.9 && err < 0.4 * s) { 0.05 * s } else { 0.16 * s } || yaw_err > 0.45;
            // Pick the foot with the larger error first; only one foot steps at a time.
            if needs && other_planted {
                lift(&mut f);
            }
        } else {
            let catching = i == catch_foot && catch_t > 0.0;
            f.progress = (f.progress + dt / if catching || brace > 0.0 || work_w > 0.1 { 0.18 } else { 0.26 }).min(1.0);
            let mut tgt = rest_ball(side) + brace_off(i) + work_step(i) + if i == catch_foot { catch_w } else { Vec3::ZERO };
            let (ty, tp) = plant_height(&sk, ground, tgt, tyaw);
            tgt.y = ty;
            f.ball = arc(f.from, tgt, f.progress, 0.05 * s, false);
            swing_pose(&mut f, tyaw, tp);
            if f.progress >= 1.0 {
                plant(&sk, &mut f, ground);
            }
        }
        if inp.grounded && !f.planted {
            let d = ground_deficit(&sk, &f, ground);
            if d > 0.0 {
                f.ball.y += d;
            }
        }
        // Footfall: a swing foot touched down this frame (landing frames are reported once
        // above; prone crawl below).
        if inp.grounded && !landed && st.prone <= 0.02 && !was_planted && f.planted {
            let kind = if moving { FootfallKind::Step } else { FootfallKind::Shuffle };
            st.footfalls.push(Footfall { foot: i, pos: f.ball, speed, kind });
        }
        st.feet[i] = f;
    }

    // ---- MOTION7 (ANIM-1) who turns: girdle up to 40 deg on the pelvis, then the pelvis up to 25 deg on the feet, then the
    // arms and the neck while the feet catch up (`turn::hip_yaw` in the controller keeps that rest at zero in a steady strafe).
    let tw_aim = ang_diff(inp.aim_yaw, yaw).clamp(-1.5, 1.5);
    // Bladed stance with a long gun in both hands: the chest turns ~32 deg to the right of the
    // aim so the support shoulder comes forward toward the foregrip (head still faces the aim).
    let blade = match inp.extra.grip {
        // (MOTION5: short guns keep the blade at a sprint: they stay at the two-hand low ready)
        Some(g) if g.long_gun() => crate::turn::BLADE_LONG * smoothstep(st.hold) * (1.0 - 0.6 * st.sprint * if g.short_long_gun() { 0.0 } else { 1.0 }),
        _ => 0.0,
    };
    // Wave 8 A2: at a run a rifle across the chest needs less blade, and the chest swings against the legs.
    let blade = if carry == Some(crate::interact::carry::Carry::Port) { blade * (1.0 - 0.6 * st.carry.run * (1.0 - st.sprint)) } else { blade };
    let blade = if carry.is_some() { st.carry.chest(blade, dt) } else { blade };
    let tw_want = tw_aim.clamp(-1.3, 1.3) + st.hits.twist + blade + gird8;
    let tw_want = work.map_or(tw_want, |w| tw_want + (w.3.twist - tw_want) * w.2);
    if inp.extra.old_twist {
        (st.pel_yaw, st.girdle, st.girdle_over) = (0.0, tw_want, 0.0);
    } else {
        let over = crate::turn::girdle(tw_want).1.clamp(-PEL_YAW, PEL_YAW);
        st.pel_yaw = crate::turn::track(st.pel_yaw, over, crate::turn::GAZE_DEG_S, dt);
        (st.girdle, st.girdle_over) = crate::turn::girdle(tw_want - st.pel_yaw);
    }
    let (tw, tw_over, pel_yaw) = (st.girdle, st.girdle_over, st.pel_yaw);
    let pel_right = basis(yaw + pel_yaw).1;
    // MOTION7: a planted foot pivots on its ball before the hip turns past 38 deg.
    if joints && inp.grounded {
        for f in st.feet.iter_mut() {
            let d = ang_diff(f.yaw, yaw + pel_yaw);
            if d.abs() > 0.62 {
                f.yaw = yaw + pel_yaw + d.clamp(-0.62, 0.62);
            }
        }
    }

    // ---- pelvis height: spring, limited by what the planted legs can reach ----------------
    let nominal = root.y + rest_h + st.pel_x + st.dip + land_y;
    let mut pel_y = nominal;
    let reach = sk.reach() * 0.995;
    if inp.grounded && st.prone < 0.5 {
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            let f = &st.feet[i];
            if f.weight <= 0.0 {
                continue;
            }
            let (ankle, ..) = foot_points(&sk, f);
            let hip = root + pel_right * (side * sk.hip_half) + right * shift + work_shift;
            let dh = Vec3::new(ankle.x - hip.x, 0.0, ankle.z - hip.z).length();
            let lim = if dh < reach { ankle.y + (reach * reach - dh * dh).sqrt() } else { ankle.y } + sk.hip_drop + hip_tilt(side);
            if lim < nominal {
                pel_y = pel_y.min(nominal + f.weight * (lim - nominal));
            }
        }
        let floor = root.y + rest_h + st.pel_x.min(0.0) + land_y - 0.2 * sk.leg * if joints { 1.0 - (st.hill.max(0.0) / 0.45).min(0.8) } else { 1.0 };
        pel_y = pel_y.max(floor);
        if joints && st.land.is_none() {
            // A knee folds 138 deg at most: the hips stay that far over the higher foot (the lower heel lifts instead).
            for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
                let f = &st.feet[i];
                let ankle = foot_points(&sk, f).0;
                let hip = root + pel_right * (side * sk.hip_half) + right * shift + work_shift;
                let dh = (ankle - hip).with_y(0.0).length();
                let need = sk.leg_at(112.0); // the ankle rule lifts the heel afterwards: room for that
                if f.planted && dh < need {
                    pel_y = pel_y.max(ankle.y + (need * need - dh * dh).sqrt() + sk.hip_drop + hip_tilt(side));
                }
            }
        }
        // Still out of reach: roll further onto the ball (heel rise), ball stays locked.
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            let f = &mut st.feet[i];
            if !f.planted {
                continue;
            }
            let hip = Vec3::new(root.x, pel_y - sk.hip_drop - hip_tilt(side), root.z) + pel_right * (side * sk.hip_half) + right * shift + work_shift;
            let mut n = 0;
            while (foot_points(&sk, f).0 - hip).length() > sk.reach() * 0.999 && n < 24 {
                f.heel_up += 0.05;
                n += 1;
            }
        }
    }
    if let Some(w) = st.work.as_mut() {
        w.dip = (nominal - pel_y).max(w.dip - 0.8 * s * dt).max(0.0);
        if pel_y <= nominal {
            // (higher than that = a knee that folds no further holds them up)
            pel_y = nominal - w.dip;
        }
    }
    // Limp: the pelvis sags and the trunk lurches over the injured leg while it bears weight.
    let inj_load = if inj_in_stance && inp.grounded { (PI * u_inj / duty.max(0.05)).sin().max(0.0) } else { 0.0 };
    let limp_lurch = 0.16 * sev * inj_load * if inj == 0 { -1.0 } else { 1.0 };
    pel_y -= 0.045 * sev * sk.leg * inj_load;
    // MOTION3 flinch: the knees give a little under the hit.
    // MOTION4: bots hold the reaction longer (slow release after the envelope peak, ~0.5 s visible).
    st.react_hold = if inp.extra.npc { st.hits.flinch.max(st.react_hold * (-dt * 2.0).exp()) } else { st.hits.flinch };
    let fl = st.react_hold.min(1.3);
    // MOTION4 (G2, J18 "hit reactions only in the insets"): bots react bigger so a hit reads in the
    // main view at 20-45 m (torso, knees, gun knocked off line); the player keeps MOTION3's amount.
    let fl_k = if inp.extra.npc { NPC_FLINCH_GAIN } else { 1.0 };
    st.npc = inp.extra.npc;
    // (bots: knees buckle ~2.5x deeper, a vertical drop reads from every camera)
    pel_y -= if inp.extra.npc { 0.11 } else { 0.05 } * s * fl * fl_k;
    // Hit push: pelvis (and the upper body built on it) shoved along the shot, feet stay locked.
    let push_w = Quat::from_rotation_y(yaw) * Vec3::new(st.hits.push.x, 0.0, st.hits.push.z);
    // Stunned: his weight goes with the foot that catches him.
    let catch_follow = if stun.w > 0.0 { st.catch_off * (0.5 * smoothstep((1.0 - st.catch_t) / 0.25) * smoothstep(st.catch_t / 0.35)) } else { Vec3::ZERO };
    let pelvis_w = Vec3::new(root.x, pel_y - stun.sag * s, root.z) + push_w + right * shift + work_shift + Quat::from_rotation_y(yaw) * (stun.pelvis * s + catch_follow);
    st.pelvis_world = pelvis_w;

    // ---- legs ------------------------------------------------------------------------------
    let inv = Quat::from_rotation_y(-yaw);
    let to_local = |p: Vec3| inv * (p - root);
    let mut pose = Pose::default();
    let tuck = if inp.grounded { 0.0 } else { (inp.velocity.y / 3.0).clamp(0.0, 1.0) * (st.air_time * 5.0).min(1.0) };
    let mut clearance = f32::MAX;
    let legs = [
        (0usize, -1.0f32, Joint::HipL, Joint::KneeL, Joint::AnkleL, Joint::HeelL, Joint::BallL, Joint::ToeTipL),
        (1, 1.0, Joint::HipR, Joint::KneeR, Joint::AnkleR, Joint::HeelR, Joint::BallR, Joint::ToeTipR),
    ];
    for (i, side, jh, jk, ja, jhe, jb, jt) in legs {
        let hip = pelvis_w + pel_right * (side * sk.hip_half) - Vec3::Y * (sk.hip_drop + hip_tilt(side));
        if !inp.grounded {
            // Hanging legs: tucked on the way up, reaching for the ground on the way down.
            let f = &mut st.feet[i];
            let stagger = side * 0.08 * s;
            let ankle_t = hip + Vec3::Y * -(sk.reach() * (0.97 - 0.3 * tuck)) + fwd * (0.12 * tuck * s + stagger);
            f.yaw = yaw + toe_out(side);
            f.heel_up = 0.25;
            f.toe_down = 0.25;
            f.pitch = 0.0;
            f.ball = Vec3::ZERO;
            let (a0, ..) = foot_points(&sk, f);
            f.ball = ankle_t - a0;
            if joints {
                let (thigh, knee, ankle) = crate::gait::in_the_air(i == 0, st.air_time, inp.velocity.y);
                let dir = |deg: f32| fwd * deg.to_radians().sin() - Vec3::Y * deg.to_radians().cos();
                let off = smoothstep(st.air_time / 0.13);
                f.heel_up = f.from_heel + ((-ankle).to_radians().max(-0.3) - f.from_heel) * off;
                f.toe_down = f.heel_up * off;
                f.ball = Vec3::ZERO;
                let a0 = foot_points(&sk, f).0;
                let to = hip + dir(thigh) * sk.thigh + dir(thigh - knee) * sk.shin + right * (side * 0.05 * s) - a0;
                // Off the ground in a tenth of a second, not in one frame; the body moves on meanwhile.
                f.ball = to.lerp(f.from + (root - st.last_root).with_y(0.0), 1.0 - off);
                f.from += root - st.last_root;
            }
            let d = ground_deficit(&sk, f, ground);
            if d > 0.0 {
                f.ball.y += d;
            }
        }
        // MOTION7: the knee follows the foot (0.6 foot yaw + 0.4 pelvis yaw) instead of the root.
        let knee_yaw = yaw + 0.6 * ang_diff(st.feet[i].yaw, yaw) + 0.4 * pel_yaw;
        let (kf, kr) = if joints { basis(knee_yaw) } else { (fwd, right) };
        let pole = kf + kr * (side * if joints { 0.06 } else { 0.12 });
        if joints || brace > 0.0 {
            let phi = contact_pitch(&st.feet[i], vn, sneak, lat, back, st.feet[1 - i].ball.y);
            ankle_rule(&sk, &mut st.feet[i], hip, pole, ground, inp.grounded && joints, moving, phi);
            if joints && inp.grounded && !st.feet[i].planted && unfold(&sk, &mut st.feet[i], hip, -fwd, ground) {
                // The foot has moved: its angle to the shin once more, about the ankle and not about the ball.
                let f = &mut st.feet[i];
                let (a0, heel, ball, _) = foot_points(&sk, f);
                let (knee, ankle) = two_bone(hip, a0, sk.thigh, sk.shin, pole);
                let a = PI * 0.5 - (knee - ankle).angle_between(ball - heel);
                let over = a - a.clamp(-0.80, 0.41);
                f.heel_up += over;
                f.toe_down = f.heel_up;
                f.ball += a0 - foot_points(&sk, f).0;
                let d = ground_deficit(&sk, f, ground);
                f.ball.y += d.max(0.0);
            }
        }
        let f = st.feet[i];
        let (ankle_t, heel, ball, toe) = foot_points(&sk, &f);
        let (knee, ankle) = two_bone(hip, ankle_t, sk.thigh, sk.shin, pole);
        if joints {
            // Limb rolls: the thigh carries the knee away from the pelvis, the shin takes the rest up to its limit
            // (4 deg straight, 15 from 30 deg of flexion).
            let flex = (knee - hip).angle_between(ankle - knee);
            let lim = (4.0 + 11.0 * (flex / 0.5236).min(1.0)).to_radians();
            st.twist.thigh[i] = ang_diff(knee_yaw, yaw + pel_yaw);
            st.twist.shin[i] = ang_diff(f.yaw, knee_yaw).clamp(-lim, lim);
            let to = if inp.grounded { cross_roll(&sk, &f, side, ground) } else { 0.0 };
            st.feet[i].roll += (to - st.feet[i].roll) * (dt * 14.0).min(1.0);
            st.twist.foot_roll[i] = st.feet[i].roll;
        }
        let delta = ankle - ankle_t;
        let (heel, ball, toe) = (heel + delta, ball + delta, toe + delta);
        for p in [heel, ball, toe] {
            clearance = clearance.min(p.y - ground(p.x, p.z));
        }
        pose.set(jh, to_local(hip));
        pose.set(jk, to_local(knee));
        pose.set(ja, to_local(ankle));
        pose.set(jhe, to_local(heel));
        pose.set(jb, to_local(ball));
        pose.set(jt, to_local(toe));
    }
    st.ground_clearance_min = clearance;
    if joints && inp.grounded {
        // The frame a foot leaves a slope: the foot turns about its ankle, not the ankle past its limit.
        let mut q = pose.clone();
        limit_ankles(&mut q);
        for (i, js) in [(0usize, [Joint::HeelL, Joint::BallL, Joint::ToeTipL]), (1, [Joint::HeelR, Joint::BallR, Joint::ToeTipR])] {
            if !st.feet[i].planted {
                js.into_iter().for_each(|j| pose.set(j, q.get(j)));
            }
        }
    }
    // MOTION6 kick (C1): the right leg chambers then extends forward (push kick, heel leading); the planted
    // foot state is untouched, so the leg returns onto it when the kick recovers.
    if let (Some(kp), true) = (ap.kick, st.prone < 0.3) {
        let hip = pose.get(Joint::HipR);
        let (ank0, heel0, ball0, toe0) = (pose.get(Joint::AnkleR), pose.get(Joint::HeelR), pose.get(Joint::BallR), pose.get(Joint::ToeTipR));
        let tgt = hip + crate::action::kick_ankle(ank0 - hip, sk.leg, kp);
        let (knee, ankle) = two_bone(hip, tgt, sk.thigh, sk.shin, Vec3::new(0.0, 0.35, -1.0));
        let shin0 = (ank0 - pose.get(Joint::KneeR)).normalize_or(Vec3::NEG_Y);
        let shin1 = (ankle - knee).normalize_or(Vec3::NEG_Y);
        // Foot follows the shin, then flexes toes-up at the strike (sole toward the target).
        let q = Quat::from_axis_angle(Vec3::X, 0.75 * kp.extend - 0.35 * kp.chamber * (1.0 - kp.extend)) * Quat::from_rotation_arc(shin0, shin1);
        pose.set(Joint::KneeR, knee);
        pose.set(Joint::AnkleR, ankle);
        pose.set(Joint::HeelR, ankle + q * (heel0 - ank0));
        pose.set(Joint::BallR, ankle + q * (ball0 - ank0));
        pose.set(Joint::ToeTipR, ankle + q * (toe0 - ank0));
        st.action_out.kick_ankle = ankle;
        st.action_out.kick_ball = ankle + q * (ball0 - ank0);
    }

    // ---- upper body (local space) ---------------------------------------------------------
    let pel_l = to_local(pelvis_w);
    pose.set(Joint::Pelvis, pel_l);
    // MOTION3: a hit throws the torso along the shot (back when shot from the front), recoil
    // rocks the chest back, the idle counter-tilts the spine over the shifted pelvis.
    let fd = st.hits.flinch_dir;
    let rk = st.recoil.x;
    // MOTION4: a crouched shooter aiming a long gun keeps the trunk more upright (head above the stock).
    let aim_pre = raise.aim.max(st.shoulder) * matches!(inp.extra.grip, Some(g) if g.long_gun()) as i32 as f32;
    let lean_f = gs.lean + 0.35 * st.crouch * (1.0 - 0.5 * aim_pre) + 0.1 * st.sneak + SPRINT_LEAN * st.sprint - 0.30 * fl * fl_k * fd.z - crate::react::ROCK * rk;
    // MOTION6: pickup bends over the item; the kick leans the trunk back against the strike.
    let lean_f = lean_f + crate::raise::TRUNK * raise.stance * (1.0 - st.crouch) * inp.extra.npc as i32 as f32;
    // MOTION7: into the hill, a little back downhill, and over the knees when he lands.
    let lean_f = lean_f + stun.lean + land_lean + st.hill * if st.hill > 0.0 { 0.5 } else { 0.3 };
    let lean_f = lean_f + PICK_LEAN * ap.lean - 0.20 * ap.kick.map_or(0.0, |k| k.extend);
    // Wave 8: into the reach; a heavy gun at a run pulls him back.
    let lean_f = lean_f + work.map_or(0.0, |w| w.3.lean * w.2) - st.carry.heavy * st.carry.run * smoothstep(st.hold) * (claw.heavy_lean + SPRINT_LEAN * st.sprint);
    let roll = work.map_or(0.0, |w| w.3.roll * w.2) + 0.32 * st.lean + limp_lurch + 0.22 * fl * fl_k * fd.x - 0.03 * idle_side * iw * npc_k + stun.roll;
    let share = if inp.extra.old_twist { [0.2, 0.45, 0.7, 1.0] } else { crate::turn::TWIST_SHARE };
    let pa = inp.aim_pitch.clamp(-1.4, 1.3);
    let rot2 = |ky: f32, k: f32| Quat::from_rotation_y(pel_yaw + tw * ky) * Quat::from_rotation_z(-roll * k) * Quat::from_rotation_x(-lean_f * k + 0.2 * pa * k);
    let rot = |k: f32| rot2(k, k);
    let mut cur = pel_l;
    for (j, k, l) in [(Joint::SpineLower, 0.2, 0), (Joint::SpineMid, 0.45, 1), (Joint::Chest, 0.7, 2), (Joint::Neck, 1.0, 3)] {
        cur += rot2(share[l], k) * Vec3::Y * sk.spine[l];
        pose.set(j, cur);
    }
    // Breathing (idle): chest and everything above rise and fall ~6 mm.
    let breath_off = Vec3::Y * (0.006 * s * breath * iw);
    pose.set(Joint::Chest, pose.get(Joint::Chest) + breath_off * 0.6);
    let neck = cur + breath_off;
    pose.set(Joint::Neck, neck);
    // Pose-level aim blend: ADS, or shouldered because this actor just fired; a flinch drops it.
    let handgun = matches!(inp.extra.grip, Some(g) if !g.long_gun() && g.length_m > 0.0);
    let pose_ads = ((1.0 - stun.w) * raise.aim.max(st.shoulder) * (1.0 - 0.6 * fl.min(1.0))).clamp(0.0, 1.0).min(ap.ads_cap).min(1.0 - work_w);
    // Gate 8.2: his cheek comes off the stock while he works the bolt under it.
    let pose_ads = pose_ads * (1.0 - crate::cycle::CHEEK_UP * st.cycle.reach());
    st.pose_ads = pose_ads;
    // Head looks along the aim; at ADS with a long gun it tilts onto the stock (cheek weld).
    let cheek = match inp.extra.grip {
        Some(g) if g.long_gun() => 0.26 * pose_ads.max(raise.weld.min(ap.ads_cap) * (1.0 - crate::cycle::CHEEK_UP * st.cycle.reach()) * (1.0 - 0.6 * fl.min(1.0))) * smoothstep(st.hold),
        _ => 0.0,
    };
    let look_yaw = if inp.extra.npc { look * iw } else { 0.0 };
    // MOTION5 (H1, J30 "head above the sight line, not behind it"): at ADS the head cants further and
    // the neck flexes toward the stock so the right eye comes over the bore (V3: eye 9-12 cm left of it).
    let weld_k = cheek / 0.26;
    let head_yaw = tw_aim + st.hits.twist * 0.5 + look_yaw + stun.head_yaw;
    // Wave 8 A1: the head goes to the thing first.
    let (work_look, work_pitch) = work.map_or((0.0, 0.0), |w| {
        let to = w.4 .0 - Vec3::Y * (rest_h + sk.spine.iter().sum::<f32>());
        (w.1.look * smoothstep(w.0.w), to.y.atan2(to.with_y(0.0).length().max(0.2)).clamp(-0.7, 0.4))
    });
    let head_yaw = work.map_or(head_yaw, |w| head_yaw + (ang_diff((-w.6.x).atan2(-w.6.z), 0.0) - head_yaw) * work_look);
    // MOTION7: the skull stays within 63 deg of the girdle.
    let head_yaw = if inp.extra.old_twist { head_yaw } else { pel_yaw + tw + (head_yaw - pel_yaw - tw).clamp(-SKULL, SKULL) };
    let qh = Quat::from_rotation_y(head_yaw) * Quat::from_rotation_z(-roll * 0.6 - cheek - WELD_CANT * weld_k - stun.head_roll) * Quat::from_rotation_x(-lean_f * 0.3 + pa * 0.55 * (1.0 - work_look) + 0.8 * work_pitch * work_look - 1.7 * cheek - ap.look - stun.head_pitch);
    // Head snap (MOTION3): the head is thrown along the shot (headshots: 20-45 deg in ~50 ms).
    let sd = Vec3::new(st.hits.snap_dir.x, 0.0, st.hits.snap_dir.z).normalize_or(Vec3::Z);
    let qh = Quat::from_axis_angle(Vec3::Y.cross(sd).normalize_or(Vec3::X), st.hits.snap) * qh;
    // MOTION4: aiming a long gun the head comes FORWARD over the stock (neck flexed, nose toward the
    // receiver) so the butt sits in the shoulder pocket in front of the shoulder, not in the skull.
    let protract = rot(1.0) * Vec3::NEG_Z * (0.05 * s * cheek / 0.26 * (1.0 - 0.6 * st.crouch));
    // The three soldier bodies carry their shoulder flesh lower than the agent: the head comes down to the gun, too.
    let soldier = co_body::bodies::index_of(&st.props).is_some();
    let bow = if soldier { rot(1.0) * Vec3::Y * (SOLDIER_BOW * s * weld_k * (1.0 + 2.1 * (1.0 - (((sk.upper_arm + sk.forearm) / s - 0.50) / 0.044).clamp(0.0, 1.0)))) } else { Vec3::ZERO };
    let head = neck + qh * Vec3::Y * sk.spine[4] + protract - bow + rot(1.0) * Vec3::X * (WELD_SHIFT * s * weld_k);
    // Eyes: BODY/CHAR2's face puts them 55 % up the skull (Head joint = skull base), 0.4 head forward.
    let eye = head + qh * Vec3::new(0.0, 0.55 * sk.spine[5], -0.4 * sk.spine[5]);
    st.eye = eye;
    pose.set(Joint::Head, head);
    pose.set(Joint::HeadTop, head + qh * Vec3::Y * sk.spine[5]);
    let qc = rot(1.0);
    let (rc, uc, fc) = (qc * Vec3::X, qc * Vec3::Y, qc * Vec3::NEG_Z);
    // Shoulders follow the aim: the girdle takes the full aim twist (via rot) plus extra pitch.
    let qs = qc * Quat::from_rotation_x(0.25 * pa);
    let (rs, us) = (qs * Vec3::X, qs * Vec3::Y);
    // Recoil kicks the firing shoulder back along the chest (ShoulderR = the body-recoil probe).
    let kick = crate::react::BACK * rk * s;
    for (side, jc, js) in [(-1.0f32, Joint::ClavicleL, Joint::ShoulderL), (1.0, Joint::ClavicleR, Joint::ShoulderR)] {
        let k = if side > 0.0 { 0.6 * kick } else { 0.2 * kick };
        // Cheek weld: the firing shoulder shrugs up into the stock while the head comes down.
        let shrug = if side > 0.0 { cheek / 0.26 * if soldier { 0.075 } else { 0.05 } * s } else { 0.0 };
        pose.set(jc, neck - uc * sk.clav_drop + rc * (side * sk.clav_half) + fc * 0.01 * sk.height - fc * k * 0.5 + us * shrug * 0.5);
        pose.set(js, neck - us * sk.shoulder_drop + rs * (side * sk.shoulder_half) - fc * k + us * shrug);
    }
    // Weapon direction (MOTION3): low ready (long gun 27 deg / pistol 36 deg muzzle-down) at
    // idle/walk, on the aim when aiming or firing, muzzle flips with recoil, dips with a flinch;
    // sprint = port arms (long gun across the chest, muzzle up-left) / pistol one-hand carry.
    let low = match inp.extra.grip {
        None => -0.15,
        Some(_) if handgun => -0.62,
        Some(g) if g.short_long_gun() => SHORT_LOW,
        Some(_) => -0.56,
    };
    let rise = rk * if handgun { crate::react::RISE_HANDGUN } else { crate::react::RISE_LONG };
    let low = low + (-crate::stun::GUN_DOWN - low) * stun.w;
    let carry_drop = if inp.extra.grip.is_none() { st.sprint * 0.75 } else { 0.0 };
    let pw = ((low + 0.35 * pa) * (1.0 - pose_ads) + pa * pose_ads - 0.35 * fl * fl_k + rise - carry_drop + 0.02 * breath * iw).clamp(-1.3, 1.2);
    // MOTION4 (G2): low ready points the muzzle a little outboard (right) so the weapon clears the
    // torso silhouette from the over-the-right-shoulder camera (V2 M0_J4 / M8_J5 read "hands empty").
    // A soldier with short arms on broad shoulders (STOCKY) keeps the gun nearer the middle, or his left hand hangs in the air.
    let short_arms = if soldier { (((sk.upper_arm + sk.forearm) / s - 0.50) / 0.044).clamp(0.0, 1.0) } else { 1.0 };
    // MOTION5 (H1): from behind-right the torso hid the support hand (V3 "one-handed SMG" with
    // `hg_gap` 0): short guns point further outboard so the support hand on the fore-end shows past
    // the right hip; rifles a little; handguns sit in front of the right hip (see `view.rs` numbers).
    let outboard = match inp.extra.grip {
        // (the longer the fore-end, the less yaw the support arm can follow: carbines ~0.8 of it)
        Some(g) if g.short_long_gun() => SHORT_OUTBOARD * (1.0 - 0.35 * ((g.foregrip_from_butt - g.grip_from_butt - 0.22) / 0.08).clamp(0.0, 1.0)),
        // (a long fore-end needs the support arm's reach: less yaw on battle rifles / snipers)
        Some(g) if g.long_gun() => LONG_OUTBOARD * ((0.36 - (g.foregrip_from_butt - g.grip_from_butt)) / 0.05).clamp(0.0, 1.0),
        Some(_) => HANDGUN_OUTBOARD,
        None => 0.0,
    } * (1.0 - pose_ads) * short_arms;
    // MOTION7: at the low ready the gun stays with the chest it hangs on; raised or fired it is on the aim.
    let gun_yaw = if inp.extra.old_twist { tw_aim } else { tw_aim - tw_over * (1.0 - pose_ads) };
    let pw = pw + raise.tremor[1];
    let tw_w = gun_yaw - outboard + 0.015 * breath * iw + raise.tremor[0];
    let mut d = Vec3::new(-tw_w.sin() * pw.cos(), pw.sin(), -tw_w.cos() * pw.cos());
    let calm = (1.0 - pose_ads) * (1.0 - stun.w) * (1.0 - raise.port);
    // Wave 8 A2: weight of the run carry.
    let run8 = if carry.is_some() { smoothstep(st.carry.run) * calm * (1.0 - st.carry.busy) } else { 0.0 };
    use crate::interact::carry::Carry;
    let sprint_k = match carry {
        // Port arms from a run on, not only at a sprint.
        Some(Carry::Port) => run8 * (1.0 - work_w),
        Some(Carry::Heavy | Carry::OneLow) => 0.0,
        _ => smoothstep(st.sprint) * (1.0 - pose_ads),
    };
    if let (Some(g), true) = (inp.extra.grip, sprint_k > 0.01) {
        let fa = Vec3::new(-gun_yaw.sin(), 0.0, -gun_yaw.cos());
        let ra = Vec3::new(gun_yaw.cos(), 0.0, -gun_yaw.sin());
        // MOTION5: rifles at a true port arms (diagonal across the chest: butt at the right hip, muzzle
        // past the left shoulder, both hands); short guns and handguns keep the two-hand low ready
        // (muzzle down, outboard) at a run.
        let port = if g.long_gun() && !g.short_long_gun() {
            (fa * PORT[0] + Vec3::Y * PORT[1] - ra * PORT[2]).normalize()
        } else {
            let ob = gun_yaw - outboard.max(SPRINT_LOW_OUTBOARD);
            { let sl = SPRINT_LOW; Vec3::new(-ob.sin() * sl.cos(), sl.sin(), -ob.cos() * sl.cos()) }
        };
        d = d.lerp(port, sprint_k).normalize_or(d);
    }
    // Wave 8 A2: a gun in both hands rocks with the chest it lies on; a heavy one points ahead from the hip; a handgun hangs
    // muzzle down, away from his own legs. A1: while the other hand works, the muzzle is down as well.
    let low8 = match carry {
        Some(Carry::OneLow) => run8.max(work_gun),
        _ => if handgun { work_gun } else { 0.0 },
    };
    if let Some(g) = inp.extra.grip {
        let (fa, ra) = (Vec3::new(-gun_yaw.sin(), 0.0, -gun_yaw.cos()), Vec3::new(gun_yaw.cos(), 0.0, -gun_yaw.sin()));
        if carry == Some(Carry::Heavy) {
            d = d.lerp((fa * 0.95 - Vec3::Y * 0.20 - ra * 0.22).normalize(), run8).normalize_or(d);
        }
        if matches!(carry, Some(Carry::Port | Carry::LowTwo | Carry::Heavy)) {
            d = Quat::from_rotation_y(0.8 * gird8 * run8) * Quat::from_axis_angle(fa, 0.35 * gird8 * run8) * d;
        }
        if low8 > 0.001 {
            d = d.lerp((fa * 0.30 - Vec3::Y * 0.88 + ra * 0.36).normalize(), low8).normalize_or(d);
        } else if g.long_gun() && work_gun > 0.001 {
            d = d.lerp((fa * 0.42 - Vec3::Y * 0.88 + ra * 0.22).normalize(), work_gun).normalize_or(d);
        }
    }
    // MOTION7 challenge, first beat: port arms.
    if raise.port > 0.001 && inp.extra.grip.is_some() {
        let (fa, ra) = (Vec3::new(-gun_yaw.sin(), 0.0, -gun_yaw.cos()), Vec3::new(gun_yaw.cos(), 0.0, -gun_yaw.sin()));
        d = d.lerp(crate::raise::port_dir(handgun, ra, Vec3::Y, fa), raise.port).normalize_or(d);
    }
    // MOTION6: reload tilt (muzzle up / toward the support side so the well faces the support hand;
    // break-open / revolver muzzle up-down) and the pickup's muzzle-down.
    if ap.pitch != 0.0 || ap.yaw != 0.0 {
        d = Quat::from_rotation_y(ap.yaw) * d;
        let ax = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let cur = d.y.clamp(-1.0, 1.0).asin();
        let pitch = (cur + ap.pitch).clamp(-1.35, 1.35) - cur;
        d = (Quat::from_axis_angle(ax, pitch) * d).normalize_or(d);
    }
    st.bore = d;
    let gr = d.cross(Vec3::Y).normalize_or(Vec3::X);
    let gu = gr.cross(d);
    let ads = pose_ads;
    let sh_r = pose.get(Joint::ShoulderR);
    let sh_l = pose.get(Joint::ShoulderL);
    let anchor = sh_r + fc * 0.05 * s - rc * (0.05 + 0.05 * ads) * s - uc * 0.02 * s;
    // MOTION4 (G2): body volume (BODY's hit capsules of the torso, head and thighs as posed so far)
    // the held weapon is pushed out of: no stock through the cheek, the vest or a thigh.
    // Long gun: the support shoulder protracts (scapula forward/in) toward the fore-end (set before
    // the capsules: the chest frame is built from the shoulders).
    if carry.is_some() {
        // Wave 8: the same two rules, eased from one weapon to the next.
        let w = smoothstep(st.hold);
        let to = match inp.extra.grip {
            Some(g) if g.long_gun() => [0.09 * w, 0.03 * w],
            Some(g) if g.length_m > 0.0 && g.held => [HG_PROTRACT[0] * w * (1.0 - low8), HG_PROTRACT[1] * w * (1.0 - low8)],
            _ => [0.0; 2],
        };
        let p = st.carry.support(to, dt);
        pose.set(Joint::ShoulderL, sh_l + (fc * p[0] + rc * p[1]) * s);
    } else if let Some(g) = inp.extra.grip.filter(|g| g.long_gun()) {
        let w = smoothstep(st.hold);
        // MOTION4: 9 cm of protraction (was 5): the butt now sits ON the vest, not in it.
        pose.set(Joint::ShoulderL, sh_l + (fc * 0.09 + rc * 0.03) * s * w);
        let _ = g;
    }
    // MOTION5: a two-hand handgun hold rolls the support shoulder forward and in too (the left hand
    // reaches the grip in front of the right hip and at full isosceles extension).
    if let Some(g) = inp.extra.grip.filter(|g| carry.is_none() && !g.long_gun() && g.length_m > 0.0) {
        let w = smoothstep(st.hold) * g.held as i32 as f32;
        pose.set(Joint::ShoulderL, sh_l + (fc * HG_PROTRACT[0] + rc * HG_PROTRACT[1]) * s * w);
    }
    // MOTION6 pickup: the support shoulder drops and reaches toward the item.
    if ap.squat > 0.0 {
        pose.set(Joint::ShoulderL, pose.get(Joint::ShoulderL) + (fc * 0.07 - uc * 0.05 - rc * 0.02) * s * ap.squat);
    }
    let sh_l = pose.get(Joint::ShoulderL);
    let mut caps = Vec::new();
    if inp.extra.grip.is_some() && st.prone < 0.5 {
        crate::fit::body_caps(&pose, &st.props, &mut caps);
    }
    match inp.extra.grip {
        None => {
            // Wave-1 pose (no WeaponGrip on this actor): low-ready long-gun hold.
            let grip_r = anchor + d * 0.19 * s - gu * 0.07 * s;
            let grip_l = anchor + d * 0.42 * s - gu * 0.05 * s - gr * 0.015 * s;
            let (el_r, wr_r) = two_bone(sh_r, grip_r, sk.upper_arm, sk.forearm, rc * 0.6 - uc * 0.8 - fc * 0.1);
            let (el_l, wr_l) = two_bone(sh_l, grip_l, sk.upper_arm, sk.forearm, -rc * 0.4 - uc * 0.9);
            pose.set(Joint::ElbowR, el_r);
            pose.set(Joint::WristR, wr_r);
            pose.set(Joint::FingerTipR, wr_r + (d * 0.75 - gu * 0.35).normalize_or(d) * sk.hand);
            pose.set(Joint::ElbowL, el_l);
            pose.set(Joint::WristL, wr_l);
            pose.set(Joint::FingerTipL, wr_l + (d * 0.3 + gr * 0.4 - gu * 0.6).normalize_or(d) * sk.hand);
        }
        Some(g) => {
            match ap.hold_w {
                // MOTION6: swap on COMBAT's switch clock (holster / draw shares, GEAR hands over at 50 %).
                Some(hw) if g.length_m > 0.0 => st.hold = hw,
                _ => st.hold += ((g.held as i32 as f32) - st.hold) * (dt * 10.0).min(1.0),
            }
            // The model's points only when it matches the grip GEAR reports (same length).
            let gun = st.gun.as_ref().filter(|m| (m.length - g.length_m).abs() < 0.01).map(|m| (st.gun_pts.as_slice(), m.grip_drop));
            let pull = (rc * ap.pull.x + uc * ap.pull.y + fc * ap.pull.z) * s;
            let mut arm = ArmFrame { sk: &sk, sh_r, sh_l, rc, uc, fc, pel: pel_l, d, gr, gu, ads, phase: st.phase, moving, eye, sprint: sprint_k, kick, caps: &caps, gun, npc: inp.extra.npc, crouch: st.crouch, warm: work.filter(|w| w.0.inp.t01 > 0.5).map_or(st.gun_push, |w| st.gun_push.lerp(w.0.gun, 0.15 * (1.0 - work_gun))), pull, port: raise.port, unfold: joints || raise.port > 0.0, soldier, short_arms, known: None, one: low8, hip: if carry == Some(Carry::Heavy) { run8 } else { 0.0 }, swing: st.carry.s * run8, low_out: claw.low_out_m };
            // A guard's gun is fitted to his body every few frames, not every one (225 us on a STOCKY), and glides between.
            let thrifty = soldier && inp.extra.npc && g.long_gun();
            // While he aims or the shot kicks through him it is fitted every frame.
            let kicked = rk.abs() > 0.02 || arm.ads > 0.05;
            if thrifty && !kicked && st.fit_wait > 0 && st.fit_wait <= FIT_EVERY {
                st.fit_wait -= 1;
                st.fit_off += (st.fit_goal - st.fit_off) * (dt * 14.0).min(1.0);
                arm.known = Some(st.fit_off);
            }
            if thrifty {
                arm.warm = st.gun_push * if kicked { 1.0 } else { 0.3 }; // seven frames' worth of settling back into contact
            }
            let mut held = grip_targets(&arm, &g);
            if thrifty && arm.known.is_none() {
                // The first time he takes it as it is; men are apart by their seed.
                let first = kicked || st.fit_goal == Vec3::ZERO;
                st.fit_goal = held.off;
                st.fit_wait = if first { 1 + (st.idle_seed * FIT_EVERY as f32) as u8 % FIT_EVERY } else { FIT_EVERY };
                if first {
                    st.fit_off = held.off;
                } else {
                    st.fit_off += (held.off - st.fit_off) * (dt * 14.0).min(1.0);
                    arm.known = Some(st.fit_off);
                    held = grip_targets(&arm, &g);
                }
            }
            if arm.known.is_none() {
                st.gun_push = held.push;
            }
            let away = holster_targets(&arm, &g);
            let w = smoothstep(st.hold);
            // ---- MOTION6 actions on the held targets (gun pull applied in grip_targets before the clearance)
            let pr = held.palm[0];
            let class = st.action.reload.map(|r| r.plan.class);
            let well = match (class, st.mag_part) {
                (Some(c), Some((off, half))) if matches!(c, crate::action::ReloadClass::PistolMag) => off - Vec3::Y * (half * 0.9),
                (Some(c), Some((off, _))) if matches!(c, crate::action::ReloadClass::SmgMag | crate::action::ReloadClass::RifleMag) => off,
                (Some(c), _) => crate::action::work_points(c).1,
                (None, _) => Vec3::new(0.0, -0.06, 0.12),
            };
            let gun_pt = |v: Vec3| pr + (gr * v.x + gu * v.y + d * v.z) * s;
            let mag_well = gun_pt(well);
            st.action_out.right_palm = pr;
            st.action_out.mag_well = mag_well;
            st.action_out.left_active = false;
            if let Some((ta, tb, bw)) = ap.left {
                use crate::action::Tgt;
                let hold_l = held.palm[1];
                let resolve = |t: Tgt| -> (Vec3, Vec3) {
                    match t {
                        Tgt::Hold => (held.palm[1], held.dir[1]),
                        Tgt::Along(f, v) => (pr + (hold_l - pr) * f + (gr * v.x + gu * v.y + d * v.z) * s, if f > 0.9 { held.dir[1] } else { (d * 0.45 - gu * 0.55 - gr * 0.2).normalize_or(d) }),
                        Tgt::Gun(v) => (gun_pt(v), (d * 0.45 - gu * 0.55 - gr * 0.2).normalize_or(d)),
                        Tgt::Mag(v) => (gun_pt(well + v), (d * 0.35 + gr * 0.25 - gu * 0.6).normalize_or(d)),
                        Tgt::Belt(v) => (pel_l + (rc * v.x + uc * v.y + fc * v.z) * s, (-uc * 0.8 + fc * 0.3).normalize_or(-uc)),
                        Tgt::Chest(v) => (neck + (rc * v.x + uc * v.y + fc * v.z) * s, (fc * 0.7 + rc * 0.5).normalize_or(fc)),
                        Tgt::World(p) => (to_local(p), (-Vec3::Y * 0.8 + fc * 0.4).normalize_or(-Vec3::Y)),
                    }
                };
                let (pa_, da) = resolve(ta);
                let (pb, db) = resolve(tb);
                let mut palm = pa_.lerp(pb, bw);
                if let Some(prev) = st.l_prev {
                    palm = prev.lerp(palm, (dt * 30.0).min(1.0));
                }
                st.l_prev = Some(palm);
                held.palm[1] = palm;
                held.dir[1] = da.lerp(db, bw).normalize_or(db);
                st.action_out.left_active = true;
                // (the requested palm after the 33 ms smoothing: reach = IK miss, not transit lag)
                st.action_out.left_target = palm;
                st.action_out.left_key = pa_.lerp(pb, bw);
            } else {
                st.l_prev = None;
            }
            // Gate 8.2: after a shot the support hand works the pump or the bolt. A reload, a switch or a pick-up
            // takes the hand over; what is left of its way fades out under it.
            {
                let into = |v: Vec3| Vec3::new(v.dot(gr), v.dot(gu), v.dot(d));
                let c = inp.extra.cycle.filter(|_| ap.left.is_none() && ap.hold_w.is_none() && g.held);
                let to = match (c, st.worked) {
                    (Some(c), Some(w)) => w.hand(&c, into(held.palm[1] - pr), s),
                    _ => Default::default(),
                };
                let to = st.cycle.step(c.filter(|_| st.worked.is_some()), to, dt);
                if st.cycle.busy() {
                    held.palm[1] += gr * to.off.x + gu * to.off.y + d * to.off.z;
                    let k = crate::cycle::KNOB_DIR;
                    held.dir[1] = crate::interact::turn_to(held.dir[1], gr * k.x + gu * k.y + d * k.z, to.reach);
                    (st.work_out.palm[0], st.work_out.palm_w[0]) = (-gu - gr * 0.3, to.reach);
                }
            }
            st.action_out.props = ap.props;
            st.action_out.hold_w = st.hold;
            // Swap transit: the firing hand arcs outside the torso (over the shoulder to the sling, beside
            // the hip to the holster) instead of cutting through the chest.
            let via = if g.long_gun() { (rc * 0.20 + uc * 0.12 + fc * 0.06) * s } else { (rc * 0.10 + fc * 0.12 + uc * 0.04) * s };
            let arc_r = if ap.hold_w.is_some() { 4.0 * w * (1.0 - w) } else { 0.0 };
            // A bot's hit knocks the support hand off the weapon for a moment (reads in the main view).
            let release = if inp.extra.npc { (fl * 2.0).min(0.95) } else { 0.0 };
            // MOTION7 stunned: the support hand hangs, then goes to the forehead.
            let release = release.max(stun.w * 0.97 * (1.0 - stun.hand));
            if stun.hand > 0.0 {
                let brow = eye + qh * Vec3::new(-0.035, 0.045, -0.085) * s;
                held.palm[1] = held.palm[1].lerp(brow, stun.hand);
                held.dir[1] = held.dir[1].lerp(qh * Vec3::new(0.75, 0.6, 0.0), stun.hand).normalize_or(Vec3::Y);
                held.pole[1] = held.pole[1].lerp(-rc * 0.8 - uc * 0.5, stun.hand);
            }
            // Wave 8 A2: arms that hold nothing pump. (palm, direction, pole) and weight, right then left.
            let free = |k: usize| -> Option<((Vec3, Vec3, Vec3), f32)> {
                let kind = carry?;
                let on = (1.0 - stun.w) * (1.0 - st.carry.busy);
                let wt = match kind {
                    Carry::Free => on,
                    Carry::OneLow if k == 1 => run8 * w,
                    _ => return None,
                };
                let (sh, side) = if k == 0 { (sh_r, 1.0) } else { (sh_l, -1.0) };
                Some((claw.pump(&sk, sh, [rc, uc, fc], side, -side * st.carry.s, st.carry.vn), wt))
            };
            let mix = |a: Vec3, b: Vec3| a.lerp(b, w);
            let mixd = |a: Vec3, b: Vec3| if carry.is_some() { crate::interact::turn_to(a, b, w) } else { a.lerp(b, w).normalize_or(b) };
            let mut drawn = [(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO); 2];
            for k in 0..2 {
                drawn[k] = if k == 1 && release > 0.01 {
                    let wl = w * (1.0 - release);
                    (away.palm[k].lerp(held.palm[k], wl), if carry.is_some() { crate::interact::turn_to(away.dir[k], held.dir[k], wl) } else { away.dir[k].lerp(held.dir[k], wl).normalize_or(held.dir[k]) }, away.pole[k].lerp(held.pole[k], wl))
                } else {
                    let arc = if k == 0 { via * arc_r } else { Vec3::ZERO };
                    (mix(away.palm[k], held.palm[k]) + arc, mixd(away.dir[k], held.dir[k]), mix(away.pole[k], held.pole[k]))
                };
                if let Some((p, x)) = free(k) {
                    let q = drawn[k];
                    drawn[k] = (q.0.lerp(p.0, x), q.1.lerp(p.1, x).normalize_or(p.1), q.2.lerp(p.2, x));
                }
            }
            if let Some(kind) = carry {
                let into = |v: Vec3| Vec3::new(v.dot(rc), v.dot(uc), v.dot(fc));
                let out = |v: Vec3| rc * v.x + uc * v.y + fc * v.z;
                let g = st.carry.glide(&claw, kind, [0, 1].map(|k| (into(drawn[k].0 - neck), into(drawn[k].1), into(drawn[k].2))), dt);
                for k in 0..2 {
                    drawn[k] = (neck + out(g[k].0), out(g[k].1), out(g[k].2));
                }
            }
            // Wave 8 A1: the working hand, its elbow and its shoulder go to the thing.
            let (mut sh_r, mut sh_l) = (sh_r, sh_l);
            if let Some((ws, b, _, _, main, other, n)) = work {
                let fade = smoothstep(ws.w);
                for (left, to) in [(ws.left, Some(main)), (!ws.left, other)] {
                    let Some((palm, dir, look)) = to else { continue };
                    let k = left as usize;
                    let r = b.reach * fade;
                    let (sh, js, side) = if left { (&mut sh_l, Joint::ShoulderL, -1.0) } else { (&mut sh_r, Joint::ShoulderR, 1.0) };
                    let (home, hd, pole) = drawn[k];
                    let p = (home - n * b.back * s * fade).lerp(palm, r);
                    let hd = crate::interact::turn_to(hd, dir, r);
                    let mut wrist = p - hd * PALM_AT * sk.hand;
                    // Shoulder blade: a little always, more when the arm is almost straight.
                    let arm_l = sk.upper_arm + sk.forearm;
                    let v = wrist - *sh;
                    let more = (v.length() - arm_l * crate::interact::STRAIGHT).max(0.0);
                    let far = ((v.length() / arm_l - 0.55) / 0.25).clamp(0.0, 1.0);
                    if let Some(w) = st.work.as_mut().filter(|_| r > 0.15) {
                        w.short = (w.short + ((more - 0.07 * s).max(0.0) - if more < 0.05 * s { 0.02 * s } else { 0.0 }) * (dt * 40.0).min(1.0)).clamp(0.0, 0.25 * s);
                    }
                    *sh += v.normalize_or(n) * ((ilaw.blade_m * s * far).max(more).min(0.09 * s) * r);
                    pose.set(js, *sh);
                    // Not through his own shoulder on the way.
                    let dmin = (sk.upper_arm.powi(2) + sk.forearm.powi(2) - 2.0 * sk.upper_arm * sk.forearm * 40f32.to_radians().cos()).sqrt();
                    let v = wrist - *sh;
                    if r > 0.0 {
                        // (soft on the way, exact at the thing)
                        let soft = 0.05 * s * (1.0 - r) + 1e-4;
                        let x = (v.length() - dmin) / soft;
                        let len = dmin + soft * if x > 20.0 { x } else { x.exp().ln_1p() };
                        wrist = *sh + v.normalize_or(n) * (v.length() + (len - v.length()) * smoothstep(r * 5.0));
                    }
                    let pole = crate::interact::elbow_side(wrist - *sh, rc * side, pole, r, ws.elbow[!left as usize], dt);
                    if let Some(w) = st.work.as_mut() {
                        w.elbow[!left as usize] = Some(pole);
                    }
                    drawn[k] = (wrist + hd * PALM_AT * sk.hand, hd, pole);
                    (st.work_out.palm[!left as usize], st.work_out.palm_w[!left as usize]) = (look, r);
                }
            }
            for (side, sh, je, jw, jf) in [(1.0f32, sh_r, Joint::ElbowR, Joint::WristR, Joint::FingerTipR), (-1.0, sh_l, Joint::ElbowL, Joint::WristL, Joint::FingerTipL)] {
                let k = if side > 0.0 { 0 } else { 1 };
                let (palm, hd, pole) = drawn[k];
                // GEAR reads palm = Wrist + 0.42 (FingerTip - Wrist); hand axis = FingerTip - Wrist
                // (right hand: exactly the bore direction `d`).
                let mut wrist = palm - hd * PALM_AT * sk.hand;
                if k == 1 && stun.w > 0.0 {
                    // On its way to the forehead the hand passes in front of the shoulder, not through it.
                    let (la, lb) = (sk.upper_arm, sk.forearm);
                    let dmin = (la * la + lb * lb - 2.0 * la * lb * 40f32.to_radians().cos()).sqrt();
                    let v = wrist - sh;
                    if v.length() < dmin {
                        let out = v - fc * v.dot(fc);
                        wrist = sh + out + fc * (dmin * dmin - out.length_squared()).max(0.0).sqrt();
                    }
                }
                if k == 1 && (stun.w > 0.0 || st.stun_wrist.is_some()) {
                    // A dazed hand has a top speed; the limit stays on until it is back on the gun.
                    let goal = wrist;
                    if let Some(was) = st.stun_wrist {
                        wrist = was + (goal - was).clamp_length_max(crate::stun::HAND_M_S * s * dt);
                    }
                    st.stun_wrist = (stun.w > 0.0 || wrist.distance(goal) > 0.002).then_some(wrist);
                }
                let pole = if carry.is_some() {
                    let v = wrist - sh;
                    let into = |v: Vec3| Vec3::new(v.dot(rc), v.dot(uc), v.dot(fc));
                    let p = st.carry.swivel(k, into(v), into(pole), dt);
                    rc * p.x + uc * p.y + fc * p.z
                } else {
                    pole
                };
                let (el, wr) = two_bone(sh, wrist, sk.upper_arm, sk.forearm, pole);
                pose.set(je, el);
                pose.set(jw, wr);
                pose.set(jf, wr + hd * sk.hand);
                if k == 1 {
                    st.action_out.left_palm = wr + hd * PALM_AT * sk.hand;
                }
                if let Some((ws, ..)) = work.filter(|x| x.0.left == (k == 1)) {
                    st.work_out.hand = wr + hd * sk.hand * if ws.inp.act == crate::interact::Act::Flip { 1.0 } else { PALM_AT };
                }
            }
        }
    }

    // ---- MOTION7 dodge roll: the folded body over the crouching one --------------------------------
    if let Some(t) = inp.extra.roll {
        let w = crate::roll::weight(t);
        if w > 0.0 {
            let rp = crate::roll::pose(&sk, t);
            for (a, b) in pose.joints.iter_mut().zip(rp.joints) {
                *a = a.lerp(b, w);
            }
            if w < 1.0 {
                bend_limbs(&sk, &mut pose);
                co_body::enforce_lengths(&mut pose, &st.props);
                limit_ankles(&mut pose);
                let lo = [Joint::HeelL, Joint::HeelR, Joint::BallL, Joint::BallR].map(|j| pose.get(j).y).into_iter().fold(f32::MAX, f32::min) - sk.sole_y;
                if lo < 0.0 {
                    pose.joints.iter_mut().for_each(|p| p.y -= lo);
                }
            }
        }
        for n in crate::roll::NOISE_S {
            if st.roll_t.is_none_or(|l| l < n) && t >= n {
                st.footfalls.push(Footfall { foot: 0, pos: root, speed: prm.top_run, kind: FootfallKind::Step });
            }
        }
        // The feet start afresh under the hips when he comes up.
        if (crate::roll::CANCEL_S..crate::roll::FREE_S).contains(&t) {
            for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
                let mut f = FootState { ball: rest_ball(side), yaw: yaw + toe_out(side), ..Default::default() };
                plant(&sk, &mut f, ground);
                st.feet[i] = f;
            }
            st.moving = false;
        }
    }
    st.roll_t = inp.extra.roll;

    // ---- prone blend -------------------------------------------------------------------------
    if st.prone > 0.001 {
        let crawl_amt = (speed / 0.3).min(1.0);
        let prev_crawl = st.crawl_phase;
        st.crawl_phase = (st.crawl_phase + speed / (0.5 * s) * TAU * dt) % TAU;
        // One crawl "step" (knee + elbow drag) per half crawl cycle.
        if st.prone > 0.5 && crawl_amt > 0.3 && inp.grounded && ((prev_crawl / PI).floor() != (st.crawl_phase / PI).floor()) {
            st.footfalls.push(Footfall { foot: (st.crawl_phase >= PI) as usize, pos: root, speed, kind: FootfallKind::Crawl });
        }
        let mut pp = prone_pose(&sk, st.crawl_phase, crawl_amt, pa);
        fit_prone_to_ground(&mut pp, root, yaw, ground);
        let t = smoothstep(st.prone);
        for j in 0..Joint::COUNT {
            pose.joints[j] = pose.joints[j].lerp(pp[j], t);
        }
    }

    // ---- hit reactions (additive) -----------------------------------------------------------
    for j in 0..Joint::COUNT {
        pose.joints[j] += st.hits.off[j];
    }
    pose.root_offset = Vec3::new(0.0, pel_y - root.y - sk.stand_pelvis, 0.0);
    // MOTION6: cue points (character-local): magazine at the well (pistol: falls free) or in the support
    // hand (rifles / SMGs strip and drop it, revolver loader), shells at the hand, kick at the foot.
    for c in cues_now {
        use crate::action::{Cue, ReloadClass};
        let o = &st.action_out;
        let at = match c {
            Cue::MagOut | Cue::MagIn => o.mag_well,
            Cue::MagDrop => {
                if st.action.reload.is_some_and(|r| r.plan.class == ReloadClass::PistolMag) || st.action_out.mag_well == Vec3::ZERO {
                    o.mag_well
                } else {
                    o.left_palm
                }
            }
            Cue::KickContact | Cue::KickDone => o.kick_ball,
            Cue::CasesOut | Cue::Rack | Cue::BreakOpen | Cue::BreakClose | Cue::CylOut | Cue::CylIn | Cue::BoltOpen | Cue::BoltClose | Cue::ReloadDone => o.right_palm,
            Cue::ShellIn | Cue::PickupGrab | Cue::PickupDone => o.left_palm,
        };
        st.action_cues.push((c, at));
    }

    // ---- outputs --------------------------------------------------------------------------
    let contact = if !inp.grounded {
        0.0
    } else if st.prone > 0.5 {
        1.0
    } else {
        st.feet.iter().map(|f| if f.planted { 1.0 - 0.35 * f.heel_up.min(1.0) } else { 0.0 }).sum::<f32>() * 0.5
    };
    let comp = (-st.pel_x / (0.25 * sk.leg)).clamp(0.0, 1.0);
    let mut bal = 1.0 - 0.32 * (speed / prm.top_sprint.max(0.1)).powf(1.5).min(1.2) - 0.45 * comp - 0.55 * st.hits.stagger - 0.12 * prm.load - 0.12 * st.lean.abs() + 0.06 * st.crouch;
    if !inp.grounded {
        bal = 0.25 - 0.1 * prm.load - 0.55 * st.hits.stagger;
    } else if st.prone > 0.5 {
        bal = bal.max(0.92 - 0.3 * speed.min(1.0) - 0.3 * st.hits.stagger);
    } else {
        bal *= 0.75 + 0.25 * contact;
    }
    st.foot_contact = contact.clamp(0.0, 1.0);
    st.balance = bal.clamp(0.0, 1.0);
    st.mode = classify(speed, &prm, inp.grounded, sneak, st.crouch, st.prone);
    st.last_root = root;
    st.was_grounded = inp.grounded;
    st.last_yaw = yaw;
    pose
}

impl GripInput {
    /// Long gun (stock + fore-end: rifle, SMG, shotgun, sniper) vs handgun. GEAR flags pistols
    /// `two_handed` too (two-hand cup grip) with foregrip == grip, so classify by geometry.
    pub fn long_gun(&self) -> bool {
        self.foregrip_from_butt - self.grip_from_butt > 0.05 && self.length_m > 0.40
    }

    /// MOTION5: compact / stamped SMGs and short carbines (short fore-end): carried at the two-hand
    /// low ready even at a sprint, and pointed further outboard so the support hand reads.
    pub fn short_long_gun(&self) -> bool {
        self.long_gun() && (self.foregrip_from_butt - self.grip_from_butt < 0.26 || self.length_m < 0.70)
    }
}

/// MOTION7: skull against girdle, rad.
const SKULL: f32 = crate::turn::SKULL_MAX_DEG * PI / 180.0;
/// MOTION7: how far the pelvis turns on planted feet, rad (25 deg).
const PEL_YAW: f32 = 0.436;

/// MOTION5: low-ready muzzle yaw outboard (right) of the aim, rad: short long guns / rifles / handguns.
pub const SHORT_OUTBOARD: f32 = 0.80;
pub const LONG_OUTBOARD: f32 = 0.22;
pub const HANDGUN_OUTBOARD: f32 = 0.60;
/// MOTION5: sprint carry of short guns and handguns: bore pitch (rad, muzzle down) and min outboard yaw.
pub const SPRINT_LOW: f32 = -0.70;
pub const SPRINT_LOW_OUTBOARD: f32 = 0.30;
/// MOTION5: rifle port arms (forward, up, left) components of the bore at a sprint.
pub const PORT: [f32; 3] = [0.30, 0.60, 0.75];
/// MOTION5: rifle port arms butt offset from the shoulder pocket (down, forward, right; x scale).
pub const PORT_BUTT: [f32; 3] = [0.25, 0.12, 0.15];
/// MOTION5: handgun low ready, right of the hip line (x scale) and the isosceles arm extension
/// (share of upper arm + forearm from the shoulder to the wrist).
pub const HG_LOW_OUT: f32 = 0.14;
pub const ISO_EXT: f32 = 0.98;
/// MOTION5: ADS cheek weld — how far the butt may move in toward the face (x scale, m).
/// Frames between two exact fits of a guard's rifle.
const FIT_EVERY: u8 = 5;
pub const WELD_IN: f32 = 0.03;
/// Soldier bodies: how far the head bows to the stock, and how near the butt plate comes to the flesh of his own shoulder, m.
const SOLDIER_BOW: f32 = 0.025;
const POCKET_GAP: f32 = 0.02;
/// MOTION5: ADS head cant (rad) and lateral neck flex toward the stock (x scale, m) on top of the
/// cheek weld, so the right eye comes over the bore (V3 eye 9-12 cm left of it).
pub const WELD_CANT: f32 = 0.25;
pub const WELD_SHIFT: f32 = 0.06;
/// MOTION5: extra trunk lean at a sprint (rad; MOTION3 0.36 = 17-21 deg total, jury J28 asks 10-15:
/// 0.22 = 13-16 deg).
pub const SPRINT_LEAN: f32 = 0.22;
/// MOTION5: short long guns' low-ready bore pitch (rad; rifles -0.56).
pub const SHORT_LOW: f32 = -0.68;
/// MOTION5: support shoulder roll forward / in with a two-hand handgun hold (x scale, m).
pub const HG_PROTRACT: [f32; 2] = [0.09, 0.05];

/// MOTION6: pickup squat (share of the leg the pelvis drops, on top of the crouch) and trunk lean (rad).
pub const PICK_SQUAT: f32 = 0.55;
pub const PICK_LEAN: f32 = 1.0;

/// Palm position along the hand (wrist -> finger tip), shared with GEAR's `place_gear`.
pub const PALM_AT: f32 = 0.42;
/// MOTION4: bots' hit reaction gain (torso throw, knee dip, weapon knocked down) over the player's.
pub const NPC_FLINCH_GAIN: f32 = 2.2;
/// MOTION4: low-ready muzzle yaw outboard (right) of the aim for long guns (rad; handguns half).
pub const LOW_READY_OUTBOARD: f32 = 0.30;
/// MOTION4: support palm above the firing palm's bore drop (GEAR: grip 6.5-7 cm, fore-grip 3.5 cm).
pub const FORE_LIFT: f32 = 0.03;

/// Upper-body frame the arm targets are built in (character-local).
struct ArmFrame<'a> {
    sk: &'a Skeleton,
    sh_r: Vec3,
    sh_l: Vec3,
    /// Chest right / up / forward.
    rc: Vec3,
    uc: Vec3,
    fc: Vec3,
    pel: Vec3,
    /// Weapon bore direction, its right and up.
    d: Vec3,
    gr: Vec3,
    gu: Vec3,
    ads: f32,
    phase: f32,
    moving: bool,
    /// Eye point (sight line for the pistol isosceles), sprint port-arms blend, recoil push-back (m).
    eye: Vec3,
    sprint: f32,
    kick: f32,
    /// MOTION4: body capsules (character-local) the weapon is kept out of (empty = no clearance).
    caps: &'a [(BodyPart, co_core::Capsule)],
    /// MOTION4: GEAR model sample points (weapon-local) + its grip drop, when known.
    gun: Option<(&'a [Vec3], f32)>,
    /// Bots use the cheap simplified clearance (seen from afar; the dense one is ~50 us).
    npc: bool,
    /// 0..1 crouch blend (the pistol low ready rises above the thighs).
    crouch: f32,
    /// Last frame's clearance push (warm start).
    warm: Vec3,
    /// MOTION6: action pull of the whole weapon (reload: in toward the chest), before the clearance.
    pull: Vec3,
    /// MOTION7: 0..1 port arms of the challenge.
    port: f32,
    /// MOTION7: keep the support elbow under 142 deg (rifle port arms folded it to 167).
    unfold: bool,
    /// Wave 6 (A2): one of the three soldier bodies: the pocket is found on his own shoulder.
    soldier: bool,
    /// 0 = short arms .. 1 = the agent's or longer.
    short_arms: f32,
    /// How far the gun stands off its plain place on this body, (right, up, forward) of the chest: solved some frames ago.
    known: Option<Vec3>,
    /// Wave 8 A2: 0..1 handgun low beside the thigh in one hand, heavy gun at the hip; arm swing (+ = left forward).
    one: f32,
    hip: f32,
    swing: f32,
    low_out: f32,
}

/// MOTION4 clearance of the weapon whose bore point at the butt is `butt` (MOTION's palm rule:
/// palm = butt + d * gfb - gu * 0.065 s): GEAR's real model when known, else the simplified stock.
fn clear(a: &ArmFrame, butt: Vec3, gfb: f32, len: f32) -> Vec3 {
    clear_from(a, butt, gfb, len, a.warm)
}

fn clear_from(a: &ArmFrame, butt: Vec3, gfb: f32, len: f32, warm: Vec3) -> Vec3 {
    if a.caps.is_empty() {
        return Vec3::ZERO;
    }
    match a.gun {
        Some((pts, drop)) if !a.npc || a.soldier => {
            // GEAR places the model from the palm with the model's own grip drop.
            let palm = butt + a.d * gfb - a.gu * 0.065 * a.sk.s;
            let origin = palm - a.d * gfb + a.gu * drop;
            crate::fit::clear_points(pts, origin, a.d, a.gu, len, a.caps, warm)
        }
        _ => crate::fit::clear_gun(butt, a.d, a.gu, len, gfb, a.caps),
    }
}

/// Palm targets, hand (finger) directions and elbow poles: index 0 = right, 1 = left.
struct ArmTargets {
    palm: [Vec3; 2],
    dir: [Vec3; 2],
    pole: [Vec3; 2],
    /// MOTION4: clearance push applied to the weapon (m, character-local; telemetry).
    push: Vec3,
    /// MOTION7: push and way across together, (right, up, forward) of the chest.
    off: Vec3,
}

/// Weapon in the hands. Firing (right) palm on the grip, support (left) palm on the
/// foregrip, both on the bore line `d`: palm_L = palm_R + d * (foregrip - grip) (GEAR's rule).
/// Long guns: butt in the shoulder pocket (forward/low at the hip, tucked at ADS).
/// Pistols: two-handed cup grip in front of the sternum, arms extending with ADS.
/// If the support hand cannot reach, the weapon slides back along the bore until it does.
fn grip_targets(a: &ArmFrame, g: &GripInput) -> ArmTargets {
    let (sk, d, gr, gu) = (a.sk, a.d, a.gr, a.gu);
    let s = sk.s;
    let reach = (sk.upper_arm + sk.forearm) * 0.97;
    let half_hand = PALM_AT * sk.hand;
    let pole_r = a.rc * 0.6 - a.uc * 0.8 - a.fc * 0.1;
    // MOTION4: the support elbow flares out-and-down so the left arm reads past the torso from the
    // over-the-shoulder camera ("both hands on the gun" seen from behind).
    let pole_l = -a.rc * 0.75 - a.uc * 0.65;
    if g.long_gun() {
        let gfb = if g.grip_from_butt > 0.0 { g.grip_from_butt } else { 0.25 * s };
        let ffb = if g.foregrip_from_butt > gfb + 0.05 { g.foregrip_from_butt } else { gfb + 0.30 * s };
        // Butt in the shoulder pocket; at ADS it rises to a cheek weld (bore ~5 cm under the eye,
        // stock comb at the right cheek; the head tilts onto it).
        let anchor = a.sh_r + a.fc * (0.05 - 0.04 * a.ads) * s - a.rc * (0.05 + 0.03 * a.ads) * s + a.uc * (0.08 * a.ads - 0.02) * s;
        // MOTION3 cheek weld: at ADS / firing the bore runs 5.5 cm under the right eye and the butt
        // plate sits 17 cm behind the eye along the bore (the head is tilted onto the comb).
        // MOTION4: the butt stays IN the shoulder pocket (in front of the shoulder, on the vest) and
        // only rises / moves in toward the face (shrug + head down onto the comb) until the bore runs
        // ~5.5 cm under the right eye; MOTION3 hung it 17 cm behind the eye, i.e. inside the skull.
        let pocket = a.sh_r + a.fc * 0.07 * s - a.rc * 0.04 * s + a.uc * 0.03 * s;
        let want = a.eye + a.rc * 0.03 * s - gu * 0.055 * s;
        let dv = want - pocket;
        let weld = pocket + gu * dv.dot(gu).clamp(-0.03 * s, 0.09 * s) + gr * dv.dot(gr).clamp(-WELD_IN * s, 0.03 * s);
        let anchor = anchor.lerp(weld, smoothstep(a.ads));
        // Sprint port arms (rifles): the butt drops to the right hip, the gun lies across the chest.
        // Short guns stay at the low ready at a sprint (MOTION5). Low ready keeps the butt tucked in
        // the pocket (the support hand then reaches the fore-end).
        let port_k = if g.short_long_gun() { 0.0 } else { a.sprint }.max(a.port);
        let butt = anchor + (-d * 0.02 - gu * 0.03) * (1.0 - a.ads) * s + (-a.uc * PORT_BUTT[0] + a.fc * PORT_BUTT[1] + a.rc * PORT_BUTT[2]) * s * port_k;
        // Wave 8 A2: a heavy gun rides at the hip, its butt under the elbow.
        let butt = butt.lerp(a.pel + a.rc * (sk.hip_half + 0.13 * s) + a.uc * 0.26 * s - a.fc * 0.06 * s, a.hip);
        // On a soldier the plate goes to the nearest flesh of chest and shoulder, not to a place beside the joint.
        let butt = if a.soldier && a.ads > 0.0 {
            let plate = butt - gu * 0.03;
            let near = a.caps.iter().filter(|c| matches!(c.0, BodyPart::Chest | BodyPart::ShoulderR)).map(|c| {
                let v = c.1.closest_on_segment(plate) - plate;
                (v.length() - c.1.radius, v.normalize_or_zero())
            });
            let (gap, to) = near.min_by(|x, y| x.0.total_cmp(&y.0)).unwrap_or((0.0, Vec3::ZERO));
            butt + to * (gap - POCKET_GAP + 0.022 * (1.0 - a.short_arms)).max(0.0) * smoothstep(a.ads)
        } else {
            butt
        };
        // Palm 6.5 cm under the bore (GEAR's grip_drop 0.065-0.07).
        let mut pr = butt + d * gfb - gu * 0.065 * s;
        // The support palm lies UNDER the handguard, across it, fingers up the far side (BODY2, `co_body::hands::on_gun`). At
        // port arms the gun stands upright and the old grip from below stays.
        let dir_l = (d * 0.65 + gr * 0.75 + gu * 0.05).normalize_or(d).lerp((d * 0.55 + gr * 0.25 - gu * 0.55).normalize_or(d), a.port).normalize_or(d);
        // MOTION4: the support palm sits under the handguard (GEAR's fore-grip point is 3.5 cm under
        // the bore, the firing palm 6.5-7 cm): it was 3-3.5 cm low of the fore-grip.
        let mut pl = pr + d * (ffb - gfb) + gu * FORE_LIFT * s;
        // Out of reach: slide the weapon back into the shoulder (<= 8 cm), then the support
        // hand slides back along the fore-end (stays on the bore line).
        let mut slid = 0.0;
        for _ in 0..3 {
            let over_l = (pl - dir_l * half_hand - a.sh_l).length() - reach;
            if over_l <= 0.0 {
                break;
            }
            let back = (over_l * 1.1).min(0.08 - 0.05 * a.ads * (1.0 - a.short_arms) - slid);
            if back > 1e-4 {
                pr -= d * back;
                pl -= d * back;
                slid += back;
            } else {
                // Largest t along -d that brings the wrist within reach (closed form on the line).
                let w0 = pl - dir_l * half_hand - a.sh_l;
                let b = w0.dot(d);
                let c = w0.length_squared() - reach * reach;
                let disc = (b * b - c).max(0.0);
                let t = (b - disc.sqrt()).max(0.0);
                pl -= d * t.min(ffb - gfb - 0.08);
                break;
            }
        }
        if a.unfold {
            let (u, f) = (sk.upper_arm, sk.forearm);
            let dmin = (u * u + f * f - 2.0 * u * f * 38f32.to_radians().cos()).sqrt();
            for _ in 0..4 {
                let short = dmin - (pl - dir_l * half_hand - a.sh_l).length();
                if short <= 0.0 {
                    break;
                }
                pr += a.fc * (short + 0.002);
                pl += a.fc * (short + 0.002);
            }
        }
        // Recoil: the whole weapon (both hands) is driven back with the shoulder (before the
        // clearance, so the kick never drives the butt INTO the shoulder: the body takes it).
        pr -= d * a.kick;
        pl -= d * a.kick;
        pr += a.pull;
        pl += a.pull;
        // MOTION4: keep the stock/receiver/magazine out of the cheek, vest and shoulder (capsule
        // clearance on GEAR's model: a translation, so the bore keeps its direction).
        let before = pr;
        let push = match a.known {
            Some(k) => a.rc * k.x + a.uc * k.y + a.fc * k.z,
            None => clear(a, pr - d * gfb + gu * 0.065 * s, gfb, g.length_m.max(gfb + 0.1)),
        };
        pr += push;
        pl += push;
        // Short arms on broad shoulders: the whole gun comes across to the support hand until it reaches the handguard.
        for _ in 0..if a.soldier && a.known.is_none() { 4 } else { 0 } {
            let over = (pl - dir_l * half_hand - a.sh_l).length() - reach;
            if over <= 0.002 {
                break;
            }
            let v = -a.rc * (over * 1.3).min(0.05) * (1.0 - a.ads);
            // (not into `push`: that one is next frame's warm start, and this way across would add up)
            let again = v + clear_from(a, pr + v - d * gfb + gu * 0.065 * s, gfb, g.length_m.max(gfb + 0.1), Vec3::ZERO);
            pr += again;
            pl += again;
        }
        let off = pr - before;
        let off = Vec3::new(off.dot(a.rc), off.dot(a.uc), off.dot(a.fc));
        // The support hand stays on the fore-end; if the push took it out of reach it slides back
        // along the handguard (never off the gun).
        let over_l = (pl - dir_l * half_hand - a.sh_l).length() - reach;
        if over_l > 0.0 {
            let w0 = pl - dir_l * half_hand - a.sh_l;
            let b = w0.dot(d);
            let c = w0.length_squared() - reach * reach;
            let t = (b - (b * b - c).max(0.0).sqrt()).max(0.0);
            pl -= d * t.min(((pl - pr).dot(d) - 0.08).max(0.0));
        }
        ArmTargets { palm: [pr, pl], dir: [d, dir_l], pole: [pole_r, pole_l], push, off }
    } else {
        // Pistol (MOTION3): two-hand low ready = gun in front of the right hip (a hand right of the
        // centre line so it reads from the over-the-shoulder camera), muzzle 36 deg down-forward,
        // support hand cupping; ADS / firing = isosceles: both arms extended with soft elbows,
        // sights on the eye line, centred under the eyes.
        // MOTION4: a hand higher (belt buckle -> lower ribs) so a crouched low ready clears the thighs.
        let low = a.pel + a.rc * (sk.hip_half + (HG_LOW_OUT - 0.07 * (1.0 - a.short_arms)) * s) + a.fc * 0.30 * s + a.uc * (0.17 + 0.10 * a.crouch) * s;
        let base = a.eye - gu * 0.075 * s;
        // MOTION5 (H1 "pistols at full extension when aiming"): the wrist goes out to ISO_EXT of the
        // arm (V3 0.93 = 43 deg of elbow bend, read as "bent, compressed at the chest/face").
        let iso_r = (sk.upper_arm + sk.forearm) * ISO_EXT;
        let w0 = base - d * half_hand - a.sh_r;
        let b = w0.dot(d);
        let c = w0.length_squared() - iso_r * iso_r;
        let t = -b + (b * b - c).max(0.0).sqrt();
        let iso = base + d * t.max(0.1 * s);
        // MOTION7 challenge, first beat: pistol beside the right shoulder, muzzle up.
        let high = a.sh_r + (a.rc * 0.02 + a.fc * 0.30 - a.uc * 0.06) * s;
        let mut pr = low.lerp(iso, a.ads).lerp(high, a.port);
        // Wave 8 A2: one hand, low beside the thigh; it swings a little with the right arm's side of the step.
        let thigh = a.pel + a.rc * (sk.hip_half + a.low_out * s) + a.uc * 0.03 * s + a.fc * (0.05 - 0.05 * a.swing) * s;
        pr = pr.lerp(thigh, a.one);
        // MOTION5: at a sprint the pistol stays in both hands at the low ready (no one-hand pump).
        let pump = 0.0f32;
        pr += a.fc * (0.08 * s * pump * a.sprint);
        let over = (pr - d * half_hand - a.sh_r).length() - reach.max(iso_r);
        if over > 0.0 {
            pr -= d * over * 1.1;
        }
        pr += a.pull;
        // MOTION4: keep the gun and the gun hand out of the thighs / belly (crouched low ready).
        let butt = pr - d * g.grip_from_butt.max(0.03) + gu * 0.06 * s;
        let push = clear(a, butt, g.grip_from_butt.max(0.03), g.length_m.max(0.12));
        let pr = pr + push - d * a.kick;
        // MOTION4 (J20: thumbs-forward for 1985+, and a tighter two-hand grip everywhere): the
        // support palm lies against the left grip panel, heels of the hands together.
        let cup = pr - gr * 0.026 * s - gu * 0.012 * s + d * 0.006 * s;
        let pump_l = a.sh_l - a.uc * 0.36 * s + a.fc * (0.10 - 0.16 * pump) * s + a.rc * 0.04 * s;
        let _ = pump_l;
        let pl = cup;
        let dir_l = (d * 0.6 + gr * 0.3 - gu * 0.4).normalize_or(d);
        ArmTargets { palm: [pr, pl], dir: [d, dir_l], pole: [a.rc * 0.7 - a.uc * 0.7, -a.rc * 0.8 - a.uc * 0.6], push, off: Vec3::ZERO }
    }
}

/// Weapon away (`held == false`): long gun slung on the right shoulder (the firing hand
/// reaches up and back to the sling), pistol in a right-hip holster; unarmed (length 0) =
/// both arms hang and swing with the gait. Support hand hangs at the side.
fn holster_targets(a: &ArmFrame, g: &GripInput) -> ArmTargets {
    let sk = a.sk;
    let s = sk.s;
    let reach = sk.upper_arm + sk.forearm;
    let swing = if a.moving { (a.phase * TAU).sin() * 0.14 * s } else { 0.0 };
    let hang = |sh: Vec3, sw: f32| sh - a.uc * (reach * 0.93 + 0.5 * sk.hand) + a.fc * (0.03 * s + sw) + a.rc * 0.0;
    let hang_l = hang(a.sh_l, swing) - a.rc * 0.04 * s;
    let down = -a.uc;
    if g.length_m <= 0.0 {
        let hang_r = hang(a.sh_r, -swing) + a.rc * 0.04 * s;
        return ArmTargets { palm: [hang_r, hang_l], dir: [down, down], pole: [-a.fc + a.rc * 0.3, -a.fc - a.rc * 0.3], push: Vec3::ZERO, off: Vec3::ZERO };
    }
    if g.long_gun() {
        // Hand at the sling behind the right shoulder (MOTION6: lower and further back, ~17 cm from GEAR's
        // back-carry grip, so the hand-over at 50 % of the holster is short; elbow up and out).
        let pr = a.sh_r - a.fc * 0.13 * s - a.uc * 0.14 * s - a.rc * 0.03 * s;
        ArmTargets { palm: [pr, hang_l], dir: [(a.uc * 0.3 - a.fc * 0.7).normalize_or(a.uc), down], pole: [a.rc * 0.7 + a.uc * 0.45 - a.fc * 0.1, -a.fc - a.rc * 0.3], push: Vec3::ZERO, off: Vec3::ZERO }
    } else {
        // Hand on the holster at the right hip.
        let pr = a.pel + a.rc * (sk.hip_half + 0.09 * s) - a.uc * 0.04 * s + a.fc * 0.01 * s;
        ArmTargets { palm: [pr, hang_l], dir: [down, down], pole: [-a.fc * 0.8 + a.rc * 0.3, -a.fc - a.rc * 0.3], push: Vec3::ZERO, off: Vec3::ZERO }
    }
}

/// Prone on uneven ground: tilt the lying body to the ground line between its head end and
/// its feet end (|tilt| <= 0.5 rad), lift it onto that line, then clamp every joint above the
/// ground under it by 60 % of its flat-ground height (steps under the chest, slopes, kerbs).
fn fit_prone_to_ground(pp: &mut [Vec3; Joint::COUNT], root: Vec3, yaw: f32, ground: &dyn Fn(f32, f32) -> f32) {
    let q = Quat::from_rotation_y(yaw);
    let gl = |p: Vec3| {
        let w = root + q * p;
        ground(w.x, w.z) - root.y
    };
    let head_z = pp[Joint::HeadTop.index()].z.min(pp[Joint::Head.index()].z);
    let feet_z = pp[Joint::ToeTipL.index()].z.max(pp[Joint::ToeTipR.index()].z);
    let len = (feet_z - head_z).max(0.5);
    // Sample a little inside each end (the ends hang over edges).
    let gh = gl(Vec3::new(0.0, 0.0, head_z + 0.15 * len));
    let gf = gl(Vec3::new(0.0, 0.0, feet_z - 0.15 * len));
    let span = 0.7 * len;
    let tilt = ((gh - gf) / span).atan().clamp(-0.5, 0.5);
    let pivot_z = pp[Joint::Pelvis.index()].z;
    // Ground line through (zh, gh) and (zf, gf), evaluated under the pelvis.
    let zh = head_z + 0.15 * len;
    let lift = gh + (gf - gh) / span * (pivot_z - zh);
    let flat = *pp;
    if tilt.abs() > 1e-4 || lift.abs() > 1e-4 {
        let qx = Quat::from_rotation_x(tilt);
        let pivot = Vec3::new(0.0, 0.0, pivot_z);
        for p in pp.iter_mut() {
            *p = pivot + qx * (*p - pivot) + Vec3::Y * lift;
        }
    }
    for (j, p) in pp.iter_mut().enumerate() {
        let g = gl(*p);
        let min_h = flat[j].y.max(0.0) * 0.6;
        if p.y < g + min_h {
            p.y = g + min_h;
        }
    }
}

/// Prone / crawl pose, character-local (body lying along -Z, legs toward +Z).
fn prone_pose(sk: &Skeleton, phase: f32, crawl: f32, pitch: f32) -> [Vec3; Joint::COUNT] {
    use Joint::*;
    let s = sk.s;
    let mut j = [Vec3::ZERO; Joint::COUNT];
    let pel = Vec3::new(0.0, 0.14 * s, 0.10 * s);
    j[Pelvis.index()] = pel;
    let td = Vec3::new(0.0, 0.10, -1.0).normalize();
    let mut cur = pel;
    for (jj, l) in [(SpineLower, 0), (SpineMid, 1), (Chest, 2)] {
        cur += td * sk.spine[l];
        j[jj.index()] = cur;
    }
    let neck = cur + Vec3::new(0.0, 0.45, -1.0).normalize() * sk.spine[3];
    j[Neck.index()] = neck;
    let hd = Vec3::new(0.0, (0.8 + 0.4 * pitch).max(0.3), -1.0).normalize();
    let head = neck + hd * sk.spine[4];
    j[Head.index()] = head;
    j[HeadTop.index()] = head + Vec3::new(0.0, 1.0, -0.5).normalize() * sk.spine[5];
    let chest = j[Chest.index()];
    for (side, jc, js, je, jw, jf) in [(-1.0f32, ClavicleL, ShoulderL, ElbowL, WristL, FingerTipL), (1.0, ClavicleR, ShoulderR, ElbowR, WristR, FingerTipR)] {
        let c = neck + Vec3::new(side * sk.clav_half, -sk.clav_drop, 0.02 * s);
        let sh = neck + Vec3::new(side * sk.shoulder_half, -sk.shoulder_drop, 0.04 * s);
        let grip = if side > 0.0 { Vec3::new(0.06 * s, 0.16 * s, chest.z - 0.25 * s) } else { Vec3::new(0.02 * s, 0.13 * s, chest.z - 0.48 * s) };
        let (e, w) = two_bone(sh, grip, sk.upper_arm, sk.forearm, Vec3::new(side, -0.3, 0.0));
        j[jc.index()] = c;
        j[js.index()] = sh;
        j[je.index()] = Vec3::new(e.x, e.y.max(0.04 * s), e.z);
        j[jw.index()] = w;
        j[jf.index()] = w + Vec3::NEG_Z * sk.hand;
    }
    for (side, k, jh, jk, ja, jhe, jb, jt) in [
        (-1.0f32, 0.0, HipL, KneeL, AnkleL, HeelL, BallL, ToeTipL),
        (1.0, PI, HipR, KneeR, AnkleR, HeelR, BallR, ToeTipR),
    ] {
        let c = crawl * (phase + k).sin().max(0.0);
        let hip = pel + Vec3::new(side * sk.hip_half, -0.03 * s, 0.03 * s);
        let kd = Vec3::new(side * (0.12 + 0.5 * c), -0.12, 1.0 - 0.55 * c).normalize();
        let knee = hip + kd * sk.thigh;
        let ad = Vec3::new(side * 0.05, 0.02, 1.0).normalize();
        let ankle = knee + ad * sk.shin;
        let ankle = Vec3::new(ankle.x, ankle.y.max(sk.ankle_h * 0.9), ankle.z);
        j[jh.index()] = hip;
        j[jk.index()] = Vec3::new(knee.x, knee.y.max(0.05 * s), knee.z);
        j[ja.index()] = ankle;
        j[jhe.index()] = ankle + Vec3::new(0.0, 0.05, 0.03) * s;
        j[jb.index()] = Vec3::new(ankle.x, 0.01 * s, ankle.z - 0.03 * s);
        j[jt.index()] = Vec3::new(ankle.x, 0.0, ankle.z - 0.06 * s);
    }
    j
}
