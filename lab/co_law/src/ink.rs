//! INK: shapes of shadow and light, boolean operators, edge definition, star field, lamp pools. Owner: INK.
//!
//! Shapes are signed distances (px at 1800 rows, or metres): negative inside, `ABSENT` = the shape is not there.
//! Sky and lamp directions are world space: +Y up, -Z north, +X east. Every mask returns 0..1.
use crate::tunable;
use glam::{Vec2, Vec3};
use std::f32::consts::PI;

pub const ABSENT: f32 = 1e4;

tunable!(InkLaw, "ink", {
    line_px = 2.6, 1.0, 6.0, "px", "heavier drawn line round every shadow";
    k_line = 1.0, 0.0, 2.0, "x", "this level draws its shadow borders heavier";
    throw_m = 3.0, 0.5, 12.0, "m", "the border stays crisp farther from the thing that casts";
    dry = 0.7, 0.0, 1.0, "ratio", "borders break into bristles more";
    smooth_px = 6.0, 0.0, 30.0, "px", "corners between two shadows fill like wet ink";
    light_cov = 0.10, 0.0, 0.25, "ratio", "more printed tone inside the light";
    tone_cov = 0.45, 0.1, 0.7, "ratio", "darker printed tone inside the shadow";
    tone_px = 13.0, 5.0, 40.0, "px", "coarser printed tone";
    guard_px = 3.0, 1.5, 8.0, "px", "thicker line that keeps a man apart from what is behind him";
});
tunable!(SkyLaw, "sky", {
    density = 0.35, 0.0, 0.74, "ratio", "more stars";
    star_px = 1.8, 0.5, 2.3, "px", "larger stars";
    band_w = 0.20, 0.05, 0.6, "ratio", "wider milky band";
    k_band = 1.0, 0.0, 2.0, "x", "more stars inside the milky band";
    line_px = 1.6, 0.5, 5.0, "px", "heavier constellation, engraving and trail lines";
    engrave_deg = 1.6, 0.6, 6.0, "deg", "engraved lines stand farther apart";
    wash = 0.5, 0.0, 1.0, "ratio", "larger brushed and washed areas";
});
tunable!(LampLaw, "lamp", {
    cut_deg = 58.0, 15.0, 85.0, "deg", "the shade lets the light out wider";
    soft = 0.10, 0.02, 0.6, "ratio", "softer rim of the pool";
    reach_m = 16.0, 3.0, 40.0, "m", "the lamp carries farther";
    k_mast = 1.0, 0.0, 2.0, "x", "wider shadow of the lamp's own mast";
});

pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
/// `clamp` keeps NaN; this gives `lo` for it.
fn num(x: f32, lo: f32, hi: f32) -> f32 {
    if x.is_nan() { lo } else { x.clamp(lo, hi) }
}
/// Any input that is not a number means "no shape here".
fn dist(d: f32) -> f32 {
    if d.is_nan() { ABSENT } else { d.clamp(-ABSENT, ABSENT) }
}

// ------------------------------------------------------------------ E1 shape algebra
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// a or b.
    Or,
    /// Only where both are.
    And,
    /// a with b cut out of it. The plain NOT of one shape is `-d`.
    Not,
    /// One of the two, never both: where they cross, the ink turns to paper.
    Xor,
    /// Neither: everything except the two.
    Nor,
}

