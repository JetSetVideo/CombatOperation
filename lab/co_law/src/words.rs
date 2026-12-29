//! WORDS (D1-D6): the drawn sound. The game has no audio: a sound is a word. This extends wave 6 (`co_core::onoma` keeps size, growth in
//! time and the three voices); here: the plane a word lies in, brass by calibre and ground, who may speak, how letters stand, BOOM.
//! Lengths in metres; "page" = height of the picture (0.1 = a tenth of it).
use crate::tunable;
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

tunable!(WordsLaw, "words", {
    least_facing = 0.22, 0.12, 0.70, "ratio", "words on walls and floors turn more toward the reader";
    stretch_max = 2.4, 1.0, 4.0, "ratio", "words on the ground are written longer, as on a road";
    depth_ratio = 2.2, 1.05, 3.0, "ratio", "the near end of a word may be larger than its far end";
    turn_deg = 34.0, 0.0, 55.0, "deg", "words in the air at the page side turn more toward its middle";
    seen_m = 12.0, 3.0, 60.0, "m", "far sounds keep more importance";
    cooldown_s = 0.6, 0.0, 3.0, "s", "one family speaks less often";
    k_cooldown = 1.0, 0.25, 4.0, "x", "this level is more silent";
    barge = 1.6, 1.1, 4.0, "ratio", "it takes a much graver sound to break a pause";
    merge_s = 0.40, 0.0, 1.5, "s", "more repeats melt into one word";
    merge_m = 2.5, 0.0, 8.0, "m", "repeats from further apart melt into one word";
    k_bounce = 1.0, 0.0, 1.5, "x", "brass jumps longer and speaks more often";
    quiet_ms = 0.55, 0.2, 2.0, "m/s", "weak bounces stay silent";
    crouch_noise = 0.70, 0.3, 1.0, "ratio", "crouched steps are heard from further away";
    boom_spread_deg = 74.0, 30.0, 85.0, "deg", "BOOM wraps further round the fire";
    boom_tall = 0.70, 0.3, 1.2, "radius", "BOOM letters are taller";
    boom_taper = 0.80, 0.5, 0.95, "ratio", "the outer edge of a BOOM letter is wider";
    boom_lean_deg = 28.0, 0.0, 50.0, "deg", "BOOM letters lean further back from the reader";
    boom_bite = 0.14, 0.0, 0.4, "radius", "the feet of BOOM stand deeper in the fire";
    shift_page = 0.14, 0.0, 0.3, "page", "crowded words may move further from their source";
    boom_page = 0.46, 0.15, 0.48, "page", "a near blast fills more of the page";
});

fn fin(v: f32, or: f32) -> f32 {
    if v.is_finite() { v } else { or }
}
fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_add(1).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

// ---------------------------------------------------------------- D1: the plane of a word

/// The reader. `tan` = tangent of half the vertical field of view.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub fwd: Vec3,
    pub tan: f32,
    pub aspect: f32,
}

impl Cam {
    pub fn look(eye: Vec3, at: Vec3, fov_deg: f32, aspect: f32) -> Cam {
        let fwd = (at - eye).normalize_or(Vec3::NEG_Z);
        let right = fwd.cross(Vec3::Y).normalize_or(Vec3::X);
        Cam { eye, right, up: right.cross(fwd), fwd, tan: (fov_deg.to_radians() * 0.5).tan(), aspect }
    }
    pub fn depth(&self, p: Vec3) -> f32 {
        (p - self.eye).dot(self.fwd)
    }
    /// Place on the page, middle = 0, y up, page height = 1. None behind the lens.
    pub fn page(&self, p: Vec3) -> Option<Vec2> {
        let (v, z) = (p - self.eye, self.depth(p));
        (z > 0.05).then(|| Vec2::new(v.dot(self.right), v.dot(self.up)) / (2.0 * self.tan * z))
    }
}

/// What carries the word.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lie {
    /// Painted on a surface with this normal: wall, ground, ceiling, slope.
    On(Vec3),
    /// Nothing carries it: an upright sheet, turned toward the middle of the page like the wall of a corridor.
    Air,
}

/// A word laid in the world. `at`: lower left, lower right, upper right, upper left (the order of the game's `Mark.at`).
#[derive(Clone, Copy, Debug)]
pub struct Laid {
    pub at: [Vec3; 4],
    pub right: Vec3,
    pub up: Vec3,
    /// Letter height in the plane, metres.
    pub cap: f32,
}

impl Laid {
    /// Point of the word: x 0..1 along the line, y 0..1 from foot to head.
    pub fn point(&self, x: f32, y: f32) -> Vec3 {
        self.at[0] + (self.at[1] - self.at[0]) * x + (self.at[3] - self.at[0]) * y
    }
}

