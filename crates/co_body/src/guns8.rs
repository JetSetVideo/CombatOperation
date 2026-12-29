//! Wave 8, lane GUNS. G1 (weapon models) and F3 (seeded, bounded variation).
//!
//! `gun_spec` stays the contract: length, grip, fore-grip, muzzle, stock line. MOTION's fit tests, the disarm boxes and the
//! muzzle flash read it. `model(&spec, &look, lod)` builds the gun that is DRAWN around those points: side outlines cut from
//! plates, turned barrels, a trigger guard with a real hole, moving parts as separate named meshes. One material: every colour
//! sits in the vertices, so a gun is one draw plus one per moving part, and one draw in all when it is far away.
//!
//! Space as in `gear`: origin = butt on the bore, -Z = muzzle, +Y = sights, +X = right side. All builders below take
//! `(s, y)`: `s` = metres from the butt along the bore.
use crate::gear::{GunFamily, GunSpec, PartTag, SUPPRESSOR_PISTOL_D};
use co_mesh::{loft, slab, sweep, Caps, PMesh, Ring, ALL_TAGS, CREASE, TAG_BEVEL, TAG_CAP1};
use glam::{Mat3, Quat, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

pub type Rgb = [u8; 3];

/// Lighter than real blued steel: under heavy ink the old value swallowed every line inside a receiver.
pub const STEEL: Rgb = [80, 86, 102];
pub const STEEL_DARK: Rgb = [46, 49, 58];
pub const BRIGHT: Rgb = [184, 184, 173];
pub const POLYMER: Rgb = [56, 58, 66];
pub const HOLE: Rgb = [10, 10, 12];
pub const BRASS: Rgb = [196, 148, 62];
pub const OLIVE: Rgb = [104, 116, 64];
pub const WALNUT: Rgb = [84, 46, 28];
pub const BEECH: Rgb = [190, 128, 66];

/// Most triangles of a gun in the hands, and of one carried far away.
pub const MAX_TRIS: usize = 2500;
pub const MAX_TRIS_FAR: usize = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lod {
    /// In somebody's hands, near.
    Near,
    /// Carried by a man further away than `FAR_FROM_M`: no chamfers, no small parts, everything in one mesh.
    Far,
}
/// Metres from the lens at which a guard's gun becomes `Lod::Far`: a 4 mm part is under 1 px there.
pub const FAR_FROM_M: f32 = 14.0;

/// Parts that move on their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Moving {
    /// Pistol slide, or the bolt of an automatic as seen through its port.
    Slide,
    Hammer,
    Magazine,
    Safety,
    /// Turn-bolt: lifts, then slides back.
    BoltHandle,
    Pump,
    /// Revolver drum: turns by one chamber per shot, swings out on a reload.
    Cylinder,
    /// Break action: barrel and fore-end drop around the hinge pin.
    Break,
    /// Dust cover over the ejection port: falls open with the first shot.
    Cover,
}

/// Way of a moving part, from t = 0 (at rest) to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Travel {
    pub shift: Vec3,
    pub pivot: Vec3,
    pub axis: Vec3,
    /// Radians at t = 1.
    pub angle: f32,
    /// Share of the way in which it only turns; the shift takes the rest. 0 = both together.
    pub turn_first: f32,
}

impl Travel {
    const NONE: Travel = Travel { shift: Vec3::ZERO, pivot: Vec3::ZERO, axis: Vec3::X, angle: 0.0, turn_first: 0.0 };
    fn back(m: f32) -> Self {
        Travel { shift: Vec3::new(0.0, 0.0, m), ..Self::NONE }
    }
    fn turn(pivot: Vec3, axis: Vec3, angle: f32) -> Self {
        Travel { pivot, axis, angle, ..Self::NONE }
    }
    /// (translation, rotation) of the part's node, weapon-local. Any `t`, also NaN, stays inside the way.
    pub fn at(&self, t: f32) -> (Vec3, Quat) {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let (turn, slide) = if self.turn_first > 0.0 { ((t / self.turn_first).min(1.0), ((t - self.turn_first) / (1.0 - self.turn_first)).max(0.0)) } else { (t, t) };
        let q = Quat::from_axis_angle(self.axis, self.angle * turn);
        (self.pivot - q * self.pivot + self.shift * slide, q)
    }
}

#[derive(Clone, Debug)]
pub struct Part8 {
    pub moving: Moving,
    pub travel: Travel,
    /// Weapon-local at t = 0.
    pub mesh: PMesh,
}

#[derive(Clone, Debug)]
pub struct Gun8 {
    /// Everything that never moves.
    pub base: PMesh,
    pub parts: Vec<Part8>,
    /// Hot steel, 2.5 mm proud of the barrel: the glow sleeve.
    pub glow: PMesh,
}

impl Gun8 {
    pub fn tris(&self) -> usize {
        self.base.triangles().len() + self.parts.iter().map(|p| p.mesh.triangles().len()).sum::<usize>()
    }
    pub fn part(&self, m: Moving) -> Option<&Part8> {
        self.parts.iter().find(|p| p.moving == m)
    }
    /// One mesh, all parts at rest.
    pub fn whole(&self) -> PMesh {
        let mut m = self.base.clone();
        self.parts.iter().for_each(|p| join(&mut m, p.mesh.clone()));
        m
    }
}

fn join(m: &mut PMesh, other: PMesh) {
    m.append(other);
}

// --- what the parts do ---------------------------------------------------------------------------------------------

/// How a gun works, as far as the eye can tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action8 {
    /// The shot itself works the slide or bolt.
    SelfLoading,
    /// The hand works pump or bolt after the shot.
    Manual,
    Revolver,
}

pub fn action_of(f: GunFamily) -> Action8 {
    match f {
        GunFamily::Revolver | GunFamily::DoubleShotgun => Action8::Revolver,
        GunFamily::PumpShotgun | GunFamily::BoltSniper => Action8::Manual,
        _ => Action8::SelfLoading,
    }
}

/// What the parts need to know each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorkIn {
    pub dt: f32,
    pub shot: bool,
    /// Last round gone: a pistol's slide stays back.
    pub empty: bool,
    /// Seconds from shot to shot.
    pub cycle_s: f32,
    /// MOTION's reload: 0..1 action open, 0..1 slide, bolt or pump pulled back.
    pub open01: f32,
    pub rack01: f32,
    pub aiming: bool,
}

/// State of the moving parts of one gun. `t(part)` is always 0..1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Work {
    since: f32,
    /// The bolt of a self-loader as drawn, and whether the last frame had a shot too.
    own: f32,
    shot: bool,
    fired: bool,
    cover: f32,
    safe: f32,
    now: WorkIn,
}

impl Default for Work {
    fn default() -> Self {
        let now = WorkIn { dt: 0.0, shot: false, empty: false, cycle_s: 0.1, open01: 0.0, rack01: 0.0, aiming: false };
        Work { since: 99.0, own: 0.0, shot: false, fired: false, cover: 0.0, safe: 0.0, now }
    }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Back in the first third, home in the rest.
fn stroke(t: f32, len: f32) -> f32 {
    let x = t / len.max(1e-3);
    if !(0.0..1.0).contains(&x) {
        0.0
    } else if x < 0.33 {
        ease(x / 0.33)
    } else {
        ease((1.0 - x) / 0.67)
    }
}

/// Seconds since the last shot, one frame on. The shot fell somewhere inside the frame: in its middle, as far as we know.
/// MOTION runs the same clock for the hand (`co_motion::cycle`), so hand and pump cannot part.
pub fn clock(since: f32, shot: bool, dt: f32) -> f32 {
    let dt = if dt.is_finite() { dt.clamp(0.0, 0.25) } else { 0.0 };
    if shot { (0.5 * dt).min(0.025) } else { (since + dt).min(99.0) }
}

/// The stroke by hand, in shares of the cycle: a beat to recover, then back and home before the next shot.
pub const HAND_FROM: f32 = 0.24;
pub const HAND_LEN: f32 = 0.62;

/// Pump or turn-bolt worked by hand: 0 home, 1 back.
pub fn hand_stroke(since: f32, cycle_s: f32) -> f32 {
    stroke(since - cycle_s * HAND_FROM, cycle_s * HAND_LEN)
}

/// The part a hand has to work after each shot: where the hand takes it (weapon-local, at rest) and its way.
pub fn hand_part(spec: &GunSpec) -> Option<(Moving, Vec3, Travel)> {
    if action_of(spec.family) != Action8::Manual {
        return None;
    }
    let g = model(spec, &Look::plain(1965), Lod::Far);
    let g = if g.parts.is_empty() { model(spec, &Look::plain(1965), Lod::Near) } else { g };
    g.parts.iter().find_map(|p| match p.moving {
        Moving::Pump => Some((p.moving, spec.foregrip_point(), p.travel)),
        // The knob is the end of the handle that stands furthest out.
        Moving::BoltHandle => {
            let out = p.mesh.bounds().1.x;
            let far: Vec<Vec3> = p.mesh.pos.iter().copied().filter(|v| v.x > out - 0.012).collect();
            Some((p.moving, far.iter().sum::<Vec3>() / far.len().max(1) as f32, p.travel))
        }
        _ => None,
    })
}

impl Work {
    pub fn step(&mut self, i: WorkIn) {
        let c = |v: f32| if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.0 };
        let dt = if i.dt.is_finite() { i.dt.clamp(0.0, 0.25) } else { 0.0 };
        self.since = clock(self.since, i.shot, dt);
        self.fired |= i.shot;
        self.cover = (self.cover + if self.fired { dt * 14.0 } else { 0.0 }).min(1.0);
        let safe = !i.aiming && self.since > 6.0;
        self.safe = (self.safe + if safe { dt * 6.0 } else { -dt * 20.0 }).clamp(0.0, 1.0);
        let cycle_s = if i.cycle_s.is_finite() { i.cycle_s.clamp(0.04, 3.0) } else { 0.1 };
        // Real slides are back in 10 ms. Drawn over 0.11 s, shorter than one shot of the fastest gun, so it can be seen.
        let len = (cycle_s * 0.92).min(0.11);
        // A shot in every frame: back in one picture, all but home in the next, or it would seem to stand still.
        self.own = if i.shot && self.shot && self.own > 0.5 { 0.1 } else if i.shot { stroke(self.since.min(len / 3.0), len) } else { stroke(self.since, len) };
        self.shot = i.shot;
        self.now = WorkIn { dt, open01: c(i.open01), rack01: c(i.rack01), cycle_s, ..i };
    }
    pub fn t(&self, m: Moving, a: Action8) -> f32 {
        let n = &self.now;
        let (own, hand) = (self.own, hand_stroke(self.since, n.cycle_s));
        match (m, a) {
            (Moving::Slide | Moving::Pump | Moving::BoltHandle, Action8::Manual) => hand.max(n.rack01).max(if m == Moving::Pump { 0.0 } else { n.open01 }),
            (Moving::Slide, _) => own.max(n.rack01).max(if n.empty { 0.92 } else { 0.0 }),
            (Moving::Hammer, Action8::Revolver) => stroke(self.since, 0.16),
            (Moving::Hammer, _) if self.fired => own.max(0.85),
            (Moving::Hammer, _) => own.max(n.rack01),
            // One chamber per shot; the drum looks the same at 0 and 1, so it can start again.
            (Moving::Cylinder, _) if self.since < 0.12 => ease(self.since / 0.12),
            (Moving::Break, _) => ease(n.open01),
            (Moving::Cover, _) => ease(self.cover),
            (Moving::Safety, _) => ease(self.safe),
            _ => 0.0,
        }
    }
    /// The revolver's drum swings out to the left on a reload.
    pub fn swing(&self) -> Vec3 {
        Vec3::new(-0.034, -0.014, 0.0) * ease(self.now.open01)
    }
}

// --- seeded variation (F3) ----------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SightKind {
    /// Bare steel post.
    Iron,
    /// Post with a white dot or line, from 1972.
    Dotted,
    /// Tube red dot, 1990 to 2000 (rail guns only).
    Tube,
    /// Square window sight, from 2000 (rail guns only).
    Window,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tape {
    None,
    Stock,
    Magazine,
}

/// What makes two guns of one family different. Every field is bounded; none of them touches a grip, a muzzle or the butt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub wood: Rgb,
    /// 0 = from the armoury .. 1 = twenty years in the field. Share and brightness of rubbed edges.
    pub wear: f32,
    pub sling: bool,
    pub tape: Tape,
    pub tape_rgb: Rgb,
    pub sight: SightKind,
    pub seed: u32,
}

/// Looks of one family that are built per level.
pub const LOOKS: u32 = 5;

fn hash(mut x: u32) -> u32 {
    x = (x ^ 61) ^ (x >> 16);
    x = x.wrapping_mul(9);
    x ^= x >> 4;
    x = x.wrapping_mul(0x27d4_eb2d);
    x ^ (x >> 15)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * t.clamp(0.0, 1.0)).round() as u8)
}

impl Look {
    /// The clean gun of the agent and of the picture book.
    pub fn plain(year: u16) -> Self {
        Look { wood: mix(WALNUT, BEECH, 0.45), wear: 0.35, sling: false, tape: Tape::None, tape_rgb: [70, 62, 44], sight: Self::sight(0, year), seed: 0 }
    }
    fn sight(h: u32, year: u16) -> SightKind {
        match year {
            0..=1971 => SightKind::Iron,
            1972..=1989 => if h % 3 == 0 { SightKind::Iron } else { SightKind::Dotted },
            1990..=1999 => SightKind::Tube,
            _ => if h % 3 == 0 { SightKind::Tube } else { SightKind::Window },
        }
    }
    /// Same seed and year = same gun. Seeds that follow each other never share wood tone, sling and tape at once.
    pub fn new(seed: u32, year: u16) -> Self {
        let h = hash(seed.wrapping_add(17));
        let r = |k: u32| (hash(h.wrapping_add(k * 7919)) & 0xffff) as f32 / 65535.0;
        // Five steps from dark to light, taken two at a time: neighbours are at least two steps apart (or a full three).
        let step = (seed.wrapping_mul(2)) % 5;
        Look {
            wood: mix(WALNUT, BEECH, (step as f32 + 0.6 * r(1)) / 4.6),
            wear: 0.15 + 0.85 * r(2),
            sling: seed % 2 == 0,
            tape: [Tape::None, Tape::Magazine, Tape::None, Tape::Stock, Tape::None][(seed % 5) as usize],
            tape_rgb: [[70, 62, 44], [150, 132, 92], [44, 46, 44]][(h >> 5) as usize % 3],
            sight: Self::sight(h >> 9, year),
            seed,
        }
    }
    /// Look number of an actor. Neighbouring ids get neighbouring numbers, so men of one patrol differ.
    pub fn of_actor(id: u32) -> u32 {
        id % LOOKS
    }
}

