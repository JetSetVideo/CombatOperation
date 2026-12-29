//! Joints that depend on their neighbours (C9, C10, C11, A9, C3). Owner: JOINTS.
//!
//! The body is a list of angles in degrees (`Dof`). What a body can do is a CONVEX set: rows `sum(c * angle) <= room`, where a row
//! with several angles is a coupling (a straight knee stops the hip, a raised arm needs a raised shoulder). `project` returns the
//! NEAREST allowed pose. For a convex set that gives: projecting twice changes nothing, and two poses never end further apart than
//! they started, so a limit cannot make a joint jump. Ranges are usual human ones, rounded; `co_motion::limits` wins where it has one.
use crate::alert::{tempo, GuardLaw, Rank, Role, ENTER};
use crate::tunable;
use glam::{Quat, Vec3};

tunable!(JointLaw, "joints", {
    k_range = 1.0, 0.6, 1.4, "x", "looser bodies, wider poses";
    head_side_deg = 10.0, 4.0, 15.0, "deg", "the skull levels the eyes against a more bent neck";
    weld_neck_deg = 13.0, 0.0, 25.0, "deg", "the neck bends further toward the stock";
    weld_chest_deg = 3.0, 0.0, 10.0, "deg", "the chest leans further away from the gun";
    weld_jut_deg = 22.0, 0.0, 30.0, "deg", "the chin comes further forward over the stock";
    weld_up_deg = 14.0, 0.0, 25.0, "deg", "the weapon shoulder rises further to the cheek";
    weld_drop_deg = 6.0, 0.0, 8.0, "deg", "the other shoulder hangs lower";
    weld_blade_deg = 31.5, 0.0, 40.0, "deg", "the chest stands more sideways behind a long gun";
    strike_deg = 16.0, 0.0, 25.0, "deg", "walking boots land more on the heel";
    push_deg = 52.0, 20.0, 80.0, "deg", "the heel rises higher before the foot leaves";
    ball_max_deg = 60.0, 30.0, 70.0, "deg", "the boot bends more before the toe tips carry him";
    bite_deg = 12.0, 0.0, 20.0, "deg", "toes press harder at the end of the step";
    grip_deg = 22.0, 0.0, 30.0, "deg", "toes claw harder on a slope of 30 degrees";
    fade_s = 0.9, 0.2, 3.0, "s", "a dying body keeps its shape longer before it hangs";
    stun_floor = 0.35, 0.05, 1.0, "ratio", "a stunned man stays stiffer";
    hold_per_s = 9.0, 1.0, 30.0, "1/s", "muscles bring a pushed limb back sooner";
    stop_per_s = 40.0, 10.0, 120.0, "1/s", "joints end harder at their limit";
    calm_pause_s = 1.5, 0.0, 10.0, "s", "longer stillness between two idle gestures";
    calm_weight = 0.6, 0.0, 1.5, "ratio", "bored guards sink deeper onto one leg";
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Left, Right }

/// Every angle, degrees, 0 = standing with hanging arms. Flex + = forward, side + = to his right, yaw + = to his left.
/// Clavicles: up and forward +. `Ankle` and `Ball` + = toes up. `Toe` + = claw into the ground. `HipOut` + = away from the middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Dof {
    SpineFlex, SpineSide, SpineYaw, NeckFlex, NeckSide, NeckYaw, HeadFlex, HeadSide, HeadYaw,
    ClavUpL, ClavFwdL, ArmL, ElbowL, HipFlexL, HipOutL, HipRotL, KneeL, AnkleL, BallL, ToeL,
    ClavUpR, ClavFwdR, ArmR, ElbowR, HipFlexR, HipOutR, HipRotR, KneeR, AnkleR, BallR, ToeR,
}
pub const N: usize = 31;
pub const LIMB: usize = Dof::ClavUpL as usize;
pub const LIMBS: usize = 11;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angles(pub [f32; N]);