/// Lay a word of `wide` cap heights round `src`. `cap_page` = the height it shall have on the page (wave 6: `onoma::cap_px` / rows).
/// None when the source is under or behind the lens. Always reads left to right, is never edge-on (`least_facing`), is never higher on
/// the page than asked at its middle, and its nearest corner is at most `depth_ratio` times nearer than its farthest.
/// Give it the camera of the moment the word was BORN for `Air`, so that it stands still in the world afterwards.
pub fn lay(src: Vec3, lie: Lie, cap_page: f32, wide: f32, cam: &Cam, law: &WordsLaw) -> Option<Laid> {
    let z = cam.depth(src);
    if !src.is_finite() || !(0.4..1e5).contains(&z) {
        return None;
    }
    let (cap_page, wide) = (fin(cap_page, 0.03).clamp(0.005, 0.5), fin(wide, 3.0).clamp(0.3, 24.0));
    let view = (src - cam.eye).normalize_or(cam.fwd);
    let ahead = (view * Vec3::new(1.0, 0.0, 1.0)).try_normalize().filter(|_| view.y.abs() < 0.999).unwrap_or(cam.up.with_y(0.0).normalize_or(Vec3::NEG_Z));
    let n = match lie {
        Lie::On(n) if (1e-6..1e12).contains(&n.length_squared()) => n.normalize(),
        Lie::On(_) => -ahead,
        Lie::Air => {
            let side = (cam.page(src).map_or(0.0, |p| p.x) / (0.5 * cam.aspect)).clamp(-1.0, 1.0);
            // right half of the page: the sheet faces left, its right end is the near one
            let a = side * law.turn_deg.to_radians();
            -ahead * a.cos() - ahead.cross(Vec3::Y) * a.sin()
        }
    };
    let flat = n.y.abs() > 0.7;
    let mut n = if n.dot(view) > 0.0 { -n } else { n };
    if -n.dot(view) < law.least_facing {
        let side = (n - view * n.dot(view)).normalize_or(cam.up);
        n = -view * law.least_facing + side * (1.0 - law.least_facing * law.least_facing).sqrt();
    }
    // The line of writing is level: across the look on the ground, along the wall on a wall.
    let line = if flat { ahead.cross(Vec3::Y) } else { Vec3::Y.cross(n) };
    let right = (line - n * line.dot(n)).try_normalize().filter(|_| line.length() > 0.05).unwrap_or_else(|| (cam.right - n * cam.right.dot(n)).normalize_or(cam.right));
    // A steep look can turn a level line up the page or backward: then write along the line of the surface that is level on the PAGE.
    let run = |r: Vec3| Vec2::new(r.dot(cam.right) * z - r.dot(cam.fwd) * (src - cam.eye).dot(cam.right), r.dot(cam.up) * z - r.dot(cam.fwd) * (src - cam.eye).dot(cam.up));
    let q = run(right);
    let right = if q.x > 0.0 && q.y.abs() <= 1.2 * q.x {
        right
    } else {
        let r = n.cross(view.cross(cam.right)).normalize_or(cam.right);
        if run(r).x < 0.0 { -r } else { r }
    };
    let up = n.cross(right);
    // Seen flat, a letter is written longer, as STOP on a road.
    let seen = (1.0 - up.dot(view).powi(2)).max(0.0).sqrt();
    let page_m = 2.0 * cam.tan * z;
    let mut cap = cap_page * page_m * (1.0 / seen.max(1e-3)).min(law.stretch_max);
    let mut half = 0.5 * wide * cap_page * page_m;
    // Two bounds, one factor: no corner runs into the lens, no word is wider than the page.
    let deep = half * right.dot(cam.fwd).abs() + 0.5 * cap * up.dot(cam.fwd).abs();
    let mid = src + n * 0.02;
    let room = cam.depth(mid) * (law.depth_ratio - 1.0) / (law.depth_ratio + 1.0);
    let k = (room / deep.max(1e-6)).min(0.45 * cam.aspect * page_m / half).min(1.0);
    (cap, half) = (cap * k, half * k);
    // very near and steep, perspective itself makes it higher than asked: measure and correct
    if let (Some(a), Some(b)) = (cam.page(mid - up * (0.5 * cap)), cam.page(mid + up * (0.5 * cap))) {
        cap *= (cap_page / a.distance(b).max(1e-6)).min(1.0);
    }
    let foot = mid - up * (0.5 * cap);
    let (r, u) = (right * half, up * cap);
    Some(Laid { at: [foot - r, foot + r, foot + r + u, foot - r + u], right, up, cap })
}

/// Middle of a word of `half` metres half width written right after `prev` on the same line: bounces make a trail, never a heap.
pub fn follow(prev: &Laid, half: f32) -> Vec3 {
    prev.point(1.0, 0.5) + prev.right * (fin(half, 0.0).clamp(0.0, 20.0) + 0.35 * prev.cap.min(1.0))
}

// ---------------------------------------------------------------- D2: brass, calibre x ground

/// Names as in `co_core::Surface`, one to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground { PackedSnow, FreshSnow, Ice, Stone, Wood, Metal, Gravel, Sand, Mud, Grass, Leaves, Carpet, Water, Glass }

impl Ground {
    pub const ALL: [Ground; 14] = {
        use Ground::*;
        [PackedSnow, FreshSnow, Ice, Stone, Wood, Metal, Gravel, Sand, Mud, Grass, Leaves, Carpet, Water, Glass]
    };
    /// Share of the speed a casing keeps when it bounces, 0..0.5.
    pub fn bounce(self) -> f32 {
        use Ground::*;
        match self { Metal => 0.45, Ice | Glass => 0.42, Stone => 0.38, Wood => 0.30, Gravel => 0.12, _ => 0.0 }
    }
}

/// Voice of an empty case, from its length: a small one tinks, a long one clangs, a plastic shotgun hull knocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Case { Tiny, Pistol, Rifle, Heavy, Hull }

impl Case {
    pub const ALL: [Case; 5] = [Case::Tiny, Case::Pistol, Case::Rifle, Case::Heavy, Case::Hull];
    pub fn of(case_mm: f32, plastic: bool) -> Case {
        match case_mm {
            _ if plastic => Case::Hull,
            m if m < 18.0 => Case::Tiny,
            m if m < 36.0 => Case::Pistol,
            m if m < 60.0 => Case::Rifle,
            _ => Case::Heavy,
        }
    }
    /// Size of the word against a pistol case, 0.8..1.7.
    pub fn gain(self) -> f32 {
        match self { Case::Tiny => 0.8, Case::Pistol => 1.0, Case::Rifle => 1.25, Case::Heavy => 1.7, Case::Hull => 1.1 }
    }
}

/// One touch of the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// Seconds after the case left the gun.
    pub t: f32,
    /// Speed into the ground, m/s.
    pub v: f32,
    /// Size of its word against the first one, 0..1, each smaller than the one before.
    pub size: f32,
}

