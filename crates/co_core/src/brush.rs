//! Wave 8, lane PAINT. P1 P3: brush table, layer order, blend operators, colour script, rooms, beams, focus lines, impact grammar.
//!
//! Pure laws. The shaders in `assets/shaders/render` mirror them line by line; the name of the mirror stands in each doc comment.
//! Lengths on the page are px at 1800 rows. Shape operators and the dry border come from wave 7 `crates/co_law/src/ink.rs` (`Op`,
//! `combine`, `dry_brush`), the tone families per level from wave 7 `style.rs`: ported, not invented again.
use glam::{Vec2, Vec3};

fn num(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_nan() { lo } else { x.clamp(lo, hi) }
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = num((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

// ------------------------------------------------------------------ brushes
/// A stroke is a brush along a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    pub name: &'static str,
    /// Half width at 3 m from the lens, px at 1800 rows, 1..5.
    pub width: f32,
    /// How much of the width comes and goes along the stroke, 0..0.8.
    pub taper: f32,
    /// Share of the width the bristles may lose, 0..0.85. The rest is the core: it never breaks.
    pub dryness: f32,
    /// How far the edge wanders, px at 1800 rows, 0..2.
    pub wobble: f32,
    /// Ink laid down, 0.3..1.
    pub opacity: f32,
    /// Distance between strokes of a tone, x the page's tone period, 0.6..2.
    pub spacing: f32,
}

pub const MAX_BRUSHES: usize = 8;
/// Bounds of the six parameters, in the order of the fields.
pub const BRUSH_BOUNDS: [(f32, f32); 6] = [(1.0, 5.0), (0.0, 0.8), (0.0, 0.85), (0.0, 2.0), (0.3, 1.0), (0.6, 2.0)];
/// Widest border the ink pass can find: its quarter-resolution pre-pass looks this far for a colour edge.
pub const MAX_BORDER_PX: f32 = 6.0;

const fn b(name: &'static str, width: f32, taper: f32, dryness: f32, wobble: f32, opacity: f32, spacing: f32) -> Brush {
    Brush { name, width, taper, dryness, wobble, opacity, spacing }
}
pub const BRUSHES: [Brush; 8] = [
    b("technical pen", 2.0, 0.05, 0.0, 0.2, 1.0, 0.8),
    b("steel nib", 3.0, 0.45, 0.10, 0.5, 1.0, 0.9),
    b("sable", 4.6, 0.55, 0.35, 0.8, 0.95, 1.1),
    b("wet round", 3.8, 0.45, 0.05, 1.2, 0.80, 1.3),
    b("dry flat", 5.0, 0.50, 0.80, 1.4, 0.90, 1.25),
    b("felt marker", 4.6, 0.15, 0.20, 0.4, 0.90, 1.2),
    b("reed pen", 4.4, 0.55, 0.45, 1.6, 1.0, 1.1),
    b("charcoal", 5.0, 0.35, 0.85, 1.8, 0.75, 1.3),
];

impl Brush {
    pub fn values(&self) -> [f32; 6] {
        [self.width, self.taper, self.dryness, self.wobble, self.opacity, self.spacing]
    }
    /// Every value finite and inside its bounds.
    pub fn legal(self) -> Brush {
        let v: [f32; 6] = std::array::from_fn(|i| num(self.values()[i], BRUSH_BOUNDS[i].0, BRUSH_BOUNDS[i].1));
        b(self.name, v[0], v[1], v[2], v[3], v[4], v[5])
    }
    /// Reach of a shadow border into its shadow, px at 1800 rows. `swell` and `bristle` are noises 0..1 fixed to the world, `lens_m` the
    /// distance to the eye. Mirror: `cast_border` in ink_post.wgsl.
    pub fn border_px(&self, lens_m: f32, swell: f32, bristle: f32) -> f32 {
        let q = self.legal();
        let z = if lens_m.is_finite() { lens_m.max(0.5) } else { 1e3 };
        let far = (1.6 - 0.36 * (z / 3.0).log2()).clamp(0.35, 1.6);
        let press = 1.0 - q.taper * (1.0 - num(swell, 0.0, 1.0));
        (q.width * far * press * (1.0 - q.dryness * num(bristle, 0.0, 1.0))).min(MAX_BORDER_PX)
    }
}

/// What is printed inside the half tone of a level (it used to be dots everywhere).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LitTone {
    /// Clean paper: only the border and the shadow speak.
    Empty,
    Dots,
    Hatch,
    /// Flat, uneven, like watered ink.
    Wash,
}

/// Drawing hand of a level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    pub brush: usize,
    pub tone: LitTone,
}
pub fn hand_of(level: u32) -> Hand {
    use LitTone::*;
    let (brush, tone) = match level {
        // moonlit snow stays clean paper: only its shadows are hatched
        1 => (2, Empty),
        2 => (3, Wash),
        3 => (1, Dots),
        4 => (1, Wash),
        5 => (5, Dots),
        6 => (4, Hatch),
        7 => (4, Wash),
        8 => (0, Dots),
        9 => (5, Dots),
        10 => (6, Hatch),
        11 => (7, Wash),
        12 => (0, Empty),
        _ => (1, Dots),
    };
    Hand { brush, tone }
}