impl Default for Angles { fn default() -> Self { Self([0.0; N]) } }
impl Angles {
    pub fn get(&self, d: Dof) -> f32 { self.0[d as usize] }
    pub fn set(&mut self, d: Dof, v: f32) { self.0[d as usize] = v; }
    /// The same pose in a mirror.
    pub fn mirror(&self) -> Self {
        let mut m = *self;
        for d in [Dof::SpineSide, Dof::SpineYaw, Dof::NeckSide, Dof::NeckYaw, Dof::HeadSide, Dof::HeadYaw] { m.set(d, -self.get(d)); }
        (LIMB..LIMB + LIMBS).for_each(|i| m.0.swap(i, i + LIMBS));
        m
    }
    /// Euclidean distance, degrees.
    pub fn distance(&self, o: &Self) -> f32 { self.0.iter().zip(&o.0).map(|(a, b)| (a - b) * (a - b)).sum::<f32>().sqrt() }
}

/// Limb wounds 0..1, index 0 = left. 1 = numb arm / leg that barely bends. Ease changes over 0.3 s: the limits follow at once. Cut legs,
/// and the arms of a man who holds a gun, at `vitals::POSE_MAX`: above it he can no longer crouch or keep his hand on the grip.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wound { pub arm: [f32; 2], pub leg: [f32; 2] }

/// `sum(c * angle) <= room`, room >= 0, so standing still is always allowed and the set is never empty.
#[derive(Clone, Debug)]
pub struct Row { pub name: &'static str, c: Vec<(usize, f64)>, room: f64 }

fn unit(v: f32) -> f32 { if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 } }
fn smooth(u: f32) -> f32 { let u = unit(u); u * u * (3.0 - 2.0 * u) }
/// All limits of a body, single and coupled.
pub fn limits(law: &JointLaw, wound: &Wound) -> Vec<Row> {
    use Dof::*;
    let mut rows = Vec::with_capacity(110);
    let mut row = |name, c: &[(usize, f32)], room: f32| rows.push(Row { name, c: c.iter().map(|&(i, k)| (i, k as f64)).collect(), room: (room * law.k_range).max(0.0) as f64 });
    let mut span = |name, d: usize, lo: f32, hi: f32| { row(name, &[(d, 1.0)], hi); row(name, &[(d, -1.0)], -lo); };
    for (name, d, lo, hi) in [
        ("spine flex", SpineFlex, -25.0, 60.0), ("spine side", SpineSide, -30.0, 30.0), ("spine twist", SpineYaw, -40.0, 40.0),
        ("neck flex", NeckFlex, -35.0, 40.0), ("neck side", NeckSide, -35.0, 35.0), ("neck turn", NeckYaw, -40.0, 40.0),
        ("head nod", HeadFlex, -28.0, 18.0), ("head side", HeadSide, -law.head_side_deg, law.head_side_deg), ("head turn", HeadYaw, -40.0, 40.0),
    ] { span(name, d as usize, lo, hi); }
    for s in 0..2 {
        let (arm, leg) = (1.0 - unit(wound.arm[s]), 1.0 - unit(wound.leg[s]));
        for (name, d, lo, hi) in [
            ("shoulder up", ClavUpL, -8.0, 8.0 + 27.0 * arm), ("shoulder forward", ClavFwdL, -20.0, 5.0 + 20.0 * arm),
            ("arm", ArmL, 0.0, 20.0 + 160.0 * arm), ("elbow", ElbowL, 0.0, 40.0 + 105.0 * arm),
            ("hip flex", HipFlexL, -17.0, 40.0 + 90.0 * leg), ("hip out", HipOutL, -20.0, 45.0), ("hip turn", HipRotL, -35.0, 40.0),
            ("knee", KneeL, 0.0, 45.0 + 93.0 * leg), ("ankle", AnkleL, -10.0 - 40.0 * leg, 8.0 + 17.0 * leg),
            ("ball of foot", BallL, -20.0, law.ball_max_deg), ("toes", ToeL, 0.0, 40.0),
        ] { span(name, d as usize + s * LIMBS, lo, hi); }
    }
    // Couplings. A sign loop writes |x| as two rows.
    for y in [1.0f32, -1.0] {
        let turn = [(NeckYaw as usize, y), (HeadYaw as usize, y)];
        row("skull against chest", &turn, 63.0);
        row("a turned neck looks up less", &[turn[0], turn[1], (NeckFlex as usize, -1.0), (HeadFlex as usize, -1.0)], 95.0);
        row("a bent back turns less", &[(SpineYaw as usize, y), (SpineFlex as usize, 0.4)], 50.0);
        for z in [1.0f32, -1.0] {
            row("a turned neck tilts less", &[turn[0], turn[1], (NeckSide as usize, z * 1.4), (HeadSide as usize, z * 1.4)], 85.0);
            row("a leaning back turns less", &[(SpineYaw as usize, y), (SpineSide as usize, z * 1.33)], 60.0);
        }
    }
    for s in 0..2 {
        let j = |d: Dof| d as usize + s * LIMBS;
        let to = if s == 0 { -1.0 } else { 1.0 };
        row("ear meets shoulder", &[(NeckSide as usize, to), (HeadSide as usize, to), (j(ClavUpL), 1.0)], 58.0);
        row("a raised shoulder holds the neck", &[(NeckSide as usize, -to), (HeadSide as usize, -to), (j(ClavUpL), 0.6)], 40.0);
        row("a high arm lifts the shoulder", &[(j(ArmL), 1.0), (j(ClavUpL), -2.0)], 115.0);
        row("shoulder blade glides up or forward", &[(j(ClavUpL), 1.0), (j(ClavFwdL), 1.0)], 48.0);
        row("a straight knee stops the hip", &[(j(HipFlexL), 1.0), (j(KneeL), -0.5)], 85.0);
        row("a stretched hip stops the knee", &[(j(KneeL), 1.0), (j(HipFlexL), -1.0)], 120.0);
        for z in [1.0f32, -1.0] { row("a spread hip turns less", &[(j(HipOutL), 1.0), (j(HipRotL), z)], 65.0); }
        row("a straight knee stops the ankle", &[(j(AnkleL), 1.0), (j(KneeL), -0.5)], 12.0);
        row("a raised ankle stops the ball", &[(j(BallL), 1.0), (j(AnkleL), 1.0)], 75.0);
        row("a stretched foot cannot claw", &[(j(ToeL), 1.0), (j(AnkleL), -0.5)], 45.0);
        row("a bent ball cannot claw", &[(j(ToeL), 1.0), (j(BallL), 0.5)], 55.0);
    }
    rows
}

