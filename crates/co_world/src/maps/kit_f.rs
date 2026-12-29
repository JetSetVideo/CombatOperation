//! Wave 8, lane FRAME (F1 F2 F3). Door and window frames, junctions, eaves; seeded variations.
//!
//! Everything here is computed FROM a finished `LevelDef` and never changes it: frames, skirtings and gutters are props, so
//! feet, bullets, sight and routes stay as they were. `plugins/world.rs` bakes the pieces into a few meshes per level.
//! An opening is found by the solids `Kit::wall` leaves: a `lintel`, the `sill` under it or the floor beside it, a pane.
use super::kit::{jitter, srgb, v};
use crate::def::*;
use co_core::{Aabb, MaterialId, Vec3};
use std::collections::HashMap;

mod junction;
mod leaf;
pub use junction::{eaves, Eave};
pub use leaf::{leaf, leaf_parts, leaf_yaw, LeafPart};

type Rgb = [f32; 3];

/// Contract 4: a frame never takes more than this from one side of a gap, metres.
pub const MAX_NARROW_M: f32 = 0.05;
/// Surfaces that look the same way and overlap stay at least this far apart, metres.
pub const MIN_STEP_M: f32 = 0.01;

/// Trim this far outside the bounds of a level is dropped: the wall on the edge keeps its outer face, metres.
const OUTSIDE_M: f32 = 1.0;

/// Rows that are switched on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rows {
    /// Frames and leaves.
    pub f1: bool,
    /// Junctions.
    pub f2: bool,
    /// Seeded differences and crate battens.
    pub f3: bool,
}

pub const ALL_ROWS: Rows = Rows { f1: true, f2: true, f3: true };

/// One piece of trim. `host` = index of the solid it hangs on, only when that solid can be destroyed.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub prop: PropDef,
    pub host: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeafKind {
    /// Oak planks on iron straps.
    Planks,
    /// Stiles, rails and raised panels.
    Panels,
    /// Glass above, panel below.
    French,
    /// Welded plate with a wheel.
    Hatch,
    /// Flat sheet steel with ribs and a vision slit.
    Sheet,
    /// Bamboo poles and cloth.
    Bamboo,
    /// Cedar with nail heads.
    Studs,
    /// Thick plate, hazard band.
    Blast,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    Ring,
    Knob,
    Lever,
    Wheel,
    PushBar,
    Rope,
}

/// How a level builds its openings and edges. Lengths in metres, colours in sRGB.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameStyle {
    pub year: u16,
    /// Frame, leaf, stone (sills, skirtings, copings, quoins), fittings, gutter.
    pub frame: Rgb,
    pub leaf: Rgb,
    pub stone: Rgb,
    pub iron: Rgb,
    pub gutter: Rgb,
    pub mat: MaterialId,
    /// Lining inside the gap, 0.02..=MAX_NARROW_M.
    pub jamb_m: f32,
    /// Board around the gap on the wall face, 0.05..0.30, and how far it stands out, 0.045..0.10.
    pub casing_m: f32,
    pub proud_m: f32,
    /// Largest pane, width and height, 0.3..3.0; bar width 0.03..0.08.
    pub pane_w: f32,
    pub pane_h: f32,
    pub bar_m: f32,
    /// How far the sill stands out, 0.06..0.25.
    pub sill_m: f32,
    /// 0.01..0.03: a foot does not notice it.
    pub threshold_m: f32,
    pub leaf_kind: LeafKind,
    pub handle: Handle,
    pub shutters: Option<Rgb>,
    /// Heights of the junction pieces, 0..0.25 (band 0..0.6); 0 = this place has none.
    pub skirting_m: f32,
    pub cornice_m: f32,
    pub band_m: f32,
    pub coping_m: f32,
    /// Overhang of a flat roof, 0..0.6.
    pub eave_m: f32,
    pub gutters: bool,
    pub quoins: bool,
    /// 0..1, how far the tone of neighbours drifts.
    pub wear: f32,
}

