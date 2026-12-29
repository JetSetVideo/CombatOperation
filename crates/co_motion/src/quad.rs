//! Lane DOG (wave 6, ANIM-8 / ANIM-9): four feet on one stride clock. `step` keeps planted paws locked in the world, swings the
//! others to where the body will be, and hangs a [`DogPose`] over them; acts (`acts.rs`) bend that pose, `leash.rs` is the line.
//!
//! Units: metres, radians. World = `pos` + turn(`yaw`) * local; the dog faces -Z at yaw 0, `pos` is on the ground under the withers.
use co_body::dog::{at, dims, rest_pose, scapula_top, DogDims, DogJoint as J, DogPose, Leg, JAW_HINGE, EAR_ROOT, W};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

pub mod acts;
pub mod leash;
pub use acts::{plan_for, Act, Plan};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DogGait {
    Stand,
    Walk,
    Trot,
    /// Slow gallop.
    Gallop,
    /// Fast rotary gallop.
    Run,
}

/// Touch-down phases (LH, LF, RH, RF) and duty (hind, fore) of ANIM-8.
pub fn table(g: DogGait) -> ([f32; 4], [f32; 2]) {
    match g {
        DogGait::Stand | DogGait::Walk => ([0.0, 0.18, 0.50, 0.68], [0.60, 0.65]),
        DogGait::Trot => ([0.0, 0.50, 0.50, 0.0], [0.37, 0.44]),
        DogGait::Gallop => ([0.0, 0.62, 0.14, 0.48], [0.30, 0.30]),
        DogGait::Run => ([0.0, 0.60, 0.12, 0.46], [0.18, 0.19]),
    }
}

/// Stride length, metres (Malinois fit, ANIM-8).
pub fn stride_m(speed: f32) -> f32 {
    W * (1.04 + 1.36 * speed / (9.81 * W).sqrt())
}