impl Row {
    /// Degrees past this limit, <= 0 when inside.
    pub fn past(&self, a: &Angles) -> f32 { (self.c.iter().map(|&(i, k)| k * a.0[i] as f64).sum::<f64>() - self.room) as f32 }
}

pub const INSIDE_DEG: f32 = 1e-2;
const SWEEPS: usize = 2000;

/// The nearest allowed pose. NaN reads as 0, angles are first cut to +-360. Feed yaws that do not wrap at 180.
pub fn project(a: &Angles, rows: &[Row]) -> Angles { project_counted(a, rows).0 }

/// `project` and the number of sweeps it took (0 = already inside).
pub fn project_counted(a: &Angles, rows: &[Row]) -> (Angles, usize) {
    let clean = Angles(a.0.map(|v| if v.is_finite() { v.clamp(-360.0, 360.0) } else { 0.0 }));
    if rows.iter().all(|r| r.past(&clean) <= INSIDE_DEG) { return (clean, 0); }
    // Hildreth's method: a row may later take back what it pushed. That memory makes the end point the NEAREST pose.
    let mut x = clean.0.map(|v| v as f64);
    let mut held = vec![0.0f64; rows.len()];
    for n in 1..=SWEEPS {
        let mut moved = 0.0f64;
        for (r, h) in rows.iter().zip(&mut held) {
            let size: f64 = r.c.iter().map(|&(_, k)| k * k).sum();
            let over = (r.c.iter().map(|&(i, k)| k * x[i]).sum::<f64>() - r.room) / size;
            let push = over.max(-*h);
            *h += push;
            r.c.iter().for_each(|&(i, k)| x[i] -= push * k);
            moved = moved.max(push.abs() * size.sqrt());
        }
        if moved < 1e-5 { return (Angles(x.map(|v| v as f32)), n); }
    }
    // Safety net for far poses: allowed, not promised nearest. Shrinking toward standing always works, every room is >= 0.
    let mut out = Angles(x.map(|v| v as f32));
    while rows.iter().any(|r| r.past(&out) > INSIDE_DEG) { out.0.iter_mut().for_each(|v| *v = if v.abs() < 1e-3 { 0.0 } else { *v * 0.98 }); }
    (out, SWEEPS)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weld {
    pub angles: Angles,
    /// Tilt of the line through both eyes, degrees, + = right eye low. 0 inside the limits.
    pub eye_roll: f32,
    /// What the neck cannot reach of the aim pitch, degrees: the eyeballs do the rest.
    pub eye_pitch_left: f32,
}

/// Cheek on the stock (C10). `w` 0..1 = how far he aims, `aim_pitch` degrees + = up. The weapon shoulder rises, the other drops, the
/// chest leans away, the neck bends toward the gun, and the skull turns back by the sum of both, so the eyes stay level.
pub fn cheek_weld(side: Side, w: f32, aim_pitch: f32, law: &JointLaw) -> Weld {
    use Dof::*;
    let w = unit(w);
    let up = if aim_pitch.is_finite() { aim_pitch.clamp(-80.0, 80.0) } else { 0.0 };
    let mut a = Angles::default();
    let blade = law.weld_blade_deg.min(38.0 * law.k_range) * w;
    a.set(SpineYaw, -blade);
    a.set(NeckYaw, blade * 0.5);
    a.set(HeadYaw, blade * 0.5);
    // The skull takes back at most `head_side_deg`: a neck bent further would tilt the eyes.
    let chest = law.weld_chest_deg;
    let neck = law.weld_neck_deg.min(law.head_side_deg * law.k_range + chest);
    a.set(HeadSide, (chest - neck) * w);
    for (d, v) in [(SpineSide, -chest), (NeckSide, neck), (ClavUpR, law.weld_up_deg), (ClavUpL, -law.weld_drop_deg), (ClavFwdL, 12.0)] { a.set(d, v * w); }
    // Pitch: the back takes a quarter, the neck a third, the skull the rest; the jut bends the neck and lifts the face again.
    let jut = law.weld_jut_deg.min(26.0 * law.k_range) * w;
    a.set(SpineFlex, -0.25 * up);
    a.set(NeckFlex, jut - 0.35 * up);
    a.set(HeadFlex, -jut - 0.40 * up);
    let mut a = project(&a, &limits(law, &Wound::default()));
    if side == Side::Left { a = a.mirror(); }
    let sum = |d: [Dof; 3]| d.map(|d| a.get(d)).iter().sum::<f32>();
    Weld { angles: a, eye_roll: sum([SpineSide, NeckSide, HeadSide]), eye_pitch_left: up + sum([SpineFlex, NeckFlex, HeadFlex]) }
}

/// Points of the shoulder girdle and head, metres, for a 1.8 m body (`co_body::BodyDims`), origin at the base of the neck, -Z ahead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadChain { pub shoulder: [Vec3; 2], pub skull: Vec3, pub crown: Vec3, pub eye: [Vec3; 2] }

pub const NECK_M: f32 = 0.081;
pub const SKULL_M: f32 = 0.225;
pub const CLAV_M: f32 = 0.176;

/// Turns only, so no bone can change its length. A part's direction is the sum of the angles below it, laid on as yaw, pitch, roll.
pub fn head_chain(a: &Angles) -> HeadChain {
    use Dof::*;
    let turn = |y: f32, f: f32, s: f32| Quat::from_rotation_y(y.to_radians()) * Quat::from_rotation_x(-f.to_radians()) * Quat::from_rotation_z(-s.to_radians());
    let g = |d| a.get(d);
    let (y, f, s) = (g(SpineYaw), g(SpineFlex), g(SpineSide));
    let chest = turn(y, f, s);
    let (y, f, s) = (y + g(NeckYaw), f + g(NeckFlex), s + g(NeckSide));
    let skull = turn(y, f, s) * Vec3::Y * NECK_M;
    let head = turn(y + g(HeadYaw), f + g(HeadFlex), s + g(HeadSide));
    let arm = |x: f32, up: f32, fwd: f32| {
        let q = Quat::from_rotation_y((x * fwd).to_radians()) * Quat::from_rotation_z((x * up).to_radians());
        chest * (Vec3::new(x * 0.036, -0.04, 0.0) + q * Vec3::X * x * CLAV_M)
    };
    HeadChain {
        shoulder: [arm(-1.0, g(ClavUpL), g(ClavFwdL)), arm(1.0, g(ClavUpR), g(ClavFwdR))],
        skull,
        crown: skull + head * Vec3::Y * SKULL_M,
        eye: [-1.0f32, 1.0].map(|x| skull + head * Vec3::new(x * 0.032, 0.124, -0.09)),
    }
}

/// One foot against the ground under it, degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FootRoll {
    pub planted: bool,
    /// Sole against the ground, + = heel up, - = toes up (heel strike).
    pub sole: f32,
    /// Bend at the ball, 0..`ball_max_deg`. While it equals `sole` the toes lie flat.
    pub ball: f32,
    /// Claw of the toes, 0..40.
    pub toe: f32,
}

