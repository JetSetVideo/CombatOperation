//! Words as marks of the `LetterPass`: where each letter stands in the world. Walls and floors carry their words in
//! perspective, a shot runs along its barrel, a voice faces the reader. The atlas metrics come from
//! `assets/fonts/letters/make.py` (units: cap heights).
use super::letters::Grown;
use super::{FxState, Word};
use crate::plugins::letter_pass::{LetterFrame, Mark, K_BALLOON, K_LETTER, K_RIBBON};
use crate::state::*;
use bevy::prelude::*;
use co_core::onoma::{self, Place, Voice};
use co_core::CueId;
use std::collections::HashMap;

/// [u, v, du, dv, left, bottom, width, height, advance]
type Glyph = [f32; 9];

pub struct Atlas {
    glyphs: HashMap<char, Glyph>,
}

impl Atlas {
    /// The metrics of an era, parsed once.
    pub fn of(era: usize) -> &'static Atlas {
        static ALL: std::sync::OnceLock<[Atlas; 4]> = std::sync::OnceLock::new();
        &ALL.get_or_init(|| {
            let src = [
                include_str!("../../../assets/fonts/letters/era0.json"),
                include_str!("../../../assets/fonts/letters/era1.json"),
                include_str!("../../../assets/fonts/letters/era2.json"),
                include_str!("../../../assets/fonts/letters/era3.json"),
            ];
            src.map(|s| {
                let v: serde_json::Value = serde_json::from_str(s).expect("atlas metrics");
                let glyphs = v["glyphs"].as_object().expect("glyphs").iter().filter_map(|(k, g)| {
                    let mut out = [0.0; 9];
                    for (i, x) in g.as_array()?.iter().enumerate().take(9) {
                        out[i] = x.as_f64()? as f32;
                    }
                    Some((k.chars().next()?, out))
                });
                Atlas { glyphs: glyphs.collect() }
            })
        })[era.min(3)]
    }
    pub fn advance(&self, c: char) -> f32 {
        if c == ' ' { 0.45 } else { self.glyphs.get(&c).map_or(0.6, |g| g[8]) }
    }
    #[cfg(test)]
    pub fn has(&self, c: char) -> bool {
        c == ' ' || self.glyphs.contains_key(&c)
    }
}

/// Lettering style of an era (LETTER-10): contour as a share of the cap height, drop block, wobble of a letter in degrees.
pub fn era_ink(era: usize) -> (f32, f32, f32) {
    match era {
        0 => (0.050, 0.0, 1.5),
        1 => (0.085, 0.09, 3.0),
        2 => (0.095, 0.0, 5.0),
        _ => (0.045, 0.0, 1.0),
    }
}

pub fn lin(c: Color) -> [f32; 4] {
    let l = c.to_linear();
    [l.red, l.green, l.blue, 1.0]
}

pub fn hash01(a: u32, b: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

/// The reader: camera, lens, screen.
pub struct Reader<'a> {
    pub cam: &'a Camera,
    pub at: &'a GlobalTransform,
    pub tan: f32,
    pub scr: Vec2,
    /// Row of the reticle, 0..1.
    pub ry: f32,
    pub night: bool,
}

impl Reader<'_> {
    pub fn axes(&self) -> (Vec3, Vec3, Vec3) {
        (self.at.right().as_vec3(), self.at.up().as_vec3(), self.at.forward().as_vec3())
    }
    /// Metres per logical pixel at depth `z`.
    pub fn m_per_px(&self, z: f32) -> f32 {
        2.0 * self.tan * z / self.scr.y
    }
    pub fn depth(&self, p: Vec3) -> f32 {
        (p - self.at.translation()).dot(self.at.forward().as_vec3())
    }
    pub fn screen(&self, p: Vec3) -> Option<Vec2> {
        if self.depth(p) < 0.2 { None } else { self.cam.world_to_viewport(self.at, p).ok() }
    }
}