// --- builders -----------------------------------------------------------------------------------------------------

type P = [f32; 2];

fn at(x: f32, s: f32, y: f32) -> Vec3 {
    Vec3::new(x, y, -s)
}

struct G {
    out: Gun8,
    look: Look,
    lod: Lod,
    /// Where new pieces go: the base, or the moving part opened last.
    open: bool,
    n: u32,
}

impl G {
    fn near(&self) -> bool {
        self.lod == Lod::Near
    }
    fn put(&mut self, mut m: PMesh, rgb: Rgb) {
        self.n += 1;
        let all = m.all();
        // Keep what a builder painted itself.
        let own: Vec<u32> = all.0.into_iter().filter(|f| m.faces[*f as usize].rgb == [190; 3]).collect();
        m.paint(&co_mesh::Sel(own), rgb);
        // Rubbed edges: single chamfers go bright, more of them on an older gun.
        let metal = rgb == STEEL || rgb == POLYMER;
        if metal && self.near() {
            let (n, seed, wear) = (self.n, self.look.seed, self.look.wear);
            for (i, f) in m.faces.iter_mut().enumerate() {
                let r = (hash(seed ^ (n * 977 + i as u32 / 2)) & 1023) as f32 / 1023.0;
                if f.tag == TAG_BEVEL && r < wear * 0.8 {
                    f.rgb = mix(rgb, BRIGHT, if rgb == STEEL { 0.25 + 0.5 * wear } else { 0.2 });
                }
            }
        }
        let to = if self.open { &mut self.out.parts.last_mut().expect("an open part").mesh } else { &mut self.out.base };
        join(to, m);
    }
    /// Pieces put until `fixed()` move together.
    fn moving(&mut self, moving: Moving, travel: Travel) {
        self.out.parts.push(Part8 { moving, travel, mesh: PMesh::default() });
        self.open = true;
    }
    fn fixed(&mut self) {
        self.open = false;
    }

    /// Side outline `prof`, `x0..x1` wide, edges cut by `c`.
    fn plate(&mut self, prof: &[P], x0: f32, x1: f32, c: f32, rgb: Rgb) {
        let c = if self.near() { c } else { 0.0 };
        self.put(plate(prof, x0, x1, c), rgb);
    }
    /// Same, centred, `w` wide.
    fn body(&mut self, prof: &[P], w: f32, c: f32, rgb: Rgb) {
        self.plate(prof, -w * 0.5, w * 0.5, c, rgb);
    }
    /// Turned part along the bore: rows of (s, radius).
    fn turned(&mut self, x: f32, y: f32, rows: &[P], rgb: Rgb) {
        let seg = if self.near() { 12 } else { 6 };
        self.put(turned(x, y, rows, seg), rgb);
    }
    /// Turned part with a dark mouth at its front end.
    fn tube(&mut self, x: f32, y: f32, rows: &[P], bore: f32, rgb: Rgb) {
        let (e, seg) = (rows[rows.len() - 1][0], if self.near() { 12 } else { 6 });
        if !self.near() {
            return self.turned(x, y, rows, rgb);
        }
        let mut v = rows.to_vec();
        v.extend([[e, bore], [e - 0.012, bore]]);
        let mut m = turned(x, y, &v, seg);
        let k = m.select(|c, n, tag| (tag == TAG_CAP1 || n.z > -0.5) && Vec2::new(c.x - x, c.y - y).length() < bore * 0.99 && -c.z > e - 0.0125);
        m.paint(&k, HOLE);
        self.put(m, rgb);
    }
    /// The barrel: glows when hot.
    fn barrel(&mut self, x: f32, y: f32, rows: &[P], bore: f32, rgb: Rgb) {
        self.tube(x, y, rows, bore, rgb);
        let fat: Vec<P> = rows.iter().map(|r| [r[0], r[1] + 0.0025]).collect();
        join(&mut self.out.glow, turned(x, y, &fat, 10));
    }
    /// Box with cut edges: middle (x, s, y), size (x, s, y).
    fn block(&mut self, c: [f32; 3], size: [f32; 3], cut: f32, rgb: Rgb) {
        let mut m = slab(Vec3::new(size[0], size[2], size[1]), [0; 3]);
        if self.near() && cut > 0.0 {
            m.bevel(ALL_TAGS, cut, 1);
            m.soften(CREASE);
        }
        self.put(m.moved(at(c[0], c[1], c[2])), rgb);
    }
    /// Disc with its axis across the gun.
    fn disc(&mut self, s: f32, y: f32, r: f32, x0: f32, x1: f32, c: f32, rgb: Rgb) {
        let n = if self.near() { 14 } else { 8 };
        let p: Vec<P> = (0..n).map(|i| i as f32 / n as f32 * TAU).map(|a| [s + r * a.cos(), y + r * a.sin()]).collect();
        self.plate(&p, x0, x1, c, rgb);
    }
    fn ball(&mut self, c: Vec3, half: Vec3, rgb: Rgb) {
        let (seg, rings) = if self.near() { (10, 6) } else { (6, 4) };
        self.put(co_mesh::ellipsoid(c, half, seg, rings), rgb);
    }
    /// Bent strip of constant thickness: trigger guards, hooks, swivels, slings. Its opening is a real one.
    fn strip(&mut self, path: &[P], thick: f32, w: f32, rgb: Rgb) {
        self.plate(&ribbon(path, thick), -w * 0.5, w * 0.5, 0.0, rgb);
    }
    /// Trigger guard between two points of the underside, `drop` deep, and the trigger in it.
    fn guard(&mut self, s0: f32, s1: f32, y: f32, drop: f32, rgb: Rgb) {
        // A third deeper than life: ink takes 1-2 px off each side, and a real 25 mm opening closes at play distance.
        let d = drop * 1.35;
        let path = if self.near() {
            vec![[s0, y + 0.004], [s0 + 0.001, y - d * 0.72], [s0 + 0.009, y - d], [s1 - 0.016, y - d], [s1 - 0.004, y - d * 0.62], [s1, y + 0.004]]
        } else {
            vec![[s0, y + 0.004], [s0 + 0.004, y - d], [s1 - 0.010, y - d], [s1, y + 0.004]]
        };
        self.strip(&path, 0.0045, 0.011, rgb);
        let t = s0 + (s1 - s0) * 0.48;
        self.strip(&[[t + 0.003, y + 0.004], [t - 0.001, y - d * 0.28], [t + 0.004, y - d * 0.52]], 0.0045, 0.007, BRIGHT);
    }
    /// Pistol grip around the hand's place in `spec`: `top` below the bore, `len` long, `rake` back, `d` deep, `w` wide.
    #[allow(clippy::too_many_arguments)]
    fn grip(&mut self, s: f32, top: f32, len: f32, rake: f32, d: f32, w: f32, swell: f32, rgb: Rgb) {
        let q = |t: f32, f: f32| -> P { [s - t * rake.sin() + f * rake.cos(), top - t * rake.cos() - f * rake.sin()] };
        let h = d * 0.5;
        let prof = if self.near() {
            vec![q(-0.012, -h), q(len * 0.12, -h * 0.86), q(len * 0.45, -h * (1.0 + swell)), q(len * 0.92, -h * 1.02), q(len, -h * 0.85), q(len, h * 0.95), q(len * 0.93, h * 1.08), q(len * 0.60, h * 0.90), q(len * 0.30, h * 1.0), q(-0.012, h * 0.92)]
        } else {
            vec![q(-0.012, -h), q(len, -h), q(len, h), q(-0.012, h)]
        };
        self.body(&prof, w, w * 0.2, rgb);
    }
    /// Straight or curved box magazine. `curve` as in `gear::mag`: bottom towards the muzzle.
    #[allow(clippy::too_many_arguments)]
    fn magazine(&mut self, s: f32, top: f32, len: f32, d: f32, w: f32, curve: f32, tape: bool, rgb: Rgb) {
        let n = if curve < 0.2 { 1 } else if self.near() { 5 } else { 3 };
        let (mut p, mut front, mut back) = ([s, top + 0.012], vec![], vec![]);
        for i in 0..=n {
            let a = if n == 1 { curve } else { curve * (0.25 + 1.35 * i as f32 / n as f32) };
            let (sn, cs) = a.sin_cos();
            let h = d * 0.5 * (1.0 - 0.10 * i as f32 / n as f32);
            front.push([p[0] + h * cs, p[1] + h * sn]);
            back.push([p[0] - h * cs, p[1] - h * sn]);
            let seg = if i == 0 { len / n as f32 + 0.012 / n as f32 } else { len / n as f32 };
            p = [p[0] + seg * sn, p[1] - seg * cs];
        }
        let foot = [front[n], back[n]];
        front.extend(back.into_iter().rev());
        self.moving(Moving::Magazine, Travel { shift: Vec3::new(0.0, -0.14, -0.14 * curve.sin()), ..Travel::NONE });
        self.body(&front, w, 0.004, rgb);
        // Floor plate, and one pressed rib that runs down the side.
        let (f, b) = (foot[0], foot[1]);
        let dir = Vec2::new(f[0] - b[0], f[1] - b[1]).normalize_or(Vec2::X);
        let down = Vec2::new(dir.y, -dir.x) * 0.009;
        self.body(&[[b[0] - dir.x * 0.003, b[1] - dir.y * 0.003], [f[0] + dir.x * 0.004, f[1] + dir.y * 0.004], [f[0] + dir.x * 0.004 + down.x, f[1] + dir.y * 0.004 + down.y], [b[0] - dir.x * 0.003 + down.x, b[1] - dir.y * 0.003 + down.y]], w + 0.004, 0.0, mix(rgb, HOLE, 0.3));
        if tape {
            let k = 0.45;
            let along = |a: P, b: P, t: f32| -> P { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t] };
            let m = front.len();
            let (i, j) = if n == 1 { (0, m - 1) } else { (n / 2, m - 1 - n / 2) };
            let (f0, f1, b0, b1) = (front[i], front[i + 1], front[j], front[j - 1]);
            let (t0, t1) = if n == 1 { (k, k + 0.24) } else { (0.0, 1.0) };
            let c = self.look.tape_rgb;
            self.body(&[along(b0, b1, t0), along(f0, f1, t0), along(f0, f1, t1), along(b0, b1, t1)], w + 0.006, 0.0, c);
        }
        self.fixed();
    }
    /// Two swivels and a slack strap under the gun, on its left side.
    fn sling(&mut self, rear: P, front: P, sag: f32) {
        if !self.look.sling {
            return;
        }
        let n = if self.near() { 8 } else { 4 };
        let path: Vec<P> = (0..=n).map(|i| i as f32 / n as f32).map(|t| [rear[0] + (front[0] - rear[0]) * t, rear[1] + (front[1] - rear[1]) * t - sag * 4.0 * t * (1.0 - t)]).collect();
        self.plate(&ribbon(&path, 0.006), -0.034, -0.008, 0.0, [96, 84, 56]);
    }
    /// Front or rear post on height `y`, with a white dot from 1972.
    fn post(&mut self, s: f32, y: f32, h: f32, d: f32) {
        self.body(&[[s - d * 0.8, y - 0.004], [s + d * 0.8, y - 0.004], [s + d * 0.25, y + h], [s - d * 0.4, y + h]], 0.007, 0.0, STEEL);
        if self.look.sight == SightKind::Dotted && self.near() {
            self.block([0.0, s - d * 0.55, y + h * 0.75], [0.005, 0.003, 0.005], 0.0, [232, 230, 214]);
        }
    }
    /// Ejection port on the right side at `x`: a dark mouth. The bolt in it is a part of its own.
    fn port(&mut self, x: f32, s0: f32, s1: f32, y: f32, h: f32) {
        self.plate(&[[s0, y - h * 0.5], [s1, y - h * 0.5], [s1, y + h * 0.5], [s0, y + h * 0.5]], x - 0.004, x + 0.001, 0.0, HOLE);
    }
    /// Bolt seen in the port, with a charging handle that sticks out to the right.
    fn bolt(&mut self, x: f32, s0: f32, s1: f32, y: f32, h: f32, way: f32, handle: f32) {
        self.moving(Moving::Slide, Travel::back(way));
        self.plate(&[[s0, y - h * 0.32], [s1, y - h * 0.32], [s1, y + h * 0.32], [s0, y + h * 0.32]], x - 0.003, x + 0.003, 0.0, BRIGHT);
        if handle > 0.0 {
            self.plate(&[[s1 - 0.012, y - 0.005], [s1 + 0.001, y - 0.005], [s1 + 0.001, y + 0.005], [s1 - 0.012, y + 0.005]], x, x + handle, 0.0, BRIGHT);
        }
        self.fixed();
    }
    /// Cloth tape around the stock's wrist: `prof` = that stretch of the stock, already a little bigger.
    fn stock_tape(&mut self, prof: &[P], w: f32) {
        if self.look.tape == Tape::Stock {
            let c = self.look.tape_rgb;
            self.body(prof, w, 0.0, c);
        }
    }
}