// ------------------------------------------------------------------ layers and operators
/// Fixed order of a page, bottom first. The passes keep it: cel (Wash..Cast), grade (Cast), ink (Tone, Line), flash (Light, Effect), letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layer { Paper, Wash, FormShadow, CastShadow, Tone, Line, Light, Effect, Letter }
impl Layer {
    pub const ORDER: [Layer; 9] = [Layer::Paper, Layer::Wash, Layer::FormShadow, Layer::CastShadow, Layer::Tone, Layer::Line, Layer::Light, Layer::Effect, Layer::Letter];
    /// How the layer meets what lies under it.
    pub fn blend(self) -> Blend {
        match self {
            Layer::Paper | Layer::Line | Layer::Effect | Layer::Letter => Blend::Cover,
            Layer::Wash | Layer::FormShadow | Layer::CastShadow | Layer::Tone => Blend::Multiply,
            Layer::Light => Blend::Screen,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blend { Cover, Multiply, Screen, Overlay }
/// One channel 0..1, `a` = opacity of the upper layer. Never leaves 0..1.
pub fn blend(op: Blend, under: f32, over: f32, a: f32) -> f32 {
    let (u, o, a) = (num(under, 0.0, 1.0), num(over, 0.0, 1.0), num(a, 0.0, 1.0));
    let full = match op {
        Blend::Cover => o,
        Blend::Multiply => u * o,
        Blend::Screen => 1.0 - (1.0 - u) * (1.0 - o),
        Blend::Overlay => if u < 0.5 { 2.0 * u * o } else { 1.0 - 2.0 * (1.0 - u) * (1.0 - o) },
    };
    mix(u, full, a)
}
/// Lay layers in the fixed order, whatever order they come in.
pub fn page(stack: &[(Layer, f32, f32)]) -> f32 {
    Layer::ORDER.iter().flat_map(|l| stack.iter().filter(move |s| s.0 == *l)).fold(1.0, |u, s| blend(s.0.blend(), u, s.1, s.2))
}

/// Shape operators on signed distances (negative inside). Port of wave 7 `ink::Op`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op { Or, And, Not, Xor, Nor }
const ABSENT: f32 = 1e4;
fn dist(d: f32) -> f32 {
    if d.is_nan() { ABSENT } else { d.clamp(-ABSENT, ABSENT) }
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-4 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}
/// Port of wave 7 `ink::combine`. `k` px rounds the joints like wet ink.
pub fn combine(op: Op, a: f32, b: f32, k: f32) -> f32 {
    let (a, b, k) = (dist(a), dist(b), if k.is_finite() { k.clamp(0.0, 100.0) } else { 0.0 });
    let or = |a, b| smin(a, b, k);
    let and = |a: f32, b: f32| -smin(-a, -b, k);
    match op {
        Op::Or => or(a, b),
        Op::And => and(a, b),
        Op::Not => and(a, -b),
        Op::Xor => and(or(a, b), -and(a, b)),
        Op::Nor => -or(a, b),
    }
}

// ------------------------------------------------------------------ colour script
/// One temperature and one accent per level, and how they move from calm to alarm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Script {
    /// -1 cold .. 1 warm.
    pub calm: f32,
    pub alarm: f32,
    /// Linear rgb: the one colour that stays when the others drain.
    pub accent: Vec3,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptLaw {
    /// Strength of the temperature, 0..0.5.
    pub temp: f32,
    /// Saturation lost by everything but the accent in full alarm, 0..0.5.
    pub drain: f32,
    /// Saturation the accent gains in full alarm, 0..0.5.
    pub lift: f32,
    /// Seconds to rise / fall, 0.1..20.
    pub rise_s: f32,
    pub fall_s: f32,
}
impl Default for ScriptLaw {
    fn default() -> Self {
        ScriptLaw { temp: 0.16, drain: 0.25, lift: 0.20, rise_s: 0.7, fall_s: 5.0 }
    }
}
pub fn script_of(level: u32) -> Script {
    let s = |calm: f32, alarm: f32, r: f32, g: f32, b: f32| Script { calm, alarm, accent: Vec3::new(r, g, b) };
    match level {
        1 => s(-0.35, -0.75, 1.0, 0.22, 0.05),
        2 => s(0.45, 0.10, 0.90, 0.05, 0.12),
        3 => s(0.10, 0.60, 1.0, 0.45, 0.02),
        4 => s(-0.15, -0.60, 1.0, 0.42, 0.03),
        5 => s(0.20, 0.65, 0.14, 1.0, 0.50),
        6 => s(0.35, 0.75, 0.75, 0.06, 0.03),
        7 => s(-0.10, 0.50, 0.95, 0.12, 0.02),
        8 => s(-0.20, -0.65, 1.0, 0.40, 0.08),
        9 => s(0.05, -0.55, 0.95, 0.02, 0.10),
        10 => s(0.30, 0.80, 0.02, 0.35, 0.60),
        11 => s(-0.45, -0.90, 1.0, 0.20, 0.0),
        12 => s(0.15, 0.15, 0.80, 0.05, 0.03),
        _ => s(0.05, 0.45, 0.85, 0.10, 0.03),
    }
}
pub fn luma(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}
/// Multiplier of a temperature. A grey keeps its brightness exactly.
pub fn tint(temp: f32, law: &ScriptLaw) -> Vec3 {
    let t = num(temp, -1.0, 1.0) * num(law.temp, 0.0, 0.5);
    let m = Vec3::new(1.0 + 1.1 * t, 1.0, 1.0 - 1.5 * t);
    m / luma(m)
}
/// The page colour (linear, 0..1) under the script. LUMINANCE IS KEPT, so the contrast of a man against his ground is what it was.
/// Mirror: `mood` in grade.wgsl.
pub fn graded(c: Vec3, s: &Script, danger: f32, law: &ScriptLaw) -> Vec3 {
    if !c.is_finite() {
        return Vec3::ZERO;
    }
    let c = c.clamp(Vec3::ZERO, Vec3::ONE);
    let (y, d) = (luma(c), num(danger, 0.0, 1.0));
    if y < 1e-5 {
        return c;
    }
    let hue = |v: Vec3| (v - luma(v)).normalize_or_zero();
    let near = smooth(0.6, 0.9, hue(c).dot(hue(s.accent))) * smooth(0.15, 0.5, (c - y).length() / y);
    let w = c * tint(mix(s.calm, s.alarm, d), law).lerp(Vec3::ONE, near);
    let sat = 1.0 + d * mix(-num(law.drain, 0.0, 0.5), num(law.lift, 0.0, 0.5), near);
    fit(w * (y / luma(w).max(1e-6)), y, sat)
}
/// Saturation `sat` round the grey `y`, taken back just far enough to stay inside 0..1. The luminance is `y`, always.
fn fit(c: Vec3, y: f32, sat: f32) -> Vec3 {
    let e = (c - y) * sat;
    let (hi, lo) = (e.max_element(), e.min_element());
    let k = (if hi > 1e-6 { (1.0 - y) / hi } else { 1.0 }).min(if lo < -1e-6 { y / -lo } else { 1.0 }).clamp(0.0, 1.0);
    y + e * k
}
/// Danger as the page shows it: quick up, slow down.
pub fn follow(now: f32, want: f32, dt: f32, law: &ScriptLaw) -> f32 {
    let (now, want) = (num(now, 0.0, 1.0), num(want, 0.0, 1.0));
    let tau = num(if want > now { law.rise_s } else { law.fall_s }, 0.1, 20.0);
    want + (now - want) * (-num(dt, 0.0, 1.0) / tau).exp()
}

// ------------------------------------------------------------------ rooms
/// What walls and a roof do to the drawing. Every value is what holds at enclosure 1; 0 is the outdoor page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLaw {
    /// Tone period, x outside, 0.5..1.
    pub tone: f32,
    /// Fog that is left, 0..1.
    pub fog: f32,
    /// How far a lamp pool leans to warm light, 0..1.
    pub warm: f32,
    /// Light a corner loses at most, 0..0.5.
    pub corner: f32,
    /// How far from the edge of a room its corner reaches, metres, 0.3..3.
    pub corner_m: f32,
}
impl Default for RoomLaw {
    fn default() -> Self {
        RoomLaw { tone: 0.62, fog: 0.0, warm: 0.45, corner: 0.16, corner_m: 1.4 }
    }
}
impl RoomLaw {
    pub const LOW: RoomLaw = RoomLaw { tone: 0.5, fog: 0.0, warm: 0.0, corner: 0.0, corner_m: 0.3 };
    pub const HIGH: RoomLaw = RoomLaw { tone: 1.0, fog: 1.0, warm: 1.0, corner: 0.5, corner_m: 3.0 };
    /// (tone period, fog, warmth) factors at enclosure `k`.
    pub fn at(&self, k: f32) -> [f32; 3] {
        let k = num(k, 0.0, 1.0);
        [mix(1.0, num(self.tone, 0.5, 1.0), k), mix(1.0, num(self.fog, 0.0, 1.0), k), num(self.warm, 0.0, 1.0) * k]
    }
    /// 0..1 share of a corner at `p` on the skin of the room `lo..hi`: a wall is near one face, a corner near two.
    /// Mirror: `corner` in grade.wgsl.
    pub fn corner_at(&self, p: Vec3, lo: Vec3, hi: Vec3) -> f32 {
        if !p.is_finite() || !lo.is_finite() || !hi.is_finite() || p.cmplt(lo - 0.4).any() || p.cmpgt(hi + 0.4).any() {
            return 0.0;
        }
        let d = (p - lo).min(hi - p).max(Vec3::ZERO);
        // the middle one of the three distances
        let mid = d.x.min(d.y).max(d.z.min(d.x.max(d.y)));
        // two flat steps: a printed corner, not a gradient
        let c = 1.0 - smooth(0.25, 0.25 + num(self.corner_m, 0.3, 3.0), mid);
        0.5 * smooth(0.28, 0.32, c) + 0.5 * smooth(0.76, 0.80, c)
    }
}
/// Volumes under one roof that touch become one room: a house with a stairwell is several slabs, but its ceiling has no wall across it.
/// Only where the common box is mostly theirs. In place, returns how many are left.
pub fn rooms(b: &mut [(Vec3, Vec3)]) -> usize {
    let mut n = b.len();
    let area = |q: &(Vec3, Vec3)| (q.1.x - q.0.x).max(0.0) * (q.1.z - q.0.z).max(0.0);
    let mut i = 0;
    while i < n {
        let hit = (0..n).filter(|j| *j != i).find(|&j| {
            let (p, q) = (b[i], b[j]);
            let (lo, hi) = (p.0.max(q.0), p.1.min(q.1));
            let one = (p.0.min(q.0), p.1.max(q.1));
            let level = (p.0.y - q.0.y).abs() < 0.3 && (p.1.y - q.1.y).abs() < 0.5;
            level && hi.x - lo.x > -0.15 && hi.z - lo.z > -0.15 && (hi.x - lo.x).max(hi.z - lo.z) > 0.8 && area(&one) <= 1.4 * (area(&p) + area(&q))
        });
        match hit {
            Some(j) => {
                b[i] = (b[i].0.min(b[j].0), b[i].1.max(b[j].1));
                n -= 1;
                b.swap(j, n);
                i = 0;
            }
            None => i += 1,
        }
    }
    n
}

// ------------------------------------------------------------------ beams
/// A searchlight as it is drawn: a hard core, a hatched rim, a few dust marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BeamLaw {
    /// Light laid over what is behind the core, 0..0.6.
    pub core: f32,
    /// The same for a stroke of the rim, 0..0.6.
    pub rim: f32,
    /// Strokes from the core to the edge, 1..8.
    pub strokes: f32,
    /// Share of the dust cells that hold a mark, 0..0.3.
    pub dust: f32,
}
impl Default for BeamLaw {
    fn default() -> Self {
        BeamLaw { core: 0.30, rim: 0.24, strokes: 4.0, dust: 0.10 }
    }
}
/// Width of the lamp's own glass, the beam's radius at the lens, m. Mirror: `r0` in flash.wgsl.
pub const BEAM_GLASS: f32 = 0.30;
/// Way out of the light over which the lit air comes back, m.
pub const BEAM_AIR_M: f32 = 3.0;
/// Share 0..1 of the beam's air that is drawn. `who` = lens and agent, seen from the lamp; the beam runs along `axis` with `tan` of its
/// half angle and is `len` metres long. With one of them in the light nothing: there the air lies over the page and hides the edge
/// of the pool, the one thing he must see to get out. The lit ground stays, it is no part of the air.
pub fn beam_air(who: &[Vec3], axis: Vec3, tan: f32, len: f32) -> f32 {
    let out = |p: &Vec3| {
        let z = p.dot(axis);
        let r = (*p - axis * z).length();
        (r - BEAM_GLASS - tan * z.max(0.0)).max(-z).max(z - len)
    };
    smooth(0.0, BEAM_AIR_M, num(who.iter().map(out).fold(1e3, f32::min), 0.0, 1e3))
}
/// How far from the axis a sight line passes, 0 through the middle .. 1 at the edge, from the length it runs inside the cone over the
/// cone's own width there. A wall that cuts the line short pushes it outward, so the beam thins against what it touches.
/// Mirror: `beams` in flash.wgsl.
pub fn beam_off(chord: f32, width: f32) -> f32 {
    let c = num(chord / width.max(1e-3), 0.0, 1.0);
    (1.0 - c * c).max(0.0).sqrt()
}
/// (core, rim stroke) coverage 0..1 at `off` with the core ending at `inner`. Strokes run from the lamp outward and thin to the edge.
pub fn beam_ink(off: f32, inner: f32, aa: f32, law: &BeamLaw) -> (f32, f32) {
    let (m, inner, aa) = (num(off, 0.0, 1.0), num(inner, 0.05, 0.95), num(aa, 1e-4, 0.5));
    let core = 1.0 - smooth(inner - aa, inner + aa, m);
    let u = (m - inner) / (1.0 - inner);
    if u <= 0.0 || u >= 1.0 {
        return (core, 0.0);
    }
    let n = num(law.strokes, 1.0, 8.0);
    let w = 0.36 * (1.0 - u);
    let a = (n * aa / (1.0 - inner)).min(0.5);
    let x = ((u * n).fract() - 0.5).abs();
    (core, (1.0 - smooth(w - a, w + a, x)) * smooth(0.0, 0.05, 1.0 - u))
}

// ------------------------------------------------------------------ the blow
/// Grammar of a hit: anticipation, contact, follow-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlowLaw {
    /// Impulse that fills the page with lines, N s, 10..500.
    pub full_ns: f32,
    /// Empty middle round the contact, share of the frame height, 0.12..0.4.
    pub hole: f32,
    /// How long one inverted picture stands, ms, 16..40.
    pub picture_ms: f32,
    /// Lines thin out over this, ms, 60..300.
    pub follow_ms: f32,
    /// Pause of the lightest and of the heaviest blow, ms, 50..110.
    pub pause_ms: (f32, f32),
}
impl Default for BlowLaw {
    fn default() -> Self {
        BlowLaw { full_ns: 120.0, hole: 0.15, picture_ms: 22.0, follow_ms: 150.0, pause_ms: (50.0, 110.0) }
    }
}
impl BlowLaw {
    pub const LOW: BlowLaw = BlowLaw { full_ns: 10.0, hole: 0.12, picture_ms: 16.0, follow_ms: 60.0, pause_ms: (50.0, 50.0) };
    pub const HIGH: BlowLaw = BlowLaw { full_ns: 500.0, hole: 0.4, picture_ms: 40.0, follow_ms: 300.0, pause_ms: (110.0, 110.0) };
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Beat {
    /// The page is its own negative.
    Contact,
    /// Ink lines only, 1 at the contact .. 0 gone.
    Follow(f32),
    Over,
}
/// One picture turned to its negative, two for a heavy blow.
pub fn inverted(strength: f32) -> u8 {
    1 + (num(strength, 0.0, 1.0) >= 0.7) as u8
}
/// What the page shows `ms` after the contact. `flash` = the page's flash limiter allowed the negative; without it the lines still come.
pub fn beat(ms: f32, strength: f32, flash: bool, law: &BlowLaw) -> Beat {
    let t0 = if flash { inverted(strength) as f32 * num(law.picture_ms, 16.0, 40.0) } else { 0.0 };
    let (ms, follow) = (num(ms, 0.0, 1e6), num(law.follow_ms, 60.0, 300.0));
    if ms < t0 {
        Beat::Contact
    } else if ms < t0 + follow {
        let u = 1.0 - (ms - t0) / follow;
        Beat::Follow(u * u)
    } else {
        Beat::Over
    }
}
/// Share of the focus lines a blow gets.
pub fn density(impulse_ns: f32, law: &BlowLaw) -> f32 {
    num(num(impulse_ns, 0.0, 1e6) / num(law.full_ns, 10.0, 500.0), 0.0, 1.0).powf(0.7)
}
pub fn pause_ms(strength: f32, law: &BlowLaw) -> f32 {
    mix(num(law.pause_ms.0, 50.0, 110.0), num(law.pause_ms.1, 50.0, 110.0), num(strength, 0.0, 1.0))
}
/// Focus line `i` of `n`: (unit direction from the contact, distance of its tip from the contact in frame heights). `jag` 0..1 per line.
/// The tip never comes nearer than `hole`. `u` = `Beat::Follow`: lines draw back to the rim of the page as they fade.
pub fn focus(i: usize, n: usize, jag: f32, u: f32, law: &BlowLaw) -> (Vec2, f32) {
    let j = num(jag, 0.0, 1.0);
    let a = (i as f32 + 0.5 + (j - 0.5) * 0.7) / n.max(1) as f32 * std::f32::consts::TAU;
    (Vec2::new(a.cos(), a.sin()), num(law.hole, 0.12, 0.4) * (1.0 + 0.7 * j) + 0.5 * (1.0 - num(u, 0.0, 1.0)))
}
/// Wind-up before the contact, `t01` 0..1: how far lines have gathered at the rim of the page.
pub fn gather(t01: f32) -> f32 {
    smooth(0.15, 1.0, num(t01, 0.0, 1.0))
}
/// Echo `k` of `n` behind a fast limb, 0 = newest: thickness of the drawn copy, x the limb. Nothing below 4 m/s.
pub fn echo(k: usize, n: usize, speed: f32) -> f32 {
    let fast = smooth(4.0, 8.0, num(speed, 0.0, 100.0));
    fast * (0.95 - 0.45 * k as f32 / n.max(1) as f32).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    const BAD: [f32; 6] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -3.0, 0.0, 1e9];
    const STEPS: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