/// When a case thrown up at `v_up` from `h` metres touches the ground. The first touch always speaks; at most 3; weak ones are silent.
pub fn touches(h: f32, v_up: f32, g: Ground, law: &WordsLaw) -> Vec<Touch> {
    const G: f32 = 9.81;
    let (h, v0) = (fin(h, 1.4).clamp(0.0, 30.0), fin(v_up, 0.0).clamp(-10.0, 10.0));
    let mut v = (v0 * v0 + 2.0 * G * h).sqrt();
    let first = v.max(1e-3);
    let mut out = vec![Touch { t: ((v0 + v) / G).max(0.0), v, size: 1.0 }];
    let e = (g.bounce() * law.k_bounce).clamp(0.0, 0.65);
    while out.len() < 3 {
        let last = out[out.len() - 1];
        v *= e;
        if v < law.quiet_ms {
            break;
        }
        out.push(Touch { t: last.t + 2.0 * v / G, v, size: (v / first).sqrt() });
    }
    out
}

// ---------------------------------------------------------------- D4: spelling and the way letters stand

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
    /// Brass, its n-th touch.
    Casing(Case, Ground, u8),
    Shot(Case),
    Blast,
    /// A mine or claymore arms, a wire is touched (seam with HAZARD).
    Click,
    Wire,
}

/// All spellings of a sound; the bracket grows as in wave 6 (`BL(A)M`). Empty = silent, else at least two that differ even when stretched.
pub fn spellings(c: Cause) -> &'static [&'static str] {
    use {Case::*, Ground::*};
    match c {
        Cause::Casing(_, Water, 0) => &["PL(I)P", "BL(I)P", "PL(O)P"],
        Cause::Casing(_, PackedSnow | FreshSnow, 0) => &["PF", "TS(S)", "FP"],
        Cause::Casing(_, Sand | Mud | Grass | Leaves | Carpet, 0) => &["PF", "TUP", "FT"],
        Cause::Casing(_, Gravel, 0) => &["TK(R)", "CH(I)K", "KR(I)K"],
        Cause::Casing(_, Water | PackedSnow | FreshSnow | Sand | Mud | Grass | Leaves | Carpet, _) => &[],
        Cause::Casing(Hull, Metal, 0) => &["T(O)NK", "D(O)NK", "PL(O)NK"],
        Cause::Casing(Hull, _, 0) => &["P(O)K", "T(O)P", "PL(O)K"],
        Cause::Casing(Hull, _, _) => &["POK", "TOP", "PK"],
        Cause::Casing(c, Wood, 0) => match c { Tiny => &["TIK", "TEK", "T(I)P"], Heavy => &["D(O)NK", "KL(O)K", "T(O)NK"], _ => &["T(O)K", "KL(O)K", "T(U)K"] },
        Cause::Casing(_, Wood, _) => &["TK", "TOK", "TUK"],
        Cause::Casing(c, Metal, 0) => match c { Tiny => &["TL(I)N", "T(I)N", "PL(I)NG"], Heavy => &["KL(A)NG", "D(A)NG", "KT(A)NG"], _ => &["TL(I)NG", "KL(I)NG", "T(A)NG"] },
        Cause::Casing(_, Metal, _) => &["LING", "TLING", "TIN"],
        Cause::Casing(c, _, 0) => match c { Tiny => &["T(I)N", "TS(I)N", "TIK"], Heavy => &["KL(A)NK", "T(O)NK", "KT(I)NG"], Rifle => &["KL(I)NK", "T(I)NG", "KT(I)NK"], _ => &["T(I)NK", "PL(I)NK", "T(I)NG"] },
        Cause::Casing(..) => &["TK", "TINK", "TIN"],
        Cause::Shot(Tiny) => &["P(A)F", "P(O)P", "SN(A)P"],
        Cause::Shot(Pistol) => &["BL(A)M", "P(A)N", "B(A)NG"],
        Cause::Shot(Rifle) => &["KR(A)K", "KP(O)W", "CR(A)CK"],
        Cause::Shot(Heavy) => &["KTH(OO)M", "BR(A)M", "DO(O)M"],
        Cause::Shot(Hull) => &["B(OO)MF", "BL(A)MF", "KBL(A)M"],
        Cause::Blast => &["B(OO)M", "KAB(OO)M", "BR(OO)M", "BAD(OO)M"],
        Cause::Click => &["CLIK", "TCHK", "KLIK"],
        Cause::Wire => &["TW(A)NG", "TZ(I)NG", "PL(I)NG"],
    }
}

impl Cause {
    /// Warns of something that may wound the player (decision 3.7): it always gets a seat.
    pub fn tell(self) -> bool {
        matches!(self, Cause::Click | Cause::Wire)
    }
}

/// What the eye keeps of a spelling: no brackets, a run of one letter counts once (`T(I)NK` = `TIINK` = `TINK`).
pub fn bare(s: &str) -> String {
    let mut v: Vec<char> = s.chars().filter(|c| !"()!".contains(*c)).collect();
    v.dedup();
    v.into_iter().collect()
}

/// One spelling, never the one the family wrote last (as the eye reads it).
pub fn spell(c: Cause, last: Option<&str>, seed: u32) -> Option<&'static str> {
    let last = last.map(bare);
    let left: Vec<&'static str> = spellings(c).iter().copied().filter(|s| Some(bare(s)) != last).collect();
    (!left.is_empty()).then(|| left[((hash01(seed, 3) * left.len() as f32) as usize).min(left.len() - 1)])
}

/// How letters stand on their line; chosen by what happened, not by chance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stand { Level, Arc, Fall, Climb, Shake, Swell }

pub fn stand(c: Cause) -> Stand {
    match c {
        Cause::Casing(_, Ground::Metal | Ground::Glass | Ground::Ice, _) | Cause::Wire => Stand::Arc,
        Cause::Casing(_, _, 0) => Stand::Fall,
        Cause::Casing(..) => Stand::Climb,
        Cause::Shot(Case::Heavy | Case::Hull) | Cause::Blast => Stand::Swell,
        Cause::Shot(_) => Stand::Shake,
        Cause::Click => Stand::Level,
    }
}