/// Smooth minimum; never above `min(a, b)`, never more than k / 4 below it. k = 0 is the exact minimum.
fn smin(a: f32, b: f32, k: f32) -> f32 {
    if k <= 1e-4 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// The combined signed shape. The sign is exact for k = 0; k > 0 moves a border by at most k / 4 for Or, And, Not, Nor and
/// k / 2 for Xor.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface { Stone, Cloth, Snow, Metal, Wet, Glass }
impl Surface {
    pub const ALL: [Surface; 6] = [Surface::Stone, Surface::Cloth, Surface::Snow, Surface::Metal, Surface::Wet, Surface::Glass];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink { Brush, Dots, Engraving, Wash }
impl Ink {
    pub const ALL: [Ink; 4] = [Ink::Brush, Ink::Dots, Ink::Engraving, Ink::Wash];
}

/// tone = ((cast `join` form) `light` highlight) `refl` reflection; black = (cast `black` form) kept inside the tone.
/// `light` None = no highlight on this surface; `black` None = this ink never prints solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule { pub join: Op, pub light: Option<Op>, pub refl: Op, pub black: Option<Op> }

/// E1 / E2: the table. STYLE picks the ink of a level, the material gives the surface.
pub fn rule(s: Surface, i: Ink) -> Rule {
    use Op::*;
    let black = match i {
        Ink::Brush => Some(Or),
        // where two shadows lie on each other
        Ink::Dots | Ink::Engraving => Some(And),
        Ink::Wash => None,
    };
    // a pane is a pale, even tone: solid black in it hid the man behind it (WORDS' review)
    let black = if s == Surface::Glass { None } else { black };
    let (join, light, refl) = match s {
        Surface::Stone => (Or, Some(Not), Or),
        Surface::Cloth => (Or, None, Or),
        // snow bounces light back: form shadow and cast shadow cancel where they cross
        Surface::Snow => (Xor, Some(Not), Or),
        Surface::Metal => (Or, Some(Xor), Xor),
        Surface::Wet => (Or, Some(Not), Xor),
        // a pane is toned where there is NEITHER light NOR reflection; shadows do not show on it
        Surface::Glass => (Or, None, Nor),
    };
    Rule { join, light, refl, black }
}

/// The four drawn shapes at one point.
#[derive(Clone, Copy, Debug)]
pub struct Shapes { pub cast: f32, pub form: f32, pub light: f32, pub refl: f32 }

/// (tone shape, solid black shape), black always inside tone.
pub fn print_shapes(s: Surface, i: Ink, q: &Shapes, law: &InkLaw) -> (f32, f32) {
    let (r, k) = (rule(s, i), law.smooth_px);
    let body = combine(r.join, q.cast, q.form, k);
    let lit = if s == Surface::Glass { q.light } else { r.light.map_or(body, |op| combine(op, body, q.light, 0.0)) };
    let tone = combine(r.refl, lit, q.refl, 0.0);
    let black = r.black.map_or(ABSENT, |op| combine(op, q.cast, q.form, k).max(tone));
    (tone, black)
}

/// Coverage of a shape at one pixel, 0..1, edge one pixel wide.
pub fn fill(d_px: f32) -> f32 {
    (0.5 - dist(d_px)).clamp(0.0, 1.0)
}

// ------------------------------------------------------------------ E3 borders and tones
/// (half width px, dryness 0..1) of a shadow border: heavy and wet at the foot of what casts it, thin and dry far along the
/// throw, thinner with distance to the lens. Width 0..`2 * 2 * 1.6 * line_px`.
pub fn border_width_px(throw_m: f32, lens_m: f32, law: &InkLaw) -> (f32, f32) {
    let t = if throw_m.is_finite() { (throw_m / law.throw_m).clamp(0.0, 1.0) } else { 1.0 };
    let z = if lens_m.is_finite() { lens_m.max(0.5) } else { 1e3 };
    // same taper as ink_post.wgsl `taper`
    let taper = (1.6 - 0.36 * (z / 3.0).log2()).clamp(0.35, 1.6);
    (law.line_px * law.k_line * taper * mix(1.0, 0.45, t), law.dry * t)
}

/// A stroke of half width `w` px along a border. `along_px` runs with it. 0..1, exactly 0 from `w` on.
/// Dryness eats bristle lanes from the outer side; the core line `w * (1 - dry)` never breaks.
pub fn dry_brush(d_px: f32, along_px: f32, w: f32, dry: f32) -> f32 {
    let (d, w, dry) = (dist(d_px).abs(), num(w, 0.0, 100.0), num(dry, 0.0, 1.0));
    if w < 1e-3 || d >= w {
        return 0.0;
    }
    let along = num(along_px, -1e6, 1e6);
    let edge = ((w - d) / w.min(1.0)).min(1.0);
    let out = ((d / w - (1.0 - dry)) / dry.max(1e-3)).clamp(0.0, 1.0);
    let n = noise2(Vec2::new(along / 26.0, dist(d_px) / 1.3 + 40.0));
    edge * if out <= 0.0 { 1.0 } else { smooth(-0.08, 0.08, n - 0.15 - 0.6 * out) }
}

/// The printed pattern of an ink at page or world position `p` (px), 0..1, mean close to `cov` (0..0.7).
pub fn tone(i: Ink, p: Vec2, cov: f32, law: &InkLaw) -> f32 {
    let (c, cell) = (num(cov, 0.0, 0.7), law.tone_px);
    if c <= 0.0 {
        return 0.0;
    }
    let p = Vec2::new(num(p.x, -1e6, 1e6), num(p.y, -1e6, 1e6));
    let r = Vec2::new(p.x + p.y, p.y - p.x) * std::f32::consts::FRAC_1_SQRT_2 / cell;
    let line = |x: f32, w: f32| ((0.5 * w - (x - x.floor() - 0.5).abs()) * cell + 0.5).clamp(0.0, 1.0);
    match i {
        Ink::Dots => fill(((r - r.floor() - 0.5).length() - (c / PI).sqrt()) * cell),
        // thick and thin with the hand
        Ink::Engraving => line(r.y, (c * (0.7 + 0.6 * noise2(r * 0.35))).min(0.9)),
        Ink::Brush => line(r.y * 0.5, c * 1.385) * smooth(0.2, 0.5, noise2(Vec2::new(r.x * 0.5, r.y * 6.0))),
        Ink::Wash => c * (0.6 + 0.8 * noise2(r * 0.12)),
    }
}

/// Ink 0..1 of one surface point. `quiet` = GROUND's factor for signs (1 = tone allowed). Solid black and borders ignore it.
#[allow(clippy::too_many_arguments)]
pub fn ink_at(s: Surface, i: Ink, q: &Shapes, p: Vec2, throw_m: f32, lens_m: f32, quiet: f32, law: &InkLaw) -> f32 {
    let (t, b) = print_shapes(s, i, q, law);
    let quiet = if quiet.is_finite() { quiet.clamp(0.0, 1.0) } else { 1.0 };
    // tone inside the light too, but the core of a highlight stays clean paper
    let clean = smooth(0.0, 12.0, dist(q.light));
    let full = if s == Surface::Glass { 0.4 * law.tone_cov } else { law.tone_cov };
    let cov = mix(law.light_cov.min(full) * clean, full, fill(t)) * quiet;
    let (w, dry) = border_width_px(throw_m, lens_m, law);
    tone(i, p, cov, law).max(fill(b)).max(dry_brush(t, p.x + p.y, w, dry)).clamp(0.0, 1.0)
}

/// Decision 5: a man's outline wins over every rule. Ink of the contour line between a figure and what is behind it.
/// `man`, `behind` = MEAN ink of the two sides (the cel band, never the printed pattern, or the line would flicker).
/// Black line, or a line of bare paper when both sides are dark. It always differs from at least one side by 0.5 or more.
pub fn contour_ink(man: f32, behind: f32) -> f32 {
    if man > 0.5 && behind > 0.5 { 0.0 } else { 1.0 }
}
/// The page with the contour laid last. `d_man_px` = signed distance to the man's outline.
pub fn outline_guard(page: f32, man: f32, behind: f32, d_man_px: f32, law: &InkLaw) -> f32 {
    mix(num(page, 0.0, 1.0), contour_ink(man, behind), fill(dist(d_man_px).abs() - 0.5 * law.guard_px))
}

/// E7: a reflection drawn as a cut-out: the mirrored shape sliced by calm lines that open with the distance from its foot.
/// `below_px` = how far under the waterline or the foot. Returns a signed shape for `Shapes::refl`.
pub fn reflection(d_mirror: f32, below_px: f32, law: &InkLaw) -> f32 {
    let y = if below_px.is_finite() { below_px.max(0.0) } else { 0.0 };
    let row = law.tone_px * 1.5;
    let gap = 0.42 * smooth(0.0, 30.0 * row, y) * row;
    combine(Op::Not, d_mirror, ((y / row).fract() - 0.5).abs() * row - gap, 0.0)
}

// ------------------------------------------------------------------ noise
/// Port of `hash21` in grade.wgsl.
pub fn hash21(p: Vec2) -> f32 {
    let mut q = p * Vec2::new(123.34, 456.21);
    q -= q.floor();
    q += q.dot(q + 45.32);
    (q.x * q.y).rem_euclid(1.0)
}
/// Port of `vnoise`, 0..1, continuous.
pub fn noise2(p: Vec2) -> f32 {
    let i = p.floor();
    let u = (p - i) * (p - i) * (3.0 - 2.0 * (p - i));
    let h = |x, y| hash21(i + Vec2::new(x, y));
    mix(mix(h(0.0, 0.0), h(1.0, 0.0), u.x), mix(h(0.0, 1.0), h(1.0, 1.0), u.x), u.y)
}
/// Integer hash (pcg3d): the same bits on CPU and GPU, one call gives six 16-bit randoms.
pub fn pcg3(x: u32, y: u32, z: u32) -> [u32; 3] {
    let f = |v: u32| v.wrapping_mul(1664525).wrapping_add(1013904223);
    let mut v = [f(x), f(y), f(z)];
    for round in 0..2 {
        v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
        v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
        v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
        if round == 0 {
            v = v.map(|a| a ^ (a >> 16));
        }
    }
    v
}
fn u16s(v: u32) -> (f32, f32) {
    ((v & 0xffff) as f32 / 65536.0, (v >> 16) as f32 / 65536.0)
}

// ------------------------------------------------------------------ E4 night sky
#[derive(Clone, Copy, Debug)]
pub struct Lens { pub right: Vec3, pub up: Vec3, pub fwd: Vec3, pub fov_deg: f32, pub rows: f32 }
impl Lens {
    pub fn look(fwd: Vec3, fov_deg: f32, rows: f32) -> Lens {
        let f = fwd.normalize_or(Vec3::NEG_Z);
        let right = f.cross(if f.y.abs() > 0.999 { Vec3::X } else { Vec3::Y }).normalize();
        Lens { right, up: right.cross(f), fwd: f, fov_deg, rows }
    }
    pub fn focal(&self) -> f32 {
        0.5 * self.rows / (0.5 * self.fov_deg.to_radians()).tan()
    }
    /// Screen place in px from the centre, y up.
    pub fn px(&self, d: Vec3) -> Option<Vec2> {
        let w = d.dot(self.fwd);
        (w > 1e-3).then(|| Vec2::new(d.dot(self.right), d.dot(self.up)) * self.focal() / w)
    }
    pub fn ray(&self, px: Vec2) -> Vec3 {
        (self.fwd * self.focal() + self.right * px.x + self.up * px.y).normalize()
    }
}

/// THE SHIPPED FORMULA (grade.wgsl, "round stars, fixed in the sky"): its grid coordinate in cells.
pub fn old_star_coords(dir: Vec3, focal: f32, scale: f32) -> Vec2 {
    let el = dir.y.clamp(-1.0, 1.0).asin();
    Vec2::new(dir.x.atan2(dir.z) * el.cos().max(0.2), el) * focal / (26.0 * scale)
}
/// The shipped star, without twinkle, 0..1.
pub fn old_star(dir: Vec3, lens: &Lens, law: &SkyLaw) -> f32 {
    let scale = lens.rows / 1800.0;
    let q = old_star_coords(dir, lens.focal(), scale);
    let c = q.floor();
    let o = Vec2::new(hash21(c), hash21(c + Vec2::new(17.31, 91.7))) * 0.7 + 0.15;
    if hash21(c + Vec2::new(7.1, 3.3)) > law.density {
        return 0.0;
    }
    let r = law.star_px * scale * mix(0.55, 1.35, hash21(c + Vec2::new(2.0, 9.0)));
    1.0 - smooth(r - 0.75, r + 0.75, (q - c - o).length() * 26.0 * scale)
}

/// Cells along one side of a cube face; the sky has 6 x 96 x 96. Fewer and larger cells leave a star room to wander, or the grid shows.
pub const CELLS: f32 = 96.0;
/// Warp that makes the cells nearly equal: s = u (W - (W - 1) |u|), about 4/pi atan(u). Its inverse needs one square root.
const W: f32 = 1.3476;
/// Narrowest cell in px at 1800 rows with the widest lens the settings allow (72 deg). Measured by a test.
pub const CELL_MIN_PX: f32 = 13.4;
/// Edge softness 0.75 px at 1080 rows, in px at 1800 rows.
const AA_PX: f32 = 1.25;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub dir: Vec3,
    /// px at 1800 rows
    pub r_px: f32,
    /// 0..1: twinkle phase, colour choice
    pub seed: f32,
}
/// (face 0..5, u, v) of the cube around the eye.
fn cube(d: Vec3) -> (u32, Vec2) {
    let a = d.abs();
    let (m, uv, f) = if a.x >= a.y && a.x >= a.z { (d.x, Vec2::new(d.y, d.z), 0) } else if a.y >= a.z { (d.y, Vec2::new(d.x, d.z), 2) } else { (d.z, Vec2::new(d.x, d.y), 4) };
    (f + (m < 0.0) as u32, uv / m.abs().max(1e-9))
}
/// Cell of a direction: face and integer place. No trigonometry, no lens: the grid is nailed to the sky.
pub fn star_cell(dir: Vec3) -> (u32, u32, u32) {
    let (f, u) = cube(dir);
    let s = u * (Vec2::splat(W) - (W - 1.0) * u.abs());
    let c = ((s * 0.5 + 0.5) * CELLS).floor().clamp(Vec2::ZERO, Vec2::splat(CELLS - 1.0));
    (f, c.x as u32, c.y as u32)
}
/// The star of a cell, if it has one. `boost(dir)` multiplies the density (milky band); 1 = even sky.
/// A star keeps its whole disc inside its cell, so the field is 0 on every cell border and on every cube edge: no seam can exist.
pub fn star_of((f, x, y): (u32, u32, u32), law: &SkyLaw, boost: impl Fn(Vec3) -> f32) -> Option<Star> {
    let h = pcg3(x, y, f);
    let ((present, size), (ox, oy)) = (u16s(h[0]), u16s(h[1]));
    // many small stars, few large ones
    let r_px = law.star_px * mix(0.55, 1.35, size * size);
    let m = ((r_px + AA_PX) / CELL_MIN_PX).min(0.5);
    let s = (Vec2::new(x as f32, y as f32) + m + (1.0 - 2.0 * m) * Vec2::new(ox, oy)) * (2.0 / CELLS) - 1.0;
    let root = (Vec2::splat(W * W) - 4.0 * (W - 1.0) * s.abs()).max(Vec2::ZERO).powf(0.5);
    let u = (Vec2::splat(W) - root) / (2.0 * (W - 1.0)) * s.signum();
    let inv = 1.0 / (1.0 + u.length_squared()).sqrt();
    let g = if f & 1 == 1 { -1.0 } else { 1.0 };
    let dir = match f >> 1 { 0 => Vec3::new(g, u.x, u.y), 1 => Vec3::new(u.x, g, u.y), _ => Vec3::new(u.x, u.y, g) } * inv;
    // `root` is the slope of the warp: this keeps the stars per solid angle equal, at the shipped number
    let p = law.density * 2.185 * inv.powi(3) / (root.x * root.y).max(1e-3) * boost(dir).max(0.0);
    (present < p).then_some(Star { dir, r_px, seed: u16s(h[2]).0 })
}
/// The new star field at a view direction, 0..1, without twinkle. Round on the page: the distance is taken in pixels.
pub fn star_light(dir: Vec3, lens: &Lens, law: &SkyLaw, boost: impl Fn(Vec3) -> f32) -> f32 {
    if !dir.is_finite() || dir.length_squared() < 1e-6 {
        return 0.0;
    }
    let Some(s) = star_of(star_cell(dir), law, boost) else { return 0.0 };
    let (Some(a), Some(b)) = (lens.px(dir), lens.px(s.dir)) else { return 0.0 };
    let r = s.r_px * lens.rows / 1800.0;
    1.0 - smooth(r - 0.75, r + 0.75, a.distance(b))
}

// ------------------------------------------------------------------ E5 skies
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkyStyle { Dots, Constellations, Milky, Brush, Wash, Engraving, Trails }
impl SkyStyle {
    pub const ALL: [SkyStyle; 7] = [SkyStyle::Dots, SkyStyle::Constellations, SkyStyle::Milky, SkyStyle::Brush, SkyStyle::Wash, SkyStyle::Engraving, SkyStyle::Trails];
}
/// World direction of a star by right ascension (h) and declination (deg) at a latitude and local sidereal time. North = -Z.
pub fn sky_dir(ra_h: f32, dec_deg: f32, lat_deg: f32, lst_h: f32) -> Vec3 {
    let (ra_h, dec_deg, lat_deg, lst_h) = (num(ra_h, 0.0, 24.0), num(dec_deg, -90.0, 90.0), num(lat_deg, -90.0, 90.0), num(lst_h, 0.0, 24.0));
    let ((sh, ch), (sd, cd), (sl, cl)) = (((lst_h - ra_h) * PI / 12.0).sin_cos(), dec_deg.to_radians().sin_cos(), lat_deg.to_radians().sin_cos());
    Vec3::new(-cd * sh, sd * sl + cd * ch * cl, -(sd * cl - cd * ch * sl))
}
/// Lines of the figures drawn, as pairs of (ra h, dec deg): Plough, Cassiopeia, Orion, Southern Cross.
pub const FIGURES: [&[[f32; 4]]; 4] = [
    &[[13.79, 49.3, 13.40, 54.9], [13.40, 54.9, 12.90, 56.0], [12.90, 56.0, 12.26, 57.0], [12.26, 57.0, 11.90, 53.7], [11.90, 53.7, 11.03, 56.4], [11.03, 56.4, 11.06, 61.8], [11.06, 61.8, 12.26, 57.0]],
    &[[0.15, 59.2, 0.68, 56.5], [0.68, 56.5, 0.95, 60.7], [0.95, 60.7, 1.43, 60.2], [1.43, 60.2, 1.91, 63.7]],
    &[[5.92, 7.4, 5.42, 6.4], [5.92, 7.4, 5.68, -1.9], [5.42, 6.4, 5.53, -0.3], [5.68, -1.9, 5.53, -0.3], [5.68, -1.9, 5.80, -9.7], [5.53, -0.3, 5.24, -8.2]],
    &[[12.44, -63.1, 12.52, -57.1], [12.80, -59.7, 12.25, -58.7]],
];
/// The sky over a level: where it is and the sidereal hour.
#[derive(Clone, Copy, Debug)]
pub struct Sky { pub style: SkyStyle, pub lat_deg: f32, pub lst_h: f32 }

/// (light 0..1, ink 0..1) to print on the sky gradient at `dir`. Fades out at the horizon. Continuous in `dir`.
pub fn sky_ink(sky: &Sky, dir: Vec3, lens: &Lens, law: &SkyLaw) -> (f32, f32) {
    if !dir.is_finite() || dir.length_squared() < 1e-6 {
        return (0.0, 0.0);
    }
    let d = dir.normalize();
    let at = |ra, dec| sky_dir(ra, dec, sky.lat_deg, sky.lst_h);
    let (w, px) = (law.line_px * lens.rows / 1800.0, lens.focal());
    let hz = smooth(0.03, 0.15, d.y);
    // cloud plane of the shipped ink pass: continuous over the whole upper half
    let cp = Vec2::new(d.x, d.z) / (d.y + 0.18).max(0.08);
    let pole = at(0.0, 90.0);
    let band = |v: Vec3| { let s = v.dot(at(12.86, 27.1)) / law.band_w; (-s * s).exp() };
    let stars = |k: f32| star_light(d, lens, law, |v| k * if sky.style == SkyStyle::Milky { 0.55 + 1.6 * law.k_band * band(v) } else { 1.0 });
    let edge = |f: f32, e: f32| smooth(e - 0.015, e + 0.015, f);
    let lines = |axis: Vec3, broken: f32| {
        let s = d.dot(axis).clamp(-1.0, 1.0);
        let step = law.engrave_deg.to_radians();
        let a = s.acos() / step;
        fill((a - a.floor() - 0.5).abs() * step * px - 0.5 * w * broken)
    };
    let (light, ink) = match sky.style {
        SkyStyle::Dots => (stars(1.0), 0.0),
        SkyStyle::Constellations => {
            let mut l = stars(0.6);
            for s in FIGURES.iter().flat_map(|f| f.iter()) {
                let (a, b) = (at(s[0], s[1]), at(s[2], s[3]));
                let ab = b - a;
                let t = (d - a).dot(ab) / ab.length_squared();
                // the thin line stops short of the two stars, as in an old atlas
                let gap = 0.012 / ab.length();
                if t > gap && t < 1.0 - gap && d.dot(a) > 0.0 {
                    l = l.max(0.7 * fill(d.dot(a.cross(b).normalize()).abs() * px - 0.5 * w));
                }
                l = l.max(fill(d.distance(a).min(d.distance(b)) * px - 2.6 * law.star_px * lens.rows / 1800.0));
            }
            (l, 0.0)
        }
        SkyStyle::Milky => {
            // noise runs along the band and a little across it: no smear at the horizon, no seam
            let n = at(12.86, 27.1);
            let a = n.any_orthonormal_vector();
            let q = Vec2::new(d.dot(a), d.dot(n.cross(a))) * 3.5 + d.dot(n) * Vec2::new(5.0, -4.0);
            let (big, small) = (noise2(q) - 0.5, noise2(q * 3.1 + 9.0) - 0.5);
            let river = edge(band(d) + 0.55 * big + 0.25 * small, 0.90 - 0.6 * law.wash);
            let rift = edge((-(d.dot(n) / (0.3 * law.band_w)).powi(2)).exp() + 1.3 * small - 0.6 * big, 1.0 - 0.3 * law.wash);
            (stars(1.0).max(0.30 * river * (1.0 - rift)), 0.35 * rift * river)
        }
        SkyStyle::Brush => {
            let n = noise2(Vec2::new(cp.x * 0.7 + cp.y * 0.3, cp.y * 9.0 - cp.x * 3.0));
            let bristle = noise2(Vec2::new(cp.x * 3.0, cp.y * 60.0 - cp.x * 20.0));
            (stars(0.5), 0.7 * edge(n * 0.75 + bristle * 0.25, 0.85 - 0.6 * law.wash))
        }
        SkyStyle::Wash => {
            let n = noise2(cp * 0.9 + 3.0) * 0.7 + noise2(cp * 2.3 + 8.0) * 0.3;
            let e = 0.8 - 0.6 * law.wash;
            (stars(0.7) * (1.0 - edge(n, e)), 0.35 * edge(n, e) + 0.35 * edge(n, e + 0.13))
        }
        SkyStyle::Engraving => (stars(0.4), lines(Vec3::Y, 0.5 + 4.0 * law.wash * noise2(cp * 1.2)) * (1.0 - smooth(0.90, 0.985, d.y))),
        SkyStyle::Trails => {
            // short arcs round the pole: each ring opens and closes along its way
            let ring = (d.dot(pole).clamp(-1.0, 1.0).acos() / law.engrave_deg.to_radians()).floor();
            let side = pole.cross(Vec3::X).normalize();
            let q = Vec2::new(d.dot(side), d.x).normalize_or_zero();
            (0.9 * lines(pole, 1.0) * edge(noise2(q * 2.2 + Vec2::splat(ring * 7.0)), 0.62), 0.0)
        }
    };
    ((light * hz).clamp(0.0, 1.0), (ink * hz).clamp(0.0, 1.0))
}

// ------------------------------------------------------------------ E6 lamp pools
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade { Dish, Box, Lantern }
/// A lamp on an arm: `mast` = horizontal place of its mast relative to the bulb (x, z), metres.
#[derive(Clone, Copy, Debug)]
pub struct Lamp { pub shade: Shade, pub mast: Vec2, pub mast_r: f32 }

/// Light 0..1 at `rel` = point - bulb. Exactly 0 at and above the bulb, whatever the numbers. Walls need no second law:
/// the same function on a wall gives the drawn arch.
pub fn lamp_pool(rel: Vec3, lamp: &Lamp, law: &LampLaw) -> f32 {
    let (down, h) = (-rel.y, Vec2::new(rel.x, rel.z));
    if !(down > 0.0) || !rel.is_finite() || rel.abs().max_element() > 1e4 {
        return 0.0;
    }
    let side = match lamp.shade { Shade::Box => (h.x.abs()).max(h.y.abs() / 0.6), _ => h.length() };
    let m = side / (down * law.cut_deg.to_radians().tan());
    let rim = 1.0 - smooth(1.0 - law.soft, 1.0, m);
    let far = 1.0 - smooth(0.6 * law.reach_m, law.reach_m, rel.length());
    // four bars of a lantern
    let bars = match lamp.shade {
        Shade::Lantern => smooth(0.02, 0.06, (h.x.abs() - h.y.abs()).abs() / h.length().max(1e-3) + 1.0 - smooth(0.0, 0.5, h.length())),
        _ => 1.0,
    };
    rim * far * bars * (1.0 - mast_shadow(h, lamp, law))
}
/// 0..1 darkness behind the lamp's own mast, seen from above. A bulb on top of its mast (arm shorter than the radius) has none.
pub fn mast_shadow(h: Vec2, lamp: &Lamp, law: &LampLaw) -> f32 {
    let (arm, r) = (lamp.mast.length(), lamp.mast_r * law.k_mast);
    if !(arm > r && arm < 1e4 && r > 1e-4) || !h.is_finite() || h.abs().max_element() > 1e4 {
        return 0.0;
    }
    let (dir, along) = (lamp.mast / arm, h.dot(lamp.mast) / arm);
    // half width at the point; the bulb is no point, so the edge softens behind the mast
    let half = r * along / arm;
    let off = (h - dir * along).length();
    let blur = (0.08 * (along - arm)).clamp(0.01, 0.4);
    (1.0 - smooth(half - 0.5 * blur, half + 0.5 * blur, off)) * smooth(arm - r, arm, along)
}
/// Height above which a wall `away` metres from the bulb stays dark, relative to the bulb (always negative).
pub fn wall_top(away_m: f32, law: &LampLaw) -> f32 {
    -num(away_m, 0.0, 1e4) / law.cut_deg.to_radians().tan()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{audit, sweep, Tunable};
    const BAD: [f32; 5] = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -3.0];
    const OPS: [Op; 5] = [Op::Or, Op::And, Op::Not, Op::Xor, Op::Nor];

    /// Deterministic directions spread over the whole sphere.
    fn dirs(n: u32) -> impl Iterator<Item = Vec3> {
        (0..n).map(move |i| {
            let (y, a) = (1.0 - 2.0 * (i as f32 + 0.5) / n as f32, i as f32 * 2.399963);
            Vec3::new(a.cos() * (1.0 - y * y).sqrt(), y, a.sin() * (1.0 - y * y).sqrt())
        })
    }
    fn stars(law: &SkyLaw) -> Vec<((u32, u32, u32), Star)> {
        let n = CELLS as u32;
        (0..6 * n * n).map(|i| (i / (n * n), i / n % n, i % n)).filter_map(|c| star_of(c, law, |_| 1.0).map(|s| (c, s))).collect()
    }
    /// Largest and mean change of brightness over a hundredth of a pixel straight across a plane through the eye, el 5..60 deg.
    fn seam(n: Vec3, along: Vec3, f: impl Fn(Vec3, &Lens) -> f32) -> (f32, f32) {
        let (mut worst, mut sum) = (0.0f32, 0.0);
        for i in 0..20000 {
            let (s, c) = (5f32 + 55.0 * i as f32 / 20000.0).to_radians().sin_cos();
            let mid = (along * c + n.cross(along) * s).normalize();
            let lens = Lens::look(mid, 52.0, 1800.0);
            let e = 0.005 / lens.focal();
            let d = (f((mid + n * e).normalize(), &lens) - f((mid - n * e).normalize(), &lens)).abs();
            worst = worst.max(d);
            sum += d;
        }
        (worst, sum / 20000.0)
    }

    #[test]
    fn everything_is_bounded() {
        let ok = |v: f32, who: &str| assert!((0.0..=1.0).contains(&v), "{who}: {v}");
        assert_eq!(audit(&[InkLaw::default().list(), SkyLaw::default().list(), LampLaw::default().list()].concat()), Vec::<String>::new());
        sweep::<InkLaw>(|law, who| {
            for a in [-40.0, -1.0, 0.3, 9.0].into_iter().chain(BAD) {
                for b in [-7.0, 0.0, 5.0].into_iter().chain(BAD) {
                    let q = Shapes { cast: a, form: b, light: b + 3.0, refl: reflection(a, b, law) };
                    for s in Surface::ALL {
                        for i in Ink::ALL {
                            ok(ink_at(s, i, &q, Vec2::new(a, b * 7.0), b, a, b, law), who);
                            let (t, k) = print_shapes(s, i, &q, law);
                            assert!(k >= t, "{who}: solid black outside the tone shape");
                        }
                    }
                    ok(outline_guard(a.max(0.0), 0.7, 0.8, b, law), who);
                }
            }
        });
        sweep::<SkyLaw>(|law, who| {
            for style in SkyStyle::ALL {
                for d in dirs(400).chain([Vec3::Y, Vec3::NEG_Z, Vec3::ZERO, Vec3::NAN, Vec3::ONE.normalize()]) {
                    let (l, i) = sky_ink(&Sky { style, lat_deg: 47.0, lst_h: 5.0 }, d, &Lens::look(d, 52.0, 1080.0), law);
                    ok(l, who);
                    ok(i, who);
                }
            }
        });
        sweep::<LampLaw>(|law, who| {
            for shade in [Shade::Dish, Shade::Box, Shade::Lantern] {
                let lamp = Lamp { shade, mast: Vec2::new(-0.9, 0.0), mast_r: 0.08 };
                for d in dirs(3000) {
                    let v = lamp_pool(d * 5.0, &lamp, law);
                    ok(v, who);
                    // E6: no light upward, and none outside the shade's angle (a box: its corner)
                    let out = (d.x.hypot(d.z) / (-d.y).max(1e-6)).atan().to_degrees();
                    let cut = if shade == Shade::Box { (law.cut_deg.to_radians().tan() * 1.17).atan().to_degrees() } else { law.cut_deg };
                    assert!(v == 0.0 || (d.y < 0.0 && out <= cut + 0.01), "{who}: {v} at {out} deg, cut {cut}");
                }
                ok(lamp_pool(Vec3::NAN, &lamp, law), who);
            }
        });
    }

    #[test]
    fn operators_keep_their_truth_table() {
        for (a, b) in [(-5.0, -3.0), (-5.0, 3.0), (5.0, -3.0), (5.0, 3.0)] {
            let (x, y) = (a < 0.0, b < 0.0);
            for (op, want) in OPS.into_iter().zip([x || y, x && y, x && !y, x != y, !(x || y)]) {
                assert_eq!(combine(op, a, b, 0.0) < 0.0, want, "{op:?} {a} {b}");
            }
        }
        for i in 0..4000 {
            let (a, b, k) = ((i % 63) as f32 - 31.0, (i / 63) as f32 - 31.0, 12.0);
            for op in OPS {
                let lim = if op == Op::Xor { k / 2.0 } else { k / 4.0 };
                assert!((combine(op, a, b, k) - combine(op, a, b, 0.0)).abs() <= lim + 1e-4, "{op:?} {a} {b}");
            }
        }
    }

    #[test]
    fn a_man_is_always_readable_and_bad_numbers_stay_out() {
        let law = InkLaw::default();
        for v in BAD.into_iter().chain([3.4e38, -3.4e38]) {
            let (p, lamp) = (Vec2::splat(v), Lamp { shade: Shade::Box, mast: Vec2::new(-0.9, 0.0), mast_r: 0.08 });
            for i in Ink::ALL {
                assert!([tone(i, Vec2::ONE, v, &law), tone(i, p, 0.4, &law)].iter().all(|x| (0.0..=1.0).contains(x)), "{i:?} {v}");
            }
            let l = LampLaw::default();
            let out = [dry_brush(0.5, v, v, 0.5), dry_brush(0.5, 1.0, 4.0, v), outline_guard(v, v, v, v, &law), mast_shadow(p, &lamp, &l), lamp_pool(Vec3::new(1.0, -3.4e38, v), &lamp, &l), lamp_pool(Vec3::new(v, -5.0, v), &lamp, &l)];
            assert!(out.iter().all(|x| (0.0..=1.0).contains(x)) && wall_top(v, &l).is_finite(), "{v}: {out:?}");
            for style in SkyStyle::ALL {
                let (a, b) = sky_ink(&Sky { style, lat_deg: v, lst_h: v }, Vec3::new(0.3, 0.5, -0.8), &Lens::look(Vec3::NEG_Z, 52.0, 1080.0), &SkyLaw::default());
                assert!((0.0..=1.0).contains(&a) && (0.0..=1.0).contains(&b), "{style:?} {v}");
            }
        }
        for i in Ink::ALL {
            let mean = |c: f32| (0..160_000).map(|k| tone(i, Vec2::new((k % 400) as f32, (k / 400) as f32), c, &law)).sum::<f32>() / 160_000.0;
            assert!((mean(0.25) - 0.25).abs() < 0.03 && (mean(0.45) - 0.45).abs() < 0.04, "{i:?} prints {} for 0.25, {} for 0.45", mean(0.25), mean(0.45));
        }
        for i in 0..=100 {
            for j in 0..=100 {
                let (man, bg) = (i as f32 / 100.0, j as f32 / 100.0);
                let line = outline_guard(bg, man, bg, 0.0, &InkLaw::default());
                assert!((line - man).abs().max((line - bg).abs()) >= 0.499, "man {man} page {bg} line {line}");
            }
        }
    }

    #[test]
    fn the_shipped_sky_is_cut_and_the_new_one_is_not() {
        let law = SkyLaw::default();
        let old = |d: Vec3, l: &Lens| old_star(d, l, &law);
        let new = |d: Vec3, l: &Lens| star_light(d, l, &law, |_| 1.0);
        let (o, n, ctl) = (seam(Vec3::X, Vec3::NEG_Z, old), seam(Vec3::X, Vec3::NEG_Z, new), seam(Vec3::X, Vec3::Z, old));
        println!("SEAM step over 0.01 px, max/mean: old at -Z {o:?}, old at +Z {ctl:?}, new at -Z {n:?}");
        assert!(o.0 > 0.9 && n.0 < 0.02 && ctl.0 < 0.02, "{o:?} {n:?} {ctl:?}");
        // all twelve cube edges of the new field lie in the planes |a| = |b|
        for (p, a) in [(Vec3::new(1.0, 1.0, 0.0), Vec3::Z), (Vec3::new(1.0, -1.0, 0.0), Vec3::Z), (Vec3::new(1.0, 0.0, 1.0), Vec3::Y), (Vec3::new(1.0, 0.0, -1.0), Vec3::Y), (Vec3::new(0.0, 1.0, 1.0), Vec3::X), (Vec3::new(0.0, 1.0, -1.0), Vec3::X)] {
            for s in [1.0, -1.0] {
                for along in [a * s, p.normalize().cross(a) * s] {
                    assert!(seam(p.normalize(), along, new).0 < 0.02, "seam at {p} {along}");
                }
            }
        }
    }

    #[test]
    fn stars_stay_whole_even_and_in_place() {
        let law = SkyLaw { star_px: 2.3, ..SkyLaw::default() };
        let all = stars(&law);
        // whole: the disc and its soft edge stay inside the cell with the widest lens
        for (c, s) in &all {
            let r = (s.r_px + AA_PX) / Lens::look(s.dir, 72.0, 1800.0).focal();
            let (a, b) = s.dir.any_orthonormal_pair();
            for k in 0..16 {
                let (sn, cs) = (k as f32 * PI / 8.0).sin_cos();
                assert_eq!(star_cell((s.dir + (a * cs + b * sn) * r).normalize()), *c, "a star is cut by its cell");
            }
        }
        // even: stars per steradian round a face centre, an edge and a corner
        let law = SkyLaw::default();
        let all = stars(&law);
        let near = |v: Vec3| all.iter().filter(|s| s.1.dir.abs().dot(v.normalize()) > 0.97).count() as f32;
        let count = [near(Vec3::Z), near(Vec3::new(0.0, 1.0, 1.0)) / 2.0, near(Vec3::ONE) / 4.0];
        println!("STARS {} on the sphere; the shipped density gives {:.0}. Two caps at centre, edge, corner: {count:?}", all.len(), 4.0 * PI * law.density * (1845.2f32 / 26.0).powi(2));
        assert!(count.iter().all(|c| (c / count[0] - 1.0).abs() < 0.12));
        // in place: what is a star at the hip is a star at every zoom
        let (hip, n) = (all.iter().take(3000), 3000.0);
        let kept = |fov: f32| hip.clone().filter(|s| star_light(s.1.dir, &Lens::look(s.1.dir, fov, 1800.0), &law, |_| 1.0) > 0.99).count() as f32 / n;
        assert!([72.0, 52.0, 44.0, 37.0, 16.0, 5.0].into_iter().all(|f| kept(f) == 1.0));
    }

    #[test]
    fn borders_and_quiet_zones() {
        let law = InkLaw::default();
        assert!(border_width_px(0.0, 5.0, &law).0 > 2.0 * border_width_px(9.0, 5.0, &law).0);
        let cover = |dry| (0..4000).map(|i| dry_brush((i % 8) as f32 - 3.5, i as f32, 4.0, dry)).sum::<f32>();
        assert!(cover(1.0) < 0.8 * cover(0.0));
        assert!((0..500).all(|i| dry_brush(0.5, i as f32, 4.0, 0.7) == 1.0), "the core of a border never breaks");
        let q = Shapes { cast: 200.0, form: 200.0, light: 200.0, refl: ABSENT };
        let page = |quiet| (0..4000).map(|i| ink_at(Surface::Stone, Ink::Dots, &q, Vec2::new((i % 64) as f32, (i / 64) as f32), 1.0, 5.0, quiet, &law)).sum::<f32>();
        assert!(page(1.0) > 100.0 && page(0.0) == 0.0);
    }

    #[test]
    fn the_mast_cuts_the_pool_and_the_wall_shows_an_arch() {
        let law = LampLaw::default();
        let lamp = Lamp { shade: Shade::Dish, mast: Vec2::new(-0.9, 0.0), mast_r: 0.08 };
        let at = |x: f32, y: f32, z: f32| lamp_pool(Vec3::new(x, y, z), &lamp, &law);
        assert!(at(-3.0, -5.0, 0.0) < 0.05 && at(3.0, -5.0, 0.0) > 0.9 && at(-3.0, -5.0, 1.5) > 0.9);
        let top = wall_top(2.0, &law);
        assert!(at(2.0, top + 0.01, 0.0) == 0.0 && at(2.0, top - 1.0, 0.0) > 0.5 && at(2.0, top - 0.3, 2.0) == 0.0, "top {top}");
    }
}