/// Polygon offset inwards by `c` (counter-clockwise in (y, s)).
fn inset(p: &[Vec2], c: f32) -> Vec<Vec2> {
    let n = p.len();
    (0..n).map(|i| {
        let (a, b) = ((p[i] - p[(i + n - 1) % n]).normalize_or_zero(), (p[(i + 1) % n] - p[i]).normalize_or_zero());
        let (na, nb) = (Vec2::new(-a.y, a.x), Vec2::new(-b.y, b.x));
        p[i] + (na + nb) * (c / (1.0 + na.dot(nb)).max(0.45))
    }).collect()
}

/// Plate with its edges cut by `c`. Where the outline is too fine for that, the cut gets shallower until no face folds.
fn plate(prof: &[P], x0: f32, x1: f32, c: f32) -> PMesh {
    let mut c = c;
    loop {
        let m = plate_cut(prof, x0, x1, c);
        let r = m.check();
        if c <= 0.0 || r.folded + r.flat_faces == 0 {
            return m;
        }
        c = if c < 0.0015 { 0.0 } else { c * 0.7 };
    }
}

fn plate_cut(prof: &[P], x0: f32, x1: f32, c: f32) -> PMesh {
    let mut p: Vec<Vec2> = prof.iter().map(|q| Vec2::new(q[1], q[0])).collect();
    if (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() < 0.0 {
        p.reverse();
    }
    let n = p.len();
    let ring = |x: f32| Ring::round(Vec3::Y * x, 1.0);
    let c = c.min((x1 - x0) * 0.49);
    let xs = if c > 0.0 { vec![x0, x0 + c, x1 - c, x1] } else { vec![x0, x1] };
    let mut m = sweep(&p, &xs.iter().map(|x| ring(*x)).collect::<Vec<_>>(), false);
    if c > 0.0 {
        let small = inset(&p, c);
        for (i, q) in small.iter().enumerate() {
            for k in [0, 3] {
                let v = &mut m.pos[k * n + i];
                (v.x, v.z) = (q.x, q.y);
            }
        }
        for k in (0..n).chain(2 * n..3 * n) {
            m.faces[k].tag = TAG_BEVEL;
        }
    }
    // (y, x, s) -> (x, y, -s): a turn, not a mirror.
    m.pos.iter_mut().for_each(|v| *v = Vec3::new(v.y, v.x, -v.z));
    let nn = n as u32;
    // A chamfer is one line from afar and a highlight up close: its long edges never split.
    m.soften_where(CREASE, |a, b| c <= 0.0 || a / nn != b / nn);
    m
}

fn turned(x: f32, y: f32, rows: &[P], seg: u16) -> PMesh {
    let q = Quat::from_rotation_x(-FRAC_PI_2);
    let rings: Vec<Ring> = rows.iter().map(|r| Ring::round(at(x, r[0], y), r[1]).turned(q)).collect();
    loft(&rings, seg, Caps::FLAT)
}

/// Turns a part round whose surface came out facing inwards.
fn outward(mut m: PMesh) -> PMesh {
    if m.check().inside_out > 0 {
        m.faces.iter_mut().for_each(|f| f.v = if f.v[3] == f.v[2] { [f.v[2], f.v[1], f.v[0], f.v[0]] } else { [f.v[3], f.v[2], f.v[1], f.v[0]] });
        m.soften(CREASE);
    }
    m
}

/// Outline of a strip along `path`, `t` thick.
fn ribbon(path: &[P], t: f32) -> Vec<P> {
    let v: Vec<Vec2> = path.iter().map(|p| Vec2::from_array(*p)).collect();
    let n = v.len();
    let off = |i: usize, side: f32| -> P {
        let a = if i > 0 { (v[i] - v[i - 1]).normalize_or_zero() } else { Vec2::ZERO };
        let b = if i + 1 < n { (v[i + 1] - v[i]).normalize_or_zero() } else { Vec2::ZERO };
        let (na, nb) = (Vec2::new(-a.y, a.x), Vec2::new(-b.y, b.x));
        let k = if i == 0 || i + 1 == n { 1.0 } else { 1.0 / (1.0 + na.dot(nb)).max(0.5) };
        (v[i] + (na + nb) * (side * t * 0.5 * k)).to_array()
    };
    (0..n).map(|i| off(i, 1.0)).chain((0..n).rev().map(|i| off(i, -1.0))).collect()
}

/// Butt-distance span of the first part with `tag`.
fn span(spec: &GunSpec, tag: PartTag) -> Option<(f32, f32)> {
    spec.parts.iter().find(|p| p.tag == tag).map(|p| (-p.center.z - p.size.z * 0.5, -p.center.z + p.size.z * 0.5))
}

/// A gun hit by a rifle (`gear::broken_spec`'s rule on the drawn mesh): cut through at the receiver's middle, the front half
/// hangs down and stands off. Both ends are closed with a dark face.
pub fn broken(m: &PMesh, spec: &GunSpec) -> PMesh {
    use crate::gear::BROKEN_BEND;
    let z = spec.parts.iter().find(|p| matches!(p.tag, PartTag::Receiver | PartTag::Body)).map_or(-spec.length * 0.5, |p| p.center.z - p.size.z * 0.1);
    let (pivot, bend) = (Vec3::new(0.0, 0.0, z), Quat::from_rotation_x(-BROKEN_BEND));
    let hang = |p: Vec3| pivot + bend * (p - pivot + Vec3::new(0.0, 0.0, -0.022));
    let mut out = PMesh::default();
    for f in &m.faces {
        let p: Vec<Vec3> = f.ids().iter().map(|i| m.pos[*i as usize]).collect();
        for ahead in [true, false] {
            // Clip the face at the plane.
            let side = |v: Vec3| if ahead { z - v.z } else { v.z - z };
            let mut q: Vec<Vec3> = vec![];
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if side(a) >= 0.0 {
                    q.push(a);
                }
                if side(a) * side(b) < 0.0 {
                    q.push(a.lerp(b, side(a) / (side(a) - side(b))));
                }
            }
            for i in 2..q.len() {
                let t = [q[0], q[i - 1], q[i]].map(|v| if ahead { hang(v) } else { v });
                if (t[1] - t[0]).cross(t[2] - t[0]).length() < 1e-9 {
                    continue;
                }
                let n = out.pos.len() as u32;
                out.pos.extend(t);
                out.uv.extend([Vec2::ZERO; 3]);
                out.faces.push(co_mesh::Face { rgb: f.rgb, ..co_mesh::Face::tri(n, n + 1, n + 2) });
            }
        }
    }
    // Torn steel in the gap.
    let torn = spec.parts.iter().find(|p| p.tag == PartTag::Receiver).map_or(Vec2::splat(0.03), |p| Vec2::new(p.size.x, p.size.y));
    for ahead in [true, false] {
        let mut b = slab(Vec3::new(torn.x * 0.7, torn.y * 0.7, 0.012), [0; 3]).moved(pivot + Vec3::new(0.0, 0.0, if ahead { -0.004 } else { 0.004 }));
        if ahead {
            b.pos.iter_mut().for_each(|v| *v = hang(*v));
        }
        let all = b.all();
        b.paint(&all, HOLE);
        join(&mut out, b);
    }
    out
}

// --- the models ---------------------------------------------------------------------------------------------------

pub fn model(spec: &GunSpec, look: &Look, lod: Lod) -> Gun8 {
    use GunFamily::*;
    let mut g = G { out: Gun8 { base: PMesh::default(), parts: vec![], glow: PMesh::default() }, look: *look, lod, open: false, n: 0 };
    match spec.family {
        Pistol => pistol(&mut g, spec),
        Revolver => revolver(&mut g, spec),
        DartGun => dart(&mut g, spec),
        TubeSmg => tube_smg(&mut g, spec),
        DrumSmg => drum_smg(&mut g, spec),
        CompactSmg => compact_smg(&mut g, spec),
        BattleRifle => battle_rifle(&mut g, spec),
        ClassicAssault => classic_assault(&mut g, spec),
        ModernAssault => modern_assault(&mut g, spec),
        Carbine => carbine(&mut g, spec),
        PumpShotgun => pump(&mut g, spec),
        DoubleShotgun => double(&mut g, spec),
        BoltSniper => bolt_sniper(&mut g, spec),
        HeavySniper => heavy(&mut g, spec),
        Crossbow => crossbow(&mut g, spec),
        Launcher => launcher(&mut g, spec),
        FragGrenade | FlashGrenade | SmokeGrenade => grenade(&mut g, spec),
    }
    g.out
}

fn can_of(spec: &GunSpec) -> Option<(f32, f32)> {
    span(spec, PartTag::Suppressor)
}

fn pistol(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let can = can_of(spec);
    let e = can.map_or(l, |c| c.0 + 0.005);
    let (s, small, colt) = (spec.grip_from_butt, can.is_none() && l < 0.185, can.is_none() && l >= 0.21);
    let grips = if small { POLYMER } else if can.is_some() { [84, 52, 34] } else { g.look.wood };
    // Barrel first: it stays when the slide runs back.
    g.barrel(0.0, 0.002, &[[s + 0.02, 0.0075], [e + if can.is_some() { 0.0 } else { -0.001 }, 0.0075]], 0.0045, BRIGHT);
    // Slide.
    let (top, low, w) = if small { (0.014, -0.011, 0.024) } else { (0.016, -0.013, 0.028) };
    let nose = if small { 0.030 } else if colt { 0.004 } else { 0.012 };
    g.moving(Moving::Slide, Travel::back(if small { 0.028 } else { 0.038 }));
    let e1 = e - 0.003;
    if can.is_some() {
        // Target pistol: a slim fixed barrel, only the rear half is a slide.
        g.body(&[[0.004, low], [0.086, low], [0.086, top - 0.002], [0.078, top], [0.006, top], [0.001, top - 0.006]], w, 0.004, STEEL);
    } else {
        g.body(&[[0.003, low], [e1, low], [e1, top - nose * 0.6 - 0.003], [e1 - nose, top], [0.007, top], [0.0, top - 0.006]], w, 0.005, STEEL);
    }
    if g.near() {
        // Finger grooves: three dark cuts, 4 mm each.
        for k in 0..3 {
            let z = 0.010 + 0.008 * k as f32;
            g.plate(&[[z, low + 0.004], [z + 0.004, low + 0.004], [z + 0.004, top - 0.004], [z, top - 0.004]], -w * 0.5 - 0.0008, w * 0.5 + 0.0008, 0.0, STEEL_DARK);
        }
        let p = if can.is_some() { 0.056 } else { s + (e - s) * 0.32 };
        g.plate(&[[p, 0.001], [p + 0.026, 0.001], [p + 0.026, top - 0.002], [p, top - 0.002]], w * 0.5 - 0.004, w * 0.5 + 0.0012, 0.0, BRIGHT);
    }
    g.post(0.012, top, 0.006, 0.006);
    if can.is_none() {
        g.post(e1 - nose - 0.006, top, 0.005, 0.005);
    }
    g.fixed();
    // Frame, dust cover, tang over the hand.
    let fr = if small { e - 0.040 } else { e - 0.028 };
    g.body(&[[0.010, low + 0.002], [fr, low + 0.002], [fr - 0.006, -0.027], [0.070, -0.030], [0.024, -0.034], [0.004, -0.028], [-0.010, -0.021], [-0.011, -0.016]], w - 0.004, 0.003, if small || colt { STEEL } else { STEEL_DARK });
    if can.is_some() {
        g.body(&[[0.084, -0.024], [e, -0.016], [e, 0.010], [0.084, 0.012]], 0.020, 0.003, STEEL);
        g.post(e - 0.012, 0.009, 0.009, 0.007);
    }
    let len = if small { 0.082 } else { 0.095 };
    let (d, gw) = if small { (0.040, 0.026) } else { (0.045, 0.030) };
    g.grip(s, -0.024, len, 0.28, d, gw - 0.004, 0.05, STEEL);
    // Grip panels stand proud on both sides.
    let q = |t: f32, f: f32| -> P { [s - t * 0.28f32.sin() + f * 0.28f32.cos(), -0.024 - t * 0.28f32.cos() - f * 0.28f32.sin()] };
    let h = d * 0.5 - 0.006;
    g.body(&[q(0.012, -h * 0.8), q(len * 0.5, -h), q(len - 0.008, -h), q(len - 0.008, h), q(len * 0.5, h * 0.92), q(0.012, h)], gw + 0.003, 0.003, grips);
    g.guard(s + 0.018, s + if colt { 0.056 } else { 0.060 }, -0.030, if small { 0.026 } else { 0.029 }, STEEL);
    // Magazine: its foot shows under the grip; a finger rest on the pocket pistol.
    let (r, m) = (Quat::from_rotation_x(-0.28), len - 0.004);
    let c = Vec3::new(0.0, -0.024, -s) + r * Vec3::new(0.0, -m, 0.0);
    g.moving(Moving::Magazine, Travel { shift: r * Vec3::new(0.0, -0.13, 0.0), ..Travel::NONE });
    let f = |u: f32, v: f32| -> P { let p = c + r * Vec3::new(0.0, v, -u); [-p.z, p.y] };
    g.body(&[f(-d * 0.42, 0.05), f(d * 0.36, 0.05), f(d * 0.36, 0.0), f(-d * 0.42, 0.0)], 0.018, 0.0, STEEL_DARK);
    let reach = if small { 0.64 } else { 0.48 };
    g.body(&[f(-d * 0.50, 0.002), f(d * 0.46, 0.002), f(d * reach, -0.002), f(d * reach, -0.008), f(-d * 0.50, -0.008)], gw - 0.003, 0.0, STEEL_DARK);
    g.fixed();
    // Hammer: spur on the .45, ring on the 9 mm, small on the others.
    g.moving(Moving::Hammer, Travel::turn(at(0.0, 0.004, -0.010), Vec3::X, 0.85));
    let k = if colt { 0.013 } else { 0.009 };
    g.body(&[[0.006, -0.014], [0.006, 0.006], [-0.004 - k * 0.5, 0.012], [-0.004 - k, 0.009], [-0.004, 0.001], [-0.002, -0.014]], 0.008, 0.0, BRIGHT);
    g.fixed();
    if g.near() {
        g.moving(Moving::Safety, Travel::turn(at(0.0, 0.022, -0.018), Vec3::X, 0.5));
        g.plate(&[[0.018, -0.022], [0.024, -0.022], [0.042, -0.016], [0.042, -0.011], [0.018, -0.014]], -w * 0.5 - 0.002, w * 0.5 + 0.002, 0.0, BRIGHT);
        g.fixed();
    }
    if let Some((a, b)) = can {
        let r = SUPPRESSOR_PISTOL_D * 0.5;
        g.barrel(0.0, 0.0, &[[a, r * 0.72], [a + 0.008, r], [a + 0.020, r], [a + 0.020, r * 0.90], [a + 0.026, r * 0.90], [a + 0.026, r], [b - 0.018, r], [b - 0.018, r * 0.90], [b - 0.012, r * 0.90], [b - 0.012, r], [b - 0.003, r], [b, r * 0.86]], 0.006, STEEL_DARK);
    }
}