/// Letter `i` of `n`: (lift in cap heights -0.45..0.45, turn in degrees -20..20, size 0.7..1.3). Reading order never changes.
pub fn letter(s: Stand, i: usize, n: usize, seed: u32) -> (f32, f32, f32) {
    let u = if n > 1 { i.min(n - 1) as f32 / (n - 1) as f32 } else { 0.5 };
    let (a, b) = (hash01(seed, i as u32) - 0.5, hash01(seed ^ 0x55, i as u32) - 0.5);
    let (y, turn, size) = match s {
        Stand::Level => (0.0, 0.0, 1.0),
        Stand::Arc => (0.30 * (PI * u).sin() - 0.10, 14.0 * (1.0 - 2.0 * u), 1.0),
        Stand::Fall => (0.30 - 0.60 * u * u, -12.0 * u, 1.12 - 0.27 * u),
        Stand::Climb => (-0.15 + 0.30 * u, 6.0, 0.9 + 0.1 * u),
        Stand::Shake => (0.22 * if i % 2 == 0 { 1.0 } else { -1.0 }, 16.0 * a, 1.05 + 0.2 * b),
        Stand::Swell => (0.0, 0.0, 0.85 + 0.35 * (PI * u).sin()),
    };
    ((y + 0.08 * b).clamp(-0.45, 0.45), (turn + 5.0 * a).clamp(-20.0, 20.0), (size + 0.05 * a).clamp(0.7, 1.3))
}

// ---------------------------------------------------------------- D5: crouched boots