/// Baseline and up of a word lying in the plane of `n`: it reads from left to right for the reader and is never edge-on
/// (`least` = smallest |n . view|; the plane is turned toward him until then).
pub fn in_plane(n: Vec3, view: Vec3, cam_right: Vec3, cam_up: Vec3, least: f32) -> (Vec3, Vec3) {
    let v = -view; // toward the reader
    let mut n = n.normalize_or(v);
    if n.dot(v) < 0.0 {
        n = -n;
    }
    if n.dot(v) < least {
        // n' = blend of n and v with n'.v = least
        let side = (n - v * n.dot(v)).normalize_or(cam_up);
        n = v * least + side * (1.0 - least * least).sqrt();
    }
    let right = (cam_right - n * cam_right.dot(n)).normalize_or(cam_right);
    let mut up = n.cross(right).normalize_or(cam_up);
    if up.dot(cam_up) < 0.0 {
        up = -up;
    }
    (right, up)
}

/// Turn the camera's right toward `dir` by at most `max` radians, always reading left to right.
/// Returns the baseline and whether the sound runs along it (false = against it).
pub fn along(dir: Vec3, cam_right: Vec3, max: f32) -> (Vec3, bool) {
    let d = dir.normalize_or(cam_right);
    let (d, with) = if d.dot(cam_right) < 0.0 { (-d, false) } else { (d, true) };
    let a = cam_right.angle_between(d);
    if a <= max || a < 1e-3 {
        return (d, with);
    }
    let side = (d - cam_right * d.dot(cam_right)).normalize_or(Vec3::Y);
    (cam_right * max.cos() + side * max.sin(), with)
}

/// Hard first letters have pointed shapes.
fn jag(first: char) -> f32 {
    match first.to_ascii_uppercase() {
        'K' | 'T' | 'C' | 'Z' => 0.8,
        'P' | 'S' | 'F' => 0.4,
        _ => 0.1,
    }
}

/// What the word needs to be laid out.
struct Line<'a> {
    w: &'a Word,
    right: Vec3,
    up: Vec3,
    /// Middle of the baseline.
    base: Vec3,
    cap: f32,
    era: usize,
    fill: [f32; 4],
    ink: [f32; 4],
    contour: f32,
    drop: f32,
    slack: f32,
    hollow: f32,
}

/// Letter widths and places: (centre x, scale) in cap heights, total width.
fn spread(w: &Word, atlas: &Atlas, lower: bool, range: std::ops::Range<usize>) -> (Vec<(usize, char, f32, f32)>, f32) {
    let (mut x, mut out) = (0.0, Vec::with_capacity(range.len()));
    let gap = if lower { 0.10 } else { 0.05 };
    for i in range {
        let c = w.g.l.ch[i];
        let c = if lower { c.to_lowercase().next().unwrap_or(c) } else { c.to_uppercase().next().unwrap_or(c) };
        let s = onoma::profile(w.g.fam, i, w.g.l.len);
        out.push((i, c, x, s));
        x += (atlas.advance(c) + gap) * s;
    }
    (out, (x - gap).max(0.1))
}

fn write_line(l: &Line, range: std::ops::Range<usize>, out: &mut Vec<Mark>) {
    let atlas = Atlas::of(l.era);
    let (letters, width) = spread(l.w, atlas, l.era == 3, range);
    let (_, _, wobble) = era_ink(l.era);
    let g = &l.w.g;
    let seed = (l.w.pos.x * 91.0 + l.w.pos.z * 37.0) as i32 as u32;
    let sharp = jag(g.l.ch[0]);
    for (i, c, x, s) in letters {
        let (Some((pop, worn)), Some(q)) = (g.l.letter(i, l.w.age), atlas.glyphs.get(&c)) else { continue };
        let id = g.l.id[i] as u32;
        let u = (x / width).clamp(0.0, 1.0);
        // the line itself: a ring rides on an arc, wind on a wave, the rest is a hand's straight line
        let bow = match g.fam {
            onoma::Family::Ring => 0.22 * (std::f32::consts::PI * u).sin(),
            onoma::Family::Wind => 0.12 * (u * 9.0 - l.w.age * 3.0).sin(),
            _ => 0.0,
        };
        let turn = ((hash01(seed, id) - 0.5) * 2.0 * wobble).to_radians();
        let dy = bow + (hash01(seed ^ 77, id) - 0.5) * 0.02 * wobble;
        let (r, up) = (l.right * turn.cos() + l.up * turn.sin(), l.up * turn.cos() - l.right * turn.sin());
        let h = l.cap * s * pop;
        // the letter grows from its own middle
        let mid = l.base + l.right * ((x - width * 0.5 + q[8] * s * 0.5) * l.cap) + l.up * (dy * l.cap + 0.5 * l.cap * s);
        let low = mid + r * ((q[4] - q[8] * 0.5) * h) + up * ((q[5] - 0.5) * h);
        let (dx, dyv) = (r * (q[6] * h), up * (q[7] * h));
        // spread the hands so that no two neighbours share one
        let hand = ((id + seed % 3) % 3) as f32;
        let m = Mark {
            at: [low, low + dx, low + dx + dyv, low + dyv],
            uv: [q[0], q[1], q[0] + q[2], q[1] + q[3]],
            cell: [0.0, 0.0, 1.0, 1.0],
            ratio: q[7] / q[6],
            hand,
            fill: l.fill,
            line: l.ink,
            a: [l.contour, worn, sharp, K_LETTER],
            b: [hash01(seed, id + 40) * 10.0, l.slack, l.hollow, 0.0],
        };
        if l.drop > 0.0 {
            let o = (l.right - l.up) * (l.drop * l.cap);
            out.push(Mark { at: m.at.map(|p| p + o), fill: l.ink, ..m });
        }
        out.push(m);
    }
}

