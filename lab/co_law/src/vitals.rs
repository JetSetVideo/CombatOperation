//! VITALS: segmented health, wounds per body part, medical packs, wounded guards, marks on skin and cloth.
//!
//! Health is cut in segments (5 of 20 hp). A lost segment never comes back by itself.
//! The only thing that returns is the STING: a share of the last LIGHT limb hit, never past the top of the current segment.
//! Torso, gut, head, neck: no sting, and any such hit cancels a sting that was still open. A medical pack is the only full return.
//! A limb carries `shock` (numb now, fades) and `wound` (stays until a pack). The same `Limb` serves the agent and the guards.
use crate::tunable;
use glam::{Quat, Vec3};

pub const MAX_SEGMENTS: usize = 8;

tunable!(VitalsLaw, "vitals", {
    segments = 5.0, 3.0, 8.0, "count", "more, smaller parts of the red arc: less can return";
    light_hp = 15.0, 4.0, 25.0, "hp", "bigger limb hits still count as light";
    sting_share = 0.4, 0.0, 1.0, "ratio", "more of a light limb hit comes back";
    sting_wait_s = 6.0, 1.0, 20.0, "s", "longer pause before the sting fades";
    sting_hp_s = 1.0, 0.2, 5.0, "hp/s", "the sting fades faster";
    k_damage = 1.0, 0.25, 3.0, "x", "every hit on the agent costs more";
    limb_hp = 40.0, 20.0, 80.0, "hp", "limbs take more before they are useless";
    numb_s = 8.0, 2.0, 20.0, "s", "an arm stays numb longer";
    scar = 0.35, 0.0, 0.55, "ratio", "a limb keeps more of its wound after the shock";
    sway_add = 0.6, 0.0, 1.0, "ratio", "the last segment shakes the aim more";
    slow_add = 0.10, 0.0, 0.2, "ratio", "the last segment slows the agent more";
    limp_add = 0.25, 0.0, 0.45, "ratio", "a useless leg slows more";
    speed_floor = 0.70, 0.62, 0.9, "ratio", "a hurt agent keeps more speed";
    breath_add = 0.8, 0.0, 1.5, "ratio", "faster drawn breath on the last segment";
    pause_s = 0.30, 0.0, 0.45, "s", "a hit holds the trigger longer on the last segment";
    page_add = 0.30, 0.0, 0.4, "ratio", "redder page edge on the last segment";
    pack_s = 3.5, 1.5, 8.0, "s", "a pack takes longer to use";
    guard_arm_hp = 16.0, 8.0, 40.0, "hp", "guards hold on to a hit arm longer";
    guard_hand_hp = 7.0, 3.0, 20.0, "hp", "guards hold on with a hit hand longer";
    guard_slow = 0.45, 0.1, 0.6, "ratio", "a guard with a useless leg is slower";
    mark_m = 0.035, 0.01, 0.06, "m", "larger blood marks";
    mark_soak_s = 20.0, 2.0, 90.0, "s", "blood soaks through the cloth more slowly";
});

/// Finite and inside `lo..=hi`; anything else counts as `lo`.
fn safe(v: f32, lo: f32, hi: f32) -> f32 { if v.is_finite() { v.clamp(lo, hi) } else { lo } }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { L, R }

/// Coarse part. The game maps its 39 `BodyPart`s on these (table in the spec).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part { Head, Neck, Torso, Gut, Arm(Side), Hand(Side), Leg(Side), Foot(Side) }

impl Part {
    pub const ALL: [Part; 12] = [
        Part::Head, Part::Neck, Part::Torso, Part::Gut, Part::Arm(Side::L), Part::Arm(Side::R), Part::Hand(Side::L),
        Part::Hand(Side::R), Part::Leg(Side::L), Part::Leg(Side::R), Part::Foot(Side::L), Part::Foot(Side::R),
    ];
    /// Index into `limbs`: arm L, arm R, leg L, leg R. None = head, neck, torso, gut.
    pub fn limb(self) -> Option<usize> {
        match self {
            Part::Arm(s) | Part::Hand(s) => Some(s as usize),
            Part::Leg(s) | Part::Foot(s) => Some(2 + s as usize),
            _ => None,
        }
    }
}

/// One limb, both values 0..1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limb { pub shock: f32, pub wound: f32 }