    #[test]
    fn brush_table_is_small_legal_and_every_hand_differs_from_its_neighbour() {
        assert!(BRUSHES.len() <= MAX_BRUSHES);
        for q in BRUSHES {
            assert_eq!(q, q.legal(), "{} leaves its bounds", q.name);
        }
        for l in 0..=12 {
            assert!(hand_of(l).brush < BRUSHES.len());
            assert_ne!(hand_of(l), hand_of(l + 1), "levels {l} and {} are drawn alike", l + 1);
        }
        for t in [LitTone::Empty, LitTone::Dots, LitTone::Hatch, LitTone::Wash] {
            assert!((0..=12).any(|l| hand_of(l).tone == t), "{t:?} is never used");
        }
    }

    #[test]
    fn brush_border_is_bounded_thins_with_distance_and_keeps_its_core() {
        let mut all: Vec<Brush> = BRUSHES.to_vec();
        for pick in 0..64 {
            let v: Vec<f32> = (0..6).map(|i| if pick >> i & 1 == 0 { BRUSH_BOUNDS[i].0 } else { BRUSH_BOUNDS[i].1 }).collect();
            all.push(b("corner", v[0], v[1], v[2], v[3], v[4], v[5]));
        }
        all.extend(BAD.map(|x| b("bad", x, x, x, x, x, x)));
        for q in &all {
            for z in [0.5, 3.0, 10.0, 60.0].into_iter().chain(BAD) {
                for s in STEPS.into_iter().chain(BAD) {
                    for d in STEPS.into_iter().chain(BAD) {
                        let r = q.border_px(z, s, d);
                        assert!((0.0..=MAX_BORDER_PX).contains(&r), "{q:?} {z} {s} {d}: {r}");
                    }
                    let core = q.border_px(z, s, 1.0);
                    assert!(core > 0.0 && core >= q.border_px(z, s, 0.0) * 0.149, "{} breaks", q.name);
                }
            }
            assert!(q.border_px(3.0, 1.0, 0.0) >= q.border_px(30.0, 1.0, 0.0));
        }
        // a dry brush is ragged, a pen is not
        let rag = |i: usize| BRUSHES[i].border_px(3.0, 1.0, 0.0) - BRUSHES[i].border_px(3.0, 1.0, 1.0);
        assert!(rag(4) > 3.0 && rag(0) < 0.01);
    }