fn next_gait(g: DogGait, v: f32) -> DogGait {
    use DogGait::*;
    match g {
        Stand if v > 0.15 => Walk,
        Walk if v > 1.3 => Trot,
        Walk if v < 0.10 => Stand,
        Trot if v > 4.0 => Gallop,
        Trot if v < 1.0 => Walk,
        Gallop if v > 6.5 => Run,
        Gallop if v < 3.3 => Trot,
        Run if v < 6.0 => Gallop,
        g => g,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Paw {
    /// World point of the sole.
    pub pos: Vec3,
    pub planted: bool,
    from: Vec3,
    /// 0..1 through the swing.
    u: f32,
    /// Leg clock of the last frame, and at the moment of lifting.
    c: f32,
    c0: f32,
    /// Out of reach although the body gave way.
    late: bool,
    /// Stepping on its own while the dog stands.
    solo: bool,
}

pub struct QuadInput<'a> {
    pub pos: Vec3,
    pub yaw: f32,
    pub vel: Vec3,
    pub act: Act,
    /// Seconds in this act.
    pub t: f32,
    /// World point the head looks at.
    pub look: Option<Vec3>,
    /// World point the jaws hold (`Act::Latched`).
    pub bite: Option<Vec3>,
    /// Leg held off the floor (the limp).
    pub sore: Option<Leg>,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

#[derive(Clone, Debug)]
pub struct QuadState {
    pub gait: DogGait,
    /// Strides since the start, 0..1.
    pub phase: f32,
    pub paws: [Paw; 4],
    /// Gait changes after the first step.
    pub changes: u32,
    pub plan: Plan,
    ph: [f32; 4],
    duty: [f32; 2],
    from: ([f32; 4], [f32; 2]),
    /// Strides since the last gait change, the gait before it, and how much of the new one the body shows.
    since: f32,
    was: DogGait,
    mix: f32,
    started: bool,
    last: (Vec3, f32),
    lean: f32,
    turn: f32,
    low: [f32; 2],
    air: bool,
    look: (f32, f32),
    dims: DogDims,
    clock: f32,
    /// Climb of the ground from under the hips to under the withers, radians, up = +. The whole dog lies along it, so that on a slope
    /// its legs work as they do on the flat.
    pitch: f32,
    /// How far the withers give way upwards at the foot of a bank or a step.
    hump: f32,
}

impl QuadState {
    pub fn new() -> Self {
        let (ph, duty) = table(DogGait::Walk);
        Self { gait: DogGait::Stand, phase: 0.0, paws: [Paw::default(); 4], changes: 0, plan: Plan::STAND, ph, duty, from: (ph, duty), since: 9.0, was: DogGait::Stand, mix: 1.0, started: false, last: (Vec3::ZERO, 0.0), lean: 0.0, turn: 0.0, low: [0.0; 2], air: false, look: (0.0, 0.0), dims: dims(), clock: 0.0, pitch: 0.0, hump: 0.0 }
    }
    fn duty_of(&self, l: Leg) -> f32 {
        self.duty[l.fore() as usize]
    }
    /// Touch-down phases in use, for telemetry and tests.
    pub fn phases(&self) -> [f32; 4] {
        self.ph
    }
}

impl Default for QuadState {
    fn default() -> Self {
        Self::new()
    }
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}
fn near(k: f32, dt: f32) -> f32 {
    1.0 - (-dt / k).exp()
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Place of a paw under the resting body (withers heights): fores under the shoulder, hinds a little behind the hip; at speed the
/// hinds work around the hip and all four close in to the middle line.
fn neutral(l: Leg, speed: f32, p: &Plan) -> Vec3 {
    let k = (speed / 1.5).min(1.0);
    let narrow = (speed / 8.0).min(1.0);
    if l.fore() {
        at(0.06 - 0.03 * k + p.fore_x, 0.0, 0.125 + (0.05 - 0.125) * narrow + p.wide, l.side())
    } else {
        at(-0.90 + 0.03 * k + p.hind_x, 0.0, 0.12 + (0.05 - 0.12) * narrow + p.wide, l.side())
    }
}

/// Advance by `dt` seconds and return the pose, dog-local.
pub fn step(s: &mut QuadState, i: &QuadInput, dt: f32) -> DogPose {
    let on_floor = |p: Vec3| Vec3::new(p.x, (i.ground)(p.x, p.z), p.z);
    // The dog's frame: yaw, then the climb. In a leap and on an arm there is no ground to lie along.
    let heading = Quat::from_rotation_y(i.yaw);
    let hips = i.pos + heading * (Vec3::Z * BASE);
    let climb = if matches!(i.act, Act::Leap | Act::Latched) { 0.0 } else { ((i.ground)(i.pos.x, i.pos.z) - (i.ground)(hips.x, hips.z)).atan2(BASE).clamp(-PITCH_MAX, PITCH_MAX) };
    s.pitch = if s.started { s.pitch + (climb - s.pitch) * near(0.03, dt) } else { climb };
    let turn = heading * Quat::from_rotation_x(s.pitch);
    let flat_speed = i.vel.with_y(0.0).length();
    // Along the ground: a slope is longer than its shadow.
    let speed = flat_speed / s.pitch.cos();
    if !s.started || s.last.0.distance(i.pos) > 1.5 {
        s.started = true;
        s.last = (i.pos, i.yaw);
        for l in Leg::ALL {
            let pos = on_floor(i.pos + turn * neutral(l, 0.0, &Plan::STAND));
            s.paws[l as usize] = Paw { pos, planted: true, from: pos, ..Paw::default() };
        }
    }
    s.clock += dt;
    let rate = if dt > 0.0 { wrap(i.yaw - s.last.1) / dt } else { 0.0 };
    s.last = (i.pos, i.yaw);
    s.turn += (rate.clamp(-6.0, 6.0) - s.turn) * near(0.08, dt);

    let want = plan_for(i.act, i.t, s.clock);
    s.plan = s.plan.toward(&want, dt);
    let plan = s.plan;
    let air = matches!(i.act, Act::Leap | Act::Latched) || (i.act == Act::Sleep && i.t > acts::LIE_AT);
    // Sliding: the planted paws go with the body.
    let slide = matches!(i.act, Act::Miss | Act::Shaken | Act::Yelp);
    if s.air && !air {
        // Touch-down: fores first, hinds 0.09 s later.
        for l in Leg::ALL {
            let p = &mut s.paws[l as usize];
            (p.planted, p.solo, p.from, p.u) = (false, true, p.pos, if l.fore() { 0.45 } else { 0.0 });
        }
    }
    s.air = air;

    // --- which gait, and the clock
    let mut g = if air { s.gait } else if slide { DogGait::Stand } else { next_gait(s.gait, speed) };
    while s.gait == DogGait::Stand && !slide && !air && g != next_gait(g, speed) {
        g = next_gait(g, speed);
    }
    if g != s.gait {
        s.from = (s.ph, s.duty);
        (s.since, s.was, s.mix) = (0.0, s.gait, 0.0);
        if s.gait != DogGait::Stand && g != DogGait::Stand {
            s.changes += 1;
        }
        if s.gait == DogGait::Stand {
            // Start with the left hind about to leave the floor.
            (s.ph, s.duty) = table(g);
            s.from = (s.ph, s.duty);
            s.phase = s.duty[0] - 0.02;
            for l in Leg::ALL {
                // Legs early in their swing window lift at once, the others wait on the floor for their turn.
                let c = (s.phase - s.ph[l as usize]).rem_euclid(1.0);
                let duty = s.duty_of(l);
                s.paws[l as usize].c = if (duty..duty + 0.45 * (1.0 - duty)).contains(&c) { duty - 1e-3 } else { c };
            }
        }
        s.gait = g;
    }
    let f = if s.gait == DogGait::Stand || air { 0.0 } else { speed / stride_m(speed) * want.hurry };
    s.phase = (s.phase + f * dt).rem_euclid(1.0);
    s.since += f * dt;
    let (ph, duty) = table(s.gait);
    for k in 0..4 {
        let d = (ph[k] - s.from.0[k] + 0.5).rem_euclid(1.0) - 0.5;
        s.ph[k] = s.from.0[k] + d * s.since.min(1.0);
    }
    for k in 0..2 {
        // No leg can sweep more than 1.1 withers heights along the floor: a dog that speeds up faster than its gait lifts early.
        s.duty[k] = (s.from.1[k] + (duty[k] - s.from.1[k]) * (s.since * 0.5).min(1.0)).min(1.13 * W / stride_m(speed));
    }

    // --- paws
    let swinging = s.paws.iter().filter(|p| !p.planted).count();
    // Sitting and lying down, the paws may go together.
    let folding = matches!(i.act, Act::Sit | Act::LieDown | Act::Sleep | Act::Strain);
    let dir = i.vel.with_y(0.0).normalize_or_zero();
    for l in Leg::ALL {
        let duty = s.duty_of(l);
        let home = i.pos + turn * neutral(l, speed, &plan);
        let c = (s.phase - s.ph[l as usize]).rem_euclid(1.0);
        let lift = W * match s.gait {
            DogGait::Stand | DogGait::Walk => 0.08,
            DogGait::Trot => 0.14,
            _ => 0.25,
        };
        let p = &mut s.paws[l as usize];
        if air || i.sore == Some(l) {
            // Carried by the body.
            let local = if air { plan.air[l as usize] } else { sore_paw(l) };
            let want = i.pos + turn * local;
            let from = if p.planted { p.pos } else { p.from };
            let tau = if i.act == Act::Sleep { 0.20 } else { 0.045 };
            p.from = from + (want - from) * near(tau, dt) + i.vel * dt * (-dt / tau).exp();
            (p.pos, p.planted, p.solo, p.u, p.c) = (p.from, false, false, 0.5, c);
            if !air || i.act != Act::Leap {
                p.pos.y = p.pos.y.max((i.ground)(p.pos.x, p.pos.z));
            }
            continue;
        }
        if s.gait == DogGait::Stand || p.solo {
            p.late &= p.planted;
            if slide {
                p.pos += i.vel.with_y(0.0) * dt;
                p.from += i.vel.with_y(0.0) * dt;
            }
            if p.planted {
                let far = (home - p.pos).with_y(0.0).length();
                if far > 0.09 * W * if s.clock < 0.5 { 9.0 } else { 1.0 } && (swinging == 0 || folding) {
                    let p = &mut s.paws[l as usize];
                    (p.planted, p.from, p.u, p.solo) = (false, p.pos, 0.0, true);
                }
                continue;
            }
            p.solo = true;
            p.u += dt / if slide { 0.16 } else { 0.20 };
        } else {
            let left = c >= duty && (p.c < duty || p.c > c + 0.5);
            // A paw that trails too far lifts early: after a start, or when the dog is pushed.
            let limit = (0.5 * duty * stride_m(speed) + 0.02 * W).min(0.60 * W);
            let behind = (home - p.pos).with_y(0.0).length() > limit || p.late;
            if p.planted && (left || behind) {
                (p.planted, p.from, p.u, p.c0) = (false, p.pos, 0.0, c);
            }
            if p.planted {
                p.c = c;
                continue;
            }
            // The arc spans what is left of the clock's turn, but never less than 0.10 s.
            let end = c < p.c0 - 1e-6 || p.c > c + 0.5;
            let on_clock = if end { 1.0 } else { ((c - p.c0) / (1.0 - p.c0).max(1e-3)).max(p.u) };
            p.u = on_clock.min(p.u + dt / 0.10);
        }
        let landed = p.u >= 1.0;
        let left_s = if landed || f <= 0.0 || c < p.c0 { 0.0 } else { (1.0 - c) / f };
        let reach = if f > 0.0 { 0.5 * duty * flat_speed / f } else { 0.0 };
        let bend = Quat::from_rotation_y(s.turn * left_s * 0.5);
        let goal = on_floor(i.pos + i.vel.with_y(0.0) * left_s + bend * (turn * neutral(l, speed, &plan) + dir * reach));
        let u = p.u.min(1.0);
        let k = smooth(u);
        let arc = (PI * u.powf(0.8)).sin();
        p.pos = p.from.lerp(goal, k) + Vec3::Y * (lift * arc);
        // The arc is eased in the world, the leg lives on the body: keep the paw inside the sweep of the stance.
        let off = (p.pos - home).with_y(0.0).dot(dir);
        p.pos += dir * (off.clamp(-reach - 0.05 * W, reach + 0.03 * W) - off);
        p.pos.y = p.pos.y.max((i.ground)(p.pos.x, p.pos.z));
        p.c = c;
        if landed {
            p.pos = on_floor(p.pos);
            (p.from, p.planted, p.solo, p.late) = (p.pos, true, false, false);
        }
    }
    let mut p = body(s, i, speed, turn, dt);
    if i.act != Act::Latched || i.bite.is_none() {
        let tilt = Quat::from_rotation_x(s.pitch);
        p.j.iter_mut().for_each(|j| *j = tilt * *j);
        for q in [&mut p.chest, &mut p.pelvis, &mut p.head].into_iter().chain(p.toes.iter_mut()) {
            *q = tilt * *q;
        }
    }
    p
}

/// A sore leg is drawn up under the body.
fn sore_paw(l: Leg) -> Vec3 {
    if l.fore() { at(0.10, 0.24, 0.12, l.side()) } else { at(-0.62, 0.26, 0.12, l.side()) }
}

/// The pose in the frame `turn` (yaw and climb).
fn body(s: &mut QuadState, i: &QuadInput, speed: f32, turn: Quat, dt: f32) -> DogPose {
    let plan = s.plan;
    let back = turn.inverse();
    // Ground over the plane the dog lies along (0 on an even slope), at a point of its own frame.
    let floor = |q: Vec3| {
        let w = i.pos + turn * q;
        (back * (Vec3::new(w.x, (i.ground)(w.x, w.z), w.z) - i.pos)).y
    };
    let local: [Vec3; 4] = std::array::from_fn(|k| back * (s.paws[k].pos - i.pos));
    let c = |at: f32, n: f32| (TAU * n * (s.phase - at)).cos();
    // Bob of withers and hips, flexion of the back, sway, neck, nod: per gait, eased by the plan's own spring.
    let swing = |g: DogGait| -> [f32; 6] {
        match g {
            DogGait::Stand => [0.004 * (s.clock * 1.9).sin(), 0.0, 0.0, 0.0, 0.0, 0.0],
            DogGait::Walk => [-0.02 * c(0.50, 2.0), -0.015 * c(0.30, 2.0), 0.05 * c(0.0, 2.0), 0.105 * c(0.30, 1.0), -0.165 * c(0.18, 2.0), 0.015],
            DogGait::Trot => [-0.02 * c(0.20, 2.0), -0.02 * c(0.18, 2.0), 0.07 * c(0.0, 2.0), 0.052 * c(0.20, 1.0), 0.0, 0.03],
            _ => [-0.03 * c(0.62, 1.0), -0.03 * c(0.16, 1.0), 0.131 + 0.567 * c(0.95, 1.0), 0.0, 0.09 * c(0.62, 1.0), 0.06],
        }
    };
    s.mix = if s.gait == DogGait::Stand { s.mix + dt / 0.25 } else { s.since / 0.9 }.min(1.0);
    let (old, new, k) = (swing(s.was), swing(s.gait), smooth(s.mix));
    let [bob_w, bob_h, flex, sway, nod, sink] = std::array::from_fn(|n| old[n] + (new[n] - old[n]) * k);
    let sink = sink * W;
    s.lean += ((speed * s.turn / 9.81).atan().clamp(-0.436, 0.436) - s.lean) * near(0.12, dt);
    let free = plan.steady;
    // Ground that rises over his plane just ahead lifts the chest before the paws need the room.
    let hump = [(0.25, -1.0), (0.25, 1.0), (0.50, -1.0), (0.50, 1.0)].map(|(x, side)| floor(at(x, 0.0, 0.125, side))).into_iter().fold(0.0, f32::max).min(0.24 * W) * free;
    s.hump += (hump - s.hump) * near(0.04, dt);
    let mut wy = W - sink + bob_w * free - plan.withers_down + s.hump;
    let mut hy = 0.80 * W - sink + bob_h * free - plan.hips_down;
    let flex = flex * free + plan.flex;
    let sway = sway * free + (-s.turn * 0.05).clamp(-0.26, 0.26);

    if let (Act::Latched, Some(b)) = (i.act, i.bite) {
        let level = Quat::from_rotation_y(-i.yaw);
        return hang(s, level * (b - i.pos), &std::array::from_fn(|k| level * (s.paws[k].pos - i.pos)));
    }
    // Girdles come down when a planted paw would be out of reach (its leg may not stretch), at once, and rise again on a spring.
    // Past `SINK_MAX` the paw lets go instead.
    let mut p = rest_pose();
    s.low = s.low.map(|x| x * (1.0 - near(0.07, dt)));
    for _ in 0..3 {
        trunk(&mut p, wy - s.low[1], hy - s.low[0], flex, sway, &plan, s.lean);
        let mut more = [0.0f32; 2];
        for l in Leg::ALL {
            let (paw, k) = (&mut s.paws[l as usize], l.fore() as usize);
            if paw.planted {
                let over = over_reach(&p, &s.dims, l, local[l as usize]);
                paw.late = s.low[k] + over > SINK_MAX || (!l.fore() && !thigh_ok(&p, &s.dims, l, local[l as usize]));
                more[k] = more[k].max(over).min(SINK_MAX - s.low[k]);
            }
        }
        s.low = [s.low[0] + more[0], s.low[1] + more[1]];
        if more == [0.0; 2] {
            break;
        }
    }
    (wy, hy) = (wy - s.low[1], hy - s.low[0]);
    trunk(&mut p, wy, hy, flex, sway, &plan, s.lean);
    head(s, &mut p, i, speed, nod * free, dt, back, &floor);
    for l in Leg::ALL {
        limb(&mut p, &s.dims, l, local[l as usize], &s.paws[l as usize], &plan, &floor);
    }
    p
}

/// Back, chest and pelvis from the heights of withers and hip joints and the flexion of the back (+ = gathered).
fn trunk(p: &mut DogPose, wy: f32, hy: f32, flex: f32, sway: f32, plan: &Plan, lean: f32) {
    let v = |x: f32, y: f32| at(x, y, 0.0, 1.0);
    let rx = Quat::from_rotation_x;
    let ry = Quat::from_rotation_y;
    let chain = |q: Quat| q * v(-0.30, -0.035) + q * ry(sway * 0.3) * rx(flex / 3.0) * v(-0.24, -0.035) + q * ry(sway) * rx(flex) * v(-0.18, -0.13);
    let c = chain(Quat::IDENTITY);
    let len = c.y.hypot(c.z);
    let pitch = ((hy - wy) / len).clamp(-0.999, 0.999).acos() - c.z.atan2(c.y);
    place(p, Vec3::new(0.0, wy, plan.shift * W), rx(pitch), flex, sway);
    let roll = Quat::from_rotation_z(lean + plan.roll);
    let axis = Vec3::Y * (plan.roll.abs().min(1.0) * 0.16 * W);
    if roll != Quat::IDENTITY {
        let turn = |x: Vec3| roll * (x - axis) + axis;
        for j in [J::Withers, J::MidBack, J::Loin, J::TailRoot, J::NeckBase, J::HipL, J::HipR] {
            p.set(j, turn(p.get(j)));
        }
        p.chest = roll * p.chest;
        p.pelvis = roll * p.pelvis;
    }
    if plan.shake != 0.0 {
        // Head to tail, 0.05 s apart; the skin goes 25 deg further than the bones.
        let w = |delay: f32| plan.shake * (TAU * 4.5 * (plan.shake_t - delay)).sin();
        p.chest *= Quat::from_rotation_z(0.52 * w(0.05));
        p.pelvis *= Quat::from_rotation_z(0.52 * w(0.15));
        p.coat = [0.44 * w(0.14), 0.44 * w(0.11), 0.44 * w(0.09), 0.44 * w(0.05)];
    } else {
        p.coat = [0.0; 4];
    }
}

fn place(p: &mut DogPose, withers: Vec3, chest: Quat, flex: f32, sway: f32) {
    let v = |x: f32, y: f32, o: f32, s: f32| at(x, y, o, s);
    p.chest = chest;
    p.set(J::Withers, withers);
    p.set(J::NeckBase, withers + chest * v(0.14, -0.07, 0.0, 1.0));
    let mid = withers + chest * v(-0.30, -0.035, 0.0, 1.0);
    let loin = mid + chest * Quat::from_rotation_y(sway * 0.3) * Quat::from_rotation_x(flex / 3.0) * v(-0.24, -0.035, 0.0, 1.0);
    p.pelvis = chest * Quat::from_rotation_y(sway) * Quat::from_rotation_x(flex);
    p.set(J::MidBack, mid);
    p.set(J::Loin, loin);
    p.set(J::TailRoot, loin + p.pelvis * v(-0.30, -0.07, 0.0, 1.0));
    p.set(J::HipL, loin + p.pelvis * v(-0.18, -0.13, 0.105, -1.0));
    p.set(J::HipR, loin + p.pelvis * v(-0.18, -0.13, 0.105, 1.0));
}

/// Neck, head, ears, jaw, tail.
#[allow(clippy::too_many_arguments)]
fn head(s: &mut QuadState, p: &mut DogPose, i: &QuadInput, speed: f32, nod: f32, dt: f32, back: Quat, floor: &dyn Fn(Vec3) -> f32) {
    let plan = s.plan;
    // Neck angle over the horizon: 50 deg alert, 34 walking, 28 trotting, 12 at the gallop.
    let by_speed = 0.88 - 0.28 * (speed / 1.2).min(1.0) - 0.11 * ((speed - 1.2) / 2.0).clamp(0.0, 1.0) - 0.28 * ((speed - 3.2) / 2.0).clamp(0.0, 1.0);
    let base = p.get(J::NeckBase);
    let mut aim = (0.0f32, 0.0f32);
    if let Some(q) = i.look {
        let d = back * (q - i.pos) - p.get(J::Skull);
        aim = ((-d.x).atan2(-d.z).clamp(-1.25, 1.25), d.y.atan2(d.x.hypot(d.z)).clamp(-0.6, 0.6));
    }
    let k = near(0.10, dt);
    s.look = (s.look.0 + (aim.0 - s.look.0) * k, s.look.1 + (aim.1 - s.look.1) * k);
    let tilt = Quat::from_rotation_z(plan.roll * 0.9);
    let neck = by_speed + nod + plan.neck;
    let nq = tilt * Quat::from_rotation_y(s.look.0 * 0.45 + plan.head_yaw * 0.4) * Quat::from_rotation_x(neck);
    p.set(J::Skull, base + nq * Vec3::NEG_Z * s.dims.neck);
    let roll = if plan.shake != 0.0 { 0.52 * plan.shake * (TAU * 4.5 * plan.shake_t).sin() } else { plan.head_roll };
    p.head = tilt * Quat::from_rotation_y(s.look.0 + plan.head_yaw) * Quat::from_rotation_x(s.look.1 - 0.12 + plan.head_pitch) * Quat::from_rotation_z(roll);
    face(p, &plan);
    let wag = 0.17 * (TAU * s.phase).sin() * (speed / 0.6).min(1.0) + plan.wag * (s.clock * 17.0).sin() - s.turn.clamp(-1.0, 1.0) * 0.26;
    // Tail angle over the horizon, straight back = 0: hangs at -63 deg, level at the gallop.
    let up = -1.10 + 1.02 * ((speed - 1.0) / 3.0).clamp(0.0, 1.0) + plan.tail;
    let turn = p.pelvis;
    let seg = |a: f32, w: f32| turn * Quat::from_rotation_y(w) * Quat::from_rotation_x(-a) * Vec3::Z;
    // A tail that would go through the floor lies on it.
    let laid = |from: Vec3, a: f32, w: f32, len: f32| {
        // Never past straight down: it would point ahead.
        let d = seg(a.max(-1.45), w);
        let low = 0.05 * W + floor(from + d * len);
        if from.y + d.y * len >= low {
            return from + d * len;
        }
        let y = (low - from.y).clamp(-len, len);
        from + seg(0.0, w).with_y(0.0).normalize_or(Vec3::Z) * (len * len - y * y).max(0.0).sqrt() + Vec3::Y * y
    };
    let mid = laid(p.get(J::TailRoot), up, wag, 0.304 * W);
    let tip = laid(mid, up - 0.17 + 0.35 * (up + 1.1).clamp(0.0, 1.0), wag * 1.8, 0.313 * W);
    p.set(J::TailMid, mid);
    p.set(J::TailTip, tip);
}

fn face(p: &mut DogPose, plan: &Plan) {
    let r = rest_pose();
    let (o, skull) = (p.get(J::Skull), r.get(J::Skull));
    let rel = |j: J| r.get(j) - skull;
    p.set(J::Nose, o + p.head * rel(J::Nose));
    let hinge = at(JAW_HINGE.0, JAW_HINGE.1, 0.0, 1.0);
    p.set(J::Jaw, o + p.head * (hinge + Quat::from_rotation_x(-plan.jaw) * (rel(J::Jaw) - hinge)));
    for (j, side) in [(J::EarL, -1.0), (J::EarR, 1.0)] {
        let root = at(EAR_ROOT.0, EAR_ROOT.1, EAR_ROOT.2, side);
        let swing = if plan.shake != 0.0 { 0.7 * plan.shake * (TAU * 4.5 * plan.shake_t + 0.6).sin() } else { 0.0 };
        let q = Quat::from_rotation_z(swing) * Quat::from_rotation_x(if plan.ears < 0.0 { -plan.ears * 1.45 } else { -plan.ears * 0.25 });
        p.set(j, o + p.head * (root + q * (rel(j) - root)));
    }
}

/// Two bones: middle joint between `a` and `b`, bent towards `pole`. Lengths are kept when `b` is out of reach.
fn knee(a: Vec3, b: Vec3, l1: f32, l2: f32, pole: Vec3) -> Vec3 {
    let d = b - a;
    let r = d.length().clamp((l1 - l2).abs() + 1e-4, l1 + l2 - 1e-4);
    let u = d.normalize_or(Vec3::NEG_Y);
    let side = (pole - u * pole.dot(u)).normalize_or(Vec3::Z);
    let x = (l1 * l1 - l2 * l2 + r * r) / (2.0 * r);
    a + u * x + side * (l1 * l1 - x * x).max(0.0).sqrt()
}

/// Two bones in a row with a fixed inside angle, as one stiff link.
fn link(l1: f32, l2: f32, angle: f32) -> f32 {
    (l1 * l1 + l2 * l2 - 2.0 * l1 * l2 * angle.cos()).sqrt()
}

/// Turn of the shoulder blade with the leg: a third of the leg's own swing, forward = +.
fn blade(p: &DogPose, l: Leg, paw: Vec3) -> Vec3 {
    let top = scapula_top(p, l.side());
    let d = p.chest.inverse() * (paw - top);
    let swing = (-d.z).atan2((-d.y).max(0.02)) - 0.041;
    let k = (0.50 * swing).clamp(-0.52, 0.52);
    let r = rest_pose();
    let v = r.get(l.joints()[0]) - scapula_top(&r, l.side());
    top + p.chest * Quat::from_rotation_x(k) * v
}

const CARPUS_STANCE: f32 = 3.28; // 188 deg
const ELBOW_MAX: f32 = 2.80; // to the wrist-paw link; the joint itself then opens to 163 deg
const STIFLE_MAX: f32 = 2.76; // 158 deg
/// The hock opens with the knee, 12 deg ahead of it.
const HOCK_LEAD: f32 = 0.21;

/// A girdle gives way this far for a planted paw.
const SINK_MAX: f32 = 0.14 * W;
/// Steepest slope it lies along (LevelDef.height_patches: 32 deg at most; a stair counts as that too).
const PITCH_MAX: f32 = 0.5585;
/// Hips behind the withers, on the ground.
const BASE: f32 = 0.90 * W;
/// Hock of a swinging leg over the ground under it.
const HOCK_CLEAR: f32 = 0.04;

/// How far a girdle must come down for this paw.
fn over_reach(p: &DogPose, d: &DogDims, l: Leg, paw: Vec3) -> f32 {
    let (a, max) = if l.fore() {
        (blade(p, l, paw), link(d.fore[1], link(d.fore[2], d.fore[3], CARPUS_STANCE), ELBOW_MAX))
    } else {
        (p.get(l.joints()[0]), hind_len(d, STIFLE_MAX))
    };
    let v = a - paw;
    let flat = v.with_y(0.0).length();
    if v.length() <= max || v.y <= 0.0 {
        return 0.0;
    }
    (v.y - (max * max - flat * flat).max(0.04 * W * W).sqrt()).max(0.0) + 2e-4
}

/// Hip to paw for a knee angle, the hock following.
fn hind_len(d: &DogDims, stifle: f32) -> f32 {
    let hock = (stifle + HOCK_LEAD).clamp(0.70, 2.85);
    // Thigh, shin and rear pastern fold like a Z: go through the plane.
    let (a, b) = (PI - stifle, PI - hock);
    let shin = glam::Vec2::from_angle(-a) * d.hind[1];
    let past = glam::Vec2::from_angle(-a + b) * d.hind[2];
    (glam::Vec2::X * d.hind[0] + shin + past).length()
}

fn limb(p: &mut DogPose, d: &DogDims, l: Leg, paw: Vec3, state: &Paw, plan: &Plan, floor: &dyn Fn(Vec3) -> f32) {
    let j = l.joints();
    let folded = if state.planted { 0.0 } else { (PI * state.u.clamp(0.0, 1.0).powf(0.75)).sin().max(0.0) };
    let mut paw = paw;
    if l.fore() {
        let shoulder = blade(p, l, paw);
        // Wrist: a little over-straight under load, folds back in the swing.
        let carpus = CARPUS_STANCE - 1.45 * folded.max(plan.fold);
        let eff = link(d.fore[2], d.fore[3], carpus);
        let reach = link(d.fore[1], eff, ELBOW_MAX);
        let v = paw - shoulder;
        if !state.planted || state.late {
            // A folding leg keeps its joints open: never nearer to the shoulder than this.
            paw = shoulder + v.normalize_or(Vec3::NEG_Y) * v.length().clamp(0.56 * W, reach);
            // Pulled in at the foot of a bank it would cut the corner: up along the leg until it is out of the ground.
            for _ in 0..8 {
                let (low, far) = (floor(paw) - paw.y, (paw - shoulder).length());
                if low <= 1e-3 || far <= 0.56 * W {
                    break;
                }
                paw += (shoulder - paw).normalize_or(Vec3::Y) * low.min(far - 0.56 * W);
            }
        }
        let pole = p.chest * Vec3::new(0.0, 0.0, 1.0);
        let elbow = knee(shoulder, paw, d.fore[1], eff, pole);
        // The wrist lies off the line elbow-paw: in front when folded, behind when over-straight.
        let front = -pole * if carpus <= PI { 1.0 } else { -1.0 };
        let wrist = knee(elbow, paw, d.fore[2], d.fore[3], front);
        p.set(j[0], shoulder);
        p.set(j[1], elbow);
        p.set(j[2], wrist);
        let tilt = (wrist - paw).normalize_or(Vec3::Y);
        p.toes[l as usize] = toe(tilt, 0.195, state.planted);
    } else {
        let hip = p.get(j[0]);
        let v = paw - hip;
        let max = hind_len(d, STIFLE_MAX);
        if !state.planted || state.late {
            paw = hip + v.normalize_or(Vec3::NEG_Y) * v.length().clamp(0.37 * W, max);
        }
        let fwd = knee_pole(p);
        let hip_ok = |k: Vec3| (0.925..2.79).contains(&(k - hip).angle_between(hip_axis(p)));
        let (mut kn, mut hock) = hind(d, hip, paw, fwd);
        if (!state.planted || state.late) && !hip_ok(kn) {
            // The thigh is at its limit: the paw comes in under the hip as far as it must.
            let under = hip + Vec3::new(paw.x - hip.x, -0.70 * W, 0.10 * W);
            let (from, mut lo, mut hi) = (paw, 0.0f32, 1.0f32);
            for _ in 0..10 {
                let m = 0.5 * (lo + hi);
                if hip_ok(hind(d, hip, from.lerp(under, m), fwd).0) { hi = m } else { lo = m }
            }
            paw = from.lerp(under, hi);
            (kn, hock) = hind(d, hip, paw, fwd);
        }
        if !state.planted {
            // The heel swings over the ground it crosses, not only the paw: draw the leg up as far as that takes.
            for _ in 0..8 {
                let low = (floor(hock) + HOCK_CLEAR - hock.y).max(floor(paw) - paw.y);
                let far = (paw - hip).length();
                if low <= 1e-3 || far <= 0.37 * W {
                    break;
                }
                paw += (hip - paw).normalize_or(Vec3::Y) * low.min(0.06).min(far - 0.37 * W);
                (kn, hock) = hind(d, hip, paw, fwd);
            }
        }
        p.set(j[1], kn);
        p.set(j[2], hock);
        let tilt = (hock - paw).normalize_or(Vec3::Y);
        p.toes[l as usize] = toe(tilt, -0.15, state.planted);
    }
    p.set(j[3], paw);
}

/// The goniometer's fixed arm on the pelvis.
fn hip_axis(p: &DogPose) -> Vec3 {
    p.pelvis * Quat::from_rotation_x(0.5236) * Vec3::NEG_Z
}

/// Knees point ahead along the floor however steep the back is; lying on the side they point where the belly's front is.
fn knee_pole(p: &DogPose) -> Vec3 {
    let f = p.pelvis * Vec3::NEG_Z;
    if (p.pelvis * Vec3::X).y.abs() > 0.5 { f } else { f.with_y(0.0).normalize_or(Vec3::NEG_Z) }
}

/// Is the thigh short of its rear limit with this paw on the floor?
fn thigh_ok(p: &DogPose, d: &DogDims, l: Leg, paw: Vec3) -> bool {
    let hip = p.get(l.joints()[0]);
    (hind(d, hip, paw, knee_pole(p)).0 - hip).angle_between(hip_axis(p)) < 2.82
}

/// Knee and hock for a paw, the hock opening with the knee.
fn hind(d: &DogDims, hip: Vec3, paw: Vec3, fwd: Vec3) -> (Vec3, Vec3) {
    let want = (paw - hip).length();
    let (mut lo, mut hi) = (0.45f32, STIFLE_MAX);
    for _ in 0..18 {
        let m = 0.5 * (lo + hi);
        if hind_len(d, m) < want { lo = m } else { hi = m }
    }
    let stiff = link(d.hind[1], d.hind[2], (0.5 * (lo + hi) + HOCK_LEAD).clamp(0.70, 2.85));
    let kn = knee(hip, paw, d.hind[0], stiff, fwd);
    (kn, knee(kn, paw, d.hind[1], d.hind[2], -fwd))
}

/// Flat on the floor in stance; in the air the paw hangs from the pastern. `rest` = lean of the pastern at rest, back = +.
fn toe(tilt: Vec3, rest: f32, planted: bool) -> Quat {
    let lean = tilt.z.atan2(tilt.y) - rest;
    if planted { Quat::from_rotation_x((lean + 0.9).min(0.0)) } else { Quat::from_rotation_x((lean * 0.9).clamp(-2.0, 0.6)) }
}

/// Hanging on the arm: jaws exactly at `b`, hind paws on the floor, everything between follows.
fn hang(s: &QuadState, b: Vec3, local: &[Vec3; 4]) -> DogPose {
    let plan = &s.plan;
    let mut p = rest_pose();
    p.head = Quat::from_rotation_y(plan.head_yaw) * Quat::from_rotation_x(0.30 + plan.head_pitch) * Quat::from_rotation_z(plan.head_roll);
    let skull = b - p.head * co_body::dog::bite_offset();
    let neck = Quat::from_rotation_y(plan.head_yaw * 0.4) * Quat::from_rotation_x(1.0) * Vec3::NEG_Z;
    let base = skull - neck * s.dims.neck;
    // Pitch of the back so that the hips come to a height the hind legs can stand at.
    let hips = |a: f32| {
        let mut q = rest_pose();
        let chest = Quat::from_rotation_x(a);
        place(&mut q, base - chest * at(0.14, -0.07, 0.0, 1.0), chest, plan.flex, 0.0);
        q
    };
    let (mut lo, mut hi) = (-0.2f32, 0.96f32);
    for _ in 0..16 {
        let m = 0.5 * (lo + hi);
        if hips(m).hips().y > 0.74 * W { lo = m } else { hi = m }
    }
    let mut q = hips(0.5 * (lo + hi));
    q.head = p.head;
    q.set(J::Skull, skull);
    face(&mut q, plan);
    let seg = |a: f32| q.pelvis * Quat::from_rotation_x(-a) * Vec3::Z;
    let mid = q.get(J::TailRoot) + seg(-0.4) * (0.304 * W);
    let tip = mid + seg(-0.1) * (0.313 * W);
    q.set(J::TailMid, mid);
    q.set(J::TailTip, tip);
    for l in Leg::ALL {
        let k = l as usize;
        if l.fore() {
            let paw = q.get(J::Withers) + q.chest * at(0.42, -0.42, 0.13, l.side()) ;
            limb(&mut q, &s.dims, l, paw, &Paw { planted: false, u: 0.3, ..Paw::default() }, plan, &|_| -9.0);
        } else {
            let floor = local[k].y.max(0.0).min(0.02);
            let paw = Vec3::new(0.14 * W * l.side(), floor, q.hips().z + 0.16 * W + 0.10 * W * l.side());
            limb(&mut q, &s.dims, l, paw, &Paw { planted: true, late: true, ..Paw::default() }, plan, &|_| -9.0);
        }
    }
    q
}

/// Inside angles in degrees for the joint limits: [shoulder, elbow, wrist] or [hip, knee, hock]. The wrist passes 180 when it is
/// over-straight.
pub fn angles(p: &DogPose, l: Leg) -> [f32; 3] {
    let j = l.joints().map(|k| p.get(k));
    let inside = |a: Vec3, b: Vec3, c: Vec3| (a - b).angle_between(c - b).to_degrees();
    if l.fore() {
        let mut w = inside(j[1], j[2], j[3]);
        let back = p.chest * Vec3::Z;
        // Over-straight: the wrist stands behind the line elbow-paw.
        let on = j[1] + (j[3] - j[1]) * ((j[2] - j[1]).dot(j[3] - j[1]) / (j[3] - j[1]).length_squared());
        if (j[2] - on).dot(back) > 0.0 {
            w = 360.0 - w;
        }
        [inside(scapula_top(p, l.side()), j[0], j[1]), inside(j[0], j[1], j[2]), w]
    } else {
        let axis = p.pelvis * Quat::from_rotation_x(30f32.to_radians()) * Vec3::NEG_Z;
        [(j[1] - j[0]).angle_between(axis).to_degrees(), inside(j[0], j[1], j[2]), inside(j[1], j[2], j[3])]
    }
}