fn revolver(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let f = span(spec, PartTag::Receiver).map_or(0.1, |r| r.1);
    let snub = l < 0.22;
    // Frame with an open window for the cylinder.
    g.body(&[[0.012, 0.012], [0.030, 0.021], [f, 0.021], [f, -0.022], [f - 0.012, -0.034], [0.030, -0.036], [0.018, -0.046], [0.008, -0.030]], 0.012, 0.003, STEEL);
    g.body(&[[0.012, 0.012], [0.030, 0.021], [0.034, 0.020], [0.034, -0.030], [0.022, -0.036], [0.008, -0.030]], 0.025, 0.004, STEEL);
    g.body(&[[f - 0.022, 0.020], [f, 0.020], [f, -0.024], [f - 0.022, -0.026]], 0.022, 0.003, STEEL);
    let (c0, c1, y) = (0.036, f - 0.023, -0.005);
    let r = if snub { 0.0185 } else { 0.0215 };
    // Cylinder: flutes are flats between the chambers, so it reads as a drum and its turn can be seen.
    let n = if snub { 5 } else { 6 };
    let turn = TAU / n as f32;
    let sw = Travel::turn(at(0.0, 0.0, y), Vec3::Z, turn);
    g.moving(Moving::Cylinder, sw);
    g.turned(0.0, y, &[[c0, r * 0.94], [c0 + 0.004, r], [c1 - 0.004, r], [c1, r * 0.90]], BRIGHT);
    if g.near() {
        for k in 0..n {
            let q = Quat::from_rotation_z(turn * (k as f32 + 0.5));
            let mut m = slab(Vec3::new(0.007, 0.006, (c1 - c0) * 0.62), [0; 3]);
            m.pos.iter_mut().for_each(|p| *p = q * (*p + Vec3::Y * (r - 0.0020)) + at(0.0, c1 - (c1 - c0) * 0.33, y));
            g.put(m, STEEL_DARK);
        }
    }
    g.fixed();
    // Barrel with a full lug under it, rib on top.
    g.barrel(0.0, 0.006, &[[f - 0.004, 0.0105], [l, 0.0105]], 0.0050, STEEL);
    let lug = if snub { l - 0.004 } else { l - 0.030 };
    g.body(&[[f - 0.002, -0.004], [f - 0.002, -0.020], [lug - 0.008, -0.020], [lug, -0.012], [lug, -0.004]], 0.014, 0.004, STEEL);
    g.body(&[[f - 0.030, 0.014], [f - 0.030, 0.023], [l - 0.006, 0.021], [l - 0.004, 0.014]], 0.009, 0.0, STEEL);
    g.body(&[[l - 0.030, 0.020], [l - 0.006, 0.020], [l - 0.008, 0.033], [l - 0.013, 0.033]], 0.005, 0.0, if g.look.sight == SightKind::Iron { STEEL } else { [206, 70, 40] });
    g.block([0.0, 0.030, 0.024], [0.016, 0.008, 0.008], 0.0, STEEL_DARK);
    // Grip: narrow neck, wide flared foot. Everybody knows this outline.
    let k = if snub { 0.80 } else { 1.0 };
    let q = |t: f32, u: f32| -> P { [0.036 - t * k * 0.45f32.sin() + u * 0.45f32.cos(), -0.020 - t * k * 0.45f32.cos() - u * 0.45f32.sin()] };
    g.body(&[q(-0.004, -0.018), q(0.012, -0.012), q(0.035, -0.017), q(0.070, -0.024), q(0.094, -0.030), q(0.103, -0.020), q(0.100, 0.018), q(0.090, 0.024), q(0.062, 0.020), q(0.036, 0.022), q(0.012, 0.020), q(-0.002, 0.016)], 0.031, 0.007, wood);
    g.guard(0.040, 0.082, -0.030, 0.030, STEEL);
    g.moving(Moving::Hammer, Travel::turn(at(0.0, 0.018, -0.006), Vec3::X, 0.75));
    g.body(&[[0.014, -0.010], [0.032, 0.006], [0.030, 0.021], [0.018, 0.024], [0.002, 0.034], [-0.002, 0.028], [0.010, 0.015], [0.004, 0.000]], 0.009, 0.0, BRIGHT);
    g.fixed();
}

fn dart(g: &mut G, spec: &GunSpec) {
    let (l, s) = (spec.length, spec.grip_from_butt);
    let wood = g.look.wood;
    g.body(&[[0.010, 0.018], [0.030, 0.024], [l * 0.36, 0.022], [l * 0.36, -0.020], [0.090, -0.024], [0.020, -0.026], [0.0, -0.014], [0.0, 0.008]], 0.034, 0.005, STEEL);
    g.turned(0.0, 0.004, &[[-0.024, 0.006], [-0.020, 0.014], [-0.010, 0.015], [-0.006, 0.007], [0.012, 0.007]], BRIGHT);
    g.moving(Moving::Break, Travel::turn(at(0.0, l * 0.37, -0.020), Vec3::X, -0.55));
    g.barrel(0.0, 0.010, &[[l * 0.36, 0.015], [l * 0.40, 0.015], [l * 0.41, 0.0115], [l - 0.018, 0.0105], [l - 0.018, 0.0155], [l, 0.0155]], 0.0065, STEEL);
    // Gas bottle: brass, with a neck and a round nose. No firearm has one.
    g.turned(0.0, -0.024, &[[l * 0.365, 0.009], [l * 0.40, 0.009], [l * 0.42, 0.017], [l * 0.78, 0.017], [l * 0.81, 0.014], [l * 0.835, 0.006]], BRASS);
    g.body(&[[l * 0.68, -0.042], [l * 0.72, -0.042], [l * 0.72, 0.024], [l * 0.68, 0.024]], 0.016, 0.003, STEEL);
    g.post(l - 0.028, 0.024, 0.013, 0.007);
    g.fixed();
    g.grip(s, -0.018, 0.110, 0.42, 0.050, 0.034, 0.10, wood);
    g.guard(s + 0.022, s + 0.066, -0.021, 0.030, BRIGHT);
    g.post(0.030, 0.022, 0.012, 0.007);
}

fn tube_smg(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let (stock, r1) = span(spec, PartTag::Receiver).unwrap_or((l * 0.3, l * 0.78));
    let (s, mag) = (spec.grip_from_butt, spec.foregrip_from_butt);
    // Folding wire stock: two bars, one curved plate, and air between them.
    let t = 0.0045;
    for x in [-0.009f32, 0.009] {
        g.plate(&ribbon(&[[stock + 0.010, 0.004], [stock * 0.5, 0.010], [0.008, 0.012]], t * 2.0), x - 0.003, x + 0.003, 0.0, STEEL);
        g.plate(&ribbon(&[[stock + 0.010, -0.022], [stock * 0.78, -0.042], [0.008, -0.045]], t * 2.0), x - 0.003, x + 0.003, 0.0, STEEL);
    }
    g.body(&[[0.012, 0.022], [0.002, 0.024], [0.0, -0.010], [0.004, -0.058], [0.016, -0.060], [0.012, -0.012]], 0.030, 0.003, STEEL);
    g.disc(stock + 0.012, -0.010, 0.014, -0.022, 0.022, 0.003, STEEL_DARK);
    // Tube receiver with an end cap, pressed housing below it.
    g.turned(0.0, 0.0, &[[stock - 0.004, 0.016], [stock, 0.023], [stock + 0.022, 0.023], [stock + 0.022, 0.021], [r1 - 0.030, 0.021], [r1 - 0.026, 0.024], [r1 - 0.004, 0.024], [r1, 0.018]], STEEL);
    g.body(&[[stock + 0.010, -0.010], [stock + 0.006, -0.034], [s - 0.020, -0.038], [mag - 0.028, -0.036], [mag - 0.026, -0.052], [mag + 0.026, -0.052], [mag + 0.028, -0.034], [r1 - 0.020, -0.022], [r1 - 0.020, -0.010]], 0.032, 0.004, [70, 54, 48]);
    g.grip(s, -0.024, 0.088, 0.30, 0.036, 0.028, 0.0, [70, 54, 48]);
    g.guard(s + 0.016, s + 0.064, -0.036, 0.028, STEEL);
    let (tape, c) = (g.look.tape == Tape::Magazine, STEEL);
    g.magazine(mag, -0.040, 0.142, 0.033, 0.024, 0.0, tape, c);
    let p0 = mag - 0.062;
    g.port(0.0195, p0, p0 + 0.050, 0.004, 0.015);
    g.bolt(0.0195, p0 + 0.004, p0 + 0.048, 0.004, 0.015, 0.046, 0.024);
    // Barrel, nut, hooded front sight, rest hook under the muzzle.
    g.barrel(0.0, 0.0, &[[r1 - 0.004, 0.015], [r1 + 0.012, 0.015], [r1 + 0.012, 0.0095], [l - 0.022, 0.0090], [l - 0.022, 0.0125], [l, 0.0125]], 0.0050, STEEL);
    g.body(&[[l - 0.056, 0.004], [l - 0.022, 0.004], [l - 0.026, 0.036], [l - 0.046, 0.036]], 0.006, 0.0, STEEL);
    g.body(&[[l - 0.064, -0.006], [l - 0.040, -0.006], [l - 0.044, -0.024], [l - 0.058, -0.020]], 0.008, 0.0, STEEL);
    g.body(&[[stock + 0.060, 0.018], [stock + 0.090, 0.018], [stock + 0.082, 0.036], [stock + 0.070, 0.036]], 0.014, 0.0, STEEL);
    g.sling([stock + 0.012, -0.020], [r1 - 0.030, -0.010], 0.075);
}

fn drum_smg(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let (stock, r1) = span(spec, PartTag::Receiver).unwrap_or((l * 0.3, l * 0.62));
    let (s, fore) = (spec.grip_from_butt, spec.foregrip_from_butt);
    g.body(&[[0.006, 0.006], [0.0, -0.030], [0.004, -0.080], [0.050, -0.080], [stock - 0.050, -0.040], [stock + 0.004, -0.030], [stock + 0.004, 0.006], [stock - 0.060, 0.010]], 0.040, 0.009, wood);
    g.stock_tape(&[[stock - 0.110, 0.012], [stock - 0.070, 0.013], [stock - 0.070, -0.050], [stock - 0.110, -0.060]], 0.044);
    g.body(&[[0.010, 0.009], [-0.002, 0.004], [-0.003, -0.030], [0.001, -0.084], [0.012, -0.084], [0.008, -0.030]], 0.036, 0.0, STEEL);
    // Long flat receiver with its cocking knob on top.
    g.body(&[[stock - 0.012, 0.012], [stock + 0.020, 0.030], [r1, 0.030], [r1, -0.018], [r1 - 0.012, -0.030], [stock + 0.030, -0.032], [stock - 0.006, -0.026]], 0.036, 0.004, STEEL);
    g.moving(Moving::Slide, Travel::back(0.055));
    g.body(&[[l * 0.555, 0.028], [l * 0.580, 0.028], [l * 0.578, 0.044], [l * 0.557, 0.044]], 0.020, 0.003, BRIGHT);
    g.fixed();
    g.port(0.0182, l * 0.49, l * 0.555, 0.014, 0.018);
    g.grip(s, -0.026, 0.092, 0.30, 0.044, 0.031, 0.06, wood);
    g.guard(s + 0.018, s + 0.066, -0.030, 0.029, STEEL);
    // The drum: rim, sunk face, winding key.
    let c = [l * 0.5, -0.085];
    g.moving(Moving::Magazine, Travel { shift: Vec3::new(-0.10, -0.03, 0.0), ..Travel::NONE });
    g.disc(c[0], c[1], 0.074, -0.025, 0.025, 0.005, STEEL);
    g.disc(c[0], c[1], 0.050, -0.0275, 0.0275, 0.002, STEEL_DARK);
    g.disc(c[0], c[1], 0.017, -0.031, 0.031, 0.0, BRIGHT);
    g.fixed();
    // Finned barrel, slotted compensator, and a front grip that hangs on a wooden bridge.
    let mut rows = vec![[r1 - 0.004, 0.0155]];
    let fins = if g.near() { 5 } else { 0 };
    for k in 0..fins {
        let z = r1 + 0.008 + k as f32 * 0.017;
        rows.extend([[z, 0.0125], [z, 0.0180], [z + 0.008, 0.0180], [z + 0.008, 0.0125]]);
    }
    rows.extend([[l * 0.775, 0.0115], [l - 0.055, 0.0100], [l - 0.055, 0.0145], [l, 0.0145]]);
    g.barrel(0.0, 0.006, &rows, 0.0070, STEEL);
    g.body(&[[r1 - 0.010, -0.014], [fore + 0.045, -0.014], [fore + 0.050, -0.030], [r1 - 0.010, -0.030]], 0.024, 0.003, STEEL);
    let q = |t: f32, f: f32| -> P { [fore + t * 0.15 + f, -0.024 - t] };
    g.body(&[q(0.0, -0.022), q(0.020, -0.014), q(0.045, -0.019), q(0.066, -0.015), q(0.078, -0.018), q(0.082, 0.018), q(0.066, 0.016), q(0.045, 0.021), q(0.020, 0.015), q(0.0, 0.022)], 0.030, 0.007, wood);
    g.post(l - 0.034, 0.018, 0.018, 0.009);
    g.body(&[[stock + 0.020, 0.028], [stock + 0.050, 0.028], [stock + 0.040, 0.050], [stock + 0.026, 0.050]], 0.018, 0.0, STEEL);
    g.sling([0.060, -0.076], [fore - 0.030, -0.030], 0.055);
}