impl Limb {
    pub fn hit(&mut self, share: f32) {
        let s = safe(share, 0.0, 1.0);
        (self.shock, self.wound) = ((self.shock + s).min(1.0), (self.wound + s).min(1.0));
    }
    pub fn step(&mut self, dt: f32, law: &VitalsLaw) { self.shock = (self.shock - dt / law.numb_s).max(0.0); }
    /// 0 = healthy, 1 = useless. Falls to `scar * wound` and stays there.
    pub fn bad(&self, law: &VitalsLaw) -> f32 { self.shock.max(law.scar * self.wound).clamp(0.0, 1.0) }
}

/// The agent's body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub hp: f32,
    pub max: f32,
    /// Hp of the last light limb hit that may still return.
    pub sting: f32,
    pub since_hit: f32,
    pub limbs: [Limb; 4],
    /// Seconds spent on a pack; 0 = not using one.
    pub pack_t: f32,
}

impl Default for Body {
    fn default() -> Self { Body { hp: 100.0, max: 100.0, sting: 0.0, since_hit: 99.0, limbs: [Limb::default(); 4], pack_t: 0.0 } }
}

fn count(law: &VitalsLaw) -> usize {
    (safe(law.segments, 3.0, MAX_SEGMENTS as f32).round() as usize).clamp(3, MAX_SEGMENTS)
}

/// Segments that are empty, 0..=count. The 1e-3 keeps a value resting on a border from falling into the segment above it.
pub fn segments_lost(hp: f32, max: f32, law: &VitalsLaw) -> usize {
    let max = safe(max, 1.0, 1.0e6);
    let seg = max / count(law) as f32;
    (((max - safe(hp, 0.0, max)) / seg + 1e-3).floor() as usize).min(count(law))
}

/// Fill 0..1 of each part of the red arc, first = last one to go. The slice `radar::arcs` wants is `&fill[..n]`.
pub fn segment_fill(hp: f32, max: f32, law: &VitalsLaw) -> ([f32; MAX_SEGMENTS], usize) {
    let n = count(law);
    let q = safe(hp, 0.0, safe(max, 1.0, 1.0e6)) / safe(max, 1.0, 1.0e6) * n as f32;
    (std::array::from_fn(|i| if i < n { (q - i as f32).clamp(0.0, 1.0) } else { 0.0 }), n)
}

/// The number inside the arc. A living man never reads 0.
pub fn shown_hp(hp: f32) -> u32 { safe(hp, 0.0, 9999.0).ceil() as u32 }

impl Body {
    pub fn alive(&self) -> bool { self.hp > 0.0 }
    pub fn lost(&self, law: &VitalsLaw) -> usize { segments_lost(self.hp, self.max, law) }
    /// Highest hp the sting may bring back, `hp ..= top of the current segment`.
    pub fn returns_to(&self, law: &VitalsLaw) -> f32 {
        let top = self.max - self.lost(law) as f32 * self.max / count(law) as f32;
        (self.hp + self.sting).min(top).max(self.hp)
    }
    /// A hit. Returns true when it kills.
    pub fn hit(&mut self, part: Part, damage: f32, law: &VitalsLaw) -> bool {
        let d = safe(damage, 0.0, 1.0e6) * law.k_damage;
        if !self.alive() || d <= 0.0 { return false; }
        self.hp = (self.hp - d).max(0.0);
        (self.since_hit, self.pack_t) = (0.0, 0.0);
        // The larger sting stays, they never add up; a heavy or vital hit ends it.
        self.sting = if part.limb().is_some() && d <= law.light_hp { self.sting.max(d * law.sting_share) } else { 0.0 };
        if let Some(i) = part.limb() { self.limbs[i].hit(d / law.limb_hp); }
        !self.alive()
    }
    pub fn step(&mut self, dt: f32, law: &VitalsLaw) {
        let dt = safe(dt, 0.0, 0.25);
        if !self.alive() { return; }
        self.since_hit = (self.since_hit + dt).min(999.0);
        self.limbs.iter_mut().for_each(|l| l.step(dt, law));
        if self.sting > 0.0 && self.since_hit >= law.sting_wait_s {
            let give = (law.sting_hp_s * dt).min(self.sting).min(self.returns_to(law) - self.hp);
            self.hp += give;
            self.sting = if give > 0.0 { self.sting - give } else { 0.0 };
        }
    }
    /// Call each frame the hand is on a pack; `still` = standing or kneeling in place. True once, when it has worked: use the pack up then.
    pub fn take_pack(&mut self, dt: f32, still: bool, law: &VitalsLaw) -> bool {
        let useful = self.hp < self.max || self.limbs.iter().any(|l| l.wound > 0.0);
        self.pack_t = if self.alive() && still && useful { self.pack_t + safe(dt, 0.0, 0.25) } else { 0.0 };
        if self.pack_t < law.pack_s { return false; }
        *self = Body { max: self.max, hp: self.max, ..Body::default() };
        true
    }
}