    #[test]
    fn brush_layers_keep_their_order_and_operators_stay_inside() {
        assert!(Layer::ORDER.windows(2).all(|w| w[0] < w[1]));
        let a = [(Layer::Line, 0.0, 1.0), (Layer::Light, 0.4, 1.0), (Layer::CastShadow, 0.5, 1.0)];
        let mut b2 = a;
        b2.reverse();
        assert_eq!(page(&a), page(&b2), "the order of arrival must not matter");
        // light laid under the line instead of over it would give 0
        assert!((page(&a) - 0.4).abs() < 1e-6);
        for op in [Blend::Cover, Blend::Multiply, Blend::Screen, Blend::Overlay] {
            for u in STEPS.into_iter().chain(BAD) {
                for o in STEPS.into_iter().chain(BAD) {
                    for x in STEPS.into_iter().chain(BAD) {
                        assert!((0.0..=1.0).contains(&blend(op, u, o, x)), "{op:?} {u} {o} {x}");
                    }
                }
            }
        }
        for u in STEPS {
            assert!(blend(Blend::Multiply, u, 0.5, 1.0) <= u && blend(Blend::Screen, u, 0.5, 1.0) >= u);
        }
    }

    #[test]
    fn brush_shape_operators_keep_their_truth_table() {
        let ops = [Op::Or, Op::And, Op::Not, Op::Xor, Op::Nor];
        for (a, c) in [(-5.0, -3.0), (-5.0, 3.0), (5.0, -3.0), (5.0, 3.0)] {
            let (x, y) = (a < 0.0, c < 0.0);
            for (op, want) in ops.into_iter().zip([x || y, x && y, x && !y, x != y, !(x || y)]) {
                assert_eq!(combine(op, a, c, 0.0) < 0.0, want, "{op:?} {a} {c}");
            }
        }
        for op in ops {
            for a in BAD {
                for c in BAD {
                    assert!(combine(op, a, c, a).is_finite(), "{op:?} {a} {c}");
                }
            }
        }
    }