/// The table of the thirteen levels.
pub fn style(level: u32) -> FrameStyle {
    use MaterialId::*;
    let base = FrameStyle {
        year: 1965,
        frame: [0.86, 0.84, 0.76],
        leaf: [0.40, 0.47, 0.42],
        stone: [0.62, 0.61, 0.58],
        iron: [0.16, 0.16, 0.18],
        gutter: [0.34, 0.37, 0.38],
        mat: Wood,
        jamb_m: 0.04,
        casing_m: 0.11,
        proud_m: 0.05,
        pane_w: 0.8,
        pane_h: 0.7,
        bar_m: 0.045,
        sill_m: 0.12,
        threshold_m: 0.015,
        leaf_kind: LeafKind::Panels,
        handle: Handle::Knob,
        shutters: None,
        skirting_m: 0.12,
        cornice_m: 0.08,
        band_m: 0.35,
        coping_m: 0.07,
        eave_m: 0.3,
        gutters: true,
        quoins: false,
        wear: 0.5,
    };
    match level {
        // Werfen, 1954: oak and iron, sandstone around every hole, small panes
        1 => FrameStyle { year: 1954, frame: [0.58, 0.42, 0.27], leaf: [0.66, 0.47, 0.29], stone: [0.76, 0.73, 0.66], iron: [0.14, 0.14, 0.16], gutter: [0.38, 0.30, 0.22], casing_m: 0.22, proud_m: 0.07, pane_w: 0.42, pane_h: 0.45, bar_m: 0.04, sill_m: 0.16, threshold_m: 0.03, leaf_kind: LeafKind::Planks, handle: Handle::Ring, skirting_m: 0.18, cornice_m: 0.16, band_m: 0.55, coping_m: 0.09, eave_m: 0.5, quoins: true, wear: 0.8, ..base },
        // Cap Ferrat, 1959: white joinery, French windows, louvred shutters
        2 => FrameStyle { year: 1959, frame: [0.95, 0.94, 0.89], leaf: [0.93, 0.92, 0.86], stone: [0.88, 0.80, 0.64], iron: [0.72, 0.56, 0.26], gutter: [0.58, 0.40, 0.24], casing_m: 0.14, pane_w: 0.6, pane_h: 0.45, bar_m: 0.04, leaf_kind: LeafKind::French, handle: Handle::Lever, shutters: Some([0.30, 0.48, 0.44]), skirting_m: 0.16, cornice_m: 0.14, band_m: 0.40, eave_m: 0.4, quoins: true, wear: 0.3, ..base },
        // Kingfisher Cay, 1963: steel hatches in cast concrete
        3 => FrameStyle { year: 1963, frame: [0.45, 0.52, 0.52], leaf: [0.50, 0.57, 0.55], stone: [0.70, 0.71, 0.68], iron: [0.80, 0.24, 0.14], mat: Steel, casing_m: 0.12, proud_m: 0.06, pane_w: 1.0, pane_h: 1.4, bar_m: 0.05, leaf_kind: LeafKind::Hatch, handle: Handle::Wheel, skirting_m: 0.10, cornice_m: 0.06, band_m: 0.30, eave_m: 0.35, ..base },
        // Port Hercule, 1968: mahogany and brass
        4 => FrameStyle { year: 1968, frame: [0.92, 0.88, 0.78], leaf: [0.44, 0.20, 0.10], stone: [0.90, 0.85, 0.72], iron: [0.84, 0.66, 0.28], gutter: [0.40, 0.50, 0.46], casing_m: 0.13, pane_w: 0.7, pane_h: 0.65, skirting_m: 0.15, cornice_m: 0.13, eave_m: 0.35, quoins: true, wear: 0.25, ..base },
        // East Berlin, 1972: sheet steel and flaking grey-green paint
        5 => FrameStyle { year: 1972, frame: [0.40, 0.45, 0.40], leaf: [0.36, 0.42, 0.40], stone: [0.55, 0.54, 0.50], iron: [0.20, 0.20, 0.20], mat: Steel, casing_m: 0.08, pane_w: 0.65, pane_h: 0.65, leaf_kind: LeafKind::Sheet, handle: Handle::Lever, skirting_m: 0.10, cornice_m: 0.05, band_m: 0.45, eave_m: 0.25, wear: 1.0, ..base },
        // La Joliette, 1977: blue painted steel, brick, shuttered offices
        6 => FrameStyle { year: 1977, frame: [0.24, 0.40, 0.52], leaf: [0.26, 0.42, 0.52], stone: [0.74, 0.68, 0.56], gutter: [0.30, 0.36, 0.40], mat: Steel, casing_m: 0.10, pane_w: 0.9, pane_h: 0.65, leaf_kind: LeafKind::Sheet, handle: Handle::Lever, shutters: Some([0.32, 0.46, 0.50]), band_m: 0.45, eave_m: 0.3, wear: 0.9, ..base },
        // Costa Sombra, 1985: poles, rope and cloth
        7 => FrameStyle { year: 1985, frame: [0.52, 0.42, 0.24], leaf: [0.66, 0.55, 0.31], stone: [0.42, 0.34, 0.22], iron: [0.70, 0.60, 0.40], casing_m: 0.09, pane_w: 1.2, pane_h: 1.4, bar_m: 0.05, leaf_kind: LeafKind::Bamboo, handle: Handle::Rope, skirting_m: 0.09, cornice_m: 0.09, band_m: 0.22, eave_m: 0.55, gutters: false, wear: 1.0, ..base },
        // Halcyon Tower, 1988: bronze anodised aluminium, fire doors
        8 => FrameStyle { year: 1988, frame: [0.34, 0.26, 0.18], leaf: [0.60, 0.48, 0.34], stone: [0.46, 0.44, 0.46], iron: [0.78, 0.78, 0.76], mat: Steel, jamb_m: 0.035, casing_m: 0.06, proud_m: 0.045, pane_w: 1.3, pane_h: 1.4, bar_m: 0.05, sill_m: 0.07, threshold_m: 0.01, leaf_kind: LeafKind::French, handle: Handle::PushBar, skirting_m: 0.10, cornice_m: 0.05, band_m: 0.25, eave_m: 0.15, wear: 0.1, ..base },
        // Golden Harbour, 1997: silver aluminium shop fronts
        9 => FrameStyle { year: 1997, frame: [0.72, 0.74, 0.76], leaf: [0.70, 0.30, 0.26], stone: [0.52, 0.50, 0.52], iron: [0.86, 0.86, 0.84], mat: Steel, jamb_m: 0.035, casing_m: 0.07, proud_m: 0.045, pane_w: 2.0, pane_h: 2.1, bar_m: 0.06, sill_m: 0.08, threshold_m: 0.01, leaf_kind: LeafKind::French, handle: Handle::PushBar, skirting_m: 0.10, cornice_m: 0.07, band_m: 0.30, eave_m: 0.2, wear: 0.4, ..base },
        // Tangier, 2010: blue paint, studded cedar
        10 => FrameStyle { year: 2010, frame: [0.16, 0.38, 0.60], leaf: [0.46, 0.29, 0.17], stone: [0.88, 0.84, 0.74], iron: [0.70, 0.52, 0.24], gutter: [0.62, 0.42, 0.28], casing_m: 0.17, pane_w: 0.45, pane_h: 0.45, sill_m: 0.10, leaf_kind: LeafKind::Studs, handle: Handle::Ring, shutters: Some([0.18, 0.42, 0.62]), skirting_m: 0.22, cornice_m: 0.10, band_m: 0.30, coping_m: 0.08, eave_m: 0.0, gutters: false, wear: 0.7, ..base },
        // Terminus, 2014: whalers' brick with new steel in it
        11 => FrameStyle { year: 2014, frame: [0.30, 0.33, 0.37], leaf: [0.44, 0.47, 0.50], stone: [0.42, 0.43, 0.46], iron: [0.95, 0.72, 0.10], gutter: [0.26, 0.29, 0.32], mat: Steel, jamb_m: 0.05, casing_m: 0.14, proud_m: 0.08, pane_w: 1.0, pane_h: 1.4, bar_m: 0.06, threshold_m: 0.03, leaf_kind: LeafKind::Blast, handle: Handle::Wheel, skirting_m: 0.10, cornice_m: 0.06, eave_m: 0.3, wear: 0.6, ..base },
        _ => base,
    }
}

impl FrameStyle {
    /// A tin shed or a plasterboard partition is not framed like the stone house beside it.
    pub fn on(mut self, wall: MaterialId) -> Self {
        match wall {
            MaterialId::SheetMetal => {
                (self.casing_m, self.proud_m, self.skirting_m, self.cornice_m, self.quoins) = (self.casing_m.min(0.08), 0.045, 0.0, 0.0, false);
                self.band_m = self.band_m.min(0.18);
                self.stone = self.stone.map(|c| c * 0.7);
            }
            MaterialId::Drywall => {
                (self.casing_m, self.proud_m, self.quoins) = (self.casing_m.min(0.07), 0.045, false);
                self.band_m = 0.0;
            }
            MaterialId::Wood | MaterialId::Plywood => {
                (self.casing_m, self.quoins) = (self.casing_m.min(0.13), false);
                self.stone = self.frame.map(|c| c * 0.85);
                self.band_m = self.band_m.min(0.25);
            }
            _ => {}
        }
        self
    }