/// What the wounds do. Every field is bounded so that 1 hp stays playable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// 1..2, multiplies the aim sway.
    pub sway: f32,
    /// `speed_floor`..1, REPLACES today's `limp_speed`.
    pub speed: f32,
    /// 0..1 per side, for the gait (JOINTS).
    pub limp: [f32; 2],
    /// 0..1 per side, 1 = the arm hangs (JOINTS), also `arm_injury` of `co_combat::stability`.
    pub numb: [f32; 2],
    /// 1..2.5, rate of the drawn breath.
    pub breath: f32,
    /// 0..0.45 s without fire after a hit.
    pub pause_s: f32,
    /// 0..0.4, red at the page edge, never in the middle.
    pub page: f32,
}

/// Cut `limp` (both sides) and the agent's `numb` at this for JOINTS' `Wound`: above it he can neither crouch nor hold a rifle.
pub const POSE_MAX: f32 = 0.35;
pub fn effects(b: &Body, law: &VitalsLaw) -> Effects {
    let s = (b.lost(law).min(count(law) - 1)) as f32 / (count(law) - 1) as f32;
    let bad = b.limbs.map(|l| l.bad(law));
    let slow = law.slow_add * s + law.limp_add * bad[2].max(bad[3]);
    let speed = (1.0 - slow).clamp(law.speed_floor, 1.0);
    let (sway, breath) = (1.0 + law.sway_add * s, 1.0 + law.breath_add * s);
    Effects { sway, speed, limp: [bad[2], bad[3]], numb: [bad[0], bad[1]], breath, pause_s: law.pause_s * s, page: law.page_add * s }
}

// ------------------------------------------------------------------ guards

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    None,
    /// The gun leaves his hands: send wave 6's `Disarmed`.
    Drop,
    /// A pistol goes to the good hand, `CHANGE_S` without fire.
    ChangeHand,
}

/// Limbs of a guard. The gun itself (`co_combat::disarm`) stays wave 6's; this adds what the ARM and LEG do.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GuardLimbs { pub limbs: [Limb; 4], pub left_handed: bool }

pub const CHANGE_S: f32 = 1.2;
/// A limb at or above this is out of use.
pub const USELESS: f32 = 0.6;

impl GuardLimbs {
    fn works(&self, side: Side, law: &VitalsLaw) -> bool { self.limbs[side as usize].bad(law) < USELESS }
    fn gun_side(&self) -> Side { if self.left_handed { Side::L } else { Side::R } }
    /// May he hold this gun now? Ask before `co_ai::disarm::choose` offers him one from the floor.
    pub fn may_hold(&self, long: bool, law: &VitalsLaw) -> bool {
        let (l, r) = (self.works(Side::L, law), self.works(Side::R, law));
        if long { l && r } else { l || r }
    }
    /// `armed`: Some(long gun?) or None = empty hands.
    pub fn hit(&mut self, part: Part, damage: f32, armed: Option<bool>, law: &VitalsLaw) -> Act {
        let d = safe(damage, 0.0, 1.0e6);
        let full = match part { Part::Hand(_) => law.guard_hand_hp, Part::Arm(_) => law.guard_arm_hp, _ => law.limb_hp };
        let Some(i) = part.limb().filter(|_| d > 0.0) else { return Act::None };
        self.limbs[i].hit(d / full);
        match armed {
            Some(long) if !self.may_hold(long, law) => Act::Drop,
            Some(false) if !self.works(self.gun_side(), law) => { self.left_handed ^= true; Act::ChangeHand }
            _ => Act::None,
        }
    }
    pub fn step(&mut self, dt: f32, law: &VitalsLaw) {
        self.limbs.iter_mut().for_each(|l| l.step(safe(dt, 0.0, 0.25), law));
    }
    /// (speed 0.4..1, spread 1..2.5). Speed goes on `MotionExtra::limp`, spread on `co_combat::bot_spread`.
    pub fn effects(&self, law: &VitalsLaw) -> (f32, f32) {
        let b = self.limbs.map(|l| l.bad(law));
        ((1.0 - law.guard_slow * b[2].max(b[3])).max(0.4), 1.0 + 1.5 * b[0].max(b[1]))
    }
}