    fn wcag(a: f32, b: f32) -> f32 {
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn script_never_lowers_the_contrast_of_a_man_against_his_ground() {
        let laws = [ScriptLaw::default(), ScriptLaw { temp: 0.0, drain: 0.0, lift: 0.0, rise_s: 0.1, fall_s: 0.1 }, ScriptLaw { temp: 0.5, drain: 0.5, lift: 0.5, rise_s: 20.0, fall_s: 20.0 }];
        let g = [0.0f32, 0.02, 0.1, 0.3, 0.6, 1.0];
        let page: Vec<Vec3> = (0..216).map(|i| Vec3::new(g[i / 36], g[i / 6 % 6], g[i % 6])).collect();
        let mut worst = f32::MAX;
        for law in &laws {
            for l in 0..=12 {
                let s = script_of(l);
                for d in STEPS {
                    let out: Vec<Vec3> = page.iter().map(|c| graded(*c, &s, d, law)).collect();
                    for (c, o) in page.iter().zip(&out) {
                        assert!(o.is_finite() && o.min_element() >= -1e-5 && o.max_element() <= 1.0 + 1e-5, "M{l} {c} -> {o}");
                        assert!((luma(*c) - luma(*o)).abs() < 1e-4, "M{l} danger {d}: {c} -> {o} changes its value");
                    }
                    for i in (0..page.len()).step_by(7) {
                        for j in (0..page.len()).step_by(11) {
                            worst = worst.min(wcag(luma(out[i]), luma(out[j])) / wcag(luma(page[i]), luma(page[j])));
                        }
                    }
                }
            }
        }
        println!("CONTRAST after / before, worst pair: {worst:.4}");
        assert!(worst > 0.995);
        assert_eq!(graded(Vec3::NAN, &script_of(1), 0.5, &laws[0]), Vec3::ZERO);
    }

    #[test]
    fn script_moves_a_little_and_differs_from_level_to_level() {
        let law = ScriptLaw::default();
        let grey = Vec3::splat(0.3);
        for l in 0..=12u32 {
            let s = script_of(l);
            assert!(s.calm.abs() <= 1.0 && s.alarm.abs() <= 1.0);
            let (a, b) = (graded(grey, &s, 0.0, &law), graded(grey, &s, 1.0, &law));
            let move_ = (a - b).abs().max_element() / 0.3;
            assert!(move_ < 0.20, "M{l} jumps by {move_}");
            assert!(l == 12 || move_ > 0.03, "M{l}: alarm looks like calm ({move_})");
        }
        // everything drains in alarm but the accent
        let sat = |c: Vec3| (c.max_element() - c.min_element()) / c.max_element();
        let s = script_of(1);
        let (blue, red) = (Vec3::new(0.05, 0.08, 0.30), s.accent * 0.5);
        assert!(sat(graded(red, &s, 1.0, &law)) >= sat(red) - 1e-4);
        assert!(sat(graded(blue, &s, 1.0, &law)) < sat(graded(blue, &s, 0.0, &law)));
        let (mut up, mut down) = (0.0, 1.0);
        for _ in 0..60 {
            up = follow(up, 1.0, 1.0 / 60.0, &law);
            down = follow(down, 0.0, 1.0 / 60.0, &law);
        }
        assert!(up > 0.7 && down > 0.75, "alarm comes fast ({up}) and leaves slowly ({down})");
        assert!((0.0..=1.0).contains(&follow(f32::NAN, f32::NAN, f32::NAN, &law)));
    }

    #[test]
    fn brush_rooms_change_smoothly_and_only_their_corners_go_dark() {
        let (lo, hi) = (Vec3::ZERO, Vec3::new(10.0, 3.2, 8.0));
        for law in [RoomLaw::LOW, RoomLaw::default(), RoomLaw::HIGH] {
            assert_eq!(law.at(0.0), [1.0, 1.0, 0.0], "outside is wave 6");
            let mut last = law.at(0.0);
            for i in 1..=100 {
                let now = law.at(i as f32 / 100.0);
                assert!(now.iter().zip(last).all(|(a, b)| (a - b).abs() <= 0.0101), "a jump in the doorway");
                last = now;
            }
            for k in BAD {
                assert!(law.at(k).iter().all(|v| (0.0..=1.0).contains(v)));
                assert!((0.0..=1.0).contains(&law.corner_at(Vec3::splat(k), lo, hi)));
            }
            assert!(law.corner_at(Vec3::new(0.1, 0.1, 4.0), lo, hi) > 0.99, "wall meets floor");
            assert_eq!(law.corner_at(Vec3::new(20.0, 0.0, 4.0), lo, hi), 0.0, "outside the room");
        }
        let law = RoomLaw::default();
        assert_eq!(law.corner_at(Vec3::new(5.0, 0.0, 4.0), lo, hi), 0.0, "middle of the floor");
        assert!(law.corner_at(Vec3::new(0.0, 1.6, 4.0), lo, hi) < 0.02, "middle of a wall");
    }

    #[test]
    fn brush_a_stairwell_does_not_cut_a_room_in_two() {
        let v = Vec3::new;
        // the ground floor of a 10 x 10 m house: three slabs round the hole of the stairs, and an awning next door
        let house = [(v(0.0, 0.0, 0.0), v(10.0, 3.2, 2.0)), (v(1.5, 0.0, 2.0), v(10.0, 3.2, 10.0)), (v(0.0, 0.0, 8.0), v(1.5, 3.2, 10.0)), (v(12.0, 0.0, 0.0), v(14.0, 2.5, 3.0))];
        for turn in 0..4 {
            let mut b2 = house;
            b2.rotate_left(turn);
            let n = rooms(&mut b2);
            assert_eq!(n, 2);
            assert!(b2[..n].contains(&(v(0.0, 0.0, 0.0), v(10.0, 3.2, 10.0))), "{b2:?}");
        }
        assert_eq!(rooms(&mut []), 0);
        // two far wings of an L keep their own corners
        let mut l = [(v(0.0, 0.0, 0.0), v(20.0, 3.0, 2.0)), (v(0.0, 0.0, 2.0), v(2.0, 3.0, 20.0))];
        assert_eq!(rooms(&mut l), 2);
    }

    #[test]
    fn brush_beams_have_a_hard_core_a_broken_rim_and_end_at_their_edge() {
        let lows = BeamLaw { core: 0.0, rim: 0.0, strokes: 1.0, dust: 0.0 };
        let highs = BeamLaw { core: 0.6, rim: 0.6, strokes: 8.0, dust: 0.3 };
        for law in [lows, BeamLaw::default(), highs] {
            for m in STEPS.into_iter().chain(BAD) {
                for inner in STEPS.into_iter().chain(BAD) {
                    let (c, r) = beam_ink(m, inner, 0.01, &law);
                    assert!((0.0..=1.0).contains(&c) && (0.0..=1.0).contains(&r));
                }
            }
        }
        let law = BeamLaw::default();
        assert_eq!(beam_ink(0.0, 0.6, 0.005, &law).0, 1.0);
        assert_eq!(beam_ink(1.0, 0.6, 0.005, &law), (0.0, 0.0));
        let row: Vec<bool> = (0..400).map(|i| beam_ink(0.61 + 0.38 * i as f32 / 400.0, 0.6, 0.004, &law).1 > 0.5).collect();
        assert!(row.windows(2).filter(|w| w[0] != w[1]).count() >= 6, "the rim is hatched, not a gradient");
        // a line through the middle, one along the edge, one cut in half by a wall
        assert!(beam_off(2.0, 2.0) < 1e-3 && beam_off(0.0, 2.0) == 1.0 && beam_off(1.0, 2.0) > 0.8);
        assert!((0.0..=1.0).contains(&beam_off(f32::NAN, f32::NAN)));
    }

    #[test]
    fn brush_blow_pauses_50_to_110_ms_inverts_once_or_twice_and_always_ends() {
        for law in [BlowLaw::LOW, BlowLaw::default(), BlowLaw::HIGH] {
            for s in STEPS.into_iter().chain(BAD) {
                assert!((50.0..=110.0).contains(&pause_ms(s, &law)));
                assert!((1..=2).contains(&inverted(s)));
                for flash in [false, true] {
                    let (mut neg, mut end, mut last) = (0, 0, f32::MAX);
                    for ms in 0..1000 {
                        match beat(ms as f32, s, flash, &law) {
                            Beat::Contact => {
                                assert_eq!(end, 0, "the negative came back");
                                neg += 1;
                            }
                            Beat::Follow(u) => {
                                assert!((0.0..=1.0).contains(&u) && u <= last);
                                last = u;
                                end = ms;
                            }
                            Beat::Over => {}
                        }
                    }
                    assert!(neg <= 80 && end < 400 && (flash || neg == 0), "{neg} ms negative, ends at {end}");
                }
            }
            for i in BAD {
                assert!((0.0..=1.0).contains(&density(i, &law)));
            }
        }
        assert!(density(90.0, &BlowLaw::default()) > density(20.0, &BlowLaw::default()));
    }

    #[test]
    fn brush_focus_lines_leave_the_contact_free() {
        for law in [BlowLaw::LOW, BlowLaw::default(), BlowLaw::HIGH] {
            for i in 0..44 {
                for j in STEPS.into_iter().chain(BAD) {
                    for u in STEPS.into_iter().chain(BAD) {
                        let (d, r) = focus(i, 44, j, u, &law);
                        assert!((d.length() - 1.0).abs() < 1e-4 && (0.12..=1.3).contains(&r), "line {i}: {r}");
                    }
                }
            }
        }
    }

    #[test]
    fn brush_echoes_follow_only_a_fast_limb_and_thin_out() {
        assert_eq!(echo(0, 3, 2.0), 0.0);
        assert!(echo(0, 3, 9.0) > echo(1, 3, 9.0) && echo(1, 3, 9.0) > echo(2, 3, 9.0) && echo(2, 3, 9.0) > 0.0);
        for s in BAD {
            assert!((0.0..=1.0).contains(&echo(0, 0, s)) && (0.0..=1.0).contains(&gather(s)));
        }
    }
}
