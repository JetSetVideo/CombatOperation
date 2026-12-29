//! Wave 8, lane SECRETS (row E2). One hidden place per level 0..=11: a small room, a panel that shuts it, one thing a hand works
//! to open it, two or more clues on ordinary ground, and one find that pays a bonus.
//!
//! `level(id)` stays as it was: `secret(&level)` says what `plugins/secrets.rs` spawns at run time. The places follow wave 7's
//! `STAKES` table; the data of each level is in `secrets8/levels.rs`.
use super::kit::{srgb, v, Kit, Side};
use crate::def::{LevelDef, PropDef, PropShape as S, SolidDef};
use crate::scoring::{grade_for, ScoreCard, StyleLine};
use co_core::{Aabb, MaterialId as M, Quat, Vec3};
use std::f32::consts::FRAC_PI_2;

mod levels;
pub use levels::secret;

/// Ids: the thing the hand works, and the find. (switches 80_000.., doors 80_500..)
pub const LATCH_ID: u32 = 81_000;
pub const FIND_ID: u32 = 81_001;
/// Points of one find. The par file of a mission does not know them: grade S needs no secret.
pub const PTS_SECRET: u32 = 300;
/// Free width and height behind the panel.
pub const GAP: [f32; 2] = [1.4, 2.2];
/// Thickness of a false wall.
const T: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClueKind {
    /// Light under a wall that should have nothing behind it.
    Light,
    /// The floor remembers what swings or slides over it.
    Scratch,
    /// Air from where no air should come.
    Draught,
    /// Somebody's habit: tracks that end at a wall, a place kept clean.
    Habit,
    /// Water that runs from, or into, a wall.
    Water,
    /// A wire or pipe that goes where nothing is.
    Wire,
    /// A thing that is one too many.
    Odd,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Clue {
    pub kind: ClueKind,
    pub at: Vec3,
    /// For the spec and the tests, never on screen.
    pub why: &'static str,
}

/// How the panel goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// About a vertical edge. `end` = -1 low, +1 high end of the panel; `out` = towards the finder.
    Swing { end: f32, out: bool },
    /// Along the wall into a pocket at the low (-1) or high (+1) end.
    Slide(f32),
    /// Up under the lintel.
    Lift,
    /// Topples outwards onto the floor.
    Fall,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub solid: SolidDef,
    /// Away from the room.
    pub out: Vec3,
    pub how: Move,
    pub seconds: f32,
    /// Drawn on the panel, positions from its centre. Moves with it.
    pub look: Vec<PropDef>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub lumens: f32,
    pub range: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Find {
    pub at: Vec3,
    pub year: u32,
    pub title: &'static str,
    pub text: &'static str,
}

/// What the hand does on the latch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Flip,
    Pull,
    Crank,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Secret8 {
    pub mission: u32,
    /// Free air inside.
    pub room: Aabb,
    /// Walls, roof, desk.
    pub solids: Vec<SolidDef>,
    pub panel: Panel,
    /// Where the hand goes, and away from what it hangs on.
    pub latch: Vec3,
    pub latch_out: Vec3,
    pub word: &'static str,
    pub work: Work,
    pub clues: Vec<Clue>,
    /// Always there. Tag `draught ..` moves in the air (here and in `before`).
    pub props: Vec<PropDef>,
    /// Only while shut / only once open.
    pub before: Vec<PropDef>,
    pub after: Vec<PropDef>,
    /// Goes out when the hand works the switch.
    pub lamp_before: Option<Glow>,
    /// Inside the room, lit when it opens.
    pub lamp: Glow,
    pub find: Find,
}

impl Panel {
    /// Along the wall.
    pub fn along(&self) -> Vec3 {
        if self.out.x.abs() > 0.5 { Vec3::Z } else { Vec3::X }
    }
    /// Centre, turn and scale at `k` = 0 shut .. 1 open.
    pub fn pose(&self, k: f32) -> (Vec3, Quat, Vec3) {
        let (c, a, h) = (self.solid.center, self.along(), self.solid.size.y);
        let w = self.solid.size.dot(a);
        match self.how {
            Move::Swing { end, out } => {
                let hinge = c + a * end * w * 0.5;
                let free = -a * end;
                let want = if out { self.out } else { -self.out };
                let q = Quat::from_rotation_y(free.cross(want).y.signum() * k * 100f32.to_radians());
                (hinge + q * (free * w * 0.5), q, Vec3::ONE)
            }
            Move::Slide(end) => {
                let gone = 0.97 * k;
                (c + a * end * w * 0.5 * gone, Quat::IDENTITY, Vec3::ONE - a * gone)
            }
            Move::Lift => {
                let gone = 0.96 * k;
                (c + Vec3::Y * h * 0.5 * gone, Quat::IDENTITY, Vec3::new(1.0, 1.0 - gone, 1.0))
            }
            Move::Fall => {
                let q = Quat::from_axis_angle(Vec3::Y.cross(self.out), k * FRAC_PI_2);
                (c - Vec3::Y * h * 0.5 + q * (Vec3::Y * h * 0.5) + Vec3::Y * 0.09 * k + self.out * 0.1 * k, q, Vec3::ONE)
            }
        }
    }
}

impl Secret8 {
    pub fn label(&self) -> String {
        format!("SECRET: {}", self.find.title)
    }
    /// The bonus on a score card. Twice on the same card counts once.
    pub fn pay(&self, card: &mut ScoreCard, completed: bool) {
        let label = self.label();
        if card.style_lines.iter().any(|l| l.label == label) {
            return;
        }
        // The par total stays what it was.
        let par = if card.percent > 0.0 { card.total as f32 / card.percent } else { f32::INFINITY };
        card.style_lines.push(StyleLine { label, count: 1, points: PTS_SECRET });
        card.style += PTS_SECRET;
        card.total += PTS_SECRET;
        card.percent = card.total as f32 / par;
        card.grade = grade_for(card.percent, completed);
    }
}

// ------------------------------------------------------------------ the builder

struct Nook {
    /// Free floor x0 z0 x1 z1, its height, and the height of the walls.
    r: [f32; 4],
    y: f32,
    h: f32,
    /// Sides that need a wall; the others lean on what stands there.
    walls: &'static [Side],
    /// Wall with the panel, and the low end of the gap along it.
    door: (Side, f32),
    roof: bool,
    how: Move,
    /// Material and colour of the wall; None = like the nearest wall of the house.
    skin: Option<(M, [f32; 3])>,
    /// The same for the panel; None = like the wall.
    panel: Option<(M, [f32; 3])>,
    latch: Latch,
    word: &'static str,
    work: Work,
    lamp: [f32; 3],
}

enum Latch {
    /// On the wall of the panel: place along it, height over the floor.
    Wall(f32, f32),
    /// Somewhere else: point, and away from what it hangs on.
    At(Vec3, Vec3),
}

fn normal(s: Side) -> Vec3 {
    match s {
        Side::N => v(0.0, 0.0, -1.0),
        Side::S => v(0.0, 0.0, 1.0),
        Side::W => v(-1.0, 0.0, 0.0),
        Side::E => v(1.0, 0.0, 0.0),
    }
}

/// Box of a wall on side `s` from `lo` to `hi` along it, `ya` to `yb` high, thinner by `inset` on both faces.
fn slab_of(r: [f32; 4], s: Side, lo: f32, hi: f32, ya: f32, yb: f32, inset: f32) -> (Vec3, Vec3) {
    let [x0, z0, x1, z1] = r;
    match s {
        Side::N => (v(lo, ya, z0 - T + inset), v(hi, yb, z0 - inset)),
        Side::S => (v(lo, ya, z1 + inset), v(hi, yb, z1 + T - inset)),
        Side::W => (v(x0 - T + inset, ya, lo), v(x0 - inset, yb, hi)),
        Side::E => (v(x1 + inset, ya, lo), v(x1 + T - inset, yb, hi)),
    }
}

/// Light that a flat linear colour throws back, 0..1.
pub fn luminance(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}
/// Contrast of two luminances, 1 (none) .. 21.
pub fn contrast(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
const CHALK: [f32; 3] = [0.98, 0.97, 0.93];
const SOOT: [f32; 3] = [0.13, 0.12, 0.13];

/// Colour and material of the wall of the house nearest to `p`.
fn house_skin(l: &LevelDef, p: Vec3) -> (M, Option<[f32; 3]>) {
    let d = |s: &SolidDef| p.distance(p.clamp(s.center - s.size * 0.5, s.center + s.size * 0.5));
    l.solids.iter().filter(|s| s.tag == "wall").min_by(|a, b| d(a).total_cmp(&d(b))).map_or((M::Plaster, None), |s| (s.material, s.color))
}

/// One level's dressing in progress.
struct Dress {
    k: Kit,
    s: Secret8,
    /// The chalk mark: its middle over or under the latch.
    mark_y: f32,
}

impl Dress {
    /// Walls, panel, desk with the find, lamp and the chalk mark. Everything else is dressing.
    fn new(l: &LevelDef, n: Nook, find: Find) -> Self {
        let mut k = Kit::new(l.mission_id, "", 1.0, 1.0, 1.0);
        let [x0, z0, x1, z1] = n.r;
        let (y, top) = (n.y, n.y + n.h);
        let mid = v((x0 + x1) * 0.5, y, (z0 + z1) * 0.5);
        let has = |s: Side| n.walls.contains(&s);
        let lin = |c: [f32; 3]| srgb(c[0], c[1], c[2]);
        let (mat, col) = n.skin.map_or_else(|| house_skin(l, mid + Vec3::Y), |(m, c)| (m, Some(lin(c))));
        let out = normal(n.door.0);
        let (g0, g1) = (n.door.1, n.door.1 + GAP[0]);
        for &s in n.walls {
            // N and S walls close the corners.
            let (a, b) = match s {
                Side::N | Side::S => (x0 - if has(Side::W) { T } else { 0.0 }, x1 + if has(Side::E) { T } else { 0.0 }),
                _ => (z0, z1),
            };
            let parts = if s == n.door.0 { vec![(a, g0, y), (g1, b, y), (g0, g1, y + GAP[1])] } else { vec![(a, b, y)] };
            for (lo, hi, from) in parts {
                let (p, q) = slab_of(n.r, s, lo, hi, from, top, 0.0);
                let i = k.bx(p, q, mat, "secret wall");
                k.l.solids[i].color = col;
            }
        }
        if n.roof {
            let e = |s| if has(s) { T + 0.06 } else { 0.0 };
            let i = k.bx(v(x0 - e(Side::W), top, z0 - e(Side::N)), v(x1 + e(Side::E), top + 0.14, z1 + e(Side::S)), M::Concrete, "secret roof");
            k.l.solids[i].color = col.map(|c| c.map(|x| x * 0.6));
        }
        // The desk stands against the wall opposite the panel.
        let depth = if out.x.abs() > 0.5 { x1 - x0 } else { z1 - z0 };
        let side = if out.x.abs() > 0.5 { Vec3::Z } else { Vec3::X };
        let back = mid - out * depth * 0.5;
        k.cbx(back - side * 0.75, back + side * 0.75 + out * 0.55 + Vec3::Y * 0.78, M::Wood, [0.44, 0.29, 0.17], "secret desk");
        let find = Find { at: back + out * 0.28 + Vec3::Y * 0.83, ..find };
        let (p, q) = slab_of(n.r, n.door.0, g0, g1, y, y + GAP[1], 0.02);
        let (m, c) = n.panel.map_or((mat, col), |(m, c)| (m, Some(lin(c))));
        let panel = SolidDef { center: (p + q) * 0.5, size: q - p, material: m, color: c, tag: "secret panel".into(), destructible: false };
        let face = panel.center + out * T * 0.5;
        let (latch, latch_out) = match n.latch {
            Latch::Wall(at, h) => (if out.x.abs() > 0.5 { v(face.x, y + h, at) } else { v(at, y + h, face.z) } + out * 0.05, out),
            Latch::At(p, o) => (p, o),
        };
        let lamp = mid + Vec3::Y * (n.h - 0.55);
        k.rod(lamp, lamp + Vec3::Y * 0.55, 0.03, [0.06, 0.06, 0.06], M::Rubber, "secret cord");
        k.prop(S::Cone, lamp + Vec3::Y * 0.08, v(0.42, 0.2, 0.42), Vec3::ZERO, [0.16, 0.24, 0.20], M::SheetMetal, "secret shade");
        let s = Secret8 {
            mission: l.mission_id,
            room: Aabb::new(v(x0, y, z0), v(x1, top, z1)),
            solids: vec![],
            panel: Panel { solid: panel, out, how: n.how, seconds: 1.1, look: vec![] },
            latch,
            latch_out,
            word: n.word,
            work: n.work,
            clues: vec![],
            props: vec![],
            before: vec![],
            after: vec![],
            lamp_before: None,
            // Behind the lintel: it lights the desk from the front, and its printed halo does not cover the room.
            lamp: Glow { pos: mid + out * (depth * 0.5 - 0.3) + Vec3::Y * (n.h - 0.2), color: n.lamp, lumens: 32_000.0, range: 6.0 },
            find,
        };
        Self { k, s, mark_y: -0.45 }
    }
    /// The Directorate's chalk: two strokes and a dot beside what must be worked. The same hand in every year. White shows
    /// neither on a pale wall nor in lamplight, so the hand rubs soot on it first. Read from 4 m, by the light of the place alone.
    fn chalk(&mut self) {
        let o = self.s.latch_out;
        let (p, a, yaw) = (self.s.latch + Vec3::Y * self.mark_y - o * 0.04, Vec3::Y.cross(o), o.x.atan2(o.z));
        self.k.prop(S::Sphere, p - o * 0.004, v(0.66, 0.60, 0.016), v(yaw, 0.0, 0.0), SOOT, M::Plaster, "secret soot");
        // Two strokes that lean the same way: no letter.
        for (dx, dy, h, roll) in [(-0.14, 0.0, 0.36, -0.22), (0.02, 0.0, 0.36, -0.22), (0.17, -0.125, 0.10, 0.0)] {
            let w = if h < 0.11 { h } else { 0.07 };
            self.k.prop(S::Box, p + a * dx + Vec3::Y * dy + o * 0.008, v(w, h, 0.012), v(yaw, 0.0, roll), CHALK, M::Plaster, "secret chalk");
        }
    }
    fn clue(&mut self, kind: ClueKind, at: Vec3, why: &'static str) {
        self.s.clues.push(Clue { kind, at, why });
    }
    /// Foot of the panel, outer face.
    fn foot(&self) -> Vec3 {
        let p = &self.s.panel;
        p.solid.center - Vec3::Y * p.solid.size.y * 0.5 + p.out * T * 0.5
    }
    /// Floor point `along` metres along the wall from the middle of the panel, `off` metres before it.
    fn floor(&self, along: f32, off: f32) -> Vec3 {
        self.foot() + self.s.panel.along() * along + self.s.panel.out * off
    }
    /// The piece added last goes when the panel opens / comes when it opens.
    fn only_before(&mut self) {
        let p = self.k.l.props.pop().unwrap();
        self.s.before.push(p);
    }
    fn only_after(&mut self) {
        let p = self.k.l.props.pop().unwrap();
        self.s.after.push(p);
    }
    /// Light under the panel. Goes when the panel goes.
    fn light_line(&mut self, col: [f32; 3], why: &'static str) {
        let (f, a, o) = (self.foot(), self.s.panel.along(), self.s.panel.out);
        self.k.glow(S::Box, f + Vec3::Y * 0.02 + o * 0.005, a * 1.3 + o.abs() * 0.03 + Vec3::Y * 0.035, Vec3::ZERO, col, 3.0, "secret light");
        self.only_before();
        self.k.glow(S::Box, f + Vec3::Y * 0.008 + o * 0.12, a * 1.2 + o.abs() * 0.22 + Vec3::Y * 0.006, Vec3::ZERO, col.map(|c| c * 0.55), 1.0, "secret light");
        self.only_before();
        self.clue(ClueKind::Light, f + o * 0.05 + Vec3::Y * 0.03, why);
    }
    /// Quarter circle that a leaf has worn into the floor.
    fn arc(&mut self, col: [f32; 3], why: &'static str) {
        let Move::Swing { end, out: true } = self.s.panel.how else { panic!("only a leaf that swings out wears an arc") };
        let (a, o) = (self.s.panel.along(), self.s.panel.out);
        let hinge = self.foot() + a * end * GAP[0] * 0.5 + Vec3::Y * 0.006;
        for r in [1.32f32, 1.18] {
            for i in 0..9 {
                let t = (6.0 + i as f32 * 9.0f32).to_radians();
                let d = -a * end * t.cos() + o * t.sin();
                let run = a * end * t.sin() + o * t.cos();
                self.k.prop(S::Box, hinge + d * r, v(0.035, 0.012, r * 0.13), v(run.x.atan2(run.z), 0.0, 0.0), col, M::Wood, "secret scratch");
            }
        }
        self.clue(ClueKind::Scratch, hinge + (o - a * end) * 0.93, why);
    }
    /// Straight groove of a sliding panel, on past the wall it slides behind.
    fn groove(&mut self, col: [f32; 3], why: &'static str) {
        let Move::Slide(end) = self.s.panel.how else { panic!("only a sliding panel wears a groove") };
        let (a, o) = (self.s.panel.along(), self.s.panel.out);
        let c = self.foot() + a * end * 0.7 + o * 0.06 + Vec3::Y * 0.006;
        self.k.prop(S::Box, c, a * 2.8 + o.abs() * 0.05 + Vec3::Y * 0.012, Vec3::ZERO, col, M::Wood, "secret groove");
        self.clue(ClueKind::Scratch, c + a * end * 0.7, why);
    }
    /// Shoe prints from `a` to `b`.
    fn prints(&mut self, a: Vec3, b: Vec3, col: [f32; 3]) {
        let d = (b - a).with_y(0.0);
        let (n, dir) = ((d.length() / 0.38) as i32, d.normalize());
        let (yaw, side) = (dir.x.atan2(dir.z), Vec3::Y.cross(dir));
        for i in 0..=n {
            let p = a + dir * (i as f32 * 0.38) + side * if i % 2 == 0 { 0.1 } else { -0.1 } + Vec3::Y * 0.008;
            self.k.prop(S::Sphere, p + dir * 0.05, v(0.13, 0.014, 0.23), v(yaw, 0.0, 0.0), col, M::Dirt, "secret print");
            self.k.prop(S::Sphere, p - dir * 0.1, v(0.10, 0.014, 0.11), v(yaw, 0.0, 0.0), col, M::Dirt, "secret print");
        }
    }
    /// A flat sheet of water between two corners on the floor.
    fn wet(&mut self, a: Vec3, b: Vec3, col: [f32; 3]) {
        let (lo, hi) = (a.min(b), a.max(b));
        self.k.prop(S::Box, (lo + hi) * 0.5 + Vec3::Y * 0.006, (hi - lo).with_y(0.01), Vec3::ZERO, col, M::Water, "secret water");
    }
    fn b(&mut self, c: Vec3, s: Vec3, col: [f32; 3], m: M) {
        self.k.prop(S::Box, c, s, Vec3::ZERO, col, m, "secret set");
    }
    fn p(&mut self, shape: S, c: Vec3, s: Vec3, rot: Vec3, col: [f32; 3], m: M) {
        self.k.prop(shape, c, s, rot, col, m, "secret set");
    }
    fn wire(&mut self, pts: &[Vec3], d: f32, col: [f32; 3]) {
        for w in pts.windows(2) {
            self.k.rod(w[0], w[1], d, col, M::Steel, "secret wire");
        }
    }
    /// Piece on the panel: along the wall, up, out of it, from the centre of its outer face. Cylinder and ring lie flat on it.
    fn on_panel(&mut self, shape: S, at: [f32; 3], size: [f32; 3], col: [f32; 3], m: M) {
        let (a, o) = (self.s.panel.along(), self.s.panel.out);
        let t = self.s.panel.solid.size.dot(o.abs()) * 0.5;
        let c = a * at[0] + Vec3::Y * at[1] + o * (t + at[2]);
        let round = matches!(shape, S::Cylinder | S::Torus);
        let (s, rot) = if round { (v(size[0], size[2], size[1]), v(o.x.atan2(o.z), FRAC_PI_2, 0.0)) } else { (a * size[0] + Vec3::Y * size[1] + o.abs() * size[2], Vec3::ZERO) };
        self.k.prop(shape, c, s, rot, col, m, "secret panel set");
        let p = self.k.l.props.pop().unwrap();
        self.s.panel.look.push(p);
    }
    /// Sign on a wall that faces `o`.
    fn words(&mut self, text: &str, at: Vec3, o: Vec3, h: f32, ink: [f32; 3], board: [f32; 3]) {
        self.k.sign(text, at, o.x.atan2(o.z), h, ink, board, Some(ink), "secret sign");
    }
    /// A wire, cable or hose that is a clue: thick, one piece from end to end, round at the bends.
    fn cable(&mut self, pts: &[Vec3], d: f32, col: [f32; 3]) {
        for w in pts.windows(2) {
            self.k.rod(w[0], w[1], d, col, M::Rubber, "secret cable");
        }
        for p in &pts[1..pts.len() - 1] {
            self.k.prop(S::Sphere, *p, Vec3::splat(d), Vec3::ZERO, col, M::Rubber, "secret bend");
        }
    }
    /// A painted figure on a wall that faces `o`.
    fn figure(&mut self, text: &str, at: Vec3, o: Vec3, h: f32, col: [f32; 3]) {
        // The letters of the kit stand 5 cm before their board.
        self.k.letters(text, at - o * 0.04, o.x.atan2(o.z), h, col, 0.0, "secret figure");
    }
    fn done(mut self) -> Secret8 {
        self.chalk();
        self.s.solids = std::mem::take(&mut self.k.l.solids);
        self.s.props = std::mem::take(&mut self.k.l.props);
        self.s
    }
}

#[cfg(test)]
mod tests;