// ------------------------------------------------------------------ marks

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind { Blood, Tear, Graze, Dust }

/// A trace on one hit capsule: place along it (0..1) and angle round it, so it moves with the limb.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark { pub part: u8, pub u: f32, pub angle: f32, pub kind: MarkKind, pub size: f32, pub age: f32 }

/// Two directions square to the capsule axis. `body` = rotation of the pelvis or chest (-Z ahead, +Y up). The frame is carried from a
/// limb that hangs half forward: it turns over only where a limb points up and back, which no thigh, shin or upper arm reaches.
fn frame(a: Vec3, b: Vec3, body: Quat) -> (Vec3, Vec3, Vec3) {
    let n = (b - a).normalize_or(body * Vec3::NEG_Y);
    let carry = body * Quat::from_rotation_arc(Vec3::new(0.0, -1.0, -1.0).normalize(), (body.inverse() * n).normalize());
    let x = carry * Vec3::X;
    (n, x, n.cross(x))
}

/// World hit -> (u, angle) on the capsule a..b.
pub fn to_local(a: Vec3, b: Vec3, body: Quat, hit: Vec3) -> (f32, f32) {
    let (n, x, y) = frame(a, b, body);
    let (d, len) = (hit - a, (b - a).length().max(1e-4));
    (safe(d.dot(n) / len, 0.0, 1.0), safe(d.dot(y).atan2(d.dot(x)), -std::f32::consts::PI, std::f32::consts::PI))
}

/// (u, angle) -> a point on the skin of the capsule, `r` from its axis.
pub fn to_world(a: Vec3, b: Vec3, body: Quat, r: f32, u: f32, angle: f32) -> Vec3 {
    let (_, x, y) = frame(a, b, body);
    a + (b - a) * u + (x * angle.cos() + y * angle.sin()) * r
}

/// What a hit leaves: (on the skin or through the cloth, on the cloth).
pub fn mark_of(damage: f32, stopped_by_armour: bool, cloth: bool, law: &VitalsLaw) -> (Option<MarkKind>, Option<MarkKind>) {
    if stopped_by_armour {
        return (None, Some(MarkKind::Dust));
    }
    let skin = if safe(damage, 0.0, 1.0e6) < 0.4 * law.light_hp { MarkKind::Graze } else { MarkKind::Blood };
    (Some(skin), cloth.then_some(MarkKind::Tear))
}

impl Mark {
    /// Drawn radius, 0..0.12 m. Blood soaks to twice its first size and stops; nothing shrinks.
    pub fn radius(&self, law: &VitalsLaw) -> f32 {
        let soak = if self.kind == MarkKind::Blood { 1.0 - (-self.age / law.mark_soak_s).exp() } else { 0.0 };
        law.mark_m * self.size * (1.0 + soak)
    }
}

pub const MAX_MARKS: usize = 12;

/// The marks of one body, for the whole mission. Full: the new one takes the place of the smallest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkBook { pub marks: Vec<Mark>, pub dressed: bool }