/// Does a footfall write a word? Crouched and lying: never. A jump that ends in a crouch is a landing and still speaks.
pub fn step_drawn(crouch01: f32, prone01: f32, landing: bool) -> bool {
    landing || !(fin(crouch01, 0.0) >= 0.5 || fin(prone01, 0.0) >= 0.5)
}
/// Factor on the loudness of a step, `crouch_noise`..1. The circle on the radar stays true to it.
pub fn step_noise(crouch01: f32, law: &WordsLaw) -> f32 {
    1.0 - (1.0 - law.crouch_noise) * fin(crouch01, 0.0).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------- D3: the director

/// Words on the page at once, and the seats no ordinary sound may take (wave 6 numbers).
pub const SEATS: usize = 7;
pub const DANGER_SEATS: usize = 2;

/// 0..1: `weight01` = `Sound.weight` / 110, loudness 0..1.5, metres to the reader. A danger never falls under 0.5.
pub fn importance(weight01: f32, loud: f32, d_m: f32, danger: bool, law: &WordsLaw) -> f32 {
    let (w, l, d) = (fin(weight01, 0.0).clamp(0.0, 1.0), fin(loud, 0.0).clamp(0.0, 1.5), fin(d_m, 1e4).max(0.0));
    let near = 1.0 / (1.0 + (d / law.seen_m).powi(2));
    let v = w * (0.35 + 0.65 * (l / 1.5).sqrt()) * (0.25 + 0.75 * near);
    if danger { 0.5 + 0.5 * v } else { v }
}

#[derive(Clone, Copy, Debug)]
pub struct Ask {
    /// Kind of sound that shares one pause (casing, shot, step...).
    pub family: u8,
    pub cause: Cause,
    pub pos: Vec3,
    pub danger: bool,
    pub imp: f32,
    pub now: f32,
    pub life_s: f32,
    /// Which case (0 = none): its later touches follow the word of the first and never open a word of their own.
    pub chain: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub family: u8,
    pub text: &'static str,
    pub pos: Vec3,
    pub danger: bool,
    pub imp: f32,
    pub born: f32,
    pub ends: f32,
    pub cause: Cause,
    pub chain: u32,
    /// A later touch: nothing melts into it.
    pub bounce: bool,
    /// Sounds melted into it.
    pub count: u32,
}

impl Said {
    /// Who keeps his seat: tells, then dangers, then the rest; inside each the more important.
    fn rank(&self) -> (bool, bool, f32) {
        (self.cause.tell(), self.danger, self.imp)
    }
    /// Size of a word that stands for several sounds, 1..1.5.
    pub fn swell(&self) -> f32 {
        (1.0 + 0.15 * (self.count.max(1) as f32).log2()).min(1.5)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Written(&'static str),
    /// Told by a word that already stands; that word grows.
    Melted,
    /// The family spoke a moment ago.
    Pause,
    /// Seven graver words stand.
    Full,
    Silent,
}

#[derive(Clone, Debug, Default)]
pub struct Director {
    pub live: Vec<Said>,
    /// family, when, how grave, the spelling
    last: Vec<(u8, f32, f32, &'static str)>,
    seed: u32,
}

impl Director {
    pub fn ask(&mut self, a: Ask, law: &WordsLaw) -> Verdict {
        if !(a.now.is_finite() && a.pos.is_finite() && a.imp.is_finite()) {
            return Verdict::Silent;
        }
        let a = Ask { danger: a.danger || a.cause.tell(), ..a };
        // the clock ran back: a new mission, a clean page
        if self.live.iter().any(|w| w.born > a.now) || self.last.iter().any(|l| l.1 > a.now) {
            self.live.clear();
            // the pauses end, the spellings are remembered
            self.last.iter_mut().for_each(|l| l.1 = f32::NEG_INFINITY);
        }
        self.live.retain(|w| w.ends > a.now);
        let later = matches!(a.cause, Cause::Casing(_, _, k) if k > 0);
        if later && !self.live.iter().any(|w| w.chain == a.chain && a.chain != 0) {
            return Verdict::Silent;
        }
        if let Some(w) = self.live.iter_mut().find(|w| !later && !w.bounce && w.family == a.family && w.danger == a.danger && std::mem::discriminant(&w.cause) == std::mem::discriminant(&a.cause) && a.now - w.born <= law.merge_s && w.pos.distance(a.pos) <= law.merge_m) {
            (w.count, w.imp) = (w.count + 1, w.imp.max(a.imp));
            return Verdict::Melted;
        }
        let last = self.last.iter().position(|l| l.0 == a.family);
        if let Some((_, t, imp, _)) = last.map(|i| self.last[i]).filter(|_| !a.danger && !later) {
            if a.now - t < law.cooldown_s * law.k_cooldown && a.imp < imp * law.barge {
                return Verdict::Pause;
            }
        }
        self.seed = self.seed.wrapping_add(1);
        let Some(text) = spell(a.cause, last.map(|i| self.last[i].3), self.seed) else { return Verdict::Silent };
        let plain = self.live.iter().filter(|w| !w.danger).count();
        if self.live.len() >= SEATS || !a.danger && plain >= SEATS - DANGER_SEATS {
            // a bounce never pushes anybody out; the rest take the seat of the least
            if later {
                return Verdict::Full;
            }
            let least = (0..self.live.len()).filter(|&i| self.live[i].danger <= a.danger).min_by(|&x, &y| self.live[x].rank().partial_cmp(&self.live[y].rank()).unwrap());
            match least {
                Some(i) if self.live[i].rank() < (a.cause.tell(), a.danger, a.imp) => self.live.remove(i),
                _ => return Verdict::Full,
            };
        }
        self.live.push(Said { family: a.family, text, pos: a.pos, danger: a.danger, imp: a.imp, born: a.now, ends: a.now + fin(a.life_s, 0.8).clamp(0.2, 4.0), count: 1, cause: a.cause, chain: a.chain, bounce: later });
        // a bounce does not restart the pause: the next case waits from the first touch
        let since = last.filter(|_| later).map_or(a.now, |i| self.last[i].1);
        match last {
            Some(i) => self.last[i] = (a.family, since, a.imp, text),
            None => self.last.push((a.family, since, a.imp, text)),
        }
        Verdict::Written(text)
    }
}

/// Places on the page. `words`: (middle, half size, importance), page units. The gravest keeps its place, the others slide up or down
/// to the nearest free one. Answer: the slide (|y| <= `shift_page`), or None = no room, do not draw it now. Drawn boxes never overlap.
pub fn places(words: &[(Vec2, Vec2, f32)], law: &WordsLaw) -> Vec<Option<f32>> {
    let mut order: Vec<usize> = (0..words.len()).filter(|&i| words[i].0.is_finite() && words[i].1.is_finite()).collect();
    order.sort_by(|&a, &b| words[b].2.total_cmp(&words[a].2).then(a.cmp(&b)));
    let (mut out, mut put): (Vec<Option<f32>>, Vec<(Vec2, Vec2)>) = (vec![None; words.len()], vec![]);
    for i in order {
        let (c, h) = (words[i].0, words[i].1.abs());
        let hits = |y: f32, put: &[(Vec2, Vec2)]| put.iter().any(|(q, k)| (c.x - q.x).abs() < h.x + k.x && (c.y + y - q.y).abs() < h.y + k.y);
        let mut tries = vec![0.0];
        tries.extend(put.iter().flat_map(|(q, k)| [1.0f32, -1.0].map(|s| q.y + s * (h.y + k.y + 1e-3) - c.y)));
        tries.retain(|y| y.abs() <= law.shift_page && !hits(*y, &put));
        out[i] = tries.into_iter().min_by(|a, b| a.abs().total_cmp(&b.abs()));
        if let Some(y) = out[i] {
            put.push((c + Vec2::Y * y, h));
        }
    }
    out
}

// ---------------------------------------------------------------- D6: BOOM on the fireball

/// Letter `i` of `n` on a fireball of radius `r` (FIRE's `fireball_radius`; pass the largest so far, a word never shrinks): lower left,
/// lower right, upper right, upper left. The feet stand in the near face of the fire, the heads lean outward and back: the edge at the
/// fire is the nearest and the widest. The whole crown is `r` times one shape, so it grows with the fire. None behind the lens.
/// A blast that fills the page keeps its letters inside the fire (`boom_page`).
pub fn boom(c: Vec3, r: f32, i: usize, n: usize, cam: &Cam, law: &WordsLaw) -> Option<[Vec3; 4]> {
    let z = cam.depth(c);
    if !c.is_finite() || !(0.6..1e5).contains(&z) || n == 0 {
        return None;
    }
    let out = 1.0 + law.boom_tall;
    let r = fin(r, 0.0).clamp(0.0, law.boom_page * 2.0 * cam.tan * z / out);
    let to = (cam.eye - c).normalize_or(-cam.fwd);
    let up = (Vec3::Y - to * to.y).try_normalize().filter(|_| to.y.abs() < 0.95).unwrap_or(cam.up);
    let right = up.cross(to).normalize_or(cam.right);
    let (spread, lean) = (law.boom_spread_deg.to_radians(), law.boom_lean_deg.to_radians());
    let step = (2.0 * spread / n as f32).min(0.9);
    let a = step * (i.min(n - 1) as f32 + 0.5 - 0.5 * n as f32);
    let (ray, side) = (right * a.sin() + up * a.cos(), right * a.cos() - up * a.sin());
    let foot = r * (1.0 - law.boom_bite);
    // the feet on the sphere, 25 degrees in front of its outline
    let (s, co) = 25f32.to_radians().sin_cos();
    let base = c + (ray * co + to * s) * foot;
    let head = base + (ray * lean.cos() - to * lean.sin()) * (law.boom_tall * r);
    let half = side * (0.94 * foot * co * (0.5 * step).tan());
    Some([base - half, base + half, head + half * law.boom_taper, head - half * law.boom_taper])
}

/// Share of fire red in a BOOM letter at height `y` (0 foot .. 1 head) for a fire that glows `glow` 0..1 (FIRE's `fireball_glow`). 0..1.
pub fn boom_red(y: f32, glow: f32) -> f32 {
    let (y, g) = (fin(y, 1.0).clamp(0.0, 1.0), fin(glow, 0.0).clamp(0.0, 1.0));
    g * (1.0 - 0.65 * y * y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, rand01, storm, sweep, Tunable, HOSTILE};

    fn cams() -> Vec<Cam> {
        let mut v = vec![];
        for (yaw, pitch) in [(0.0f32, 0.0f32), (1.1, -0.3), (2.6, 0.5), (4.0, -1.2), (5.5, 1.2)] {
            for fov in [20.0, 52.0, 75.0] {
                let d = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
                v.push(Cam::look(Vec3::new(3.0, 1.7, -2.0), Vec3::new(3.0, 1.7, -2.0) + d, fov, 16.0 / 9.0));
            }
        }
        v
    }
    fn area(q: &[Vec2; 4]) -> f32 {
        (0..4).map(|i| q[i].perp_dot(q[(i + 1) % 4])).sum::<f32>() * 0.5
    }
    fn page(q: &[Vec3; 4], cam: &Cam) -> [Vec2; 4] {
        q.map(|p| cam.page(p).expect("in front of the lens"))
    }

    #[test]
    fn words_are_never_mirrored_edge_on_or_in_the_lens() {
        assert_eq!(audit(&WordsLaw::default().list()), Vec::<String>::new());
        let mut s = 7u64;
        let mut check = |law: &WordsLaw, who: &str| {
            for cam in cams() {
                for _ in 0..12 {
                    let mut r = || 2.0 * rand01(&mut s) - 1.0;
                    let z = 0.5 + 30.0 * r().abs();
                    let src = cam.eye + cam.fwd * z + (cam.right * r() * cam.aspect + cam.up * r()) * cam.tan * z;
                    let (n, cap, wide) = (Vec3::new(r(), r(), r()), 0.2 * r().abs(), 12.0 * r().abs());
                    for lie in [Lie::Air, Lie::On(Vec3::Y), Lie::On(n), Lie::On(Vec3::NEG_Y), Lie::On(Vec3::X)] {
                        let w = lay(src, lie, cap, wide, &cam, law).expect("in front");
                        let q = page(&w.at, &cam);
                        assert!(q[1].x > q[0].x, "{who} {lie:?}: reads backward {q:?}");
                        assert!(area(&q) > 0.0, "{who} {lie:?}: mirrored or edge-on {q:?}");
                        let d = w.at.map(|p| cam.depth(p));
                        let (lo, hi) = (d.iter().copied().fold(f32::MAX, f32::min), d.iter().copied().fold(0.0, f32::max));
                        assert!(lo > 0.0 && hi / lo <= law.depth_ratio * 1.002, "{who} {lie:?}: depth {lo}..{hi}");
                        let (a, b) = (cam.page(w.point(0.5, 0.0)).unwrap(), cam.page(w.point(0.5, 1.0)).unwrap());
                        assert!(a.distance(b) <= cap.max(0.005) * 1.002, "{who} {lie:?}: {} asked {cap}", a.distance(b));
                        let face = -w.right.cross(w.up).dot((src - cam.eye).normalize());
                        assert!(face >= law.least_facing - 1e-3, "{who} {lie:?}: facing {face}");
                    }
                }
            }
        };
        sweep::<WordsLaw>(&mut check);
        storm::<WordsLaw>(60, 1, &mut check);
    }

    #[test]
    fn perspective_follows_the_source_and_the_camera() {
        let (law, cam) = (WordsLaw::default(), Cam::look(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 1.2, -6.0), 52.0, 16.0 / 9.0));
        let ends = |x: f32, lie| {
            let q = page(&lay(Vec3::new(x, 1.4, -6.0), lie, 0.07, 3.0, &cam, &law).unwrap().at, &cam);
            (q[0].distance(q[3]), q[1].distance(q[2]))
        };
        // in the air: the end at the page side is the near one, and it swaps with the side
        let (l, r) = (ends(-3.5, Lie::Air), ends(3.5, Lie::Air));
        assert!(l.0 > l.1 * 1.03 && r.1 > r.0 * 1.03, "{l:?} {r:?}");
        // on a wall that runs away to the right the left end is larger
        let w = ends(1.0, Lie::On(Vec3::new(-1.0, 0.0, 0.4)));
        assert!(w.0 > w.1 * 1.05 || w.1 > w.0 * 1.05, "{w:?}");
        // on the ground: the foot of the letters is nearer, and wider than the head
        let q = page(&lay(Vec3::new(0.5, 0.0, -5.0), Lie::On(Vec3::Y), 0.05, 3.0, &cam, &law).unwrap().at, &cam);
        assert!(q[0].distance(q[1]) > q[3].distance(q[2]) * 1.02, "{q:?}");
    }

    #[test]
    fn brass_speaks_at_first_contact_and_then_ever_smaller() {
        sweep::<WordsLaw>(|law, who| {
            for g in Ground::ALL {
                for h in [0.0, 0.3, 1.4, 12.0] {
                    let t = touches(h, 1.4, g, law);
                    let fall = (1.4 + (1.4f32 * 1.4 + 2.0 * 9.81 * h).sqrt()) / 9.81;
                    assert!((t[0].t - fall).abs() < 1e-4 && (1..=3).contains(&t.len()), "{who} {g:?} {h}");
                    assert!(t.windows(2).all(|w| w[1].t > w[0].t && w[1].size < w[0].size && w[1].size > 0.0), "{who} {g:?} {t:?}");
                }
            }
        });
        let n = |g| touches(1.4, 1.4, g, &WordsLaw::default()).len();
        assert_eq!((n(Ground::Metal), n(Ground::Stone), n(Ground::Sand)), (3, 3, 1));
        assert!(Case::of(15.6, false).gain() < Case::of(19.0, false).gain() && Case::of(99.0, false).gain() > Case::of(45.0, false).gain());
    }

    #[test]
    fn every_sound_has_two_spellings_the_eye_can_tell_apart() {
        let mut all = vec![Cause::Blast, Cause::Click, Cause::Wire];
        for c in Case::ALL {
            all.push(Cause::Shot(c));
            all.extend(Ground::ALL.iter().flat_map(|g| (0..3).map(move |k| Cause::Casing(c, *g, k))));
        }
        for c in all {
            let mut b: Vec<String> = spellings(c).iter().map(|s| bare(s)).collect();
            b.sort();
            b.dedup();
            assert!(b.len() == spellings(c).len() && b.len() != 1, "{c:?}: {b:?}");
            let mut last = None;
            for seed in 0..50 {
                let s = spell(c, last, seed);
                assert!(s.is_none() || s.map(bare) != last.map(bare), "{c:?} {s:?} twice");
                last = s;
            }
        }
        let first = |g| spellings(Cause::Casing(Case::Pistol, g, 0));
        assert!(first(Ground::Wood) != first(Ground::Stone) && first(Ground::Stone) != spellings(Cause::Casing(Case::Heavy, Ground::Stone, 0)));
    }

    #[test]
    fn letters_keep_their_order_and_bounds() {
        for s in [Stand::Level, Stand::Arc, Stand::Fall, Stand::Climb, Stand::Shake, Stand::Swell] {
            for (n, seed) in [(0, 1), (1, 2), (4, 3), (16, 4)] {
                for i in 0..16 {
                    let (y, t, k) = letter(s, i, n, seed);
                    assert!(y.abs() <= 0.45 && t.abs() <= 20.0 && (0.7..=1.3).contains(&k), "{s:?}");
                }
            }
        }
    }

    #[test]
    fn crouched_boots_write_nothing_but_a_landing_does() {
        assert!(step_drawn(0.0, 0.0, false) && !step_drawn(1.0, 0.0, false) && !step_drawn(0.0, 1.0, false) && step_drawn(1.0, 0.0, true));
        sweep::<WordsLaw>(|law, who| {
            for c in HOSTILE {
                assert!((law.crouch_noise - 1e-6..=1.0).contains(&step_noise(c, law)), "{who} {c}");
            }
        });
    }

    #[test]
    fn the_director_holds_seven_seats_two_for_danger_and_never_repeats() {
        let run = |law: &WordsLaw, who: &str| {
            let (mut d, mut s, mut now) = (Director::default(), 5u64, 0.0);
            let mut last: Vec<(u8, String, f32)> = vec![];
            let mut seen = [0; 5];
            for _ in 0..3000 {
                let mut r = || rand01(&mut s);
                now += 0.06 * r();
                let family = (r() * 12.0) as u8;
                let cause = [Cause::Shot(Case::Rifle), Cause::Casing(Case::Pistol, Ground::Stone, 0), Cause::Blast, Cause::Click][family as usize % 4];
                let danger = family == 3 || family == 7 || family == 11;
                let imp = importance(r(), 1.5 * r(), 40.0 * r(), danger, law);
                let had = d.live.iter().filter(|w| w.danger && w.ends > now).count();
                let v = d.ask(Ask { family, cause, pos: Vec3::X * 30.0 * r(), danger, imp, now, life_s: 0.5 + 2.0 * r(), chain: 0 }, law);
                seen[match v { Verdict::Written(_) => 0, Verdict::Melted => 1, Verdict::Pause => 2, Verdict::Full => 3, Verdict::Silent => 4 }] += 1;
                let danger_now = d.live.iter().filter(|w| w.danger).count();
                assert!(d.live.len() <= SEATS && d.live.len() - danger_now <= SEATS - DANGER_SEATS, "{who}");
                assert!(danger || danger_now == had, "{who}: an ordinary sound pushed a danger out");
                if let Verdict::Written(t) = v {
                    if let Some(l) = last.iter_mut().find(|l| l.0 == family) {
                        assert!(l.1 != bare(t), "{who}: {t} twice");
                        *l = (family, bare(t), now);
                    } else {
                        last.push((family, bare(t), now));
                    }
                }
            }
            seen
        };
        sweep::<WordsLaw>(|law, who| { run(law, who); });
        let seen = run(&WordsLaw::default(), "default");
        println!("DIRECTOR 3000 asks: written {} melted {} pause {} full {} silent {}", seen[0], seen[1], seen[2], seen[3], seen[4]);
        assert!(seen[0] > 100 && seen[1] > 20 && seen[2] > 100 && seen[3] > 20);
        // thirty cases in two seconds stay a handful of words
        let mut d = Director::default();
        let n = (0..30).filter(|i| matches!(d.ask(Ask { family: 1, cause: Cause::Casing(Case::Rifle, Ground::Stone, 0), pos: Vec3::ZERO, danger: false, imp: 0.1, now: *i as f32 * 0.07, life_s: 0.8, chain: 0 }, &WordsLaw::default()), Verdict::Written(_))).count();
        assert!((2..=5).contains(&n), "{n}");
        // one case: three touches, three words; a case that was not written has silent bounces
        let mut d = Director::default();
        let mut touch = |chain, k, now| d.ask(Ask { family: 1, cause: Cause::Casing(Case::Pistol, Ground::Stone, k), pos: Vec3::ZERO, danger: false, imp: 0.1, now, life_s: 1.0, chain }, &WordsLaw::default());
        let v = [touch(1, 0, 0.70), touch(1, 1, 1.12), touch(1, 2, 1.28), touch(2, 0, 1.29), touch(2, 1, 1.60), touch(3, 0, 1.31)];
        assert!(v[..3].iter().all(|v| matches!(v, Verdict::Written(_))), "{v:?}");
        assert!(v[3..5] == [Verdict::Pause, Verdict::Silent] && matches!(v[5], Verdict::Written(_)), "{v:?}");
    }

    /// Found by JOINTS in review.
    #[test]
    fn a_tell_always_gets_a_seat_and_a_new_mission_a_clean_page() {
        let law = WordsLaw::default();
        let ask = |family, cause, danger, imp, now| Ask { family, cause, pos: Vec3::X * family as f32 * 9.0, danger, imp, now, life_s: 3.0, chain: 0 };
        let mut d = Director::default();
        for f in 0..7 {
            assert!(matches!(d.ask(ask(f, Cause::Shot(Case::Heavy), true, 0.9, 1.0), &law), Verdict::Written(_)));
        }
        assert!(matches!(d.ask(ask(9, Cause::Click, false, 0.1, 1.1), &law), Verdict::Written(_)), "a mine click is written on a full page");
        assert!(d.live.len() == SEATS && d.ask(ask(8, Cause::Shot(Case::Pistol), true, 0.5, 1.2), &law) == Verdict::Full);
        let mut d = Director::default();
        d.ask(ask(1, Cause::Shot(Case::Rifle), false, 0.2, 500.0), &law);
        assert!(matches!(d.ask(ask(1, Cause::Click, true, 0.9, 500.2), &law), Verdict::Written(_)), "danger never melts into a plain word");
        let before = d.last[0].3;
        assert!(matches!(d.ask(ask(1, Cause::Shot(Case::Rifle), false, 0.2, 0.0), &law), Verdict::Written(t) if bare(t) != bare(before)) && d.live.len() == 1);
    }

    #[test]
    fn drawn_words_never_cover_each_other() {
        let mut s = 9u64;
        sweep::<WordsLaw>(|law, who| {
            for _ in 0..200 {
                let mut r = || rand01(&mut s);
                let w: Vec<_> = (0..7).map(|_| (Vec2::new(1.6 * r() - 0.8, r() - 0.5), Vec2::new(0.05 + 0.15 * r(), 0.02 + 0.06 * r()), r())).collect();
                let at = places(&w, law);
                let top = (0..7).max_by(|&a, &b| w[a].2.total_cmp(&w[b].2)).unwrap();
                assert_eq!(at[top], Some(0.0), "{who}: the gravest stays");
                for i in 0..7 {
                    for j in 0..i {
                        if let (Some(a), Some(b)) = (at[i], at[j]) {
                            let d = (w[i].0 + Vec2::Y * a - w[j].0 - Vec2::Y * b).abs();
                            assert!(a.abs() <= law.shift_page && (d.x >= w[i].1.x + w[j].1.x - 1e-5 || d.y >= w[i].1.y + w[j].1.y - 1e-5), "{who}");
                        }
                    }
                }
            }
        });
        assert_eq!(places(&[(Vec2::NAN, Vec2::ONE, 1.0)], &WordsLaw::default()), vec![None]);
    }

    #[test]
    fn boom_stands_on_the_fire_and_grows_with_it() {
        let c = Vec3::new(1.0, 0.5, -14.0);
        let cam = Cam::look(Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 1.0, -10.0), 52.0, 16.0 / 9.0);
        let check = |law: &WordsLaw, who: &str| {
            let mut before = 0.0;
            for k in 1..=20 {
                let r = k as f32 * 0.15;
                for i in 0..6 {
                    let q = boom(c, r, i, 6, &cam, law).unwrap();
                    let p = page(&q, &cam);
                    assert!(area(&p) > 0.0, "{who}: mirrored");
                    assert!(p[0].distance(p[1]) > p[3].distance(p[2]), "{who}: the edge at the fire is the largest");
                    let (foot, head) = ((q[0] + q[1]) * 0.5, (q[2] + q[3]) * 0.5);
                    assert!(foot.distance(c) <= r + 1e-3 && head.distance(c) > foot.distance(c), "{who}: feet in the fire, heads out");
                    assert!(foot.distance(cam.eye) < head.distance(cam.eye), "{who}: feet nearer");
                    if i == 0 {
                        let h = p[0].distance(p[3]);
                        assert!(h >= before - 1e-5, "{who}: grows with the fire");
                        before = h;
                    }
                }
            }
            for (at, r) in [(Vec3::new(0.0, 0.2, -1.5), 9.0), (Vec3::new(0.0, -9.0, -0.8), 4.0), (c, f32::NAN), (c, f32::INFINITY)] {
                for q in (0..8).filter_map(|i| boom(at, r, i, 8, &cam, law)) {
                    assert!(q.iter().all(|p| p.is_finite() && cam.depth(*p) > 0.05), "{who} {at} {r}");
                }
            }
        };
        sweep::<WordsLaw>(check);
        storm::<WordsLaw>(200, 3, check);
        let one = page(&boom(c, 4.0, 0, 1, &cam, &WordsLaw::default()).unwrap(), &cam);
        assert!(one.iter().all(|p| p.x.abs() < 0.5), "a lone letter keeps its shape: {one:?}");
        assert!(boom(Vec3::Z * 5.0, 2.0, 0, 4, &cam, &WordsLaw::default()).is_none(), "behind the lens");
        assert!(boom_red(0.0, 1.0) > boom_red(1.0, 1.0) && boom_red(1.0, 0.0) == 0.0);
    }

    #[test]
    fn broken_inputs_give_bounded_answers() {
        let (law, cam) = (WordsLaw::default(), cams()[0]);
        for a in HOSTILE {
            for b in HOSTILE {
                assert!((0.0..=1.0).contains(&importance(a, b, a, false, &law)) && (0.5..=1.0).contains(&importance(a, b, b, true, &law)));
                assert!((0.0..=1.0).contains(&boom_red(a, b)));
                assert!(touches(a, b, Ground::Metal, &law).iter().all(|t| t.t.is_finite() && t.t >= 0.0 && (0.0..=1.0).contains(&t.size)));
                if let Some(w) = lay(cam.eye + cam.fwd * 5.0, Lie::On(Vec3::new(a, b, a)), a, b, &cam, &law) {
                    assert!(w.at.iter().all(|p| p.is_finite()), "{a} {b}");
                }
                assert!(lay(Vec3::new(a, b, a), Lie::Air, 0.1, 3.0, &cam, &law).is_none_or(|w| w.at.iter().all(|p| p.is_finite())), "{a} {b}");
            }
        }
    }
}