    /// Every length inside the bounds its doc line promises.
    pub fn lawful(&self) -> bool {
        let ok = |x: f32, lo: f32, hi: f32| x.is_finite() && x >= lo - 1e-6 && x <= hi + 1e-6;
        ok(self.jamb_m, 0.02, MAX_NARROW_M)
            && ok(self.casing_m, 0.05, 0.30)
            && ok(self.proud_m, 0.045, 0.10)
            && ok(self.pane_w, 0.3, 3.0)
            && ok(self.pane_h, 0.3, 3.0)
            && ok(self.bar_m, 0.03, 0.08)
            && ok(self.sill_m, 0.06, 0.25)
            && ok(self.threshold_m, 0.01, 0.03)
            && [self.skirting_m, self.cornice_m, self.coping_m].iter().all(|x| ok(*x, 0.0, 0.25))
            && ok(self.band_m, 0.0, 0.6)
            && ok(self.eave_m, 0.0, 0.6)
            && ok(self.wear, 0.0, 1.0)
    }
}

// ---------------------------------------------------------------------------------------------- seeds (F3)

/// What stands in or before a window (on a crate: which boards it has). Never covers more than the top 30 % or the outer
/// 15 % on each side: a man in the window stays visible, because the guards see him too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fitting {
    Bare,
    Blind,
    Curtains,
    Box,
    Ajar,
}
const FITTINGS: [Fitting; 5] = [Fitting::Bare, Fitting::Blind, Fitting::Curtains, Fitting::Box, Fitting::Ajar];

/// Everything in which one element may differ from the next. A pure function of the seed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vary {
    pub seed: u32,
    /// Factor on all colours, 0.90..1.10.
    pub tone: f32,
    /// Factor on the casing width, 0.92..1.08.
    pub width: f32,
    pub fitting: Fitting,
    /// 0..1 inside the bounds of the fitting (length of the blind, turn of the shutter).
    pub amount: f32,
    /// Direction of a brace, side of the open shutter.
    pub flip: bool,
    /// 0..3 rust patches.
    pub patches: u32,
}

/// The unvaried element (row F3 off).
pub const PLAIN: Vary = Vary { seed: 0, tone: 1.0, width: 1.0, fitting: Fitting::Bare, amount: 0.0, flip: false, patches: 0 };

pub fn vary(seed: u32) -> Vary {
    let r = |k: u32| jitter(seed.wrapping_mul(31).wrapping_add(k));
    Vary { seed, tone: 0.90 + 0.20 * r(1), width: 0.92 + 0.16 * r(2), fitting: FITTINGS[(r(3) * 5.0) as usize % 5], amount: r(4), flip: r(5) < 0.5, patches: (r(6) * 4.0) as u32 }
}

impl Vary {
    /// Could a player tell the two apart? Another fitting AND a tone step of at least 4 % (a door has no fitting).
    pub fn differs(&self, o: &Vary) -> bool {
        self.fitting != o.fitting && (self.tone - o.tone).abs() >= 0.04
    }
    fn tint(&self, c: Rgb, wear: f32) -> Rgb {
        c.map(|x| (x * (1.0 + (self.tone - 1.0) * wear.max(0.25))).clamp(0.0, 1.0))
    }
    /// 0..1, the k-th free number of this element.
    fn r(&self, k: u32) -> f32 {
        if self.seed == 0 {
            0.5
        } else {
            jitter(self.seed.wrapping_mul(17).wrapping_add(1000 + k))
        }
    }
}

/// Seed of a place: the same spot of the same level gives the same object, whatever else changes in the level.
pub fn seed_at(level: u32, p: Vec3) -> u32 {
    let q = (p * 100.0).round().as_ivec3();
    let mut h = 0x811C_9DC5u32 ^ level;
    for x in [q.x, q.y, q.z] {
        h = (h ^ x as u32).wrapping_mul(0x0100_0193);
        h ^= h >> 13;
    }
    h | 1
}

/// Gives every place a `Vary`; when an element would look like its nearest earlier neighbour within 8 m, its seed moves on.
fn vary_all(level: u32, at: &[Vec3], on: bool) -> Vec<Vary> {
    let mut out: Vec<Vary> = Vec::with_capacity(at.len());
    for (i, p) in at.iter().enumerate() {
        if !on {
            out.push(PLAIN);
            continue;
        }
        let near = (0..i).filter(|j| at[*j].distance(*p) < 8.0).min_by(|a, b| at[*a].distance(*p).total_cmp(&at[*b].distance(*p)));
        let seed = seed_at(level, *p);
        let x = (0..64u32).map(|k| vary(seed.wrapping_add(k * 2))).find(|x| near.is_none_or(|j| x.differs(&out[j])));
        out.push(x.unwrap_or(vary(seed)));
    }
    out
}

// ---------------------------------------------------------------------------------------------- looking things up

/// Solids by 4 m columns: which one is at this point, what is overhead.
struct Map<'a> {
    l: &'a LevelDef,
    cells: HashMap<(i32, i32), Vec<u32>>,
    /// Sloped roofs are props: their boxes. A band of tiles hung on a wall ("tile eaves") covers no room.
    lids: Vec<Aabb>,
}

const CELL: f32 = 4.0;