impl MarkBook {
    pub fn add(&mut self, mut m: Mark) {
        (m.size, m.age, m.u, m.angle) = (safe(m.size, 0.3, 1.0), 0.0, safe(m.u, 0.0, 1.0), safe(m.angle, -7.0, 7.0));
        self.dressed = false;
        if self.marks.len() < MAX_MARKS {
            return self.marks.push(m);
        }
        if let Some(least) = self.marks.iter_mut().min_by(|a, b| a.size.total_cmp(&b.size)).filter(|l| l.size <= m.size) {
            *least = m;
        }
    }
    pub fn step(&mut self, dt: f32) {
        // A pack puts a bandage on: the soaking stops, the marks stay.
        let dt = if self.dressed { 0.0 } else { safe(dt, 0.0, 0.25) };
        self.marks.iter_mut().for_each(|m| m.age = (m.age + dt).min(9999.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};
    use Side::*;

    fn wait(b: &mut Body, s: f32, law: &VitalsLaw) { (0..(s * 20.0) as usize).for_each(|_| b.step(0.05, law)); }
    /// Cheap repeatable noise 0..1.
    fn dice(seed: &mut u32) -> f32 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (*seed >> 8) as f32 / 16777216.0
    }

    #[test]
    fn nothing_but_a_pack_gives_a_segment_back() {
        assert!(audit(&VitalsLaw::default().list()).is_empty(), "{:?}", audit(&VitalsLaw::default().list()));
        sweep::<VitalsLaw>(|law, who| {
            let mut seed = 7;
            for _ in 0..20 {
                let (mut b, mut dealt, mut back) = (Body::default(), 0.0, 0.0);
                while b.alive() && dealt < 400.0 {
                    let before = b.hp;
                    b.hit(Part::ALL[(dice(&mut seed) * 12.0) as usize], 0.5 + 24.0 * dice(&mut seed), law);
                    dealt += before - b.hp;
                    let (lost, low, stung) = (b.lost(law), b.hp, b.sting);
                    wait(&mut b, 45.0 * dice(&mut seed), law);
                    assert!(b.lost(law) == lost, "{who}: segment came back, {low} -> {}", b.hp);
                    assert!(b.hp >= low && b.hp <= low + stung + 0.01 && b.hp.is_finite(), "{who}: {low} + {stung} -> {}", b.hp);
                    back += b.hp - low;
                }
                assert!(back <= law.sting_share * dealt + 0.01, "{who}: {back} of {dealt}");
            }
        });
    }

    #[test]
    fn gut_never_and_it_ends_an_open_sting() {
        let law = VitalsLaw::default();
        for p in [Part::Head, Part::Neck, Part::Torso, Part::Gut] {
            let mut b = Body::default();
            b.hit(Part::Arm(L), 10.0, &law);
            assert!(b.returns_to(&law) > b.hp);
            b.hit(p, 3.0, &law);
            wait(&mut b, 120.0, &law);
            assert_eq!(b.hp, 87.0, "{p:?}");
        }
        let mut b = Body::default();
        b.hit(Part::Leg(R), 9.5, &law);
        b.hit(Part::Arm(R), 0.5, &law);
        wait(&mut b, 5.0, &law);
        assert_eq!(b.hp, 90.0, "it waits first");
        wait(&mut b, 60.0, &law);
        assert!((b.hp - 93.8).abs() < 1e-3, "40 % of the larger one: {}", b.hp);
    }

    #[test]
    fn a_pack_is_full_and_an_interrupted_one_is_nothing() {
        let law = VitalsLaw::default();
        let mut b = Body::default();
        assert!(!(0..200).any(|_| b.take_pack(0.05, true, &law)), "not wasted on a healthy man");
        b.hit(Part::Gut, 80.0, &law);
        b.hit(Part::Leg(L), 10.0, &law);
        (0..60).for_each(|_| assert!(!b.take_pack(0.05, true, &law)));
        b.hit(Part::Torso, 1.0, &law);
        assert!(b.pack_t == 0.0 && b.hp == 9.0);
        assert!((0..80).any(|_| b.take_pack(0.05, true, &law)));
        assert_eq!((b.hp, effects(&b, &law)), (100.0, effects(&Body::default(), &law)));
    }

    #[test]
    fn one_hp_is_playable_at_every_bound() {
        sweep::<VitalsLaw>(|law, who| {
            let one = Body { hp: 1.0, limbs: [Limb { shock: 1.0, wound: 1.0 }; 4], ..Body::default() };
            let e = effects(&one, law);
            // 6.8 m/s sprint must still beat a guard's 4.2 m/s run.
            assert!(e.speed * 6.8 > 4.2, "{who}: {}", e.speed);
            assert!((1.0..=2.0).contains(&e.sway) && (1.0..=2.5).contains(&e.breath) && (0.0..=0.45).contains(&e.pause_s) && (0.0..=0.4).contains(&e.page), "{who}: {e:?}");
            let mut last = effects(&Body::default(), law);
            assert_eq!((last.sway, last.speed, last.page), (1.0, 1.0, 0.0), "a whole man feels nothing");
            for hp in (1..100).rev() {
                let e = effects(&Body { hp: hp as f32, ..Body::default() }, law);
                assert!(e.sway >= last.sway && e.speed <= last.speed && e.page >= last.page, "{who} at {hp}");
                last = e;
            }
            let (f, n) = segment_fill(61.0, 100.0, law);
            assert!((f.iter().sum::<f32>() / n as f32 - 0.61).abs() < 1e-4, "{who}");
        });
        let mut b = Body::default();
        b.hit(Part::Gut, f32::NAN, &VitalsLaw::default());
        b.step(f32::NAN, &VitalsLaw::default());
        assert!(b.hp == 100.0 && shown_hp(0.2) == 1 && segments_lost(f32::NAN, 100.0, &VitalsLaw::default()) == 5);
    }

    #[test]
    fn a_numb_arm_drops_the_rifle_and_a_pistol_changes_hand() {
        let law = VitalsLaw::default();
        let mut g = GuardLimbs::default();
        assert_eq!(g.hit(Part::Leg(L), 30.0, Some(true), &law), Act::None);
        assert!(g.effects(&law).0 < 0.7, "he limps");
        assert_eq!(g.hit(Part::Arm(L), 19.0, Some(true), &law), Act::Drop, "9 mm in the arm");
        assert!(!g.may_hold(true, &law) && g.may_hold(false, &law));
        assert_eq!(g.hit(Part::Hand(R), 13.0, Some(false), &law), Act::Drop, "no good hand is left");
        let mut p = GuardLimbs::default();
        assert_eq!(p.hit(Part::Arm(R), 19.0, Some(false), &law), Act::ChangeHand);
        assert!(p.left_handed && p.hit(Part::Arm(R), 19.0, Some(false), &law) == Act::None);
        (0..200).for_each(|_| p.step(0.05, &law));
        assert!(p.may_hold(true, &law) && p.effects(&law).1 > 1.0, "feeling returns, the aim stays worse");
        sweep::<VitalsLaw>(|law, who| {
            let (v, s) = GuardLimbs { limbs: [Limb { shock: 1.0, wound: 1.0 }; 4], left_handed: false }.effects(law);
            assert!((0.4..=1.0).contains(&v) && (1.0..=2.5).contains(&s), "{who}");
        });
    }

    #[test]
    fn a_mark_stays_where_the_round_went_in() {
        let (a, r) = (Vec3::new(0.1, 0.9, 0.0), 0.07);
        for turn in 0..12 {
            let body = Quat::from_euler(glam::EulerRot::YXZ, turn as f32, turn as f32 * 0.13, 0.2);
            // `up` 0 hanging .. 130 deg past the horizontal, `out` = to the side. Thigh, shin and upper arm.
            let limb = |up: f32, out: f32| a + body * (Quat::from_rotation_z(out) * Vec3::new(0.0, -up.to_radians().cos(), -up.to_radians().sin())) * 0.42;
            for (k, out) in [0.0f32, 0.4, 0.8, -0.3].into_iter().enumerate() {
                let (u, w) = to_local(a, limb(0.0, out), body, a + body * Vec3::new(0.02 * k as f32, -0.2, -r));
                for up in -60..130 {
                    let (p, q) = (limb(up as f32, out), limb(up as f32 + 1.0, out));
                    let (p1, q1) = (to_world(a, p, body, r, u, w), to_world(a, q, body, r, u, w));
                    assert!(p1.distance(q1) < 0.012, "{turn} {out} at {up}: jumps {}", p1.distance(q1));
                    let (u2, w2) = to_local(a, p, body, p1);
                    assert!((u - u2).abs() < 1e-3 && (w - w2).sin().abs() < 1e-3, "{u} {w} -> {u2} {w2}");
                }
            }
        }
        let law = VitalsLaw::default();
        let mut book = MarkBook::default();
        (0..40).for_each(|i| book.add(Mark { part: 3, u: 0.5, angle: 0.0, kind: MarkKind::Blood, size: i as f32 / 40.0, age: 0.0 }));
        assert!(book.marks.len() == MAX_MARKS && book.marks.iter().all(|m| m.size > 0.65), "the big ones stay");
        let r0 = book.marks[0].radius(&law);
        (0..9999).for_each(|_| book.step(0.25));
        assert!(book.marks.len() == MAX_MARKS && book.marks[0].radius(&law) > r0);
        sweep::<VitalsLaw>(|law, who| assert!((0.0..=0.121).contains(&book.marks[0].radius(law)), "{who}"));
        assert_eq!(mark_of(20.0, true, true, &law), (None, Some(MarkKind::Dust)));
        assert_eq!(mark_of(3.0, false, true, &law), (Some(MarkKind::Graze), Some(MarkKind::Tear)));
        book.add(Mark { part: 3, u: f32::NAN, angle: f32::NAN, kind: MarkKind::Blood, size: 1.0, age: 0.0 });
        assert!(book.marks.iter().all(|m| m.angle.is_finite() && m.u.is_finite()));
    }
}