fn compact_smg(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let (stock, r1) = span(spec, PartTag::Receiver).unwrap_or((l * 0.3, l * 0.68));
    let h1 = span(spec, PartTag::Handguard).map_or(l * 0.9, |h| h.1);
    let s = spec.grip_from_butt;
    let mag = l * 0.6;
    // Sliding stock: two rails and a hooked butt.
    for x in [-0.019f32, 0.019] {
        g.plate(&[[0.008, -0.004], [stock + 0.080, -0.004], [stock + 0.080, 0.006], [0.008, 0.006]], x - 0.003, x + 0.003, 0.0, STEEL_DARK);
    }
    g.body(&[[0.016, 0.022], [0.002, 0.024], [0.0, -0.012], [0.006, -0.062], [0.018, -0.064], [0.013, -0.014], [0.026, -0.010], [0.026, 0.010]], 0.040, 0.004, POLYMER);
    // Pressed receiver: rounded back, a step where the trigger group hangs.
    g.body(&[[stock - 0.004, 0.024], [stock + 0.014, 0.031], [r1 + 0.004, 0.031], [r1 + 0.004, -0.014], [mag + 0.026, -0.018], [mag + 0.024, -0.034], [mag - 0.024, -0.034], [mag - 0.026, -0.018], [stock - 0.004, -0.012]], 0.040, 0.007, STEEL);
    g.body(&[[stock - 0.002, -0.010], [stock + 0.004, -0.032], [s + 0.062, -0.030], [s + 0.066, -0.010]], 0.034, 0.004, POLYMER);
    g.grip(s, -0.020, 0.092, 0.30, 0.042, 0.031, 0.08, POLYMER);
    g.guard(s + 0.018, s + 0.062, -0.028, 0.027, POLYMER);
    let tape = g.look.tape == Tape::Magazine;
    g.magazine(mag, -0.030, 0.142, 0.034, 0.024, 0.28, tape, STEEL);
    let p0 = mag - 0.034;
    g.port(0.0202, p0, p0 + 0.046, 0.010, 0.016);
    g.bolt(0.0202, p0 + 0.003, p0 + 0.044, 0.010, 0.016, 0.040, 0.0);
    // Slim fore-end that swells to a lip, cocking tube over the barrel.
    g.body(&[[r1 - 0.002, 0.014], [h1 - 0.012, 0.014], [h1, 0.006], [h1, -0.022], [h1 - 0.012, -0.033], [h1 - 0.040, -0.026], [r1 + 0.020, -0.027], [r1 - 0.002, -0.022]], 0.046, 0.009, POLYMER);
    g.turned(0.0, 0.024, &[[r1, 0.0095], [h1 + 0.004, 0.0095], [h1 + 0.008, 0.006]], STEEL);
    g.block([-0.016, r1 + 0.055, 0.026], [0.028, 0.012, 0.012], 0.002, STEEL_DARK);
    g.barrel(0.0, 0.0, &[[h1 - 0.004, 0.0110], [h1 + 0.008, 0.0110], [h1 + 0.008, 0.0080], [l - 0.014, 0.0080], [l - 0.014, 0.0110], [l, 0.0110]], 0.0050, STEEL);
    // Ring around the front post, drum at the back.
    ring_sight(g, h1 - 0.010, 0.046, 0.015);
    g.disc(stock + 0.040, 0.037, 0.011, -0.010, 0.010, 0.0, STEEL_DARK);
    g.moving(Moving::Safety, Travel::turn(at(0.0, s + 0.004, -0.016), Vec3::X, 0.6));
    g.plate(&[[s + 0.000, -0.020], [s + 0.008, -0.020], [s + 0.030, -0.014], [s + 0.030, -0.009], [s + 0.000, -0.012]], -0.0205, 0.0205, 0.0, BRIGHT);
    g.fixed();
    g.sling([stock + 0.010, 0.000], [h1 - 0.020, -0.010], 0.090);
}

/// Hooded front sight: a real ring on a foot, the post inside it.
fn ring_sight(g: &mut G, s: f32, y: f32, r: f32) {
    let n = if g.near() { 12 } else { 6 };
    // Ring in the plane across the bore, 9 mm deep.
    let (r0, r1, d) = (r - 0.005, r, 0.0045);
    let rows: Vec<Vec<Vec3>> = [(r1, -d), (r1, d), (r0, d), (r0, -d), (r1, -d)].iter().map(|(rad, z)| {
        (0..n).map(|i| i as f32 / n as f32 * TAU).map(|a| Vec3::new(rad * a.cos(), y + rad * a.sin(), -s + z)).collect()
    }).collect();
    let mut m = co_mesh::loft_rows(&rows, true);
    m.weld(1e-5);
    m.soften(CREASE);
    g.put(outward(m), STEEL_DARK);
    g.body(&[[s - 0.010, y - r - 0.012], [s + 0.010, y - r - 0.012], [s + 0.005, y - r + 0.002], [s + 0.002, y + 0.002], [s - 0.002, y + 0.002], [s - 0.005, y - r + 0.002]], 0.006, 0.0, STEEL_DARK);
}

fn battle_rifle(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.31, 0.6));
    let h = span(spec, PartTag::Handguard).map_or(0.85, |x| x.1);
    let (s, mag) = (spec.grip_from_butt, a + (b - a) * 0.7);
    // Butt: straight comb, deep toe, a clear taper into the receiver.
    g.body(&[[0.012, 0.012], [0.012, -0.082], [0.030, -0.083], [a - 0.070, -0.046], [a + 0.006, -0.034], [a + 0.006, 0.020], [a - 0.060, 0.018]], 0.042, 0.010, wood);
    g.body(&[[0.012, 0.014], [0.002, 0.012], [0.0, -0.030], [0.002, -0.084], [0.012, -0.084]], 0.043, 0.0, STEEL_DARK);
    g.stock_tape(&[[a - 0.110, 0.021], [a - 0.070, 0.021], [a - 0.070, -0.049], [a - 0.110, -0.060]], 0.046);
    // Receiver: thin top cover, deep magazine well, step to the trigger frame.
    g.body(&[[a - 0.004, 0.022], [a + 0.030, 0.034], [b + 0.004, 0.034], [b + 0.004, -0.026], [mag + 0.045, -0.032], [mag + 0.042, -0.046], [mag - 0.044, -0.046], [mag - 0.050, -0.034], [a + 0.016, -0.036], [a - 0.004, -0.024]], 0.040, 0.005, STEEL);
    g.body(&[[a + 0.024, 0.030], [b - 0.080, 0.030], [b - 0.086, 0.040], [a + 0.040, 0.040]], 0.022, 0.004, STEEL);
    g.grip(s, -0.030, 0.095, 0.32, 0.044, 0.032, 0.06, wood);
    g.guard(s + 0.020, s + 0.068, -0.034, 0.028, STEEL);
    let tape = g.look.tape == Tape::Magazine;
    g.magazine(mag, -0.040, 0.118, 0.072, 0.026, 0.08, tape, STEEL);
    let p0 = mag - 0.020;
    g.port(0.0202, p0, p0 + 0.066, 0.016, 0.018);
    g.bolt(0.0202, p0 + 0.004, p0 + 0.063, 0.016, 0.018, 0.058, 0.014);
    // Slim wooden fore-end with two dark vents; gas tube above the barrel.
    g.body(&[[b, 0.010], [h - 0.004, 0.006], [h, -0.018], [h - 0.012, -0.028], [b + 0.060, -0.031], [b, -0.026]], 0.044, 0.010, wood);
    if g.near() {
        for k in 0..3 {
            let z = b + 0.060 + 0.050 * k as f32;
            g.plate(&[[z, -0.010], [z + 0.026, -0.010], [z + 0.026, -0.002], [z, -0.002]], -0.0228, 0.0228, 0.0, HOLE);
        }
    }
    let gas = h + 0.044;
    g.turned(0.0, 0.021, &[[b - 0.004, 0.0085], [gas, 0.0085], [gas + 0.004, 0.0060], [gas + 0.016, 0.0060]], STEEL);
    g.barrel(0.0, 0.0, &[[h - 0.010, 0.0095], [l - 0.105, 0.0085], [l - 0.105, 0.0118], [l - 0.080, 0.0118], [l - 0.076, 0.0100], [l - 0.060, 0.0100], [l - 0.056, 0.0118], [l - 0.036, 0.0118], [l - 0.032, 0.0100], [l - 0.016, 0.0100], [l - 0.012, 0.0118], [l, 0.0118]], 0.0050, STEEL);
    // Gas block with the front post between two ears.
    g.body(&[[gas - 0.018, -0.011], [gas + 0.012, -0.011], [gas + 0.010, 0.034], [gas + 0.004, 0.056], [gas - 0.006, 0.056], [gas - 0.014, 0.034]], 0.018, 0.003, STEEL);
    g.body(&[[a + 0.028, 0.038], [a + 0.054, 0.038], [a + 0.050, 0.056], [a + 0.036, 0.056]], 0.018, 0.0, STEEL);
    // Folded carrying handle along the left side: a dark bar, the mark of the family.
    g.plate(&[[mag + 0.010, 0.020], [b + 0.050, 0.020], [b + 0.050, 0.032], [mag + 0.010, 0.032]], -0.034, -0.020, 0.0, STEEL_DARK);
    g.sling([0.060, -0.076], [h - 0.014, -0.026], 0.060);
}

fn classic_assault(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.28, 0.52));
    let h = span(spec, PartTag::Handguard).map_or(0.71, |x| x.1);
    let (s, mag) = (spec.grip_from_butt, a + (b - a) * 0.72);
    let red = mix(wood, [150, 62, 26], 0.35);
    // Butt that drops away from the bore.
    g.body(&[[0.010, -0.016], [0.010, -0.082], [0.026, -0.083], [a - 0.060, -0.046], [a + 0.006, -0.030], [a + 0.006, 0.010], [a - 0.050, 0.008], [0.060, -0.010]], 0.038, 0.009, red);
    g.body(&[[0.010, -0.014], [0.0, -0.016], [0.0, -0.084], [0.010, -0.084]], 0.039, 0.0, STEEL);
    g.stock_tape(&[[a - 0.120, 0.006], [a - 0.080, 0.010], [a - 0.080, -0.053], [a - 0.120, -0.064]], 0.042);
    // Box receiver under a ribbed round cover.
    g.body(&[[a - 0.004, 0.012], [b + 0.004, 0.012], [b + 0.004, -0.026], [a + 0.020, -0.034], [a - 0.004, -0.028]], 0.036, 0.003, STEEL);
    g.body(&[[a - 0.002, 0.010], [a + 0.006, 0.026], [a + 0.026, 0.034], [b - 0.030, 0.034], [b - 0.026, 0.010]], 0.034, 0.008, STEEL);
    g.grip(s, -0.028, 0.092, 0.32, 0.038, 0.030, 0.04, mix(red, [80, 34, 20], 0.4));
    g.guard(s + 0.018, mag - 0.034, -0.031, 0.027, STEEL);
    let tape = g.look.tape == Tape::Magazine;
    g.magazine(mag, -0.030, 0.200, 0.058, 0.026, 0.38, tape, STEEL);
    let p0 = a + (b - a) * 0.42;
    g.port(0.0182, p0, p0 + 0.074, 0.018, 0.015);
    g.bolt(0.0182, p0 + 0.004, p0 + 0.071, 0.018, 0.015, 0.060, 0.022);
    // The long selector bar on the right side.
    g.moving(Moving::Safety, Travel::turn(at(0.0, a + 0.026, -0.004), Vec3::X, 0.22));
    g.plate(&[[a + 0.016, -0.012], [a + 0.034, -0.014], [a + 0.120, -0.010], [a + 0.120, -0.001], [a + 0.034, 0.002], [a + 0.016, 0.002]], 0.016, 0.0212, 0.0, BRIGHT);
    g.fixed();
    // Lower wood with a palm swell, upper wood around the gas tube, daylight in front.
    g.body(&[[b, 0.004], [h - 0.030, 0.004], [h - 0.024, -0.014], [h - 0.040, -0.026], [b + 0.070, -0.033], [b, -0.026]], 0.046, 0.010, red);
    g.body(&[[b, 0.010], [h - 0.030, 0.010], [h - 0.030, 0.036], [b, 0.038]], 0.034, 0.010, red);
    let gas = h + 0.022;
    g.turned(0.0, 0.026, &[[h - 0.032, 0.0110], [gas - 0.010, 0.0085], [gas, 0.0085]], STEEL);
    g.body(&[[gas - 0.012, -0.011], [gas + 0.014, -0.011], [gas + 0.020, 0.012], [gas + 0.002, 0.036], [gas - 0.014, 0.036]], 0.016, 0.003, STEEL);
    g.barrel(0.0, 0.0, &[[h - 0.034, 0.0095], [l - 0.032, 0.0085], [l - 0.032, 0.0110], [l - 0.010, 0.0110], [l, 0.0095]], 0.0050, STEEL);
    let f = l - 0.062;
    g.body(&[[f - 0.018, -0.012], [f + 0.018, -0.012], [f + 0.012, 0.018], [f + 0.008, 0.050], [f - 0.006, 0.050], [f - 0.010, 0.018]], 0.014, 0.0, STEEL);
    g.block([0.0, f + 0.001, 0.049], [0.020, 0.013, 0.012], 0.0, STEEL);
    g.body(&[[b - 0.024, 0.030], [b + 0.004, 0.030], [b - 0.004, 0.046], [b - 0.040, 0.050], [b - 0.040, 0.043]], 0.016, 0.0, STEEL);
    g.sling([0.070, -0.066], [gas, -0.010], 0.060);
}