fn ribbon(a: Vec3, b: Vec3, up: Vec3, w: f32, ink: [f32; 4], slack: f32, seed: f32) -> Mark {
    let u = up * (w * 0.5);
    Mark { at: [a - u, b - u, b + u, a + u], ratio: w / a.distance(b).max(1e-4), line: ink, fill: ink, a: [0.0, 0.0, 0.0, K_RIBBON], b: [seed, slack, 0.0, 0.0], ..default() }
}

/// Words older than nothing, younger than their end: every living word of the page as marks. Returns (words shown, crisp).
#[allow(clippy::too_many_arguments)]
pub fn page_words(st: &mut FxState, rd: &Reader, fit: f32, muted: bool, wind: Vec3, p: &Palette, frame: &mut LetterFrame) -> (u32, u32) {
    let era = st.era.unwrap_or_default().index();
    let (cr, cu, cf) = rd.axes();
    let (contour, drop, _) = era_ink(era);
    let (paper, ink, pencil, pencil_night) = (lin(p.paper), lin(p.ink), lin(super::letters::pencil()), lin(Color::srgb(0.68, 0.77, 0.92)));
    let mut shown = (0, 0);
    let (mut pushed, mut inside) = (0, 0);
    let mut seen_bursts = 0;
    for w in st.words.iter_mut().filter(|w| w.active && (!muted || w.g.voice == Voice::Danger)) {
        let danger = w.g.voice == Voice::Danger;
        let mut sign;
        let w: &mut Word = if muted {
            // lettering off: a danger stays as a plain sign with its distance
            sign = plain_sign(w, rd.at.translation());
            &mut sign
        } else {
            w
        };
        let cue = w.cue.unwrap_or(CueId::Small);
        let to = w.pos - rd.at.translation();
        let z = to.dot(cf);
        let on_page = rd.screen(w.pos).is_some_and(|s| s.x > -20.0 && s.y > -20.0 && s.x < rd.scr.x + 20.0 && s.y < rd.scr.y + 20.0);
        if !on_page && !danger || g_floor_passed(w, z) {
            continue;
        }
        let k = if danger { 1.0 } else { fit };
        // ---- off the page: a danger is written on its edge, hollow and smaller, with a stroke that points at it
        if !on_page {
            edge_word(w, rd, to, era, k * 0.7, contour, ink, p, frame);
            shown.0 += 1;
            continue;
        }
        // a word lying on the ground is foreshortened: written larger, it reads as high as it sounds
        let lying = if w.g.place == Place::Floor { 1.0 / 0.62 } else { 1.0 };
        let cap = w.g.px * k * lying * rd.m_per_px(z);
        let view = to.normalize_or(cf);
        let g: &Grown = &w.g;
        let width_at = |s: f32| {
            let (_, width) = spread(w, Atlas::of(era), era == 3, 0..w.g.l.len);
            width * s
        };
        let half = width_at(cap) * 0.5;
        // ---- plane
        let (mut right, mut up, mut base, mut slack) = match g.place {
            Place::Wall => {
                let n = w.normal.unwrap_or(-view);
                let (r, u) = in_plane(n, view, cr, cu, 0.35);
                (r, u, w.pos + n * (0.02 + 0.10 * cap) - u * cap * 0.5, 0.10 + cap * 0.5)
            }
            Place::Floor => {
                let (r, u) = in_plane(Vec3::Y, view, cr, cu, 0.62);
                // beside the foot, not under the body: a hand's breadth nearer to the reader
                let near = -view.with_y(0.0).normalize_or(Vec3::ZERO) * if cue == CueId::Step { 0.40 } else { 0.0 };
                (r, u, w.pos + near - u * cap * 0.5 + Vec3::Y * 0.05, 0.12 + cap)
            }
            Place::Bore => {
                let (r, with) = along(w.dir, cr, 50f32.to_radians());
                let from = w.pos + r * if with { half * 1.05 } else { -half * 1.05 };
                (r, r.cross(view).normalize_or(cu), from, 0.10)
            }
            Place::Path => {
                let (r, _) = along(w.dir, cr, 40f32.to_radians());
                (r, r.cross(view).normalize_or(cu), w.pos, 0.10)
            }
            Place::Air => (cr, cu, w.pos + Vec3::Y * 0.25 * w.age.min(1.0), 0.15),
        };
        if up.dot(cu) < 0.0 {
            up = -up;
        }
        // a hand never writes quite level; the wind leans the words of the air
        let lean = if g.place == Place::Air { (wind.dot(cr) / 25.0).atan() * 0.5 } else { 0.0 };
        let (sin, cos) = (-w.tilt - lean).sin_cos();
        (right, up) = (right * cos + up * sin, up * cos - right * sin);
        // ---- on the screen: whole, and off the reticle
        let half_px = Vec2::new((half / rd.m_per_px(z)).max(4.0), w.g.px * k * 0.62);
        if let Some(s) = rd.screen(base + up * cap * 0.5) {
            let edge = rd.scr * 0.012 + half_px;
            let t = s.clamp(edge.min(rd.scr * 0.5), (rd.scr - edge).max(rd.scr * 0.5));
            let shift = Vec2::Y * rd.scr.y * (0.5 - rd.ry);
            let (t, moved) = super::keep_out_of_centre(t + shift, half_px, rd.scr);
            pushed += moved as u32;
            inside += super::in_centre(t, half_px, rd.scr) as u32;
            let d = (t - shift - s) * rd.m_per_px(z);
            base += cr * d.x - cu * d.y;
        }
        let crisp = g.heard || danger;
        if danger {
            slack = -1.0;
        }
        let (own, own_line) = {
            // black letters belong on a light page, a night page takes them in paper
            let dark = w.color.to_linear().luminance() < 0.12;
            if rd.night && dark { (paper, ink) } else { (lin(w.color), lin(w.shadow)) }
        };
        let mood = g.voice == Voice::Mood;
        let (fill, line, c) = match (g.behind, crisp) {
            (true, _) => (paper, if rd.night { paper } else { ink }, contour.max(0.045)),
            (_, true) => (own, own_line, if cue == CueId::Tick { onoma::tick_contour(g.left_s) } else { contour }),
            // nobody but the reader heard it: written in pencil
            (_, false) if mood => (if rd.night { pencil_night } else { pencil }, if rd.night { ink } else { paper }, 0.045),
            (_, false) => (own, pencil, contour * 0.40),
        };
        let c = if cue == CueId::Wind { 0.03 } else { c };
        // a gust still on its way is only an outline: on a night page a pale one
        let line = if cue == CueId::Wind && !w.g.filled && rd.night { pencil_night } else { line };
        let hollow = (g.behind || cue == CueId::Wind && !w.g.filled) as u8 as f32;
        let mut line = Line { w, right, up, base, cap, era, fill, ink: line, contour: c, drop: if crisp && !g.behind { drop } else { 0.0 }, slack: if g.behind { -1.0 } else { slack }, hollow };
        if cue == CueId::Shout && !muted {
            shout(&mut line, rd, paper, ink, frame);
        } else {
            write_line(&line, 0..line.w.g.l.len, &mut frame.marks);
            // LETTER-19: a quick stroke under the word, toward the guard who heard it
            if let (Some(ear), true) = (line.w.g.guard, line.w.age < 0.7 && !matches!(cue, CueId::Shot | CueId::Blast)) {
                let side = if (ear - line.base).dot(right) >= 0.0 { 1.0 } else { -1.0 };
                let grow = (line.w.age / 0.12).min(1.0);
                let a = line.base - up * cap * 0.28 - right * (half * side);
                frame.marks.push(ribbon(a, a + right * (side * grow * (2.0 * half + cap)), up, cap * 0.16, lin(p.ink), line.slack, 3.0));
            }
        }
        if line.w.shot && !line.w.seen {
            seen_bursts += 1;
        }
        w.seen |= w.shot;
        shown.0 += 1;
        shown.1 += crisp as u32;
    }
    (st.words_pushed, st.words_in_centre) = (pushed, inside);
    st.bursts_worded += seen_bursts;
    shown
}