impl<'a> Map<'a> {
    fn new(l: &'a LevelDef) -> Self {
        let mut cells: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
        for (i, s) in l.solids.iter().enumerate() {
            let (a, b) = ((s.center - s.size * 0.5) / CELL, (s.center + s.size * 0.5) / CELL);
            for x in a.x.floor() as i32..=b.x.floor() as i32 {
                for z in a.z.floor() as i32..=b.z.floor() as i32 {
                    cells.entry((x, z)).or_default().push(i as u32);
                }
            }
        }
        let lids = l.props.iter().filter(|p| is_slope(p) && p.tag.contains("roof")).map(prop_box).collect();
        Self { l, cells, lids }
    }
    fn column(&self, p: Vec3) -> impl Iterator<Item = (usize, &'a SolidDef)> + '_ {
        let l = self.l;
        self.cells.get(&((p.x / CELL).floor() as i32, (p.z / CELL).floor() as i32)).into_iter().flatten().map(move |i| (*i as usize, &l.solids[*i as usize]))
    }
    /// The solid at a point; glass does not count.
    fn at(&self, p: Vec3) -> Option<usize> {
        self.column(p).find(|(_, s)| s.material != MaterialId::Glass && (p - s.center).abs().cmple(s.size * 0.5).all()).map(|(i, _)| i)
    }
    /// A sloped roof whose underside lies at the height of `p`, over it.
    fn lid(&self, p: Vec3) -> bool {
        self.lids.iter().any(|b| p.x > b.min.x && p.x < b.max.x && p.z > b.min.z && p.z < b.max.z && (b.min.y - p.y).abs() < 0.12)
    }
    /// A roof, floor or other wide thing within 14 m above. The overhang of a sloped roof (up to 0.85 m) does not count.
    fn roofed(&self, p: Vec3) -> bool {
        let e = 0.85;
        // two wedges meet at the ridge: only the outer rim is overhang, so test the point pushed out both ways
        let lid = |q: Vec3| self.lids.iter().any(|b| q.x > b.min.x && q.x < b.max.x && q.z > b.min.z && q.z < b.max.z && b.min.y > p.y && b.min.y < p.y + 14.0);
        [v(e, 0.0, 0.0), v(-e, 0.0, 0.0), v(0.0, 0.0, e), v(0.0, 0.0, -e)].iter().all(|d| lid(p + *d)) || self.column(p).any(|(_, s)| {
            let (h, d) = (s.size * 0.5, (p - s.center).abs());
            s.size.x.min(s.size.z) > 1.0 && d.x < h.x && d.z < h.z && s.center.y - h.y > p.y && s.center.y - h.y < p.y + 14.0
        })
    }
    /// Top of what stands under a point (the ground at 0 if nothing).
    fn floor(&self, p: Vec3) -> f32 {
        self.column(p).filter(|(_, s)| ((p - s.center).abs() * v(1.0, 0.0, 1.0)).cmple(s.size * 0.5).all()).map(|(_, s)| s.center.y + s.size.y * 0.5).filter(|y| *y <= p.y).fold(0.0, f32::max)
    }
    fn host(&self, i: usize) -> Option<usize> {
        self.l.solids[i].destructible.then_some(i)
    }
}

/// A wedge a level uses as a roof.
fn is_slope(p: &PropDef) -> bool {
    p.shape == PropShape::Wedge && p.rot.y == 0.0 && p.rot.z == 0.0 && p.size.z > 1.5 && p.size.x > 0.8 && p.size.y > 0.4 && ["roof", "eaves", "thatch"].iter().any(|t| p.tag.contains(t))
}

fn prop_box(p: &PropDef) -> Aabb {
    // the unit ring is only 0.2 high
    let size = if p.shape == PropShape::Torus { p.size * v(1.0, 0.2, 1.0) } else { p.size };
    let h = if p.rot == Vec3::ZERO {
        size * 0.5
    } else {
        let q = glam::Quat::from_euler(glam::EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
        (q * Vec3::X).abs() * size.x * 0.5 + (q * Vec3::Y).abs() * size.y * 0.5 + (q * Vec3::Z).abs() * size.z * 0.5
    };
    Aabb::from_center_half(p.center, h)
}

/// Draws boxes in the frame of one wall: `u` along it, `y` up, `n` out of the face.
struct Pen<'o> {
    out: &'o mut Vec<Piece>,
    o: Vec3,
    u: Vec3,
    n: Vec3,
    host: Option<usize>,
}

impl Pen<'_> {
    #[allow(clippy::too_many_arguments)]
    fn bx(&mut self, u: [f32; 2], y: [f32; 2], n: [f32; 2], c: Rgb, m: MaterialId, tag: &str) {
        let (a, b) = (self.o + self.u * u[0] + Vec3::Y * y[0] + self.n * n[0], self.o + self.u * u[1] + Vec3::Y * y[1] + self.n * n[1]);
        let size = (b - a).abs();
        if size.min_element() > 1e-3 {
            self.push(PropShape::Box, (a + b) * 0.5, size, Vec3::ZERO, c, m, tag);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn push(&mut self, shape: PropShape, center: Vec3, size: Vec3, rot: Vec3, c: Rgb, m: MaterialId, tag: &str) {
        self.out.push(Piece { prop: PropDef { shape, center, size, rot, color: srgb(c[0], c[1], c[2]), emissive: 0.0, material: m, tag: tag.into() }, host: self.host });
    }
}

// ---------------------------------------------------------------------------------------------- openings (F1)

/// One hole in a wall. `c` = its centre at floor level (`y0`) in the middle of the wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    pub c: Vec3,
    pub along_x: bool,
    pub w: f32,
    pub y0: f32,
    pub y1: f32,
    pub thick: f32,
    /// Top of the wall above the hole.
    pub wall_top: f32,
    pub glass: bool,
    pub door: bool,
    pub wall: MaterialId,
    /// The solid it hangs on.
    pub lintel: usize,
    /// Is the side towards +n under a roof, and the side towards -n?
    pub inside: [bool; 2],
}

impl Opening {
    /// Along the wall, out of the wall.
    pub fn axes(&self) -> (Vec3, Vec3) {
        if self.along_x {
            (Vec3::X, Vec3::Z)
        } else {
            (Vec3::Z, Vec3::X)
        }
    }
    /// The free space of the hole, `grow` wider in the plane of the wall.
    pub fn bounds(&self, grow: f32) -> Aabb {
        let (u, n) = self.axes();
        let h = (self.y1 - self.y0) * 0.5;
        Aabb::from_center_half(self.c + Vec3::Y * h, u * (self.w * 0.5 + grow) + Vec3::Y * (h + grow) + n * (self.thick * 0.5 + 0.02))
    }
}

/// Every hole `Kit::wall` left under a lintel, plus one for each door leaf that hangs in none of them.
pub fn openings(l: &LevelDef) -> Vec<Opening> {
    find_openings(&Map::new(l))
}

fn find_openings(map: &Map) -> Vec<Opening> {
    let l = map.l;
    let same = |a: f32, b: f32| (a - b).abs() < 2e-3;
    let sides = |c: Vec3, n: Vec3, t: f32| [1.0f32, -1.0].map(|s| map.roofed(c + n * (s * (t * 0.5 + 0.6)) + Vec3::Y));
    let mut out: Vec<Opening> = Vec::new();
    for (i, s) in l.solids.iter().enumerate().filter(|(_, s)| s.tag == "lintel") {
        // the wall goes on beside the lintel with the same thickness
        let next = |d: Vec3, half: f32| {
            [-1.0f32, 1.0].iter().filter_map(|k| map.at(s.center + d * (k * (half + 0.03)))).map(|j| &l.solids[j]).find(|q| {
                q.tag == "wall" && if d.x > 0.5 { same(q.size.z, s.size.z) && same(q.center.z, s.center.z) } else { same(q.size.x, s.size.x) && same(q.center.x, s.center.x) }
            })
        };
        let (px, pz) = (next(Vec3::X, s.size.x * 0.5), next(Vec3::Z, s.size.z * 0.5));
        let along_x = if px.is_some() != pz.is_some() { px.is_some() } else { s.size.x >= s.size.z };
        let Some(side) = (if along_x { px } else { pz }) else { continue };
        let (w, thick) = if along_x { (s.size.x, s.size.z) } else { (s.size.z, s.size.x) };
        let y1 = s.center.y - s.size.y * 0.5;
        let base = side.center.y - side.size.y * 0.5;
        let sill = l
            .solids
            .iter()
            .filter(|q| q.tag == "sill" && same(q.center.x, s.center.x) && same(q.center.z, s.center.z) && same(q.size.x, s.size.x) && same(q.size.z, s.size.z))
            .map(|q| q.center.y + q.size.y * 0.5)
            .filter(|y| *y < y1 && *y > base)
            .fold(f32::NEG_INFINITY, f32::max);
        let (y0, door) = if sill.is_finite() { (sill, false) } else { (base, true) };
        let c = v(s.center.x, y0, s.center.z);
        let mid = v(c.x, (y0 + y1) * 0.5, c.z);
        let glass = l.solids.iter().any(|q| q.tag == "window" && q.center.distance(mid) < 0.05);
        let n = if along_x { Vec3::Z } else { Vec3::X };
        out.push(Opening { c, along_x, w, y0, y1, thick, wall_top: s.center.y + s.size.y * 0.5, glass, door, wall: s.material, lintel: i, inside: sides(c, n, thick) });
    }
    // a wide gap that was walled up around a smaller door (`sets82`) is no hole any more
    let walled = |o: &Opening| {
        let u = o.axes().0;
        out.iter().any(|q| q.along_x == o.along_x && q.w < o.w - 0.1 && same(q.y0, o.y0) && q.y1 < o.y1 && (q.c - o.c).reject_from(u).length() < 0.05 && (q.c - o.c).dot(u).abs() + q.w * 0.5 < o.w * 0.5)
    };
    let keep: Vec<bool> = out.iter().map(|o| !walled(o)).collect();
    let mut k = keep.iter();
    out.retain(|_| *k.next().unwrap());
    for d in l.interactives.iter().filter(|d| d.kind == InteractiveKind::Door) {
        let foot = d.center.y - d.size.y * 0.5;
        let hung = out.iter().any(|o| o.door && o.w < 2.7 && (d.center - o.c).with_y(0.0).length() < 0.5 && (foot - o.y0).abs() < 0.3);
        if hung || l.solids.is_empty() {
            continue;
        }
        let along_x = d.size.x > d.size.z;
        let (u, n) = if along_x { (Vec3::X, Vec3::Z) } else { (Vec3::Z, Vec3::X) };
        let c = d.center.with_y(foot);
        // the wall it leans on, if there is one beside it
        let wall = [-0.8f32, 0.8].iter().find_map(|k| map.at(d.center + u * *k));
        let y1 = foot + d.size.y + 0.1;
        let mat = wall.map_or(MaterialId::Steel, |j| l.solids[j].material);
        out.push(Opening { c, along_x, w: d.size.x.max(d.size.z) + 0.1, y0: foot, y1, thick: 0.2, wall_top: y1 + 0.3, glass: false, door: true, wall: mat, lintel: wall.unwrap_or(0), inside: sides(c, n, 0.2) });
    }
    out
}

/// Bars that cut `len` into panes of at most `pane`.
fn bars(len: f32, pane: f32) -> usize {
    ((len / pane).ceil() as usize).saturating_sub(1).min(7)
}

/// What a level's own dressing already did on one face of an opening.
#[derive(Default)]
struct Dressed {
    trim: bool,
    shutters: bool,
    /// Outer face of a glowing pane in front of the hole, metres from the middle of the wall.
    glow: Option<f32>,
}

fn dressed(l: &LevelDef, boxes: &[Aabb], o: &Opening, side: f32) -> Dressed {
    let (u, n) = o.axes();
    let h = o.y1 - o.y0;
    let mid = o.c + Vec3::Y * (h * 0.5) + n * (side * (o.thick * 0.5 + 0.06));
    let near = Aabb::from_center_half(mid, u * (o.w * 0.5 + 0.25) + Vec3::Y * (h * 0.5 + 0.2) + n * 0.12);
    let mut d = Dressed::default();
    for (p, b) in l.props.iter().zip(boxes).filter(|(_, b)| b.intersects(&near)) {
        if (p.center - mid).dot(u).abs() > o.w || (p.center.y - mid.y).abs() > h {
            continue;
        }
        if p.emissive > 0.0 && b.max.y - b.min.y > 0.3 {
            let face = if side > 0.0 { (b.max - o.c).dot(n) } else { (o.c - b.min).dot(n) };
            d.glow = Some(d.glow.unwrap_or(0.0).max(face));
        }
        d.shutters |= p.tag.contains("shutter");
        d.trim |= ["sill", "lintel", "mullion", "window frame", "door frame", "arch", "tile frame"].iter().any(|t| p.tag.contains(t));
    }
    d
}

/// The frame of one opening.
fn frame(map: &Map, boxes: &[Aabb], o: &Opening, st: &FrameStyle, x: &Vary, out: &mut Vec<Piece>) {
    let (u, n) = o.axes();
    let (hw, h, ht) = (o.w * 0.5, o.y1 - o.y0, o.thick * 0.5);
    let mut pen = Pen { out, o: o.c, u, n, host: map.host(o.lintel) };
    let wood = x.tint(st.frame, st.wear);
    let stone = x.tint(st.stone, st.wear * 0.6);
    let gate = o.w > 2.7 && o.door;
    let j = st.jamb_m;
    if o.door {
        // lining: two jambs and a head, 1.2 cm past both faces so that no edge of the wall shows
        let d = [-ht - 0.012, ht + 0.012];
        pen.bx([-hw, -hw + j], [0.0, h], d, wood, st.mat, "frame jamb");
        pen.bx([hw - j, hw], [0.0, h], d, wood, st.mat, "frame jamb");
        pen.bx([-hw + j, hw - j], [h - j, h], d, wood, st.mat, "frame head");
        if !gate {
            let c = if st.mat == MaterialId::Steel { x.tint(st.frame.map(|c| c * 0.7), 0.2) } else { stone };
            pen.bx([-hw + j, hw - j], [0.0, st.threshold_m], [-ht - 0.03, ht + 0.03], c, st.mat, "frame threshold");
        }
    } else {
        // sash ring in the plane of the glass, bars through it
        let s = (st.bar_m * 1.1).min(MAX_NARROW_M);
        let d = [-0.045, 0.045];
        pen.bx([-hw, -hw + s], [0.0, h], d, wood, st.mat, "frame sash");
        pen.bx([hw - s, hw], [0.0, h], d, wood, st.mat, "frame sash");
        pen.bx([-hw + s, hw - s], [h - s, h], d, wood, st.mat, "frame sash");
        pen.bx([-hw + s, hw - s], [0.0, s], d, wood, st.mat, "frame sash");
        if o.glass {
            let b = st.bar_m * 0.5;
            let (nu, ny) = (bars(o.w, st.pane_w), bars(h, st.pane_h));
            for i in 1..=nu {
                let at = -hw + o.w * i as f32 / (nu + 1) as f32;
                // the middle bar is the meeting stile of two casements
                let k = if nu % 2 == 1 && i == nu / 2 + 1 { 1.5 } else { 1.0 };
                pen.bx([at - b * k, at + b * k], [s, h - s], [-0.032, 0.032], wood, st.mat, "frame mullion");
            }
            for i in 1..=ny {
                let at = h * i as f32 / (ny + 1) as f32;
                pen.bx([-hw + s, hw - s], [at - b, at + b], [-0.021, 0.021], wood, st.mat, "frame transom");
            }
            if nu % 2 == 1 {
                let s = if o.inside[0] { 1.0 } else { -1.0 };
                pen.bx([-0.012, 0.012], [h * 0.42, h * 0.42 + 0.13], [s * 0.032, s * 0.07], x.tint(st.iron, 0.2), MaterialId::Steel, "frame handle");
            }
        }
    }
    for (k, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let done = dressed(map.l, boxes, o, side);
        let outside = !o.inside[k] && o.inside[1 - k];
        let face = |a: f32, b: f32| [side * (ht + a), side * (ht + b)];
        if let Some(g) = done.glow {
            // a lit blind hangs in front of the hole: draw the bars on it, else it is a bare yellow card
            let b = st.bar_m * 0.5;
            let nu = bars(o.w, st.pane_w);
            for i in 1..=nu {
                let at = -hw + o.w * i as f32 / (nu + 1) as f32;
                pen.bx([at - b, at + b], [0.0, h], [side * (g - 0.02), side * (g + 0.02)], wood, st.mat, "frame mullion");
            }
            pen.bx([-hw, hw], [h * 0.55 - b, h * 0.55 + b], [side * (g - 0.02), side * (g + 0.032)], wood, st.mat, "frame transom");
        }
        if done.trim {
            continue;
        }
        // casing: only where the wall goes on behind it
        let c = st.casing_m * x.width;
        let wall_at = |a: f32, y: f32| map.at(o.c + u * a + Vec3::Y * y + n * (side * (ht - 0.03))).is_some();
        let free_at = |a: f32, y: f32| map.at(o.c + u * a + Vec3::Y * y + n * (side * (ht + st.proud_m))).is_none();
        let (cc, cm) = if outside && st.quoins { (stone, MaterialId::Concrete) } else { (wood, st.mat) };
        let lap = j * 0.5;
        let mut reach = [-hw + lap, hw - lap];
        for (e, sg) in [-1.0f32, 1.0].into_iter().enumerate() {
            if wall_at(sg * (hw + c - 0.01), h * 0.5) && free_at(sg * (hw + c * 0.5), h * 0.5) {
                reach[e] = sg * (hw + c);
                pen.bx([sg * (hw - lap), sg * (hw + c)], [if o.door { 0.0 } else { -0.02 }, h - lap], face(-0.02, st.proud_m), cc, cm, "frame casing");
            }
        }
        let room = o.wall_top - o.y0;
        if free_at(0.0, h + 0.05) {
            pen.bx(reach, [h - lap, (h + c * 1.1).min(room - 0.02)], face(-0.02, st.proud_m + 0.012), cc, cm, "frame head casing");
            if outside && st.quoins && !gate {
                pen.bx([-0.10, 0.10], [h - lap - 0.012, (h + c * 1.1 + 0.05).min(room - 0.01)], face(-0.02, st.proud_m + 0.035), x.tint(st.stone.map(|c| c * 1.06), 0.4), cm, "frame keystone");
            }
        }
        if o.door {
            continue;
        }
        if o.inside[k] {
            pen.bx([reach[0] - 0.02, reach[1] + 0.02], [-0.035, 0.014], face(-(ht - 0.05).max(0.0), st.proud_m + 0.03), wood, st.mat, "frame sill board");
        } else {
            pen.bx([reach[0] - 0.04, reach[1] + 0.04], [-0.085, 0.014], face(-(ht - 0.05).max(0.0), st.sill_m), stone, MaterialId::Concrete, "frame sill");
        }
        let small = o.w <= 2.6 && h < 1.8;
        if let (Some(sc), true) = (st.shutters, outside && small && !done.shutters) {
            shutters(map, &mut pen, o, st, x, side, x.tint(sc, st.wear));
        }
        if x.fitting == Fitting::Box && outside && small && o.glass && st.sill_m >= 0.1 && map.l.ambient_c >= 10.0 && (st.quoins || st.shutters.is_some()) {
            let b = [-hw * 0.7, hw * 0.7];
            pen.bx(b, [0.014, 0.17], face(-0.02, st.sill_m - 0.012), x.tint([0.62, 0.34, 0.22], 1.0), MaterialId::Brick, "frame window box");
            for i in 0..4 {
                let at = b[0] + (b[1] - b[0]) * (i as f32 + 0.3 + 0.4 * x.r(20 + i)) / 4.0;
                let size = v(0.20, 0.15 + 0.1 * x.r(30 + i), 0.18);
                pen.push(PropShape::Sphere, o.c + u * at + Vec3::Y * 0.2 + n * (side * (ht + st.sill_m * 0.4)), size, Vec3::ZERO, [0.24, 0.40, 0.20], MaterialId::Wood, "frame window plant");
            }
        }
        if o.inside[k] && o.glass && !o.inside[1 - k] {
            let cloth = x.tint([st.stone[0] * 0.6 + 0.35, st.stone[1] * 0.6 + 0.32, st.stone[2] * 0.6 + 0.26], 1.0);
            let hang = [side * 0.06, side * 0.075];
            match x.fitting {
                Fitting::Blind => pen.bx([-hw + 0.05, hw - 0.05], [h * (1.0 - (0.12 + 0.18 * x.amount)), h - 0.05], hang, cloth, MaterialId::Fabric, "frame blind"),
                Fitting::Curtains => {
                    let q = o.w * (0.08 + 0.07 * x.amount);
                    pen.bx([-hw + 0.04, -hw + q], [0.06, h - 0.05], hang, cloth, MaterialId::Fabric, "frame curtain");
                    pen.bx([hw - q, hw - 0.04], [0.06, h - 0.05], hang, cloth, MaterialId::Fabric, "frame curtain");
                }
                _ => {}
            }
        }
    }
}

/// A pair of louvred shutters, folded back on the wall; `Ajar` turns one of them out.
fn shutters(map: &Map, pen: &mut Pen, o: &Opening, st: &FrameStyle, x: &Vary, side: f32, c: Rgb) {
    let (u, n) = o.axes();
    let (hw, h, ht) = (o.w * 0.5, o.y1 - o.y0, o.thick * 0.5);
    let leaf = hw.min(0.75);
    let hinge = hw + st.casing_m * x.width + 0.01;
    for sg in [-1.0f32, 1.0] {
        let probe = |d: f32, e: f32| map.at(o.c + u * (sg * (hinge + d)) + Vec3::Y * (h * 0.5) + n * (side * (ht + e)));
        if probe(leaf, -0.05).is_none() || probe(leaf * 0.5, 0.08).is_some() {
            continue;
        }
        let turn = if x.fitting == Fitting::Ajar && (sg > 0.0) == x.flip { 0.35 + 0.6 * x.amount } else { 0.0 };
        let dir = u * (sg * turn.cos()) + n * (side * turn.sin());
        let face = n * (side * turn.cos()) - u * (sg * turn.sin());
        let yaw = v((-dir.z).atan2(dir.x), 0.0, 0.0); // local X onto `dir`
        let base = o.c + u * (sg * hinge) + n * (side * (ht + 0.075));
        pen.push(PropShape::Box, base + dir * (leaf * 0.5) + Vec3::Y * (h * 0.5), v(leaf, h, 0.03), yaw, c.map(|k| k * 0.72), MaterialId::Wood, "frame shutter");
        for e in [0.03, leaf - 0.03] {
            pen.push(PropShape::Box, base + dir * e + face * 0.004 + Vec3::Y * (h * 0.5), v(0.06, h + 0.02, 0.05), yaw, c, MaterialId::Wood, "frame shutter stile");
        }
        for i in 0..=8 {
            let y = 0.04 + (h - 0.08) * i as f32 / 8.0;
            let t = if i % 8 == 0 { 0.08 } else { 0.05 };
            pen.push(PropShape::Box, base + dir * (leaf * 0.5) + face * 0.006 + Vec3::Y * y, v(leaf - 0.1, t, 0.044), yaw, c, MaterialId::Wood, "frame shutter slat");
        }
    }
}

// ---------------------------------------------------------------------------------------------- crates (F3)

fn is_crate(s: &SolidDef) -> bool {
    s.tag.contains("crate") && s.material == MaterialId::Wood && s.size.min_element() >= 0.4 && s.size.max_element() <= 2.6
}

/// Battens and a brace on a wooden crate: the box stays the box, no two neighbours carry the same boards.
fn crate_boards(i: usize, s: &SolidDef, x: &Vary, out: &mut Vec<Piece>) {
    let base = s.color.unwrap_or(srgb(0.72, 0.48, 0.26)).map(|c| if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 });
    let c = x.tint(base.map(|k| k * 0.82), 1.0);
    let b = (s.size.min_element() * 0.11).clamp(0.05, 0.12);
    let (h, t) = (s.size.y, 0.022);
    for (n, u, deep, wide) in [(Vec3::X, Vec3::Z, s.size.x, s.size.z), (Vec3::NEG_X, Vec3::Z, s.size.x, s.size.z), (Vec3::Z, Vec3::X, s.size.z, s.size.x), (Vec3::NEG_Z, Vec3::X, s.size.z, s.size.x)] {
        let hu = wide * 0.5;
        let mut pen = Pen { out, o: s.center - Vec3::Y * (h * 0.5) + n * (deep * 0.5), u, n, host: Some(i) };
        for y in [[0.0, b], [h - b, h]] {
            pen.bx([-hu, hu], y, [-0.01, t + 0.012], c, MaterialId::Wood, "crate batten");
        }
        for u in [[-hu, -hu + b], [hu - b, hu]] {
            pen.bx(u, [b, h - b], [-0.01, t], c, MaterialId::Wood, "crate batten");
        }
        match x.fitting {
            Fitting::Bare => {}
            Fitting::Blind => pen.bx([-hu + b, hu - b], [h * 0.5 - b * 0.5, h * 0.5 + b * 0.5], [-0.01, t], c, MaterialId::Wood, "crate batten"),
            Fitting::Curtains => pen.bx([-b * 0.5, b * 0.5], [b, h - b], [-0.01, t], c, MaterialId::Wood, "crate batten"),
            // a stencilled label
            Fitting::Box => pen.bx([-hu * 0.45, hu * 0.45], [h * 0.42, h * 0.42 + 0.22 * h], [-0.01, 0.012], [0.88, 0.84, 0.72], MaterialId::Fabric, "crate label"),
            Fitting::Ajar => {
                let (a, z) = (wide - 2.0 * b, h - 2.0 * b);
                let lean = z.atan2(a) * if x.flip { 1.0 } else { -1.0 };
                let yaw = if u.x > 0.5 { 0.0 } else { -std::f32::consts::FRAC_PI_2 };
                let at = pen.o + Vec3::Y * (h * 0.5) + n * 0.004;
                pen.push(PropShape::Box, at, v(a.hypot(z) - b * 0.6, b * 0.9, 0.022), v(yaw, 0.0, lean), c, MaterialId::Wood, "crate brace");
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------- all of it

/// All trim of a finished level. Same level, same rows: same list.
pub fn trim(l: &LevelDef, rows: Rows) -> Vec<Piece> {
    let map = Map::new(l);
    let boxes: Vec<Aabb> = l.props.iter().map(prop_box).collect();
    let st = style(l.mission_id);
    let holes = find_openings(&map);
    let mut out = Vec::new();
    if rows.f1 {
        let looks = vary_all(l.mission_id, &holes.iter().map(|o| o.c).collect::<Vec<_>>(), rows.f3);
        for (o, x) in holes.iter().zip(&looks) {
            frame(&map, &boxes, o, &st.on(o.wall), x, &mut out);
        }
    }
    if rows.f2 {
        junction::build(&map, &boxes, &holes, &st, rows, &mut out);
    }
    if rows.f3 {
        let crates: Vec<usize> = (0..l.solids.len()).filter(|i| is_crate(&l.solids[*i])).collect();
        let looks = vary_all(l.mission_id, &crates.iter().map(|i| l.solids[*i].center).collect::<Vec<_>>(), true);
        for (i, x) in crates.into_iter().zip(&looks) {
            crate_boards(i, &l.solids[i], x, &mut out);
        }
    }
    let (lo, hi) = (l.bounds.min - Vec3::splat(OUTSIDE_M), l.bounds.max + Vec3::splat(OUTSIDE_M));
    out.retain(|p| {
        let b = prop_box(&p.prop);
        b.max.x > lo.x && b.min.x < hi.x && b.max.z > lo.z && b.min.z < hi.z
    });
    settle(&map, &mut out);
    out.retain(|p| p.prop.size.min_element() > 0.003);
    out
}

/// A painted stripe or a facade line of the level that runs straight across a doorway ends at the frame instead.
/// A wreath that hung on a shut leaf moves up over the door, because the leaf turns now. Returns how many strips were cut.
pub fn cut_at_doors(l: &mut LevelDef) -> usize {
    let st = style(l.mission_id);
    let holes: Vec<Opening> = openings(l).into_iter().filter(|o| o.door).collect();
    // shutters and wreaths hang a hand's breadth before the wall
    let before = |o: &Opening, grow: f32| {
        let (b, n) = (o.bounds(grow), o.axes().1 * 0.12);
        Aabb::new(b.min - n, b.max + n)
    };
    for p in l.props.iter_mut().filter(|p| p.tag.contains("wreath")) {
        if holes.iter().any(|o| o.y1 - o.y0 < 2.5 && prop_box(p).intersects(&before(o, -0.2)) && p.center.y < o.y1 - 0.2) {
            p.center.y += 1.0;
        }
    }
    let mut n = 0;
    let mut i = 0;
    while i < l.props.len() {
        let p = l.props[i].clone();
        i += 1;
        if p.shape != PropShape::Box || p.rot != Vec3::ZERO {
            continue;
        }
        let b = prop_box(&p);
        for o in &holes {
            let (u, _) = o.axes();
            let half = o.w * 0.5 + st.on(o.wall).casing_m * 0.9;
            let (lo, hi, at) = (b.min.dot(u), b.max.dot(u), o.c.dot(u));
            if p.tag.contains("shutter") && b.intersects(&before(o, st.casing_m)) && hi - lo > 0.1 {
                // a neighbour window's shutter hung over the doorway: what stays is the part beside the frame
                let (a, z) = if p.center.dot(u) < at { (lo, hi.min(at - half - 0.02)) } else { (lo.max(at + half + 0.02), hi) };
                if z - a < hi - lo - 0.01 {
                    let w = if z - a > 0.2 { z - a } else { 0.0 };
                    l.props[i - 1].center += u * ((a + z) * 0.5 - p.center.dot(u));
                    l.props[i - 1].size = p.size + u * (w - p.size.dot(u));
                    n += 1;
                    break;
                }
            }
            if !b.intersects(&before(o, -0.2)) || lo > at - half || hi < at + half {
                continue;
            }
            let piece = |a: f32, z: f32| PropDef { center: p.center + u * ((a + z) * 0.5 - p.center.dot(u)), size: p.size + u * (z - a - p.size.dot(u)), ..p.clone() };
            l.props[i - 1] = piece(lo, at - half);
            // the rest may cross the next door too, so it goes to the end of the list and is looked at again
            l.props.push(piece(at + half, hi));
            n += 1;
            // and so may the first part
            i -= 1;
            break;
        }
    }
    l.props.retain(|p| p.size.min_element() > 1e-3);
    n
}

/// Faces that look the same way, overlap and lie closer than `MIN_STEP_M`, in another colour: they would flicker.
/// Faces buried in a solid do not count. Returns (piece, axis 0..3, side 0 low 1 high).
fn clashes(map: &Map, pieces: &[Piece]) -> Vec<(usize, usize, usize)> {
    let l = map.l;
    let flat = |p: &PropDef| p.shape == PropShape::Box && p.rot == Vec3::ZERO;
    let at: Vec<usize> = (0..pieces.len()).filter(|i| flat(&pieces[*i].prop)).collect();
    let mut all: Vec<(Aabb, Rgb)> = at.iter().map(|i| (prop_box(&pieces[*i].prop), pieces[*i].prop.color)).collect();
    all.extend(l.solids.iter().filter(|s| s.material != MaterialId::Glass).map(|s| (Aabb::from_center_half(s.center, s.size * 0.5), [-1.0; 3])));
    all.extend(l.props.iter().filter(|p| flat(p)).map(|p| (prop_box(p), p.color)));
    let cells_of = |b: &Aabb| {
        let (xs, zs) = ((b.min.x / CELL).floor() as i32..=(b.max.x / CELL).floor() as i32, (b.min.z / CELL).floor() as i32..=(b.max.z / CELL).floor() as i32);
        xs.flat_map(move |x| zs.clone().map(move |z| (x, z)))
    };
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (i, (b, _)) in all.iter().enumerate() {
        for c in cells_of(b) {
            cells.entry(c).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for (i, id) in at.iter().enumerate() {
        let (a, ca) = &all[i];
        let mut near: Vec<usize> = cells_of(a).filter_map(|c| cells.get(&c)).flatten().copied().collect();
        near.sort_unstable();
        near.dedup();
        for j in near {
            let (b, cb) = &all[j];
            // of two pieces the later one moves
            if j == i || (j < at.len() && j > i) || ca == cb {
                continue;
            }
            for ax in 0..3 {
                let over = |k: usize| a.max[k].min(b.max[k]) - a.min[k].max(b.min[k]);
                if over((ax + 1) % 3) < 0.004 || over((ax + 2) % 3) < 0.004 {
                    continue;
                }
                for (side, d) in [(0, a.min[ax] - b.min[ax]), (1, a.max[ax] - b.max[ax])] {
                    if d.abs() >= MIN_STEP_M - 1e-4 {
                        continue;
                    }
                    // five points of the shared area, a hair before the face
                    let (lo, hi) = (a.min.max(b.min), a.max.min(b.max));
                    let seen = [(0.5, 0.5), (0.02, 0.02), (0.98, 0.02), (0.02, 0.98), (0.98, 0.98)].iter().any(|(s, t)| {
                        let mut q = Vec3::ZERO;
                        q[ax] = if side == 0 { a.min[ax].min(b.min[ax]) - 0.004 } else { a.max[ax].max(b.max[ax]) + 0.004 };
                        for (k, f) in [((ax + 1) % 3, s), ((ax + 2) % 3, t)] {
                            q[k] = lo[k] + (hi[k] - lo[k]) * f;
                        }
                        map.at(q).is_none() && q.y > 0.0 && !map.lids.iter().any(|b| b.contains(q))
                    });
                    if seen {
                        out.push((*id, ax, side));
                    }
                }
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// Pulls a face back where it would flicker. Inwards, so no piece ever grows into a gap.
fn settle(map: &Map, pieces: &mut [Piece]) {
    for _ in 0..12 {
        let hits = clashes(map, pieces);
        if hits.is_empty() {
            return;
        }
        for (i, ax, side) in hits {
            let p = &mut pieces[i].prop;
            // a cornice goes up into the ceiling instead: cut, it would leave a slit of light over a whole wall
            let into = ax == 1 && side == 1 && p.tag == "junction cornice";
            let cut = if into { -0.011 } else { 0.011f32.min(p.size[ax] * 0.6) };
            p.size[ax] -= cut;
            p.center[ax] += if side == 0 { cut * 0.5 } else { -cut * 0.5 };
        }
    }
}

#[cfg(test)]
mod tests;