fn modern_assault(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.31, 0.58));
    let h = span(spec, PartTag::Handguard).map_or(0.79, |x| x.1);
    let (s, r) = (spec.grip_from_butt, b - a);
    let mag = a + r * 0.7;
    // Straight-line butt: comb on the bore line, slanted toe.
    g.body(&[[0.010, 0.026], [0.010, -0.054], [0.026, -0.054], [a - 0.060, -0.024], [a + 0.004, -0.020], [a + 0.004, 0.026]], 0.040, 0.008, POLYMER);
    g.body(&[[0.010, 0.028], [0.0, 0.026], [0.0, -0.055], [0.010, -0.055]], 0.041, 0.0, STEEL_DARK);
    g.stock_tape(&[[0.150, 0.028], [0.195, 0.028], [0.195, -0.030], [0.150, -0.037]], 0.044);
    // Upper and lower receiver meet in a line; magazine well leans forward.
    g.body(&[[a - 0.004, 0.028], [b + 0.004, 0.028], [b + 0.004, -0.004], [a - 0.004, -0.004]], 0.036, 0.004, STEEL);
    g.body(&[[a - 0.002, -0.002], [b - 0.004, -0.002], [b - 0.006, -0.022], [mag + 0.040, -0.030], [mag + 0.040, -0.056], [mag - 0.038, -0.052], [mag - 0.040, -0.028], [a + 0.012, -0.030], [a - 0.002, -0.018]], 0.034, 0.004, STEEL);
    g.grip(s, -0.026, 0.098, 0.32, 0.040, 0.029, 0.0, POLYMER);
    g.guard(s + 0.020, mag - 0.036, -0.028, 0.027, STEEL);
    let tape = g.look.tape == Tape::Magazine;
    g.magazine(mag, -0.045, 0.118, 0.062, 0.024, 0.06, tape, [104, 110, 122]);
    // Carrying handle: a bridge with daylight under it, rear sight in its tail.
    let (h0, h1) = (a + r * 0.04, a + r * 0.82);
    g.body(&[[h0, 0.026], [h0 - 0.002, 0.086], [h0 + 0.040, 0.092], [h1 - 0.030, 0.082], [h1, 0.050], [h1 + 0.010, 0.026], [h1 - 0.016, 0.026], [h1 - 0.024, 0.048], [h1 - 0.044, 0.066], [h0 + 0.046, 0.070], [h0 + 0.036, 0.050], [h0 + 0.036, 0.026]], 0.018, 0.003, STEEL);
    g.disc(h0 + 0.014, 0.082, 0.009, -0.016, 0.016, 0.0, STEEL_DARK);
    // Port, bolt, and the flap that falls open under it.
    let p0 = a + r * 0.46;
    g.port(0.0182, p0, p0 + 0.062, 0.012, 0.017);
    g.bolt(0.0182, p0 + 0.003, p0 + 0.059, 0.012, 0.017, 0.054, 0.0);
    g.moving(Moving::Cover, Travel::turn(at(0.0195, 0.0, 0.001), Vec3::Z, -2.6));
    g.plate(&[[p0 + 0.001, 0.002], [p0 + 0.061, 0.002], [p0 + 0.061, 0.021], [p0 + 0.001, 0.021]], 0.0205, 0.0235, 0.0, STEEL);
    g.fixed();
    g.turned(0.019, 0.010, &[[a + 0.030, 0.0075], [a + 0.052, 0.0075]], STEEL_DARK);
    // Tapered round handguard with deep ribs.
    let mut rows = vec![[b, 0.020], [b + 0.006, 0.031]];
    if g.near() {
        for k in 0..4 {
            let z = b + 0.034 + (h - b - 0.056) * k as f32 / 3.4;
            let q = 0.031 - 0.005 * k as f32 / 3.0;
            rows.extend([[z, q], [z + 0.001, q - 0.004], [z + 0.007, q - 0.004], [z + 0.008, q]]);
        }
    }
    rows.extend([[h - 0.010, 0.0255], [h - 0.010, 0.029], [h - 0.002, 0.029], [h, 0.018]]);
    g.turned(0.0, 0.0, &rows, POLYMER);
    // Triangular front sight tower.
    let f = h + 0.034;
    g.body(&[[f - 0.036, 0.004], [f + 0.018, 0.004], [f + 0.012, 0.064], [f + 0.002, 0.064]], 0.012, 0.002, STEEL);
    g.body(&[[f - 0.018, -0.022], [f + 0.012, -0.022], [f + 0.012, 0.002], [f - 0.018, 0.002]], 0.016, 0.0, STEEL);
    g.post(f + 0.007, 0.062, 0.012, 0.004);
    g.barrel(0.0, 0.0, &[[h - 0.004, 0.0090], [l - 0.042, 0.0082], [l - 0.042, 0.0112], [l - 0.012, 0.0112], [l, 0.0095]], 0.0050, STEEL);
    g.sling([0.050, -0.048], [f, -0.022], 0.075);
}

fn carbine(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.24, 0.456));
    let h = span(spec, PartTag::Handguard).map_or(0.63, |x| x.1);
    let (s, r) = (spec.grip_from_butt, b - a);
    let mag = a + r * 0.7;
    let can = can_of(spec);
    // Sliding butt on a bare tube, hole between strut and tube.
    g.turned(0.0, 0.004, &[[0.030, 0.0145], [a + 0.002, 0.0145]], STEEL);
    g.body(&[[0.002, 0.024], [0.0, -0.030], [0.004, -0.074], [0.034, -0.074], [0.044, -0.050], [0.060, -0.026], [0.108, -0.016], [0.112, 0.022]], 0.036, 0.007, POLYMER);
    g.plate(&[[0.020, -0.052], [0.036, -0.052], [0.050, -0.024], [0.020, -0.024]], -0.0186, 0.0186, 0.0, HOLE);
    g.stock_tape(&[[0.074, 0.024], [0.100, 0.024], [0.100, -0.019], [0.074, -0.024]], 0.039);
    g.body(&[[a - 0.004, 0.030], [b + 0.004, 0.030], [b + 0.004, -0.004], [a - 0.004, -0.004]], 0.036, 0.004, STEEL);
    g.body(&[[a - 0.002, -0.002], [b - 0.004, -0.002], [b - 0.006, -0.022], [mag + 0.040, -0.028], [mag + 0.042, -0.058], [mag - 0.036, -0.054], [mag - 0.040, -0.028], [a + 0.012, -0.030], [a - 0.002, -0.018]], 0.034, 0.004, STEEL);
    g.grip(s, -0.026, 0.098, 0.32, 0.042, 0.030, 0.10, POLYMER);
    g.guard(s + 0.020, mag - 0.034, -0.028, 0.027, STEEL);
    let tape = g.look.tape == Tape::Magazine;
    g.magazine(mag, -0.046, 0.134, 0.062, 0.024, 0.22, tape, [104, 110, 122]);
    // Toothed rail over receiver and handguard: 8 mm teeth, the smallest that print at 3.6 m.
    let mut rail: Vec<P> = vec![[a, 0.026], [h, 0.026]];
    if g.near() {
        let n = ((h - a) / 0.018) as usize;
        for k in (0..n).rev() {
            let z = a + 0.004 + 0.018 * k as f32;
            rail.extend([[z + 0.009, 0.036], [z + 0.009, 0.042], [z, 0.042], [z, 0.036]]);
        }
        rail[1] = [h, 0.026];
        rail.insert(2, [h, 0.036]);
        rail.push([a, 0.036]);
    } else {
        rail.extend([[h, 0.041], [a, 0.041]]);
    }
    g.body(&rail, 0.020, 0.0, STEEL);
    let p0 = a + r * 0.44;
    g.port(0.0182, p0, p0 + 0.056, 0.012, 0.017);
    g.bolt(0.0182, p0 + 0.003, p0 + 0.053, 0.012, 0.017, 0.048, 0.0);
    g.moving(Moving::Cover, Travel::turn(at(0.0195, 0.0, 0.001), Vec3::Z, -2.6));
    g.plate(&[[p0 + 0.001, 0.002], [p0 + 0.055, 0.002], [p0 + 0.055, 0.021], [p0 + 0.001, 0.021]], 0.0205, 0.0235, 0.0, STEEL);
    g.fixed();
    // Square handguard with rails left, right and below.
    g.body(&[[b, 0.026], [h, 0.026], [h, -0.026], [h - 0.004, -0.030], [b, -0.030]], 0.036, 0.005, POLYMER);
    if g.near() {
        for k in 0..5 {
            let z = b + 0.014 + (h - b - 0.024) * k as f32 / 5.0;
            g.plate(&[[z, -0.009], [z + 0.016, -0.009], [z + 0.016, 0.009], [z, 0.009]], -0.0225, 0.0225, 0.0, STEEL_DARK);
        }
    }
    // Sight by year.
    let m = a + r * 0.55;
    if g.look.sight == SightKind::Window {
        g.body(&[[m - 0.045, 0.040], [m + 0.045, 0.040], [m + 0.045, 0.056], [m - 0.045, 0.056]], 0.030, 0.003, STEEL_DARK);
        g.body(&ribbon(&[[m - 0.004, 0.052], [m - 0.004, 0.092], [m + 0.036, 0.092], [m + 0.040, 0.052]], 0.007), 0.036, 0.0, STEEL_DARK);
        g.body(&[[m + 0.020, 0.054], [m + 0.024, 0.054], [m + 0.024, 0.089], [m + 0.020, 0.089]], 0.030, 0.0, [150, 60, 48]);
    } else {
        g.body(&[[m - 0.022, 0.040], [m + 0.022, 0.040], [m + 0.014, 0.056], [m - 0.014, 0.056]], 0.022, 0.0, STEEL);
        g.tube(0.0, 0.070, &[[m - 0.050, 0.0170], [m - 0.040, 0.0190], [m - 0.034, 0.0160], [m + 0.034, 0.0160], [m + 0.040, 0.0190], [m + 0.052, 0.0190]], 0.0140, STEEL_DARK);
        g.disc(m, 0.086, 0.008, -0.008, 0.008, 0.0, STEEL_DARK);
    }
    // Front sight tower and bare muzzle.
    let f = h + 0.018;
    g.body(&[[f - 0.016, -0.014], [f + 0.014, -0.014], [f + 0.012, 0.020], [f + 0.008, 0.062], [f - 0.002, 0.062], [f - 0.014, 0.020]], 0.013, 0.002, STEEL);
    let e = can.map_or(l, |c| c.0 + 0.006);
    if e > h + 0.05 {
        g.barrel(0.0, 0.0, &[[h - 0.004, 0.0088], [e - 0.042, 0.0082], [e - 0.042, 0.0112], [e - 0.012, 0.0112], [e, 0.0095]], 0.0050, STEEL);
    } else {
        g.barrel(0.0, 0.0, &[[h - 0.004, 0.0088], [e.max(h + 0.004), 0.0088]], 0.0050, STEEL);
    }
    rifle_can(g, 0.0, can, 0.021);
    g.sling([0.070, -0.030], [h - 0.010, -0.026], 0.080);
}

fn rifle_can(g: &mut G, y: f32, can: Option<(f32, f32)>, r: f32) {
    if let Some((a, b)) = can {
        g.barrel(0.0, y, &[[a, r * 0.70], [a + 0.010, r], [a + 0.028, r], [a + 0.028, r * 0.90], [a + 0.036, r * 0.90], [a + 0.036, r], [b - 0.004, r], [b, r * 0.88]], 0.0060, STEEL_DARK);
    }
}

/// Sporting stock with a hand's wrist: comb, toe, and the round bottom of the hand grip at `s`.
fn sporter(g: &mut G, s: f32, a: f32, comb: f32, belly: f32, w: f32, rgb: Rgb) {
    let toe = -0.088;
    g.body(
        &[[0.012, comb - 0.006], [0.012, toe], [0.030, toe], [s - 0.078, -0.070], [s - 0.052, -0.080], [s - 0.030, -0.082], [s - 0.012, -0.074], [s + 0.020, belly - 0.008], [a + 0.010, belly], [a + 0.010, 0.010], [s + 0.030, 0.000], [s - 0.010, -0.012], [s - 0.040, comb - 0.004], [s - 0.070, comb]],
        w,
        0.010,
        rgb,
    );
    g.body(&[[0.012, comb - 0.004], [0.0, comb - 0.008], [0.0, toe - 0.001], [0.012, toe - 0.001]], w + 0.001, 0.0, STEEL_DARK);
    g.stock_tape(&[[0.090, comb + 0.002], [0.140, comb + 0.002], [0.140, -0.078], [0.090, -0.084]], w + 0.004);
}