/// Share of a stride that a foot spends on the ground, 0.3..0.65.
pub fn stance_share(speed: f32) -> f32 { 0.65 - 0.35 * smooth((if speed.is_finite() { speed } else { 0.0 } - 0.8) / 4.5) }

/// `stride` 0..1 from ground contact to the next contact of the same foot (wraps), `speed` m/s, `slope` degrees, any sign.
/// Heel, sole, ball, and the toe tips last. Negative speed = walking backward: the same roll run the other way and flatter, so the ball
/// lands first and the heel last. Change the sign only when a foot starts a new step.
pub fn foot_roll(stride: f32, speed: f32, slope: f32, law: &JointLaw) -> FootRoll {
    let p = if stride.is_finite() { stride.rem_euclid(1.0) } else { 0.0 };
    if speed < 0.0 {
        let on = stance_share(-speed);
        let flat = JointLaw { push_deg: 0.4 * law.push_deg, strike_deg: 0.4 * law.strike_deg, ..law.clone() };
        return FootRoll { planted: p < on, ..foot_roll(if p < on { on - p } else { 1.0 + on - p }, -speed, slope, &flat) };
    }
    let v = if speed.is_finite() { speed.min(9.0) } else { 0.0 };
    let on = stance_share(v);
    let strike = law.strike_deg * (1.0 - smooth((v - 0.8) / 1.4));
    let push = law.push_deg * (0.6 + 0.4 * smooth(v / 4.0));
    let bent = push.min(law.ball_max_deg);
    let grip = law.grip_deg * if slope.is_finite() { (slope.abs() / 30.0).min(1.0) } else { 0.0 };
    if p < on {
        let u = p / on;
        let sole = push * smooth((u - 0.45) / 0.55) - strike * (1.0 - smooth(u / 0.18));
        FootRoll { planted: true, sole, ball: sole.clamp(0.0, bent), toe: (grip * smooth(u / 0.25) + law.bite_deg * smooth((u - 0.6) / 0.35)).min(40.0) }
    } else {
        let u = (p - on) / (1.0 - on);
        let left = 1.0 - smooth(u / 0.3);
        let sole = push * (1.0 - smooth(u / 0.7)) - strike * smooth((u - 0.5) / 0.5);
        FootRoll { planted: false, sole, ball: bent * left, toe: (grip + law.bite_deg).min(40.0) * left }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cause {
    Alive, Dead,
    /// Seconds still to go (`co_motion::stun::StunIn::left`).
    Stun { left: f32 },
    /// Hit in the skull: everything lets go at once.
    DeadHead,
}

/// Muscle tone 0..1, `t` = seconds since the cause. Alive 1, dead ends at exactly 0.
pub fn tone(cause: Cause, t: f32, law: &JointLaw) -> f32 {
    let t = if t.is_finite() { t.max(0.0) } else { 0.0 };
    match cause {
        Cause::Alive => 1.0,
        Cause::Stun { left } => 1.0 - (1.0 - law.stun_floor) * smooth(t / 0.12) * smooth(left / 0.5),
        Cause::Dead => 1.0 - smooth(t / law.fade_s),
        Cause::DeadHead => 1.0 - smooth(t / (0.15 * law.fade_s)),
    }
}

/// How much of a distance a pull of `rate` 1/s covers in `dt`, 0..1, the same path at every frame rate.
pub fn share(rate: f32, dt: f32) -> f32 { 1.0 - (-(rate * dt).max(0.0)).exp() }

/// One ragdoll step in angles: `x` degrees, `v` deg/s. Tone pulls toward the `hold` pose; the limits are soft stops that keep 40 % of
/// their strength without any tone (bones and ligaments stay). |v| never grows.
pub fn soft_step(x: &mut Angles, v: &mut Angles, hold: &Angles, rows: &[Row], tone: f32, dt: f32, law: &JointLaw) {
    let (tone, dt) = (unit(tone), if dt.is_finite() { dt.clamp(0.0, 0.1) } else { 0.0 });
    let (pull, slow) = (share(law.hold_per_s * tone, dt), (-(1.5 + 6.0 * tone) * dt).exp());
    for i in 0..N {
        v.0[i] = if v.0[i].is_finite() { v.0[i].clamp(-2000.0, 2000.0) * slow } else { 0.0 };
        x.0[i] += v.0[i] * dt;
        x.0[i] += (hold.0[i] - x.0[i]) * pull;
    }
    let near = project(x, rows);
    let stop = share(law.stop_per_s * (0.4 + 0.6 * tone), dt);
    let out: [f32; N] = std::array::from_fn(|i| if x.0[i].is_finite() { x.0[i].clamp(-360.0, 360.0) - near.0[i] } else { 0.0 });
    let len2: f32 = out.iter().map(|o| o * o).sum();
    let away: f32 = out.iter().zip(&v.0).map(|(o, v)| o * v).sum();
    for i in 0..N { x.0[i] = near.0[i] + out[i] * (1.0 - stop); }
    if len2 > 1e-6 && away > 0.0 { (0..N).for_each(|i| v.0[i] -= out[i] * away / len2 * stop); }
}

/// How a guard moves while nothing happens (A9). The speed is ALERT's `tempo`; the stillness and the weight follow from it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    /// Speed of idle and round animation, 0.3..1.3. Feed it to `IdleClock`, never multiply a running time with it.
    pub rate: f32,
    /// Stillness between two gestures, s, 0..10.
    pub pause_s: f32,
    /// Size of weight shifts, 1..2.5.
    pub weight: f32,
}

/// `alert` = scene alert 0..1, `at_post` 0..1 = he waits at an outpost (1) or walks among others (0).
pub fn idle_tempo(alert: f32, at_post: f32, rank: Rank, role: Role, guard: &GuardLaw, law: &JointLaw) -> Tempo {
    let rate = tempo(alert, rank, role, guard);
    let bored = unit(at_post) * (1.0 - smooth(unit(alert) / ENTER[3]));
    Tempo { rate, pause_s: law.calm_pause_s * bored, weight: 1.0 + law.calm_weight * bored }
}

/// Animation time that runs at a changing rate without a jump. He wakes in about 0.3 s and slumps back in about 4 s.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdleClock { pub t: f32, pub rate: f32 }

impl IdleClock {
    pub fn step(&mut self, dt: f32, want: f32) {
        let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
        let want = if want.is_finite() { want.clamp(0.0, 2.0) } else { 1.0 };
        self.rate += (want - self.rate) * share(if want > self.rate { 10.0 } else { 0.75 }, dt);
        self.t += self.rate * dt;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, rand01, sweep, Tunable, HOSTILE};
    use Dof::*;

    fn wild(seed: &mut u64, size: f32) -> Angles { Angles(std::array::from_fn(|_| (rand01(seed) * 2.0 - 1.0) * size)) }

    #[test]
    fn projection_is_nearest_idempotent_and_never_stretches() {
        assert_eq!(audit(&JointLaw::default().list()), Vec::<String>::new());
        let (mut s, mut most, mut grow) = (7u64, 0, 0.0f32);
        sweep::<JointLaw>(|law, who| {
            let wound = Wound { arm: [rand01(&mut s), 0.0], leg: [0.0, rand01(&mut s)] };
            let rows = limits(law, &wound);
            for size in [30.0, 90.0, 200.0] {
                let (x, y) = (wild(&mut s, size), wild(&mut s, size));
                let ((p, n), q) = (project_counted(&x, &rows), project(&y, &rows));
                most = most.max(n);
                rows.iter().for_each(|r| assert!(r.past(&p) <= INSIDE_DEG, "{who}: {} {}", r.name, r.past(&p)));
                assert_eq!(project(&p, &rows), p, "{who}: twice = once");
                grow = grow.max(p.distance(&q) - x.distance(&y));
                // Nearest: seen from p, no allowed pose q lies on the side where x is.
                let to: f32 = (0..N).map(|i| (x.0[i] - p.0[i]) * (q.0[i] - p.0[i])).sum();
                assert!(to <= 0.05 * x.distance(&p).max(1.0), "{who}: a nearer pose exists ({to})");
            }
        });
        println!("JOINTS projection: at most {most} sweeps, distance grew by at most {grow} deg");
        assert!(grow < 0.01 && most < SWEEPS);
    }

    #[test]
    fn neighbours_change_each_other() {
        let rows = limits(&JointLaw::default(), &Wound::default());
        let one = |set: &[(Dof, f32)], read: Dof| { let mut a = Angles::default(); set.iter().for_each(|&(d, v)| a.set(d, v)); project(&a, &rows).get(read) };
        // Asked 140 with a straight knee: the nearest pose is 140 - 55 / 1.25 = 96 and the knee gives 22. Clamping in turn ends at 94.
        assert!((one(&[(HipFlexL, 140.0)], HipFlexL) - 96.0).abs() < 0.01 && (one(&[(HipFlexL, 140.0)], KneeL) - 22.0).abs() < 0.01);
        assert!(one(&[(HipFlexL, 125.0)], HipFlexL) < 118.0 && one(&[(HipFlexL, 125.0), (KneeL, 110.0)], HipFlexL) > 124.9);
        assert!(one(&[(ArmR, 175.0)], ClavUpR) > 15.0, "a high arm lifts its shoulder");
        let mut hurt = Angles::default();
        for (d, v) in [(HipFlexL, 95.0), (KneeL, 115.0), (ArmR, 55.0), (ElbowR, 100.0)] { hurt.set(d, v); }
        let w = Wound { arm: [crate::vitals::POSE_MAX; 2], leg: [crate::vitals::POSE_MAX; 2] };
        assert!(project(&hurt, &limits(&JointLaw::default(), &w)).distance(&hurt) < 13.0, "a hurt man can still crouch and hold his gun");
        assert!(limits(&JointLaw::default(), &w).iter().all(|r| r.past(&cheek_weld(Side::Right, 1.0, 0.0, &JointLaw::default()).angles) <= INSIDE_DEG));
        assert!(one(&[(AnkleL, 24.0)], AnkleL) < 24.0 && one(&[(AnkleL, 24.0), (KneeL, 40.0)], AnkleL) == 24.0);
    }

    #[test]
    fn cheek_goes_to_the_gun_and_eyes_stay_level() {
        let mut worst = 0.0f32;
        sweep::<JointLaw>(|law, who| for up in (-60..=60i32).step_by(10) {
            let (r, l) = (cheek_weld(Side::Right, 1.0, up as f32, law), cheek_weld(Side::Left, 1.0, up as f32, law));
            assert_eq!(l.angles, r.angles.mirror());
            if up.abs() <= 30 { worst = worst.max(r.eye_roll.abs()); }
            assert!(r.eye_roll.abs() < 6.0, "{who} pitch {up}: eyes tilt {}", r.eye_roll);
        });
        println!("JOINTS weld: worst eye tilt within 30 deg of pitch {worst}");
        let r = cheek_weld(Side::Right, 1.0, 0.0, &JointLaw::default());
        let c = head_chain(&r.angles);
        assert!(r.eye_roll.abs() < 1e-3 && r.eye_pitch_left.abs() < 1e-3 && (c.eye[0].y - c.eye[1].y).abs() < 1e-4);
        assert!(c.shoulder[1].y > c.shoulder[0].y + 0.05 && c.skull.x > 0.0 && (c.skull.length() - NECK_M).abs() < 1e-6);
    }

    #[test]
    fn toes_leave_last_and_nothing_jumps() {
        sweep::<JointLaw>(|law, who| for (v, slope) in [(0.5, 0.0), (1.4, 30.0), (3.5, -12.0), (6.0, 0.0), (-1.4, 20.0)] {
            let at = |i: usize| foot_roll(i as f32 / 1000.0, v, slope, law);
            for i in 0..1000 {
                let (a, b) = (at(i), at(i + 1));
                assert!((a.sole - b.sole).abs() < 1.6 && (a.ball - b.ball).abs() < 1.6 && (a.toe - b.toe).abs() < 1.6, "{who} v {v} at {i}: {a:?} {b:?}");
                assert!((0.0..=law.ball_max_deg).contains(&a.ball) && (0.0..=40.0).contains(&a.toe));
                if v > 0.0 && a.planted && !b.planted { assert!(a.sole > 0.55 * law.push_deg, "{who}: he leaves over his toes"); }
            }
            assert!(v > 0.0 || at(0).planted && at(0).sole > 0.2 * law.push_deg && at(400).sole <= at(0).sole, "{who}: backward he lands on the ball");
        });
    }

    #[test]
    fn a_dead_body_hangs_inside_its_limits_and_a_calm_guard_is_slow() {
        let mut s = 3u64;
        sweep::<JointLaw>(|law, who| {
            let rows = limits(law, &Wound::default());
            let (mut x, mut v, hold) = (wild(&mut s, 60.0), wild(&mut s, 900.0), Angles::default());
            let mut last = f32::MAX;
            for i in 0..600 {
                soft_step(&mut x, &mut v, &hold, &rows, tone(Cause::Dead, i as f32 / 60.0, law), 1.0 / 60.0, law);
                assert!(v.distance(&hold) <= last + 1e-3, "{who}: a limit gave him speed");
                last = v.distance(&hold);
            }
            assert!(rows.iter().all(|r| r.past(&x) < 0.5) && last < 1.0, "{who}: outside, or {last} deg/s");
            let dead = |t| [tone(Cause::Dead, t, law), tone(Cause::DeadHead, t, law)];
            assert!((0..400).all(|i| (0..2).all(|k| { let (a, b) = (dead(i as f32 * 0.01)[k], dead((i + 1) as f32 * 0.01)[k]); b <= a && (0.0..=1.0).contains(&a) })));
            assert!(dead(0.0) == [1.0; 2] && dead(3.0) == [0.0; 2], "{who}: starts stiff, ends limp");
            let idle = |a, post| idle_tempo(a, post, Rank::Regular, Role::Guard, &GuardLaw::default(), law);
            for h in HOSTILE {
                let t = idle(h, h);
                assert!((0.3..=1.3).contains(&t.rate) && (0.0..=10.0).contains(&t.pause_s) && (0.0..=1.0).contains(&tone(Cause::Stun { left: h }, h, law)));
                assert!(foot_roll(h, h, h, law).sole.is_finite() && cheek_weld(Side::Left, h, h, law).eye_roll.is_finite());
            }
            assert!((0..100).all(|i| idle(i as f32 / 100.0, 1.0).pause_s >= idle((i + 1) as f32 / 100.0, 1.0).pause_s));
            assert!(idle(0.0, 1.0).pause_s >= 0.9 * law.calm_pause_s && idle(1.0, 1.0).pause_s == 0.0 && idle(0.0, 0.0).pause_s == 0.0);
        });
    }
}
