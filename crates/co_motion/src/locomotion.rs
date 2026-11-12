//! Procedural locomotion: gait cycle, world-locked foot planting, swing arcs, two-bone leg
//! IK, pelvis spring (takeoff crouch / landing compression), aim-driven upper body, prone
//! crawl, hit-reaction offsets. One call to [`step`] per frame per actor.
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
        }
    }

    /// Hit reaction: `dir` is the WORLD projectile direction, `energy_j` delivered energy.
    pub fn apply_hit(&mut self, part: BodyPart, dir: Vec3, energy_j: f32) {
        let local = Quat::from_rotation_y(-self.last_yaw) * dir;
        self.hits.apply(part, local, energy_j);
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
    if (gh - gb).abs() > 0.1 || (gt - gb).abs() > 0.1 {
        // Step edge: stand flat on the highest point under the foot.
        (gb.max(gh).max(gt) + sk.sole_y, 0.0)
    } else {
        (gb + sk.sole_y, ((gt - gh) / (back + sk.toe_len)).atan().clamp(-0.4, 0.4))
    }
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
}

fn lift(f: &mut FootState) {
    f.planted = false;
    f.from = f.ball;
    f.from_yaw = f.yaw;
    f.from_heel = f.heel_up;
    f.from_pitch = f.pitch;
    f.progress = 0.0;
}