fn pump(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, if spec.furniture == crate::gear::Furniture::Wood { g.look.wood } else { POLYMER });
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.31, 0.48));
    let (p0, p1) = span(spec, PartTag::Handguard).unwrap_or((0.56, 0.78));
    let s = spec.grip_from_butt;
    sporter(g, s, a, 0.004, -0.026, 0.040, wood);
    // Receiver: humped back, flat sides, loading gate below.
    g.body(&[[a, 0.004], [a + 0.012, 0.024], [a + 0.036, 0.033], [b + 0.002, 0.033], [b + 0.002, -0.030], [a + 0.012, -0.031], [a, -0.022]], 0.042, 0.006, STEEL);
    g.guard(a + 0.004, a + 0.058, -0.029, 0.030, STEEL);
    g.body(&[[a + 0.070, -0.029], [b - 0.008, -0.029], [b - 0.010, -0.033], [a + 0.072, -0.033]], 0.026, 0.0, BRIGHT);
    let q = b - 0.082;
    g.port(0.0212, q, q + 0.066, 0.014, 0.022);
    g.bolt(0.0212, q + 0.004, q + 0.062, 0.014, 0.020, 0.052, 0.0);
    // Barrel over tube magazine, with daylight between them.
    let tube = l * 0.93;
    g.barrel(0.0, 0.016, &[[b, 0.0150], [b + 0.020, 0.0130], [l, 0.0120]], 0.0095, STEEL);
    g.turned(0.0, -0.019, &[[b, 0.0125], [tube - 0.022, 0.0125], [tube - 0.022, 0.0150], [tube - 0.004, 0.0150], [tube, 0.0110]], STEEL);
    g.body(&[[tube - 0.044, -0.032], [tube - 0.030, -0.032], [tube - 0.030, 0.030], [tube - 0.044, 0.030]], 0.012, 0.0, STEEL);
    g.ball(at(0.0, l - 0.012, 0.0305), Vec3::splat(0.0045), if g.look.sight == SightKind::Iron { BRASS } else { [232, 230, 214] });
    // The pump: a ribbed cob that slides.
    g.moving(Moving::Pump, Travel::back(0.050));
    let mut rows = vec![[p0, 0.026], [p0 + 0.008, 0.0325]];
    let n = if g.near() { 6 } else { 0 };
    let k = (p1 - p0 - 0.030) / 6.0;
    for i in 0..n {
        let z = p0 + 0.014 + k * i as f32;
        rows.extend([[z, 0.0325], [z + 0.003, 0.0275], [z + k * 0.40, 0.0275], [z + k * 0.40 + 0.003, 0.0325]]);
    }
    rows.extend([[p1 - 0.008, 0.0325], [p1, 0.026]]);
    g.turned(0.0, -0.012, &rows, wood);
    g.fixed();
    g.sling([0.060, -0.084], [tube - 0.037, -0.030], 0.050);
}

fn double(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.17, 0.28));
    let s = spec.grip_from_butt;
    // Sawn to a bird's-head grip.
    g.body(&[[0.004, -0.020], [0.0, -0.040], [0.006, -0.066], [0.028, -0.082], [0.062, -0.084], [s - 0.034, -0.072], [s + 0.004, -0.057], [s + 0.020, -0.038], [a + 0.008, -0.027], [a + 0.008, 0.012], [s, 0.006], [s - 0.050, -0.010], [0.030, -0.012]], 0.038, 0.010, wood);
    g.body(&[[a, 0.012], [a + 0.030, 0.022], [b, 0.024], [b, -0.030], [a + 0.010, -0.028], [a, -0.020]], 0.044, 0.005, [150, 150, 144]);
    g.guard(a + 0.000, a + 0.062, -0.026, 0.030, STEEL);
    // Outside hammers, one per barrel, and the top lever.
    g.moving(Moving::Hammer, Travel::turn(at(0.0, a + 0.034, 0.004), Vec3::X, 0.8));
    for x in [-0.021f32, 0.021] {
        g.plate(&[[a + 0.026, -0.004], [a + 0.042, -0.002], [a + 0.046, 0.022], [a + 0.034, 0.030], [a + 0.016, 0.040], [a + 0.010, 0.034], [a + 0.026, 0.020]], x - 0.0045, x + 0.0045, 0.0, STEEL);
    }
    g.fixed();
    g.body(&[[a + 0.006, 0.018], [a + 0.052, 0.022], [a + 0.052, 0.029], [a + 0.000, 0.026]], 0.009, 0.0, BRIGHT);
    g.moving(Moving::Break, Travel::turn(at(0.0, b - 0.012, -0.024), Vec3::X, -0.50));
    for x in [-0.0135f32, 0.0135] {
        g.barrel(x, 0.008, &[[b, 0.0145], [b + 0.050, 0.0132], [l, 0.0124]], 0.0095, STEEL);
    }
    g.body(&[[b, 0.018], [l, 0.016], [l, 0.024], [b, 0.026]], 0.009, 0.0, STEEL);
    g.ball(at(0.0, l - 0.010, 0.0255), Vec3::splat(0.0045), BRASS);
    g.body(&[[b, -0.004], [b + l * 0.20, -0.004], [b + l * 0.20, -0.012], [b + l * 0.17, -0.022], [b + 0.040, -0.033], [b, -0.030]], 0.044, 0.008, wood);
    g.fixed();
}

/// Telescope from `s0` to `s1` on height `y`: eyepiece, turrets, bell, two rings down to `foot`.
#[allow(clippy::too_many_arguments)]
fn scope(g: &mut G, s0: f32, s1: f32, y: f32, tube: f32, eye: f32, bell: f32, rings: [f32; 2], foot: f32) {
    let m = (s0 + s1) * 0.5 - 0.010;
    g.tube(0.0, y, &[[s0, eye * 0.92], [s0 + 0.006, eye], [s0 + 0.046, eye], [s0 + 0.066, tube], [m - 0.020, tube], [m - 0.018, tube + 0.004], [m + 0.018, tube + 0.004], [m + 0.020, tube], [s1 - 0.090, tube], [s1 - 0.055, bell], [s1 - 0.003, bell], [s1, bell * 0.94]], bell * 0.82, STEEL_DARK);
    // Lens: a pale blue disc a little inside the bell.
    g.turned(0.0, y, &[[s1 - 0.014, bell * 0.80], [s1 - 0.007, bell * 0.80]], [122, 158, 176]);
    g.block([0.0, m, y + tube + 0.010], [0.016, 0.016, 0.018], 0.003, STEEL_DARK);
    if g.near() {
        g.block([tube + 0.009, m, y], [0.018, 0.015, 0.015], 0.003, STEEL_DARK);
    }
    for z in rings {
        g.body(&[[z - 0.008, foot], [z + 0.008, foot], [z + 0.008, y + tube + 0.004], [z - 0.008, y + tube + 0.004]], 0.018, 0.0, STEEL);
    }
}

fn bolt_sniper(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let old = spec.furniture == crate::gear::Furniture::Wood;
    let a = span(spec, PartTag::Stock).map_or(0.31, |x| x.1);
    let b = span(spec, PartTag::Receiver).map_or(a + l * 0.24, |x| x.1);
    let h = span(spec, PartTag::Handguard).map_or(0.85, |x| x.1);
    let (s, r) = (spec.grip_from_butt, b - a);
    let can = can_of(spec);
    let y = 0.012;
    let k = if old { g.look.wood } else { OLIVE };
    if old {
        // Hunting stock in one piece from butt to a slim, long fore-end.
        g.body(&[[0.012, -0.004], [0.012, -0.084], [0.030, -0.085], [s - 0.130, -0.062], [s - 0.080, -0.066], [s - 0.052, -0.082], [s - 0.026, -0.090], [s - 0.004, -0.085], [s + 0.012, -0.062], [s + 0.030, -0.040], [a + r * 0.9, -0.040], [b + 0.060, -0.034], [h - 0.030, -0.026], [h, -0.014], [h, 0.002], [a + 0.030, 0.004], [s + 0.004, -0.010], [s - 0.044, -0.006], [s - 0.080, 0.012], [0.060, 0.008]], 0.040, 0.010, k);
        g.body(&[[0.012, -0.002], [0.0, -0.006], [0.0, -0.085], [0.012, -0.085]], 0.041, 0.0, STEEL_DARK);
        g.stock_tape(&[[0.110, 0.012], [0.165, 0.014], [0.165, -0.067], [0.110, -0.074]], 0.044);
        g.body(&[[a + r * 0.42, -0.038], [a + r * 0.78, -0.038], [a + r * 0.76, -0.052], [a + r * 0.46, -0.050]], 0.026, 0.0, STEEL);
    } else {
        // Olive chassis: thumb hole right through the butt, raised cheek piece, box magazine.
        g.body(&[[0.014, 0.004], [0.014, -0.086], [0.070, -0.088], [s - 0.120, -0.070], [s - 0.080, -0.088], [s - 0.030, -0.104], [s - 0.016, -0.100], [s + 0.004, -0.060], [s + 0.024, -0.042], [b, -0.042], [h - 0.020, -0.038], [h, -0.026], [h, 0.002], [a + 0.020, 0.006], [s + 0.004, 0.000], [s - 0.010, -0.028], [s - 0.030, -0.056], [s - 0.062, -0.052], [s - 0.074, -0.030], [s - 0.056, -0.004], [s - 0.004, 0.002], [s + 0.004, 0.006], [s - 0.080, 0.012]], 0.040, 0.008, k);
        g.body(&[[0.050, 0.004], [s - 0.090, 0.004], [s - 0.096, 0.026], [0.060, 0.026]], 0.034, 0.006, k);
        g.body(&[[0.014, 0.008], [0.0, 0.004], [0.0, -0.088], [0.014, -0.088]], 0.041, 0.0, STEEL_DARK);
        g.magazine(a + r * 0.62, -0.040, 0.038, 0.084, 0.026, 0.0, false, STEEL);
    }
    g.guard(s + 0.020, s + 0.074, -0.040, 0.026, STEEL);
    // Round action, port, turn-bolt.
    g.turned(0.0, y, &[[a - 0.012, 0.010], [a - 0.004, 0.0165], [b, 0.0165], [b + 0.004, 0.0140]], STEEL);
    let p0 = a + r * 0.42;
    g.port(0.0150, p0, p0 + 0.074, y + 0.006, 0.014);
    let bh = a + r * 0.15;
    g.moving(Moving::BoltHandle, Travel { shift: Vec3::new(0.0, 0.0, 0.075), pivot: at(0.0, bh, y), axis: Vec3::Z, angle: 1.05, turn_first: 0.3 });
    g.turned(0.0, y, &[[a - 0.034, 0.0085], [a - 0.030, 0.0115], [a - 0.012, 0.0115], [a - 0.010, 0.0080], [a - 0.004, 0.0080]], BRIGHT);
    g.put(co_mesh::tube_tree(&[
        co_mesh::Node { p: at(0.010, bh, y), r: 0.0065, parent: None },
        co_mesh::Node { p: at(0.040, bh - 0.004, y - 0.008), r: 0.0050, parent: Some(0) },
        co_mesh::Node { p: at(0.066, bh - 0.012, y - 0.024), r: 0.0050, parent: Some(1) },
    ], 6), BRIGHT);
    g.ball(at(0.070, bh - 0.014, y - 0.028), Vec3::splat(0.0115), BRIGHT);
    g.fixed();
    // Barrel: slim and long on the old one, heavy with a brake on the new one.
    let e = can.map_or(l, |c| c.0 + 0.006);
    if old {
        g.barrel(0.0, y, &[[b, 0.0140], [b + 0.050, 0.0115], [h, 0.0100], [e, 0.0082]], 0.0050, STEEL);
        g.post(e - 0.018, y + 0.006, 0.012, 0.008);
        scope(g, a - 0.020, a + 0.262, 0.066, 0.0125, 0.0165, 0.0180, [a + r * 0.2, a + r * 0.72], y + 0.010);
    } else {
        g.barrel(0.0, y, &[[b, 0.0165], [b + 0.060, 0.0145], [e - 0.075, 0.0125], [e - 0.075, 0.0185], [e - 0.050, 0.0185], [e - 0.047, 0.0130], [e - 0.034, 0.0130], [e - 0.031, 0.0185], [e, 0.0185]], 0.0060, STEEL);
        scope(g, a - 0.020, a + 0.335, 0.075, 0.0165, 0.0215, 0.0280, [a + r * 0.25, a + r * 0.75], y + 0.012);
        bipod(g, h - 0.030, -0.034, 0.24);
    }
    rifle_can(g, y, can, 0.0225);
    g.sling([0.080, if old { -0.078 } else { -0.086 }], [h - 0.050, -0.026], 0.050);
}

/// Two folded legs that hang forward under the fore-end.
fn bipod(g: &mut G, s: f32, y: f32, len: f32) {
    g.block([0.0, s, y - 0.004], [0.034, 0.026, 0.014], 0.003, STEEL_DARK);
    for x in [-0.017f32, 0.017] {
        g.turned(x, y - 0.012, &[[s - 0.006, 0.0060], [s + len * 0.55, 0.0060], [s + len * 0.55, 0.0045], [s + len - 0.016, 0.0045], [s + len - 0.016, 0.0080], [s + len, 0.0080]], STEEL_DARK);
    }
}