/// A word on the ground that lies under the lens already: it would be cut by the edge of the page.
fn g_floor_passed(w: &Word, z: f32) -> bool {
    w.g.place == Place::Floor && z < 2.0
}

/// `! 12 M` in place of a danger word.
fn plain_sign(w: &Word, eye: Vec3) -> Word {
    let mut s = w.clone();
    let d = w.pos.distance(eye).round() as u32;
    let mut l = onoma::Lettering::new(("! ", "", ""), onoma::Family::Percussion, 0.05, true);
    l.add_syllable(&format!("{d} M"), 0.0, onoma::words::LETTERS_MAX);
    s.g.l = l;
    s.age = 0.3;
    s
}

/// A danger beyond the edge of the page.
#[allow(clippy::too_many_arguments)]
fn edge_word(w: &Word, rd: &Reader, to: Vec3, era: usize, k: f32, contour: f32, ink: [f32; 4], p: &Palette, frame: &mut LetterFrame) {
    let (cr, cu, cf) = rd.axes();
    let mut d = Vec2::new(to.dot(cr), -to.dot(cu));
    if to.dot(cf) < 0.0 {
        d.y = d.y.abs().max(0.3 * d.x.abs()); // behind: low on the page
    }
    let d = d.normalize_or(Vec2::Y);
    let z = 2.0;
    let px = w.g.px.max(rd.scr.y * 0.030) * k;
    let cap = px * rd.m_per_px(z);
    let (_, width) = spread(w, Atlas::of(era), era == 3, 0..w.g.l.len);
    let half = Vec2::new(width * 0.5 * px, 0.6 * px);
    let room = (rd.scr * 0.5 - half - rd.scr.y * 0.05).max(Vec2::splat(1.0));
    let t = (room.x / d.x.abs().max(1e-3)).min(room.y / d.y.abs().max(1e-3));
    let c = d * t;
    let at = |q: Vec2| rd.at.translation() + cf * z + (cr * q.x - cu * q.y) * rd.m_per_px(z);
    let fill = lin(w.color);
    write_line(&Line { w, right: cr, up: cu, base: at(c) - cu * cap * 0.5, cap, era, fill, ink, contour: contour.max(0.05), drop: 0.0, slack: -1.0, hollow: 0.0 }, 0..w.g.l.len, &mut frame.marks);
    let (a, b) = (at(c + d * (half * d.abs()).length()), at(c + d * ((half * d.abs()).length() + rd.scr.y * 0.045)));
    let n = (cr * d.y + cu * d.x).normalize_or(cu);
    frame.marks.push(ribbon(a, b, n, cap * 0.8, lin(p.accents[0]), -1.0, 1.0));
}