fn arc(from: Vec3, to: Vec3, u: f32, clear: f32) -> Vec3 {
    let h = smootherstep(u);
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

/// Advance the body one frame and return the character-local pose.
pub fn step(st: &mut MotionState, inp: &MotionInput, dt: f32) -> Pose {
    let dt = dt.clamp(1e-4, 0.05);
    let sk = st.skel;
    let s = sk.s;
    let prm = MotionParams::from_skeleton(&sk, inp.loadout_mass, inp.loadout_bulk);
    st.params = prm;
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
    st.sprint += (sprinting as i32 as f32 - st.sprint) * (dt * 5.0).min(1.0);
    st.lean += (inp.lean.clamp(-1.0, 1.0) - st.lean) * (dt * 8.0).min(1.0);
    let vn = prm.froude(speed);
    let sneak = st.sneak > 0.5;
    let gs = shape(vn, sneak, st.crouch);
    let rest_h = sk.stand_pelvis - 0.025 * s - st.crouch * 0.36 * sk.leg - st.sneak * 0.06 * sk.leg - 0.03 * vn.min(2.0) * s;

    // ---- takeoff / landing / step-ups ---------------------------------------------------
    let landed = inp.grounded && !st.was_grounded;
    let took_off = !inp.grounded && st.was_grounded;
    if landed {
        st.landing_speed = inp.landing_speed.max(0.0);
        st.pel_v -= st.landing_speed * prm.absorb;
        st.moving = false;
        for f in st.feet.iter_mut() {
            plant(&sk, f, ground);
        }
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

    // ---- gait clock ----------------------------------------------------------------------
    let moving = inp.grounded && speed > 0.12 && st.prone < 0.5;
    // Sideways and backward steps are shorter (and quicker) than forward ones.
    let dir_l = if speed > 1e-3 { hv / speed } else { fwd };
    let lat = dir_l.dot(right).abs();
    let back = (-dir_l.dot(fwd)).max(0.0);
    let stride = prm.stride_length(speed.max(0.01), sneak, st.crouch) * (1.0 - 0.4 * lat - 0.15 * back);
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
    if moving {
        st.phase = (st.phase + cadence * dt).fract();
    }

    // ---- feet ----------------------------------------------------------------------------
    for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let mut f = st.feet[i];
        let other_planted = st.feet[1 - i].planted;
        let tyaw = yaw + toe_out(side);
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
            }
            if !f.planted {
                if in_stance {
                    plant(&sk, &mut f, ground);
                } else {
                    let prog = ((u - duty) / (1.0 - duty)).clamp(0.0, 1.0);
                    let remaining = (1.0 - prog) * swing_t;
                    // Stance centred under the foot's own hip line (strafing may cross over).
                    let mut tgt = rest_ball(side) + hv * (remaining + 0.5 * stance_t);
                    let (ty, tp) = plant_height(&sk, ground, tgt, tyaw);
                    tgt.y = ty;
                    f.progress = prog;
                    f.ball = arc(f.from, tgt, prog, gs.clearance * s);
                    swing_pose(&mut f, tyaw, tp);
                }
            } else {
                let sp = (u / duty).clamp(0.0, 1.0);
                f.heel_up = gs.heel_rise * smoothstep((sp - 0.45) / 0.55);
                f.toe_down = 0.0;
                f.weight = 1.0;
            }
        } else if f.planted {
            f.heel_up += (0.0 - f.heel_up) * (dt * 10.0).min(1.0);
            f.weight = 1.0;
            let rb = rest_ball(side);
            let err = Vec3::new(f.ball.x - rb.x, 0.0, f.ball.z - rb.z).length();
            let yaw_err = ang_diff(f.yaw, tyaw).abs();
            let needs = err > 0.16 * s || yaw_err > 0.45;
            // Pick the foot with the larger error first; only one foot steps at a time.
            if needs && other_planted {
                lift(&mut f);
            }
        } else {
            f.progress = (f.progress + dt / 0.26).min(1.0);
            let mut tgt = rest_ball(side);
            let (ty, tp) = plant_height(&sk, ground, tgt, tyaw);
            tgt.y = ty;
            f.ball = arc(f.from, tgt, f.progress, 0.05 * s);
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
        st.feet[i] = f;
    }

    // ---- pelvis height: spring, limited by what the planted legs can reach ----------------
    let nominal = root.y + rest_h + st.pel_x + st.dip;
    let mut pel_y = nominal;
    let reach = sk.reach() * 0.995;
    if inp.grounded && st.prone < 0.5 {
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            let f = &st.feet[i];
            if f.weight <= 0.0 {
                continue;
            }
            let (ankle, ..) = foot_points(&sk, f);
            let hip = root + right * (side * sk.hip_half);
            let dh = Vec3::new(ankle.x - hip.x, 0.0, ankle.z - hip.z).length();
            let lim = if dh < reach { ankle.y + (reach * reach - dh * dh).sqrt() } else { ankle.y } + sk.hip_drop;
            if lim < nominal {
                pel_y = pel_y.min(nominal + f.weight * (lim - nominal));
            }
        }
        let floor = root.y + rest_h + st.pel_x.min(0.0) - 0.2 * sk.leg;
        pel_y = pel_y.max(floor);
        // Still out of reach: roll further onto the ball (heel rise), ball stays locked.
        for (i, side) in [(0usize, -1.0f32), (1, 1.0)] {
            let f = &mut st.feet[i];
            if !f.planted {
                continue;
            }
            let hip = Vec3::new(root.x, pel_y - sk.hip_drop, root.z) + right * (side * sk.hip_half);
            let mut n = 0;
            while (foot_points(&sk, f).0 - hip).length() > sk.reach() * 0.999 && n < 24 {
                f.heel_up += 0.05;
                n += 1;
            }
        }
    }
    let pelvis_w = Vec3::new(root.x, pel_y, root.z);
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
        let hip = pelvis_w + right * (side * sk.hip_half) - Vec3::Y * sk.hip_drop;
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
            let d = ground_deficit(&sk, f, ground);
            if d > 0.0 {
                f.ball.y += d;
            }
        }
        let f = st.feet[i];
        let (ankle_t, heel, ball, toe) = foot_points(&sk, &f);
        let pole = fwd + right * (side * 0.12) + Vec3::Y * 0.0;
        let (knee, ankle) = two_bone(hip, ankle_t, sk.thigh, sk.shin, pole);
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

    // ---- upper body (local space) ---------------------------------------------------------
    let pel_l = to_local(pelvis_w);
    pose.set(Joint::Pelvis, pel_l);
    let lean_f = gs.lean + 0.35 * st.crouch + 0.1 * st.sneak + 0.08 * st.sprint;
    let roll = 0.32 * st.lean;
    let tw_aim = ang_diff(inp.aim_yaw, yaw).clamp(-1.5, 1.5);
    let tw = tw_aim.clamp(-1.3, 1.3) + st.hits.twist;
    let pa = inp.aim_pitch.clamp(-1.4, 1.3);
    let rot = |k: f32| Quat::from_rotation_y(tw * k) * Quat::from_rotation_z(-roll * k) * Quat::from_rotation_x(-lean_f * k + 0.2 * pa * k);
    let mut cur = pel_l;
    for (j, k, l) in [(Joint::SpineLower, 0.2, 0), (Joint::SpineMid, 0.45, 1), (Joint::Chest, 0.7, 2), (Joint::Neck, 1.0, 3)] {
        cur += rot(k) * Vec3::Y * sk.spine[l];
        pose.set(j, cur);
    }
    let neck = cur;
    let qh = Quat::from_rotation_y(tw_aim + st.hits.twist * 0.5) * Quat::from_rotation_z(-roll * 0.6) * Quat::from_rotation_x(-lean_f * 0.3 + pa * 0.55);
    let head = neck + qh * Vec3::Y * sk.spine[4];
    pose.set(Joint::Head, head);
    pose.set(Joint::HeadTop, head + qh * Vec3::Y * sk.spine[5]);
    let qc = rot(1.0);
    let (rc, uc, fc) = (qc * Vec3::X, qc * Vec3::Y, qc * Vec3::NEG_Z);
    for (side, jc, js) in [(-1.0f32, Joint::ClavicleL, Joint::ShoulderL), (1.0, Joint::ClavicleR, Joint::ShoulderR)] {
        pose.set(jc, neck - uc * sk.clav_drop + rc * (side * sk.clav_half) + fc * 0.01 * sk.height);
        pose.set(js, neck - uc * sk.shoulder_drop + rc * (side * sk.shoulder_half));
    }
    // Weapon held on the aim line (low-ready when not aiming, lowered further when sprinting).
    let pw = (pa - (1.0 - inp.ads.clamp(0.0, 1.0)) * 0.15 - st.sprint * 0.75).clamp(-1.3, 1.2);
    let d = Vec3::new(-tw_aim.sin() * pw.cos(), pw.sin(), -tw_aim.cos() * pw.cos());
    let gr = d.cross(Vec3::Y).normalize_or(Vec3::X);
    let gu = gr.cross(d);
    let ads = inp.ads.clamp(0.0, 1.0);
    let anchor = pose.get(Joint::ShoulderR) + fc * 0.05 * s - rc * (0.05 + 0.05 * ads) * s - uc * 0.02 * s;
    let grip_r = anchor + d * 0.19 * s - gu * 0.07 * s;
    let grip_l = anchor + d * 0.42 * s - gu * 0.05 * s - gr * 0.015 * s;
    let (el_r, wr_r) = two_bone(pose.get(Joint::ShoulderR), grip_r, sk.upper_arm, sk.forearm, rc * 0.6 - uc * 0.8 - fc * 0.1);
    let (el_l, wr_l) = two_bone(pose.get(Joint::ShoulderL), grip_l, sk.upper_arm, sk.forearm, -rc * 0.4 - uc * 0.9);
    pose.set(Joint::ElbowR, el_r);
    pose.set(Joint::WristR, wr_r);
    pose.set(Joint::FingerTipR, wr_r + (d * 0.75 - gu * 0.35).normalize_or(d) * sk.hand);
    pose.set(Joint::ElbowL, el_l);
    pose.set(Joint::WristL, wr_l);
    pose.set(Joint::FingerTipL, wr_l + (d * 0.3 + gr * 0.4 - gu * 0.6).normalize_or(d) * sk.hand);

    // ---- prone blend -------------------------------------------------------------------------
    if st.prone > 0.001 {
        let crawl_amt = (speed / 0.3).min(1.0);
        st.crawl_phase = (st.crawl_phase + speed / (0.5 * s) * TAU * dt) % TAU;
        let pp = prone_pose(&sk, st.crawl_phase, crawl_amt, pa);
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