fn heavy(g: &mut G, spec: &GunSpec) {
    let l = spec.length;
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.31, 0.66));
    let h = span(spec, PartTag::Handguard).map_or(b + l * 0.22, |x| x.1);
    let (s, r) = (spec.grip_from_butt, b - a);
    let y = 0.0;
    // Bare girder of a butt: thick pad, tube above, strut below, daylight between.
    g.body(&[[0.0, 0.020], [0.0, -0.086], [0.026, -0.088], [0.034, -0.080], [0.034, 0.024], [0.010, 0.026]], 0.046, 0.008, POLYMER);
    g.body(&[[0.030, 0.026], [a + 0.004, 0.032], [a + 0.004, -0.022], [0.030, -0.016]], 0.040, 0.006, STEEL);
    g.body(&ribbon(&[[0.030, -0.074], [0.120, -0.070], [a - 0.060, -0.030], [a - 0.050, -0.016]], 0.014), 0.018, 0.0, STEEL);
    g.stock_tape(&[[0.120, 0.031], [0.180, 0.033], [0.180, -0.022], [0.120, -0.020]], 0.044);
    // Two-storey receiver.
    g.body(&[[a - 0.004, 0.034], [b + 0.004, 0.034], [b + 0.004, -0.010], [a - 0.004, -0.010]], 0.052, 0.005, STEEL);
    g.body(&[[a - 0.004, -0.008], [b + 0.004, -0.008], [b + 0.004, -0.036], [a + r * 0.84, -0.040], [a + r * 0.84, -0.052], [a + r * 0.56, -0.052], [a + r * 0.54, -0.038], [a - 0.004, -0.036]], 0.046, 0.005, STEEL_DARK);
    g.grip(s, -0.034, 0.100, 0.32, 0.046, 0.034, 0.08, POLYMER);
    g.guard(s + 0.024, s + 0.078, -0.038, 0.029, STEEL);
    g.magazine(a + r * 0.7, -0.046, 0.096, 0.088, 0.034, 0.0, g.look.tape == Tape::Magazine, STEEL);
    let p0 = a + r * 0.52;
    g.port(0.0262, p0, p0 + 0.105, 0.012, 0.026);
    g.bolt(0.0262, p0 + 0.005, p0 + 0.100, 0.012, 0.024, 0.080, 0.030);
    // Long slotted jacket, thick stepped barrel, arrowhead brake.
    g.body(&[[b, 0.030], [h - 0.010, 0.028], [h, 0.018], [h, -0.018], [h - 0.010, -0.028], [b, -0.034]], 0.046, 0.007, STEEL);
    if g.near() {
        for k in 0..5 {
            let z = b + 0.030 + 0.056 * k as f32;
            if z + 0.034 < h {
                g.plate(&[[z, -0.007], [z + 0.034, -0.007], [z + 0.034, 0.007], [z, 0.007]], -0.0238, 0.0238, 0.0, HOLE);
            }
        }
    }
    g.barrel(0.0, y, &[[h - 0.004, 0.0190], [h + 0.060, 0.0160], [l - 0.084, 0.0145]], 0.0090, STEEL);
    let e = l;
    let arrow = |s0: f32| vec![[s0, 0.012], [s0 + 0.038, 0.020], [s0 + 0.038, -0.020], [s0, -0.012]];
    g.barrel(0.0, y, &[[l - 0.088, 0.0165], [e, 0.0165]], 0.0090, STEEL);
    for s0 in [e - 0.086, e - 0.042] {
        // Wide wings, seen from above and from the side.
        g.body(&arrow(s0), 0.066, 0.004, STEEL);
    }
    // Folded carrying handle and rail, telescope over them.
    g.body(&[[a + 0.010, 0.032], [b - 0.004, 0.032], [b - 0.004, 0.042], [a + 0.010, 0.042]], 0.022, 0.0, STEEL_DARK);
    scope(g, a - 0.020, a + 0.370, 0.080, 0.0170, 0.0220, 0.0290, [a + r * 0.2, a + r * 0.66], 0.038);
    bipod(g, h - 0.026, -0.032, 0.30);
    g.sling([0.050, -0.070], [h - 0.050, -0.030], 0.070);
}

fn crossbow(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let a = span(spec, PartTag::Stock).map_or(l * 0.36, |x| x.1);
    let s = spec.grip_from_butt;
    let y = 0.010;
    // Butt with an open middle, long slim tiller.
    g.body(&[[0.012, 0.008], [0.012, -0.072], [0.030, -0.074], [a - 0.050, -0.036], [a + 0.020, -0.026], [l * 0.80, -0.022], [l * 0.90, -0.016], [l * 0.90, 0.020], [a + 0.030, 0.020], [a - 0.040, 0.008]], 0.036, 0.008, wood);
    g.body(&[[0.012, 0.010], [0.0, 0.006], [0.0, -0.075], [0.012, -0.075]], 0.037, 0.0, STEEL_DARK);
    g.stock_tape(&[[0.140, 0.010], [0.190, 0.010], [0.190, -0.050], [0.140, -0.056]], 0.040);
    g.grip(s, -0.022, 0.092, 0.30, 0.042, 0.030, 0.05, wood);
    g.guard(s + 0.020, s + 0.066, -0.024, 0.028, STEEL);
    // Steel lock and flight rail.
    let nut = a + 0.120;
    g.body(&[[a + 0.030, 0.016], [nut + 0.030, 0.016], [nut + 0.024, 0.030], [a + 0.040, 0.030]], 0.030, 0.003, STEEL);
    g.body(&[[nut + 0.020, 0.018], [l - 0.020, 0.018], [l - 0.020, 0.025], [nut + 0.020, 0.025]], 0.012, 0.0, STEEL);
    // The bolt: shaft, red vanes, broad head that looks out in front.
    g.turned(0.0, 0.030, &[[nut + 0.004, 0.0050], [l - 0.012, 0.0050]], BEECH);
    g.body(&[[nut + 0.010, 0.030], [nut + 0.070, 0.030], [nut + 0.050, 0.048], [nut + 0.010, 0.048]], 0.003, 0.0, [190, 44, 34]);
    g.plate(&[[l - 0.034, 0.021], [l, 0.030], [l - 0.034, 0.039]], -0.0025, 0.0025, 0.0, BRIGHT);
    // Riser and foot stirrup: a ring one can see through from the side.
    g.body(&[[l * 0.88, 0.024], [l - 0.012, 0.022], [l - 0.012, -0.034], [l * 0.90, -0.036]], 0.050, 0.006, STEEL);
    // Limbs: deep at the riser, thin at the tips, bent back. String from tip to nut.
    let half = l * 0.42;
    for side in [-1.0f32, 1.0] {
        let root = at(0.0, l - 0.034, y);
        let n = if g.near() { 7 } else { 4 };
        let pts: Vec<Vec3> = (0..n).map(|i| i as f32 / (n - 1) as f32).map(|t| root + Vec3::new(side * half * 0.94 * t, 0.0, half * (0.10 * t + 0.30 * t * t))).collect();
        let rings: Vec<Ring> = pts.iter().enumerate().map(|(i, p)| {
            let d = (pts[(i + 1).min(n - 1)] - pts[i.max(1) - 1]).normalize();
            let q = Quat::from_mat3(&Mat3::from_cols(d.cross(Vec3::Y).cross(d).normalize(), d, d.cross(Vec3::Y).cross(d).normalize().cross(d)));
            let t = i as f32 / (n - 1) as f32;
            Ring::new(*p, 0.021 - 0.010 * t, 0.0075 - 0.003 * t, 0.0075 - 0.003 * t).turned(q).squared(3.0)
        }).collect();
        let m = outward(loft(&rings, 8, Caps::FLAT));
        g.put(m, STEEL);
        let tip = pts[n - 1];
        g.ball(tip, Vec3::new(0.008, 0.014, 0.010), BRIGHT);
        g.put(co_mesh::tube_tree(&[co_mesh::Node { p: tip, r: 0.0028, parent: None }, co_mesh::Node { p: at(side * 0.003, nut, 0.028), r: 0.0028, parent: Some(0) }], 4), [214, 206, 178]);
    }
    g.post(a + 0.060, 0.028, 0.024, 0.008);
    g.sling([0.060, -0.066], [l * 0.80, -0.022], 0.060);
}

fn launcher(g: &mut G, spec: &GunSpec) {
    let (l, wood) = (spec.length, g.look.wood);
    let (a, b) = span(spec, PartTag::Receiver).unwrap_or((0.29, 0.38));
    let s = spec.grip_from_butt;
    let y = 0.008;
    // Fat butt with a strong drop and a rubber pad.
    g.body(&[[0.016, -0.002], [0.016, -0.091], [0.050, -0.092], [s - 0.090, -0.072], [s - 0.066, -0.092], [s - 0.040, -0.108], [s - 0.008, -0.104], [s + 0.012, -0.074], [s + 0.016, -0.046], [a + 0.012, -0.040], [a + 0.012, 0.014], [s - 0.020, 0.010], [s - 0.080, 0.006]], 0.046, 0.011, wood);
    g.body(&[[0.018, 0.000], [0.002, -0.006], [0.0, -0.050], [0.002, -0.094], [0.018, -0.094]], 0.047, 0.004, [70, 34, 26]);
    g.stock_tape(&[[0.100, 0.006], [0.150, 0.008], [0.150, -0.078], [0.100, -0.086]], 0.050);
    g.body(&[[a - 0.006, 0.014], [a + 0.012, 0.032], [b - 0.004, 0.034], [b - 0.004, -0.040], [a + 0.010, -0.042], [a - 0.006, -0.034]], 0.052, 0.006, STEEL);
    g.guard(s + 0.020, b + 0.012, -0.038, 0.030, STEEL);
    g.moving(Moving::Safety, Travel::turn(at(0.0, a + 0.014, 0.034), Vec3::Y, 0.5));
    g.body(&[[a - 0.010, 0.031], [a + 0.040, 0.031], [a + 0.040, 0.040], [a - 0.010, 0.038]], 0.011, 0.0, BRIGHT);
    g.fixed();
    // Barrel group: hinges at the pin.
    g.disc(b + 0.002, -0.030, 0.0085, -0.031, 0.031, 0.0, BRIGHT);
    g.moving(Moving::Break, Travel::turn(at(0.0, b + 0.002, -0.030), Vec3::X, -0.55));
    g.barrel(0.0, y, &[[b - 0.002, 0.0295], [b + 0.016, 0.0295], [b + 0.018, 0.0265], [l - 0.030, 0.0265], [l - 0.028, 0.0300], [l - 0.004, 0.0300], [l, 0.0280]], 0.0210, STEEL);
    let f1 = b + (l - b) * 0.62;
    g.body(&[[b + 0.012, -0.006], [f1, -0.006], [f1 + 0.004, -0.022], [f1 - 0.014, -0.040], [b + 0.050, -0.045], [b + 0.012, -0.040]], 0.050, 0.009, wood);
    // Ladder sight folded up: two uprights and a bar, daylight between.
    let z = b + 0.046;
    g.block([0.0, z, 0.038], [0.034, 0.034, 0.012], 0.0, STEEL);
    for x in [-0.013f32, 0.013] {
        g.plate(&[[z - 0.004, 0.040], [z + 0.004, 0.040], [z - 0.010, 0.098], [z - 0.018, 0.098]], x - 0.003, x + 0.003, 0.0, STEEL);
    }
    g.block([0.0, z - 0.013, 0.094], [0.032, 0.008, 0.008], 0.0, STEEL);
    g.block([0.0, z - 0.006, 0.066], [0.032, 0.008, 0.007], 0.0, STEEL);
    g.post(l - 0.022, y + 0.028, 0.014, 0.009);
    g.fixed();
    g.sling([0.060, -0.088], [f1 - 0.020, -0.040], 0.050);
}

fn grenade(g: &mut G, spec: &GunSpec) {
    let c = Vec3::new(0.0, 0.0, -spec.length * 0.5);
    let seg = if g.near() { 14 } else { 8 };
    let up = |rows: &[P]| co_mesh::lathe(&rows.iter().map(|r| Vec2::new(r[1], r[0])).collect::<Vec<_>>(), seg).moved(c);
    let top = match spec.family {
        GunFamily::FragGrenade => {
            // Egg with a waist line and cut rings: four belts of iron.
            let mut rows = vec![[-0.036, 0.0], [-0.036, 0.012]];
            for (y, r) in [(-0.028f32, 0.0225f32), (-0.013, 0.0290), (0.003, 0.0300), (0.018, 0.0255)] {
                if g.near() {
                    rows.extend([[y - 0.005, r - 0.004], [y - 0.003, r], [y + 0.008, r + if y < 0.0 { 0.002 } else { -0.002 }], [y + 0.010, r - 0.004]]);
                } else {
                    rows.push([y, r]);
                }
            }
            rows.extend([[0.034, 0.014], [0.034, 0.0]]);
            rows.sort_by(|a, b| a[0].total_cmp(&b[0]));
            rows[0] = [rows[0][0], 0.0];
            g.put(up(&rows), OLIVE);
            0.034
        }
        GunFamily::FlashGrenade => {
            // Steel cage: two hexagonal collars and a tube full of dark vents.
            g.put(up(&[[-0.050, 0.0], [-0.050, 0.0215], [-0.038, 0.0225], [-0.036, 0.0180], [0.034, 0.0180], [0.036, 0.0225], [0.048, 0.0215], [0.048, 0.0]]), [120, 124, 130]);
            for k in 0..if g.near() { 12 } else { 0 } {
                let a = (k % 6) as f32 / 6.0 * TAU + if k < 6 { 0.0 } else { 0.52 };
                let q = Quat::from_rotation_y(a);
                let mut m = slab(Vec3::new(0.009, 0.013, 0.004), [0; 3]);
                m.pos.iter_mut().for_each(|p| *p = c + q * (*p + Vec3::new(0.0, if k < 6 { -0.018 } else { 0.014 }, 0.0168)));
                g.put(m, HOLE);
            }
            0.050
        }
        _ => {
            // Can with a rolled rim and a coloured band: the colour of the smoke.
            g.put(up(&[[-0.060, 0.0], [-0.060, 0.0290], [-0.057, 0.0305], [-0.054, 0.0290], [0.052, 0.0290], [0.055, 0.0305], [0.058, 0.0290], [0.060, 0.0]]), OLIVE);
            g.put(up(&[[0.016, 0.0], [0.016, 0.0300], [0.036, 0.0300], [0.036, 0.0]]), [206, 196, 170]);
            0.060
        }
    };
    g.put(up(&[[top - 0.004, 0.0], [top - 0.004, 0.0115], [top + 0.016, 0.0105], [top + 0.020, 0.0070], [top + 0.020, 0.0]]), STEEL);
    // Lever: over the fuse, then down along the belly.
    let belly = if spec.family == GunFamily::FlashGrenade { 0.026 } else { 0.034 };
    let path = [[0.0f32, top + 0.022], [0.014, top + 0.021], [belly - 0.004, top + 0.006], [belly, top - 0.024], [belly - 0.002, top - 0.066]];
    let mut m = plate(&ribbon(&path, 0.004), -0.007, 0.007, 0.0);
    m.pos.iter_mut().for_each(|p| *p = c + Vec3::new(p.x, p.y, p.z));
    g.put(m, BRIGHT);
    // Pull ring with a hole in it.
    let n = if g.near() { 12 } else { 6 };
    let ring: Vec<P> = (0..=n).map(|i| i as f32 / n as f32 * TAU * 0.97).map(|a| [0.012 * a.cos(), 0.012 * a.sin()]).collect();
    let mut m = plate(&ribbon(&ring, 0.0045), -0.002, 0.002, 0.0);
    m.pos.iter_mut().for_each(|p| *p = c + Vec3::new(p.x, top + 0.002 + p.y, 0.024 + p.z));
    g.put(m, BRIGHT);
}

#[cfg(test)]
mod tests;