/// A shout: ink letters in a jagged balloon whose tail points at the mouth. Long phrases take two lines.
fn shout(l: &mut Line, rd: &Reader, paper: [f32; 4], ink: [f32; 4], frame: &mut LetterFrame) {
    let n = l.w.g.l.len;
    let cut = if n > 12 { (0..n).filter(|&i| l.w.g.l.ch[i] == ' ').min_by_key(|&i| i.abs_diff(n / 2)) } else { None };
    let rows: Vec<std::ops::Range<usize>> = match cut {
        Some(i) => vec![0..i, i + 1..n],
        None => vec![0..n],
    };
    let atlas = Atlas::of(l.era);
    let wide = rows.iter().map(|r| spread(l.w, atlas, l.era == 3, r.clone()).1).fold(0.0f32, f32::max);
    let (hw, hh) = ((wide * 0.5 + 0.9) * l.cap * 1.25, (rows.len() as f32 * 0.68 + 0.55) * l.cap * 1.35);
    let mouth = l.w.pos;
    let (cr, cu, _) = rd.axes();
    // beside and above the head, on the side with more page
    let side = if rd.screen(mouth).is_some_and(|s| s.x > rd.scr.x * 0.5) { -1.0 } else { 1.0 };
    let mut c = mouth + cr * (side * hw * 0.55) + cu * (hh + 0.35);
    let z = rd.depth(c);
    if let Some(s) = rd.screen(c) {
        let half = Vec2::new(hw, hh) / rd.m_per_px(z);
        let t = s.clamp((half + 8.0).min(rd.scr * 0.5), (rd.scr - half - 8.0).max(rd.scr * 0.5));
        c += (cr * (t.x - s.x) - cu * (t.y - s.y)) * rd.m_per_px(z);
    }
    let to = mouth - c;
    let tail = (to.dot(cu) / hh).atan2(to.dot(cr) / hw);
    let (pop, worn) = l.w.g.l.letter(0, l.w.age).unwrap_or((1.0, 1.0));
    let e = l.w.g.l.exit01(l.w.age).max(worn);
    frame.marks.push(Mark { fill: paper, line: ink, a: [0.022, e, 0.0, K_BALLOON], b: [2.3, -1.0, 0.0, tail], ..Mark::flat(c, cr * hw * pop, cu * hh * pop) });
    (l.right, l.up, l.fill, l.ink, l.contour, l.drop, l.slack, l.hollow) = (cr, cu, ink, ink, 0.0, 0.0, -1.0, 0.0);
    let top = (rows.len() as f32 - 1.0) * 0.68;
    for (k, r) in rows.into_iter().enumerate() {
        l.base = c + cu * ((top - k as f32 * 1.36 - 0.5) * l.cap);
        write_line(l, r, &mut frame.marks);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use co_core::Surface::*;

    #[test]
    fn every_letter_we_can_say_is_in_every_atlas() {
        for era in 0..4 {
            let a = Atlas::of(era);
            let mut words: Vec<String> = Vec::new();
            for (_, cue, _) in onoma::OWNER {
                for seed in 0..4 {
                    words.extend(onoma::canon(cue, era, seed).map(str::to_string));
                }
            }
            for cue in [CueId::Growl, CueId::Bark, CueId::Bite, CueId::Asleep, CueId::SoftShot, CueId::Drip, CueId::Machine] {
                words.extend((0..2).filter_map(|s| onoma::canon(cue, era, s)).map(str::to_string));
            }
            for s in [PackedSnow, FreshSnow, Ice, Stone, Wood, Metal, Gravel, Sand, Mud, Grass, Leaves, Carpet, Water, Glass] {
                words.extend((0..4).map(|k| onoma::step_word(s, era, k % 2 == 0, k).0.to_string()));
                words.extend((0..3).map(|k| onoma::casing_word(s, k).to_string()));
            }
            words.extend((0..13).map(|m| onoma::challenge(m).to_string()));
            words.extend([true, false].map(|b| onoma::tick_word(era, b).to_string()));
            for w in &words {
                for c in w.chars().filter(|c| !"()".contains(*c)) {
                    let c = if era == 3 { c.to_lowercase().next().unwrap() } else { c };
                    assert!(a.has(c), "era {era}: {c:?} of {w}");
                }
            }
        }
    }

    #[test]
    fn a_word_on_a_wall_is_never_seen_edge_on() {
        let (view, cr, cu) = (Vec3::NEG_Z, Vec3::X, Vec3::Y);
        for i in 0..72 {
            let a = (i as f32 * 5.0).to_radians();
            let (r, u) = in_plane(Vec3::new(a.sin(), 0.0, a.cos()), view, cr, cu, 0.35);
            assert!(r.cross(u).normalize().dot(-view) >= 0.34, "{}", i * 5);
            assert!(r.dot(cr) > 0.0 && u.dot(cu) > 0.0, "reads left to right, upright");
        }
    }
}
