//! MAPS builder kit: compact helpers so each level reads like a floor plan.
//! Everything ends up as `SolidDef` AABBs (ballistics/LOS/sound share them),
//! `InteractiveDef`s, `LightDef`s, bots and objectives inside one `LevelDef`.
//!
//! Conventions: +Y up, yaw 0 faces -Z. Maps start in the south (+Z) and end in
//! the north (-Z). Steps rise <= `STEP_RISE` (controller climbs <= 0.55 m).
//! Colours are authored in perceptual sRGB and stored LINEAR (def.rs contract).
use crate::grown::{boats::Boat, Grown, GrownDef, Species};
use crate::def::*;
use co_core::{Aabb, MaterialId, Vec3};

/// Max rise of one stair step built by the kit (controller limit is 0.55 m).
pub const STEP_RISE: f32 = 0.40;
/// Run (depth) of one stair step.
pub const STEP_RUN: f32 = 0.40;
// Rule: run > controller radius (0.35) so the step two ahead never blocks the capsule.

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// sRGB (0..1 perceptual) -> linear, the storage space of every colour in `LevelDef`.
pub fn srgb(r: f32, g: f32, b: f32) -> [f32; 3] {
    let f = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    [f(r), f(g), f(b)]
}

/// Compass direction of travel. N = -Z (forward), S = +Z, E = +X, W = -X.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    N,
    S,
    E,
    W,
}

impl Dir {
    pub fn vec(self) -> Vec3 {
        match self {
            Dir::N => v(0.0, 0.0, -1.0),
            Dir::S => v(0.0, 0.0, 1.0),
            Dir::E => v(1.0, 0.0, 0.0),
            Dir::W => v(-1.0, 0.0, 0.0),
        }
    }
    /// Right-hand perpendicular (looking along the direction).
    pub fn side(self) -> Vec3 {
        let d = self.vec();
        v(-d.z, 0.0, d.x)
    }
    pub fn yaw(self) -> f32 {
        use std::f32::consts::{FRAC_PI_2, PI};
        match self {
            Dir::N => 0.0,
            Dir::S => PI,
            Dir::E => -FRAC_PI_2,
            Dir::W => FRAC_PI_2,
        }
    }
}

/// An opening in a wall. `at` = distance from the wall's first end to the gap
/// centre, `w` width, `sill`/`top` heights above the wall base (sill 0 = door).
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub at: f32,
    pub w: f32,
    pub sill: f32,
    pub top: f32,
    pub glass: bool,
}

pub fn door(at: f32) -> Gap {
    Gap { at, w: 1.3, sill: 0.0, top: 2.3, glass: false }
}
pub fn wide_door(at: f32, w: f32) -> Gap {
    Gap { at, w, sill: 0.0, top: 2.6, glass: false }
}
pub fn window(at: f32, w: f32) -> Gap {
    Gap { at, w, sill: 0.9, top: 2.2, glass: true }
}
pub fn opening(at: f32, w: f32) -> Gap {
    Gap { at, w, sill: 0.9, top: 2.2, glass: false }
}
pub fn shopfront(at: f32, w: f32) -> Gap {
    Gap { at, w, sill: 0.15, top: 2.8, glass: true }
}

/// Which wall of a rectangle (N = min z, S = max z, W = min x, E = max x).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    N,
    S,
    W,
    E,
}

/// Multi-floor rectangular building with stair flights and optional roof access.
#[derive(Clone, Debug)]
pub struct House {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
    pub y0: f32,
    pub floors: u32,
    pub floor_h: f32,
    pub wall: MaterialId,
    pub slab: MaterialId,
    pub color: Option<[f32; 3]>,
    pub thick: f32,
    /// Ground-floor doors: (side, 0..1 position along the side).
    pub doors: Vec<(Side, f32)>,
    /// Windows per side per floor (glass panes, destructible).
    pub windows: u32,
    /// Window glass (true) or open holes (false).
    pub glass: bool,
    /// Internal stairs between floors (west side, two lanes).
    pub stairs: bool,
    pub roof_access: bool,
    /// Low parapet around the roof (cover for rooftop fights).
    pub parapet: bool,
    pub tag: &'static str,
}

impl Default for House {
    fn default() -> Self {
        Self {
            x0: 0.0,
            z0: 0.0,
            x1: 8.0,
            z1: 8.0,
            y0: 0.0,
            floors: 1,
            floor_h: 3.4,
            wall: MaterialId::Brick,
            slab: MaterialId::ReinforcedConcrete,
            color: None,
            thick: 0.3,
            doors: vec![(Side::S, 0.5)],
            windows: 1,
            glass: true,
            stairs: true,
            roof_access: false,
            parapet: true,
            tag: "house",
        }
    }
}

/// Info about a built house (for placing bots, lamps, objectives).
#[derive(Clone, Copy, Debug)]
pub struct Built {
    /// Floor top heights, index 0 = ground floor, last = roof.
    pub floor_y: [f32; 8],
    pub center: Vec3,
}

pub struct Kit {
    pub l: LevelDef,
    next_id: u32,
    /// Wave 6 (I2, I3): primitive boats and plants of the maps: (their props, what stands there instead).
    pub(super) old_plants: Vec<(std::ops::Range<usize>, GrownDef)>,
    /// Props that go when the lofted boats come (I2), and props that only exist with them.
    no_boat: Vec<std::ops::Range<usize>>,
    boat_only: Vec<std::ops::Range<usize>>,
    /// Hills that go when the far ring comes (I1).
    no_ring: Vec<std::ops::Range<usize>>,
    /// Pieces of the far backdrop (`is_sky`).
    sky: Vec<std::ops::Range<usize>>,
}

/// Free strip between a backdrop piece and the level, metres.
const SKY_GAP: f32 = 3.0;

/// How far `p` has to move along `out` until no part of it above the ground is inside `b` (seen from above, a circle round
/// its footprint: a hill turned about any axis fits in it).
fn push_out(p: &PropDef, b: &Aabb, out: Vec3) -> f32 {
    let r = p.size.x.hypot(p.size.z) * 0.5;
    let r = if matches!(p.shape, PropShape::Box) { r } else { p.size.x.max(p.size.z) * 0.5 };
    let need = r + SKY_GAP;
    let gap = |t: f32| {
        let c = (p.center + out * t).with_y(0.0);
        c.distance(c.clamp(b.min.with_y(0.0), b.max.with_y(0.0)))
    };
    if gap(0.0) > r {
        return 0.0;
    }
    (0..400).map(|i| i as f32).find(|t| gap(*t) >= need).unwrap_or(400.0)
}

impl Kit {
    /// New level; playable area `2*hx` x `2*hz` metres centred on the origin.
    pub fn new(mission_id: u32, name: &str, hx: f32, hz: f32, ceiling: f32) -> Self {
        let z = Aabb::new(Vec3::ZERO, Vec3::ZERO);
        Self {
            l: LevelDef {
                mission_id,
                name: name.into(),
                bounds: Aabb::new(v(-hx, -3.0, -hz), v(hx, ceiling, hz)),
                ground: MaterialId::Dirt,
                ground_color: srgb(0.62, 0.58, 0.42),
                solids: Vec::new(),
                props: Vec::new(),
                interactives: Vec::new(),
                lights: Vec::new(),
                player_spawn: Vec3::ZERO,
                player_yaw: 0.0,
                bots: Vec::new(),
                start_zone: z,
                end_zone: z,
                objectives: Vec::new(),
                sun_dir: v(-0.4, -1.0, -0.3).normalize(),
                sun_lux: 11000.0,
                sun_color: srgb(1.0, 0.95, 0.85),
                ambient: 450.0,
                ambient_color: srgb(0.9, 0.92, 1.0),
                fog_color: srgb(0.8, 0.85, 0.9),
                fog_start: 80.0,
                fog_end: 400.0,
                paper: srgb(0.95, 0.92, 0.84),
                ink: srgb(0.08, 0.07, 0.10),
                accents: [srgb(0.85, 0.15, 0.10), srgb(0.98, 0.80, 0.20), srgb(0.15, 0.35, 0.65)],
                // wave 5 (CORE): climate seed per level, physical props / entrances start empty.
                ambient_c: super::climate(mission_id).0,
                altitude_hint: super::climate(mission_id).1,
                ground_holes: Vec::new(),
                height_patches: Vec::new(),
                phys_props: Vec::new(),
                entrances: Vec::new(),
                scenes: Vec::new(),
                drum_ramps: Vec::new(),
                grown: Vec::new(),
            },
            next_id: mission_id * 1000 + 1,
            old_plants: Vec::new(),
            no_boat: Vec::new(),
            boat_only: Vec::new(),
            no_ring: Vec::new(),
            sky: Vec::new(),
        }
    }

    /// The props added since `first` are a primitive plant; with row I3 on this one stands there instead.
    pub(super) fn grows(&mut self, first: usize, species: Species, foot: Vec3, height: f32) {
        let seed = (foot.x * 13.7 + foot.z * 7.3).to_bits() ^ self.old_plants.len() as u32;
        self.old_plants.push((first..self.l.props.len(), GrownDef::plant(species, foot, height, seed)));
    }
    /// Same for a boat; `length` over all.
    pub(super) fn floats(&mut self, first: usize, b: Boat, at: Vec3, yaw: f32, length: f32) {
        self.old_plants.push((first..self.l.props.len(), GrownDef::boat(b, at, yaw, length)));
    }
    pub(super) fn gone_with_boats(&mut self, first: usize) {
        self.no_boat.push(first..self.l.props.len());
    }
    pub(super) fn only_with_boats(&mut self, first: usize) {
        self.boat_only.push(first..self.l.props.len());
    }
    pub(super) fn gone_with_ring(&mut self, first: usize) {
        self.no_ring.push(first..self.l.props.len());
    }
    /// The props added since `first` are one piece of the far backdrop: `grow` keeps it out of the level.
    pub(super) fn is_sky(&mut self, first: usize) {
        self.sky.push(first..self.l.props.len());
    }
    /// Rows I1 (far ring), I2 (boats) and I3 (plants): primitive ones out, grown ones in. Call before anything removes or reorders props.
    pub(super) fn grow(&mut self, ring: bool, boats: bool, plants: bool) {
        let mut old = std::mem::take(&mut self.old_plants);
        old.retain(|(_, g)| if matches!(g.what, Grown::Boat(_)) { boats } else { plants });
        let mut extra = std::mem::take(if boats { &mut self.no_boat } else { &mut self.boat_only });
        if ring && (1..=11).contains(&self.l.mission_id) {
            extra.append(&mut self.no_ring);
            self.l.grown.push(GrownDef { what: Grown::Ring(self.l.mission_id), pos: Vec3::ZERO, rot: Vec3::ZERO, scale: 1.0 });
        }
        // The hills of the old sky layer stood up to 64 m INSIDE the levels. They have no collider, so guards looked through
        // them and the player did not. Without the ring they stay, but outside (always on, no row).
        let b = self.l.bounds;
        for r in std::mem::take(&mut self.sky) {
            let out = (self.l.props[r.start].center - (b.min + b.max) * 0.5).with_y(0.0).normalize_or_zero();
            let push = self.l.props[r.clone()].iter().map(|p| push_out(p, &b, out)).fold(0.0, f32::max);
            for p in &mut self.l.props[r] {
                p.center += out * push;
            }
        }
        let mut i = 0;
        self.l.props.retain(|_| {
            i += 1;
            !old.iter().map(|(r, _)| r).chain(&extra).any(|r| r.contains(&(i - 1)))
        });
        self.l.grown.extend(old.into_iter().map(|(_, p)| p));
    }

    pub fn finish(self) -> LevelDef {
        self.l
    }

    pub fn ground(&mut self, m: MaterialId, col: [f32; 3]) {
        self.l.ground = m;
        self.l.ground_color = col;
    }

    // ---------------------------------------------------------------- solids
    /// Solid from centre + full size.
    pub fn solid(&mut self, c: Vec3, s: Vec3, m: MaterialId, tag: &str) -> usize {
        let destructible = matches!(m, MaterialId::Glass | MaterialId::Wood | MaterialId::Plywood | MaterialId::Drywall | MaterialId::Fabric);
        self.l.solids.push(SolidDef { center: c, size: s.abs(), material: m, color: None, tag: tag.into(), destructible });
        self.l.solids.len() - 1
    }
    /// Solid from two corners.
    pub fn bx(&mut self, a: Vec3, b: Vec3, m: MaterialId, tag: &str) -> usize {
        let (lo, hi) = (a.min(b), a.max(b));
        self.solid((lo + hi) * 0.5, hi - lo, m, tag)
    }
    /// Coloured solid from two corners (colour in sRGB).
    pub fn cbx(&mut self, a: Vec3, b: Vec3, m: MaterialId, col: [f32; 3], tag: &str) -> usize {
        let i = self.bx(a, b, m, tag);
        self.l.solids[i].color = Some(srgb(col[0], col[1], col[2]));
        i
    }
    pub fn tint(&mut self, i: usize, col: [f32; 3]) {
        self.l.solids[i].color = Some(srgb(col[0], col[1], col[2]));
    }
    /// Decorative prop (no collision). `col` in sRGB, `rot` = (yaw, pitch, roll) radians.
    pub fn prop(&mut self, shape: PropShape, center: Vec3, size: Vec3, rot: Vec3, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
        self.l.props.push(PropDef { shape, center, size, rot, color: srgb(col[0], col[1], col[2]), emissive: 0.0, material: m, tag: tag.into() });
        self.l.props.len() - 1
    }
    /// Glowing prop (neon, lit window, lantern): unlit, `glow` ~1..6.
    pub fn glow(&mut self, shape: PropShape, center: Vec3, size: Vec3, rot: Vec3, col: [f32; 3], glow: f32, tag: &str) -> usize {
        let i = self.prop(shape, center, size, rot, col, MaterialId::Glass, tag);
        self.l.props[i].emissive = glow;
        i
    }
    /// Palm: leaning trunk (cylinder) + 6 drooping frond ellipsoids. Decoration only.
    pub fn palm(&mut self, x: f32, z: f32, h: f32, lean_yaw: f32) {
        let first = self.l.props.len();
        let (sy, cy) = lean_yaw.sin_cos();
        let lean = v(sy, 0.0, cy) * (h * 0.15);
        self.prop(PropShape::Cylinder, v(x, 0.0, z) + v(0.0, h * 0.5, 0.0) + lean * 0.5, v(0.35, h, 0.35), v(lean_yaw, 0.15, 0.0), [0.48, 0.36, 0.24], MaterialId::Wood, "palm trunk");
        let top = v(x, h, z) + lean;
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            let d = v(a.sin(), 0.0, a.cos());
            self.prop(PropShape::Sphere, top + d * 1.1 - v(0.0, 0.25, 0.0), v(0.5, 0.18, 2.4), v(a, 0.35, 0.0), [0.30, 0.55, 0.22], MaterialId::Wood, "palm frond");
        }
        // M8 keeps its trunks: strings of lights are wound around them.
        match self.l.mission_id {
            8 => {}
            4 => self.grows(first, Species::DatePalm, v(x, 0.0, z), h),
            _ => self.grows(first, Species::CoconutPalm, v(x, 0.0, z), h),
        }
    }
    /// Conifer: trunk + three stacked cones (Alpine / Berlin park). Decoration only.
    pub fn pine(&mut self, x: f32, z: f32, h: f32) {
        let first = self.l.props.len();
        self.prop(PropShape::Cylinder, v(x, h * 0.15, z), v(0.3, h * 0.3, 0.3), Vec3::ZERO, [0.35, 0.25, 0.18], MaterialId::Wood, "pine trunk");
        for (i, f) in [(0, 0.55f32), (1, 0.42), (2, 0.28)] {
            let y = h * (0.35 + 0.22 * i as f32);
            self.prop(PropShape::Cone, v(x, y, z), v(h * f, h * 0.38, h * f), Vec3::ZERO, [0.16, 0.32, 0.24], MaterialId::Wood, "pine crown");
        }
        self.grows(first, Species::Spruce, v(x, 0.0, z), h);
    }
    /// Horizontal slab whose TOP is at `top` (walkable surface).
    pub fn slab(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, top: f32, thick: f32, m: MaterialId, tag: &str) -> usize {
        self.bx(v(x0, top - thick, z0), v(x1, top, z1), m, tag)
    }
    /// Solid block from the ground (or `y0`) up to `top` — platforms, quays, plinths.
    pub fn block(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y0: f32, top: f32, m: MaterialId, tag: &str) -> usize {
        self.bx(v(x0, y0, z0), v(x1, top, z1), m, tag)
    }
    /// Slab minus a rectangular hole (stairwells). Up to 4 solids.
    pub fn slab_hole(&mut self, r: [f32; 4], hole: [f32; 4], top: f32, thick: f32, m: MaterialId, col: Option<[f32; 3]>, tag: &str) {
        let [x0, z0, x1, z1] = r;
        let [hx0, hz0, hx1, hz1] = hole;
        let mut parts = vec![];
        if hz0 > z0 + 0.01 {
            parts.push([x0, z0, x1, hz0]);
        }
        if hz1 < z1 - 0.01 {
            parts.push([x0, hz1, x1, z1]);
        }
        if hx0 > x0 + 0.01 {
            parts.push([x0, hz0, hx0, hz1]);
        }
        if hx1 < x1 - 0.01 {
            parts.push([hx1, hz0, x1, hz1]);
        }
        for p in parts {
            let i = self.slab(p[0], p[1], p[2], p[3], top, thick, m, tag);
            if let Some(c) = col {
                self.tint(i, c);
            }
        }
    }

    /// Straight wall from (ax,az) to (bx,bz) (axis aligned), base `y0`, height `h`,
    /// with door/window gaps. Returns the indices of the glass panes.
    #[allow(clippy::too_many_arguments)]
    pub fn wall(&mut self, ax: f32, az: f32, bx: f32, bz: f32, y0: f32, h: f32, t: f32, m: MaterialId, col: Option<[f32; 3]>, gaps: &[Gap]) -> Vec<usize> {
        let along_x = (bz - az).abs() < 1e-3;
        let (s0, s1) = if along_x { (ax.min(bx), ax.max(bx)) } else { (az.min(bz), az.max(bz)) };
        let fixed = if along_x { az } else { ax };
        let mk = |a: f32, b: f32, y_lo: f32, y_hi: f32, tt: f32| -> (Vec3, Vec3) {
            if along_x {
                (v(a, y_lo, fixed - tt * 0.5), v(b, y_hi, fixed + tt * 0.5))
            } else {
                (v(fixed - tt * 0.5, y_lo, a), v(fixed + tt * 0.5, y_hi, b))
            }
        };
        let mut gs: Vec<Gap> = gaps.to_vec();
        gs.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut cur = s0;
        let mut panes = vec![];
        let put = |k: &mut Kit, a: Vec3, b: Vec3, mm: MaterialId, tag: &str| {
            let i = k.bx(a, b, mm, tag);
            if let Some(c) = col {
                if mm == m {
                    k.l.solids[i].color = Some(c);
                }
            }
            i
        };
        for g in gs {
            let g0 = (s0 + g.at - g.w * 0.5).max(s0);
            let g1 = (s0 + g.at + g.w * 0.5).min(s1);
            if g0 > cur + 0.01 {
                let (a, b) = mk(cur, g0, y0, y0 + h, t);
                put(self, a, b, m, "wall");
            }
            if g.sill > 0.01 {
                let (a, b) = mk(g0, g1, y0, y0 + g.sill, t);
                put(self, a, b, m, "sill");
            }
            if g.top < h - 0.01 {
                let (a, b) = mk(g0, g1, y0 + g.top, y0 + h, t);
                put(self, a, b, m, "lintel");
            }
            if g.glass {
                let (a, b) = mk(g0, g1, y0 + g.sill, y0 + g.top, 0.03);
                let i = put(self, a, b, MaterialId::Glass, "window");
                panes.push(i);
                // mirror as a Window interactive (DESTRUCTION/RENDER find panes by id)
                let s = self.l.solids[i].clone();
                self.inter(InteractiveKind::Window, s.center, s.size, MaterialId::Glass, vec![]);
            }
            cur = g1;
        }
        if s1 > cur + 0.01 {
            let (a, b) = mk(cur, s1, y0, y0 + h, t);
            put(self, a, b, m, "wall");
        }
        panes
    }

    /// Stair flight starting at `base` (bottom edge centre, floor height) going `dir`,
    /// `w` wide, climbing `rise` metres. Each step is a solid stack (no gaps under).
    /// Returns the top edge centre (landing point).
    pub fn stairs(&mut self, base: Vec3, dir: Dir, w: f32, rise: f32, m: MaterialId) -> Vec3 {
        self.steps(base, dir, w, rise, STEP_RISE, STEP_RUN, m, "stairs")
    }
    /// Generic steps (ladders, escalators use other rise/run). rise_max <= 0.5.
    #[allow(clippy::too_many_arguments)]
    pub fn steps(&mut self, base: Vec3, dir: Dir, w: f32, rise: f32, rise_max: f32, run: f32, m: MaterialId, tag: &str) -> Vec3 {
        let n = (rise / rise_max).ceil().max(1.0) as usize;
        let rh = rise / n as f32;
        let d = dir.vec();
        let s = dir.side() * (w * 0.5);
        for i in 0..n {
            let p0 = base + d * (run * i as f32);
            let p1 = base + d * (run * (i + 1) as f32);
            let a = p0 - s;
            let b = p1 + s;
            self.bx(v(a.x, base.y, a.z), v(b.x, base.y + rh * (i + 1) as f32, b.z), m, tag);
        }
        base + d * (run * n as f32) + Vec3::Y * rise
    }
    /// Ladder = steep steps (0.5 rise / 0.4 run) + a `Ladder` interactive.
    pub fn ladder(&mut self, base: Vec3, dir: Dir, rise: f32) -> Vec3 {
        let top = self.steps(base, dir, 0.8, rise, 0.5, 0.4, MaterialId::Steel, "ladder");
        let mid = (base + top) * 0.5;
        let len = (top - base).with_y(0.0).length();
        let sz = if matches!(dir, Dir::N | Dir::S) { v(0.9, rise, len) } else { v(len, rise, 0.9) };
        self.inter(InteractiveKind::Ladder, mid, sz, MaterialId::Steel, vec![]);
        top
    }
    /// Thin railing / balustrade (1.0 m high) along an axis-aligned segment at height y.
    pub fn railing(&mut self, ax: f32, az: f32, bx: f32, bz: f32, y: f32, m: MaterialId) -> usize {
        let t = 0.08;
        self.bx(v(ax.min(bx) - t * 0.5, y, az.min(bz) - t * 0.5), v(ax.max(bx) + t * 0.5, y + 1.0, az.max(bz) + t * 0.5), m, "railing")
    }
    /// Pile of cover: `n` crates in a row along X starting at (x,z).
    pub fn crates(&mut self, x: f32, z: f32, n: usize, size: f32, stack_every: usize) {
        for i in 0..n {
            let cx = x + i as f32 * (size + 0.05);
            self.solid(v(cx, size * 0.5, z), Vec3::splat(size), MaterialId::Wood, "crate");
            if stack_every > 0 && i % stack_every == 0 {
                self.solid(v(cx, size * 1.5, z), Vec3::splat(size), MaterialId::Wood, "crate");
            }
        }
    }

    /// Multi-floor building. Stairs: two lanes along the west wall, flights alternate
    /// direction; each slab has a hole over the flight that arrives through it.
    pub fn house(&mut self, h: &House) -> Built {
        let t = h.thick;
        let (x0, z0, x1, z1) = (h.x0, h.z0, h.x1, h.z1);
        let mut fy = [0.0f32; 8];
        let lane_w = 1.4;
        let n_steps = (h.floor_h / STEP_RISE).ceil();
        let flight = n_steps * STEP_RUN;
        let lane_a = x0 + t + 0.05;
        let zs = z1 - t * 0.5 - 1.2; // south end of the flights (landing south of it)
        let zn = zs - flight; // north end
        let floors = h.floors.min(6);
        for f in 0..=floors {
            fy[f as usize] = h.y0 + f as f32 * h.floor_h;
        }
        for f in 0..floors {
            let y = fy[f as usize];
            let wall_h = h.floor_h - t;
            let len_x = x1 - x0;
            let len_z = z1 - z0;
            for side in [Side::N, Side::S, Side::W, Side::E] {
                let len = if matches!(side, Side::N | Side::S) { len_x } else { len_z };
                let mut gaps = vec![];
                if f == 0 {
                    for (s, p) in &h.doors {
                        if *s == side {
                            gaps.push(door(len * p));
                        }
                    }
                }
                for k in 0..h.windows {
                    let at = len * (k as f32 + 0.5) / h.windows as f32;
                    // skip windows that collide with a door or the stair lanes on the west wall
                    if gaps.iter().any(|g| (g.at - at).abs() < 1.8) {
                        continue;
                    }
                    let w = (len / h.windows as f32 * 0.45).clamp(0.8, 2.4);
                    gaps.push(if h.glass { window(at, w) } else { opening(at, w) });
                }
                let (ax, az, bx, bz) = match side {
                    Side::N => (x0, z0 + t * 0.5, x1, z0 + t * 0.5),
                    Side::S => (x0, z1 - t * 0.5, x1, z1 - t * 0.5),
                    Side::W => (x0 + t * 0.5, z0 + t, x0 + t * 0.5, z1 - t),
                    Side::E => (x1 - t * 0.5, z0 + t, x1 - t * 0.5, z1 - t),
                };
                // west/east walls are shortened by t at both ends (corners belong to N/S)
                let gaps: Vec<Gap> = if matches!(side, Side::W | Side::E) { gaps.into_iter().map(|g| Gap { at: g.at - t, ..g }).collect() } else { gaps };
                let col = h.color.map(|c| srgb(c[0], c[1], c[2]));
                self.wall(ax, az, bx, bz, y, wall_h, t, h.wall, col, &gaps);
            }
            // stair flight from this floor to the next
            let top_floor = f + 1 == floors;
            let climb = h.stairs && (!top_floor || h.roof_access);
            if climb {
                let lane = if f % 2 == 0 { lane_a } else { lane_a + lane_w };
                let (base, dir) = if f % 2 == 0 { (v(lane + lane_w * 0.5, y, zs), Dir::N) } else { (v(lane + lane_w * 0.5, y, zn), Dir::S) };
                self.stairs(base, dir, lane_w, h.floor_h, h.slab);
            }
            // slab above (floor f+1 or roof)
            let top = fy[f as usize + 1];
            let col = None;
            if climb {
                let lane = if f % 2 == 0 { lane_a } else { lane_a + lane_w };
                self.slab_hole([x0, z0, x1, z1], [lane - 0.1, zn - 0.1, lane + lane_w + 0.1, zs + 0.1], top, t, h.slab, col, if top_floor { "roof" } else { "floor" });
            } else {
                self.slab(x0, z0, x1, z1, top, t, h.slab, if top_floor { "roof" } else { "floor" });
            }
        }
        let roof = fy[floors as usize];
        if h.parapet {
            let ph = 0.9;
            let m = h.wall;
            self.bx(v(x0, roof, z0), v(x1, roof + ph, z0 + 0.25), m, "parapet");
            self.bx(v(x0, roof, z1 - 0.25), v(x1, roof + ph, z1), m, "parapet");
            self.bx(v(x0, roof, z0 + 0.25), v(x0 + 0.25, roof + ph, z1 - 0.25), m, "parapet");
            self.bx(v(x1 - 0.25, roof, z0 + 0.25), v(x1, roof + ph, z1 - 0.25), m, "parapet");
        }
        Built { floor_y: fy, center: v((x0 + x1) * 0.5, h.y0, (z0 + z1) * 0.5) }
    }

    // ---------------------------------------------------------- interactives
    pub fn inter(&mut self, kind: InteractiveKind, c: Vec3, s: Vec3, m: MaterialId, links: Vec<u32>) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.l.interactives.push(InteractiveDef { id, kind, center: c, size: s, material: m, links });
        id
    }
    /// Link `from -> to` after creation (switch -> lamps, generator -> cables).
    pub fn link(&mut self, from: u32, to: u32) {
        if let Some(i) = self.l.interactives.iter_mut().find(|i| i.id == from) {
            if !i.links.contains(&to) {
                i.links.push(to);
            }
        }
    }
    /// Door leaf placed in a gap (non-blocking for the walk grid; MISSIONS/DESTRUCTION open it).
    pub fn door_leaf(&mut self, c: Vec3, along_x: bool) -> u32 {
        let s = if along_x { v(1.2, 2.2, 0.08) } else { v(0.08, 2.2, 1.2) };
        self.inter(InteractiveKind::Door, c + Vec3::Y * 1.1, s, MaterialId::Wood, vec![])
    }
    /// Lamp fixture + its light. The light is `powered_by` the lamp itself; switches and
    /// generators reach it through `links` (generator -> switch -> lamp).
    #[allow(clippy::too_many_arguments)]
    pub fn lamp(&mut self, pos: Vec3, col: [f32; 3], intensity: f32, range: f32, spot: Option<Vec3>, shadows: bool, volumetric: bool) -> u32 {
        let id = self.inter(InteractiveKind::Lamp, pos, v(0.35, 0.35, 0.35), MaterialId::Glass, vec![]);
        self.l.lights.push(LightDef { pos, color: srgb(col[0], col[1], col[2]), intensity, range, spot_dir: spot, shadows, powered_by: Some(id), volumetric, cone_deg: crate::def::default_cone_deg() });
        id
    }
    /// Power circuit: generator -> cable -> switch -> lamps (+ alarm on the generator).
    pub fn circuit(&mut self, gen_pos: Vec3, switch_pos: Vec3, lamps: &[u32], alarm: Option<Vec3>) -> (u32, u32) {
        let sw = self.inter(InteractiveKind::LightSwitch, switch_pos, v(0.15, 0.25, 0.1), MaterialId::SheetMetal, lamps.to_vec());
        let mid = (gen_pos + switch_pos) * 0.5;
        let d = (switch_pos - gen_pos).with_y(0.0);
        let cable_sz = if d.x.abs() > d.z.abs() { v(d.x.abs().max(0.1), 0.05, 0.05) } else { v(0.05, 0.05, d.z.abs().max(0.1)) };
        let cable = self.inter(InteractiveKind::ElectricCable, v(mid.x, gen_pos.y.min(switch_pos.y) + 0.03, mid.z), cable_sz, MaterialId::Rubber, vec![sw]);
        let mut gl = vec![cable];
        if let Some(a) = alarm {
            gl.push(self.inter(InteractiveKind::Alarm, a, v(0.3, 0.3, 0.2), MaterialId::SheetMetal, vec![]));
        }
        let gen = self.inter(InteractiveKind::Generator, gen_pos + Vec3::Y * 0.6, v(1.6, 1.2, 1.0), MaterialId::Steel, gl);
        (gen, sw)
    }
    pub fn barrel(&mut self, x: f32, y: f32, z: f32) -> u32 {
        self.inter(InteractiveKind::ExplosiveBarrel, v(x, y + 0.45, z), v(0.6, 0.9, 0.6), MaterialId::SheetMetal, vec![])
    }
    pub fn water(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, surface: f32) -> u32 {
        self.inter(InteractiveKind::Water, v((x0 + x1) * 0.5, surface - 0.5, (z0 + z1) * 0.5), v(x1 - x0, 1.0, z1 - z0), MaterialId::Water, vec![])
    }
    pub fn curtain(&mut self, c: Vec3, along_x: bool, w: f32) -> u32 {
        let s = if along_x { v(w, 2.4, 0.05) } else { v(0.05, 2.4, w) };
        self.inter(InteractiveKind::Curtain, c, s, MaterialId::Fabric, vec![])
    }
    /// Tree: trunk + canopy block (pine / palm / jungle by colour).
    pub fn tree(&mut self, x: f32, z: f32, h: f32, canopy: f32, col: [f32; 3]) {
        self.cbx(v(x - 0.2, 0.0, z - 0.2), v(x + 0.2, h * 0.6, z + 0.2), MaterialId::Wood, [0.40, 0.27, 0.16], "trunk");
        self.cbx(v(x - canopy * 0.5, h * 0.45, z - canopy * 0.5), v(x + canopy * 0.5, h, z + canopy * 0.5), MaterialId::Fabric, col, "foliage");
    }
    /// Parked vehicle: body solid (cover) + `Vehicle` interactive. Long axis along X if `along_x`.
    pub fn car(&mut self, x: f32, y: f32, z: f32, along_x: bool, col: [f32; 3]) -> u32 {
        let (sx, sz) = if along_x { (4.2, 1.8) } else { (1.8, 4.2) };
        self.cbx(v(x - sx * 0.5, y, z - sz * 0.5), v(x + sx * 0.5, y + 1.0, z + sz * 0.5), MaterialId::SheetMetal, col, "car");
        let (cx, cz) = if along_x { (2.2, 1.6) } else { (1.6, 2.2) };
        self.cbx(v(x - cx * 0.5, y + 1.0, z - cz * 0.5), v(x + cx * 0.5, y + 1.45, z + cz * 0.5), MaterialId::Glass, [0.55, 0.7, 0.8], "car");
        self.inter(InteractiveKind::Vehicle, v(x, y + 0.75, z), v(sx, 1.5, sz), MaterialId::SheetMetal, vec![])
    }

    // ------------------------------------------------------- actors & goals
    pub fn spawn(&mut self, p: Vec3, yaw: f32, zone_half: Vec3) {
        self.l.player_spawn = p;
        self.l.player_yaw = yaw;
        self.l.start_zone = Aabb::from_center_half(p + Vec3::Y * zone_half.y, zone_half);
    }
    pub fn end(&mut self, c: Vec3, half: Vec3) {
        self.l.end_zone = Aabb::from_center_half(c + Vec3::Y * half.y, half);
    }
    pub fn bot(&mut self, pos: Vec3, yaw: f32, role: &str, slot: u8, patrol: &[Vec3]) {
        self.l.bots.push(BotSpawnDef { pos, yaw, patrol: patrol.to_vec(), role: role.into(), weapon_slot: slot, rank: Default::default() });
    }
    /// Objective with id `mission*10 + k`. Label is a placeholder; MISSIONS owns the text.
    pub fn objective(&mut self, k: u32, kind: ObjectiveKind, pos: Vec3, label: &str, optional: bool, score: u32) {
        let id = self.l.mission_id * 10 + k;
        self.l.objectives.push(ObjectiveDef { id, kind, pos, radius: 2.0, label: format!("PLACEHOLDER {label}"), optional, score });
    }
}

// ------------------------------------------------------------ set dressing (SETS-A, wave 2)
// Decorative helpers built on `PropDef` (no collision). Colours in sRGB like the rest of the kit.
// SETS-B / SETS-C may use them; ask SETS-A on its board for new ones (existing signatures never change).

/// Outward normal of a house side.
pub fn side_normal(s: Side) -> Vec3 {
    match s {
        Side::N => v(0.0, 0.0, -1.0),
        Side::S => v(0.0, 0.0, 1.0),
        Side::W => v(-1.0, 0.0, 0.0),
        Side::E => v(1.0, 0.0, 0.0),
    }
}

/// Deterministic pseudo-random value in [0, 1) for scatter (no Rng state needed).
pub fn jitter(i: u32) -> f32 {
    let mut x = i.wrapping_mul(2_654_435_761).wrapping_add(0x9E37_79B9);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x % 10_000) as f32 / 10_000.0
}

/// One window opening of a `House` (same placement rules as `Kit::house`).
#[derive(Clone, Copy, Debug)]
pub struct WinSlot {
    /// Centre of the opening on the wall's OUTER face.
    pub c: Vec3,
    pub side: Side,
    pub w: f32,
    pub h: f32,
    pub floor: u32,
}

/// Window openings of a house, computed with the exact rules of `Kit::house` (door skip, widths, sill 0.9, top 2.2).
pub fn house_windows(h: &House) -> Vec<WinSlot> {
    let mut out = vec![];
    if h.windows == 0 {
        return out;
    }
    for f in 0..h.floors.min(6) {
        let y = h.y0 + f as f32 * h.floor_h;
        for side in [Side::N, Side::S, Side::W, Side::E] {
            let len = if matches!(side, Side::N | Side::S) { h.x1 - h.x0 } else { h.z1 - h.z0 };
            let mut doors = vec![];
            if f == 0 {
                for (s, p) in &h.doors {
                    if *s == side {
                        doors.push(len * p);
                    }
                }
            }
            for k in 0..h.windows {
                let at = len * (k as f32 + 0.5) / h.windows as f32;
                if doors.iter().any(|d| (d - at).abs() < 1.8) {
                    continue;
                }
                let w = (len / h.windows as f32 * 0.45).clamp(0.8, 2.4);
                let cy = y + (0.9 + 2.2) * 0.5;
                let c = match side {
                    Side::N => v(h.x0 + at, cy, h.z0),
                    Side::S => v(h.x0 + at, cy, h.z1),
                    Side::W => v(h.x0, cy, h.z0 + at),
                    Side::E => v(h.x1, cy, h.z0 + at),
                };
                out.push(WinSlot { c, side, w, h: 1.3, floor: f });
            }
        }
    }
    out
}

impl Kit {
    /// Axis-aligned prop box from two corners.
    pub fn pbx(&mut self, a: Vec3, b: Vec3, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
        let (lo, hi) = (a.min(b), a.max(b));
        self.prop(PropShape::Box, (lo + hi) * 0.5, hi - lo, Vec3::ZERO, col, m, tag)
    }
    /// Axis-aligned glowing box from two corners.
    pub fn gbx(&mut self, a: Vec3, b: Vec3, col: [f32; 3], glow: f32, tag: &str) -> usize {
        let (lo, hi) = (a.min(b), a.max(b));
        self.glow(PropShape::Box, (lo + hi) * 0.5, hi - lo, Vec3::ZERO, col, glow, tag)
    }
    /// Shape stretched from `a` to `b` (its local Y axis), cross-section `w` x `d` (cables, poles, struts, ropes).
    #[allow(clippy::too_many_arguments)]
    pub fn span(&mut self, shape: PropShape, a: Vec3, b: Vec3, w: f32, d: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
        let dv = b - a;
        let len = dv.length().max(0.001);
        let n = dv / len;
        let pitch = n.y.clamp(-1.0, 1.0).acos();
        let yaw = n.x.atan2(n.z);
        self.prop(shape, (a + b) * 0.5, v(w, len, d), v(yaw, pitch, 0.0), col, m, tag)
    }
    /// Cylinder rod from `a` to `b`, diameter `d`.
    pub fn rod(&mut self, a: Vec3, b: Vec3, d: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
        self.span(PropShape::Cylinder, a, b, d, d, col, m, tag)
    }
    /// Gable roof (two wedges) over the rectangle, eaves at `y`, ridge `rise` higher, `over` overhang.
    /// Ridge along X when `along_x`, else along Z.
    #[allow(clippy::too_many_arguments)]
    pub fn gable_roof(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, rise: f32, over: f32, along_x: bool, col: [f32; 3], tag: &str) {
        use std::f32::consts::FRAC_PI_2;
        let (x0, z0, x1, z1) = (x0 - over, z0 - over, x1 + over, z1 + over);
        let cy = y + rise * 0.5;
        if along_x {
            let half = (z1 - z0) * 0.5;
            let zm = (z0 + z1) * 0.5;
            // wedge: high at local -X, low at +X; yaw -90 deg sends local +X to +Z
            self.prop(PropShape::Wedge, v((x0 + x1) * 0.5, cy, zm + half * 0.5), v(half, rise, x1 - x0), v(-FRAC_PI_2, 0.0, 0.0), col, MaterialId::Brick, tag);
            self.prop(PropShape::Wedge, v((x0 + x1) * 0.5, cy, zm - half * 0.5), v(half, rise, x1 - x0), v(FRAC_PI_2, 0.0, 0.0), col, MaterialId::Brick, tag);
        } else {
            let half = (x1 - x0) * 0.5;
            let xm = (x0 + x1) * 0.5;
            self.prop(PropShape::Wedge, v(xm + half * 0.5, cy, (z0 + z1) * 0.5), v(half, rise, z1 - z0), Vec3::ZERO, col, MaterialId::Brick, tag);
            self.prop(PropShape::Wedge, v(xm - half * 0.5, cy, (z0 + z1) * 0.5), v(half, rise, z1 - z0), v(std::f32::consts::PI, 0.0, 0.0), col, MaterialId::Brick, tag);
        }
    }
    /// Merlons (crenellations) along an axis-aligned segment: blocks `w` wide every `every` m, `h` high, `t` thick.
    #[allow(clippy::too_many_arguments)]
    pub fn merlons(&mut self, ax: f32, az: f32, bx: f32, bz: f32, y: f32, t: f32, h: f32, w: f32, every: f32, col: [f32; 3]) {
        let a = v(ax, y, az);
        let b = v(bx, y, bz);
        let len = (b - a).length();
        let n = (len / every).floor().max(1.0) as usize;
        let d = (b - a) / len.max(0.001);
        let along_x = d.x.abs() > d.z.abs();
        for i in 0..n {
            let c = a + d * (every * (i as f32 + 0.5)) + Vec3::Y * (h * 0.5);
            let s = if along_x { v(w, h, t) } else { v(t, h, w) };
            self.prop(PropShape::Box, c, s, Vec3::ZERO, col, MaterialId::Brick, "merlon");
        }
    }
    /// Round tower: drum from `y0` to `y0 + h`, radius `r`, conical roof `roof_h` (0 = crenellated flat top).
    #[allow(clippy::too_many_arguments)]
    pub fn round_tower(&mut self, x: f32, z: f32, y0: f32, r: f32, h: f32, roof_h: f32, wall: [f32; 3], roof: [f32; 3]) {
        self.prop(PropShape::Cylinder, v(x, y0 + h * 0.5, z), v(r * 2.0, h, r * 2.0), Vec3::ZERO, wall, MaterialId::Brick, "tower drum");
        // string course just under the top
        self.prop(PropShape::Cylinder, v(x, y0 + h - 0.6, z), v(r * 2.0 + 0.5, 0.35, r * 2.0 + 0.5), Vec3::ZERO, [wall[0] * 0.8, wall[1] * 0.8, wall[2] * 0.8], MaterialId::Brick, "tower course");
        if roof_h > 0.0 {
            self.prop(PropShape::Cone, v(x, y0 + h + roof_h * 0.5, z), v(r * 2.0 + 0.9, roof_h, r * 2.0 + 0.9), Vec3::ZERO, roof, MaterialId::Wood, "tower roof");
        } else {
            let n = ((r * std::f32::consts::TAU) / 1.6).floor().max(6.0) as usize;
            for i in 0..n {
                let a = i as f32 * std::f32::consts::TAU / n as f32;
                let p = v(x + a.sin() * (r - 0.25), y0 + h + 0.45, z + a.cos() * (r - 0.25));
                self.prop(PropShape::Box, p, v(0.8, 0.9, 0.5), v(a, 0.0, 0.0), wall, MaterialId::Brick, "merlon");
            }
        }
    }
    /// Window dressing on a `WinSlot`: frame + sill; `lit` > 0 adds a glowing upper pane (lamp-lit blind);
    /// `shutter` adds two open shutters beside the opening.
    pub fn dress_window(&mut self, s: &WinSlot, frame: [f32; 3], lit: f32, glow_col: [f32; 3], shutter: Option<[f32; 3]>) {
        let n = side_normal(s.side);
        let along = v(n.z.abs(), 0.0, n.x.abs()); // unit along the wall
        let c = s.c + n * 0.04;
        let thin = |l: f32, h: f32, d: f32| along * l + Vec3::Y * h + v(n.x.abs(), 0.0, n.z.abs()) * d;
        // sill + lintel
        self.prop(PropShape::Box, c - Vec3::Y * (s.h * 0.5 + 0.06), thin(s.w + 0.3, 0.12, 0.22), Vec3::ZERO, frame, MaterialId::Concrete, "sill");
        self.prop(PropShape::Box, c + Vec3::Y * (s.h * 0.5 + 0.08), thin(s.w + 0.2, 0.16, 0.12), Vec3::ZERO, frame, MaterialId::Concrete, "lintel");
        if lit > 0.0 {
            let top = c.y + s.h * 0.5;
            let hh = s.h * 0.45;
            self.glow(PropShape::Box, v(c.x, top - hh * 0.5, c.z) - n * 0.02, thin(s.w * 0.92, hh, 0.04), Vec3::ZERO, glow_col, lit, "lit window");
        }
        if let Some(sc) = shutter {
            for sgn in [-1.0f32, 1.0] {
                let p = c + along * (sgn * (s.w * 0.5 + s.w * 0.25 + 0.05)) + n * 0.03;
                self.prop(PropShape::Box, p, thin(s.w * 0.5, s.h + 0.1, 0.06), Vec3::ZERO, sc, MaterialId::Wood, "shutter");
            }
        }
    }
    /// Mountain backdrop: cone of radius `r`, height `h` (base at y = -2), optional snow cap.
    pub fn mountain(&mut self, x: f32, z: f32, r: f32, h: f32, col: [f32; 3], cap: Option<[f32; 3]>) {
        self.prop(PropShape::Cone, v(x, h * 0.5 - 2.0, z), v(r * 2.0, h, r * 2.0), Vec3::ZERO, col, MaterialId::Concrete, "mountain");
        if let Some(cc) = cap {
            let f = 0.3;
            self.prop(PropShape::Cone, v(x, h * (1.0 - f * 0.5) - 2.0 + 0.3, z), v(r * 2.0 * f * 1.04, h * f, r * 2.0 * f * 1.04), Vec3::ZERO, cc, MaterialId::Ice, "snow cap");
        }
    }
    /// Mountain massif (4 props): dark forested foot + a tilted main peak and two shoulders in `peak` colour
    /// (snow for Alpine, rock/green elsewhere). Asymmetric so it reads as a ridge, not a triangle.
    #[allow(clippy::too_many_arguments)]
    pub fn massif(&mut self, x: f32, z: f32, r: f32, h: f32, seed: u32, foot: [f32; 3], peak: [f32; 3]) {
        let first = self.l.props.len();
        let j = |k: u32| jitter(seed * 7 + k) - 0.5;
        let face = (v(x, 0.0, z) * -1.0).normalize_or_zero(); // towards the map centre
        let side = v(-face.z, 0.0, face.x);
        self.prop(PropShape::Cone, v(x, h * 0.2 - 2.0, z), v(r * 2.4, h * 0.45, r * 2.1), v(j(1), 0.0, 0.0), foot, MaterialId::Concrete, "mountain");
        let pk = [(0.0f32, 1.0f32, 0.62f32), (0.55, 0.72, 0.46), (-0.6, 0.62, 0.44)];
        for (i, (o, hf, rf)) in pk.into_iter().enumerate() {
            let c = v(x, 0.0, z) + side * (o * r * (1.0 + j(2 + i as u32) * 0.3)) - face * (r * 0.1 * i as f32);
            let hh = h * hf * (1.0 + j(5 + i as u32) * 0.25);
            let tint = 1.0 - i as f32 * 0.07;
            self.prop(PropShape::Cone, v(c.x, hh * 0.5 + h * 0.05 - 2.0, c.z), v(r * 2.0 * rf, hh, r * 1.7 * rf), v(j(8 + i as u32), j(11 + i as u32) * 0.25, j(14 + i as u32) * 0.25), [peak[0] * tint, peak[1] * tint, peak[2] * tint], MaterialId::Ice, "mountain peak");
        }
        self.gone_with_ring(first);
    }
    /// Mangrove: arching prop roots from the water (`y` = water level) + low dense crown. Decoration only.
    pub fn mangrove(&mut self, x: f32, y: f32, z: f32, h: f32, seed: u32) {
        let first = self.l.props.len();
        let top = v(x, y + h * 0.45, z);
        for i in 0..4u32 {
            let a = (i as f32 + jitter(seed * 5 + i) * 0.6) * std::f32::consts::TAU / 4.0;
            let foot = v(x + a.sin() * h * 0.32, y - 0.2, z + a.cos() * h * 0.32);
            self.rod(foot, top, 0.14, [0.36, 0.28, 0.22], MaterialId::Wood, "mangrove root");
        }
        self.rod(top, top + v(0.0, h * 0.25, 0.0), 0.25, [0.36, 0.28, 0.22], MaterialId::Wood, "mangrove trunk");
        let g = [0.20, 0.38, 0.20];
        self.prop(PropShape::Sphere, top + v(0.0, h * 0.35, 0.0), v(h * 0.9, h * 0.38, h * 0.8), v(jitter(seed) * 3.0, 0.0, 0.0), g, MaterialId::Wood, "mangrove crown");
        self.prop(PropShape::Sphere, top + v(h * 0.25, h * 0.45, -h * 0.1), v(h * 0.5, h * 0.3, h * 0.5), Vec3::ZERO, [0.26, 0.45, 0.24], MaterialId::Wood, "mangrove crown");
        self.grows(first, Species::Mangrove, v(x, y, z), h);
    }
    /// Volcano backdrop: wide jungle foot, truncated rock cone, dark crater lip and a smoke plume.
    pub fn volcano(&mut self, x: f32, z: f32, r: f32, h: f32) {
        self.prop(PropShape::Cone, v(x, h * 0.18 - 2.0, z), v(r * 2.6, h * 0.4, r * 2.4), Vec3::ZERO, [0.20, 0.38, 0.22], MaterialId::Dirt, "volcano foot");
        self.prop(PropShape::Cone, v(x, h * 0.5 - 2.0, z), v(r * 2.0, h, r * 2.0), Vec3::ZERO, [0.40, 0.36, 0.34], MaterialId::Concrete, "volcano");
        // truncation: a flat dark crater lip hides the apex
        self.prop(PropShape::Cylinder, v(x, h * 0.82 - 2.0, z), v(r * 0.42, h * 0.06, r * 0.42), Vec3::ZERO, [0.22, 0.20, 0.20], MaterialId::Concrete, "crater");
        self.prop(PropShape::Cone, v(x, h * 0.84 - 2.0, z), v(r * 0.46, h * 0.36, r * 0.46), Vec3::ZERO, [0.30, 0.28, 0.27], MaterialId::Concrete, "volcano summit");
        for i in 0..4 {
            let k = i as f32;
            self.prop(PropShape::Sphere, v(x + k * r * 0.12, h * (1.08 + k * 0.14) - 2.0, z + k * r * 0.04), v(r * (0.35 + k * 0.1), h * 0.12, r * (0.3 + k * 0.08)), Vec3::ZERO, [0.78, 0.78, 0.76], MaterialId::Fabric, "smoke");
        }
    }
    /// F12 helper: put a ~1 m cover block (solid, tag `set cover post`) 1.3-1.6 m from a bot stop `p`, on a direction
    /// that keeps clear of every bot patrol leg already placed (>= 1.25 m) and of existing solids, standing on the
    /// ground or on a solid top at `p.y`. Returns false when no direction fits. Call after the bots are placed.
    pub fn post_cover(&mut self, p: Vec3, col: [f32; 3], m: MaterialId) -> bool {
        let mut legs: Vec<(Vec3, Vec3)> = vec![];
        for b in &self.l.bots {
            if b.patrol.is_empty() {
                continue;
            }
            let mut pts = vec![b.pos];
            pts.extend(b.patrol.iter().copied());
            pts.push(b.pos);
            for w in pts.windows(2) {
                legs.push((w[0], w[1]));
            }
        }
        let seg_d = |q: Vec3, a: Vec3, b: Vec3| -> f32 {
            let (q, a, b) = (q.with_y(0.0), a.with_y(0.0), b.with_y(0.0));
            let ab = b - a;
            let t = if ab.length_squared() < 1e-6 { 0.0 } else { ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0) };
            (a + ab * t - q).length()
        };
        let (hx, hh, hz) = (0.5f32, 1.05f32, 0.5f32);
        for r in [1.3f32, 1.6] {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                let c = v(p.x + a.sin() * r, p.y, p.z + a.cos() * r);
                if legs.iter().any(|(a, b)| (a.y - p.y).abs() < 1.0 && seg_d(c, *a, *b) < 1.25) {
                    continue;
                }
                let lo = v(c.x - hx, p.y, c.z - hz);
                let hi = v(c.x + hx, p.y + hh, c.z + hz);
                let blocked = self.l.solids.iter().any(|s| {
                    let (sl, sh) = (s.center - s.size * 0.5, s.center + s.size * 0.5);
                    sl.x < hi.x + 0.3 && sh.x > lo.x - 0.3 && sl.z < hi.z + 0.3 && sh.z > lo.z - 0.3 && sl.y < hi.y && sh.y > lo.y + 0.05
                });
                let supported = p.y < 0.05
                    || self.l.solids.iter().any(|s| {
                        let (sl, sh) = (s.center - s.size * 0.5, s.center + s.size * 0.5);
                        (sh.y - p.y).abs() < 0.06 && sl.x <= lo.x && sh.x >= hi.x && sl.z <= lo.z && sh.z >= hi.z
                    });
                if blocked || !supported || !self.l.bounds.contains(c + Vec3::Y * 0.5) {
                    continue;
                }
                let i = self.bx(lo, hi, m, "set cover post");
                self.l.solids[i].color = Some(srgb(col[0], col[1], col[2]));
                self.pbx(lo + v(0.1, hh, 0.1), v(c.x, p.y + hh + 0.45, c.z + hz - 0.1), col, m, "crate");
                return true;
            }
        }
        false
    }
    /// Snowy conifer: pine + white snow caps on the tiers.
    pub fn snowy_pine(&mut self, x: f32, z: f32, h: f32, snow: [f32; 3]) {
        self.pine(x, z, h);
        for (i, f) in [(0, 0.55f32), (1, 0.42), (2, 0.28)] {
            let y = h * (0.35 + 0.22 * i as f32) + h * 0.08;
            self.prop(PropShape::Cone, v(x, y, z), v(h * f * 0.62, h * 0.2, h * f * 0.62), Vec3::ZERO, snow, MaterialId::Ice, "pine snow");
        }
    }
    /// Conifer standing at height `y`: trunk + 3 tiers (+ 2 snow caps when `snow` is set). 4 or 6 props.
    pub fn conifer(&mut self, x: f32, y: f32, z: f32, h: f32, snow: Option<[f32; 3]>) {
        let first = self.l.props.len();
        self.prop(PropShape::Cylinder, v(x, y + h * 0.15, z), v(0.3, h * 0.3, 0.3), Vec3::ZERO, [0.35, 0.25, 0.18], MaterialId::Wood, "pine trunk");
        for (i, f) in [(0, 0.55f32), (1, 0.42), (2, 0.28)] {
            let yy = y + h * (0.35 + 0.22 * i as f32);
            self.prop(PropShape::Cone, v(x, yy, z), v(h * f, h * 0.38, h * f), v(i as f32 * 0.7, 0.0, 0.0), [0.13, 0.27, 0.21], MaterialId::Wood, "pine crown");
            if let (Some(sc), true) = (snow, i != 1) {
                self.prop(PropShape::Cone, v(x, yy + h * 0.1, z), v(h * f * 0.6, h * 0.19, h * f * 0.6), Vec3::ZERO, sc, MaterialId::Ice, "pine snow");
            }
        }
        self.grows(first, if snow.is_some() { Species::SpruceSnow } else { Species::Spruce }, v(x, y, z), h);
    }
    /// Cheap far-forest conifer (one tall cone + optional snow tip, no trunk): 1-2 props.
    pub fn far_pine(&mut self, x: f32, y: f32, z: f32, h: f32, snow: Option<[f32; 3]>) {
        let first = self.l.props.len();
        self.prop(PropShape::Cone, v(x, y + h * 0.45, z), v(h * 0.42, h * 0.9, h * 0.42), Vec3::ZERO, [0.11, 0.22, 0.18], MaterialId::Wood, "pine crown");
        if let Some(sc) = snow {
            self.prop(PropShape::Cone, v(x, y + h * 0.78, z), v(h * 0.17, h * 0.26, h * 0.17), Vec3::ZERO, sc, MaterialId::Ice, "pine snow");
        }
        // every third tree of the winter forest is a larch, bare in December
        let sp = if snow.is_none() { Species::Spruce } else if self.old_plants.len() % 3 == 2 { Species::LarchBare } else { Species::SpruceSnow };
        self.grows(first, sp, v(x, y, z), h);
    }
    /// Umbrella (stone) pine: leaning trunk + flat wide crown clumps.
    pub fn umbrella_pine(&mut self, x: f32, z: f32, h: f32, lean_yaw: f32) {
        let first = self.l.props.len();
        let (sy, cy) = lean_yaw.sin_cos();
        let top = v(x + sy * h * 0.25, h * 0.82, z + cy * h * 0.25);
        self.rod(v(x, 0.0, z), top, 0.4, [0.42, 0.30, 0.22], MaterialId::Wood, "pine trunk");
        let g = [0.22, 0.38, 0.20];
        self.prop(PropShape::Sphere, top + v(0.0, h * 0.08, 0.0), v(h * 0.95, h * 0.22, h * 0.85), v(lean_yaw, 0.0, 0.0), g, MaterialId::Wood, "pine crown");
        self.prop(PropShape::Sphere, top + v(sy * h * 0.18, h * 0.16, cy * h * 0.18), v(h * 0.6, h * 0.16, h * 0.55), v(lean_yaw, 0.0, 0.0), [0.27, 0.45, 0.24], MaterialId::Wood, "pine crown");
        self.prop(PropShape::Sphere, top + v(-sy * h * 0.22, h * 0.02, -cy * h * 0.22), v(h * 0.5, h * 0.14, h * 0.5), v(lean_yaw, 0.0, 0.0), [0.18, 0.33, 0.18], MaterialId::Wood, "pine crown");
        self.grows(first, Species::AleppoPine, v(x, 0.0, z), h);
    }
    /// Italian cypress: narrow dark spindle.
    pub fn cypress(&mut self, x: f32, z: f32, h: f32) {
        let first = self.l.props.len();
        self.prop(PropShape::Cylinder, v(x, 0.6, z), v(0.25, 1.2, 0.25), Vec3::ZERO, [0.38, 0.28, 0.20], MaterialId::Wood, "cypress trunk");
        self.prop(PropShape::Sphere, v(x, h * 0.55, z), v(h * 0.2, h * 0.95, h * 0.2), Vec3::ZERO, [0.13, 0.27, 0.17], MaterialId::Wood, "cypress");
        self.grows(first, Species::Cypress, v(x, 0.0, z), h);
    }
    /// Bush / shrub clump.
    pub fn bush(&mut self, x: f32, y: f32, z: f32, r: f32, col: [f32; 3]) {
        let first = self.l.props.len();
        self.prop(PropShape::Sphere, v(x, y + r * 0.45, z), v(r * 2.0, r * 1.1, r * 1.8), Vec3::ZERO, col, MaterialId::Wood, "bush");
        if r < 2.0 {
            self.grows(first, Species::Shrub, v(x, y, z), r * 1.35);
        }
    }
    /// String of glowing bulbs from `a` to `b` with a catenary sag; colours cycle through `cols`.
    pub fn string_lights(&mut self, a: Vec3, b: Vec3, n: usize, sag: f32, cols: &[[f32; 3]], glow: f32) {
        let n = n.max(2);
        let mut prev = a;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let p = a.lerp(b, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t));
            if i > 0 {
                self.rod(prev, p, 0.025, [0.08, 0.08, 0.08], MaterialId::Rubber, "light wire");
            }
            if i > 0 && i < n {
                let c = cols[i % cols.len().max(1)];
                self.glow(PropShape::Sphere, p - Vec3::Y * 0.15, Vec3::splat(0.34), Vec3::ZERO, c, glow, "bulb");
            }
            prev = p;
        }
    }
    /// Decorative lamp post (no light): base, fluted post, lantern glow, cap. Returns the lantern centre.
    pub fn lamp_post(&mut self, x: f32, y: f32, z: f32, h: f32, col: [f32; 3], glow: f32) -> Vec3 {
        let iron = [0.10, 0.11, 0.12];
        self.prop(PropShape::Cylinder, v(x, y + 0.35, z), v(0.45, 0.7, 0.45), Vec3::ZERO, iron, MaterialId::Steel, "lamp base");
        self.prop(PropShape::Cylinder, v(x, y + h * 0.5, z), v(0.16, h, 0.16), Vec3::ZERO, iron, MaterialId::Steel, "lamp post");
        let l = v(x, y + h + 0.3, z);
        self.glow(PropShape::Box, l, v(0.38, 0.5, 0.38), Vec3::ZERO, col, glow, "lantern");
        self.prop(PropShape::Cone, l + Vec3::Y * 0.4, v(0.6, 0.3, 0.6), Vec3::ZERO, iron, MaterialId::Steel, "lantern cap");
        l
    }
    /// Balusters (+ top rail) along an axis-aligned segment, base at `y`, height 0.95.
    #[allow(clippy::too_many_arguments)]
    pub fn balusters(&mut self, ax: f32, az: f32, bx: f32, bz: f32, y: f32, every: f32, col: [f32; 3]) {
        let a = v(ax, y, az);
        let b = v(bx, y, bz);
        let len = (b - a).length();
        let d = (b - a) / len.max(0.001);
        let n = (len / every).floor().max(1.0) as usize;
        for i in 0..=n {
            let p = a + d * (len * i as f32 / n as f32);
            self.prop(PropShape::Capsule, p + Vec3::Y * 0.45, v(0.22, 0.75, 0.22), Vec3::ZERO, col, MaterialId::Plaster, "baluster");
        }
        let along_x = d.x.abs() > d.z.abs();
        let s = |l: f32, h: f32, t: f32| if along_x { v(l, h, t) } else { v(t, h, l) };
        self.prop(PropShape::Box, (a + b) * 0.5 + Vec3::Y * 0.95, s(len + 0.2, 0.14, 0.3), Vec3::ZERO, col, MaterialId::Plaster, "balustrade rail");
        self.prop(PropShape::Box, (a + b) * 0.5 + Vec3::Y * 0.05, s(len + 0.2, 0.1, 0.28), Vec3::ZERO, col, MaterialId::Plaster, "balustrade plinth");
    }
    /// 1950s-60s mahogany runabout (Riva-like) floating at `y` (waterline), heading `yaw` (0 = bow to -Z).
    pub fn runabout(&mut self, x: f32, y: f32, z: f32, yaw: f32, len: f32, deck: [f32; 3]) {
        let first = self.l.props.len();
        let (s, c) = yaw.sin_cos();
        let fwd = v(-s, 0.0, -c);
        let p = v(x, y, z);
        let hull = [0.50, 0.24, 0.12];
        let w = len * 0.3;
        self.prop(PropShape::Box, p + Vec3::Y * 0.25 - fwd * (len * 0.1), v(w, 0.7, len * 0.8), v(yaw, 0.0, 0.0), hull, MaterialId::Wood, "riva hull");
        // pointed bow: box rotated 45 deg
        let b = w * 0.7071;
        self.prop(PropShape::Box, p + Vec3::Y * 0.25 + fwd * (len * 0.3), v(b, 0.7, b), v(yaw + std::f32::consts::FRAC_PI_4, 0.0, 0.0), hull, MaterialId::Wood, "riva bow");
        // pale deck stripe + seats + windscreen + chrome
        self.prop(PropShape::Box, p + Vec3::Y * 0.62 - fwd * (len * 0.1), v(w * 0.15, 0.04, len * 0.78), v(yaw, 0.0, 0.0), deck, MaterialId::Wood, "riva stripe");
        self.prop(PropShape::Box, p + Vec3::Y * 0.75 - fwd * (len * 0.2), v(w * 0.85, 0.3, len * 0.25), v(yaw, 0.0, 0.0), [0.85, 0.82, 0.74], MaterialId::Fabric, "riva seats");
        self.prop(PropShape::Box, p + Vec3::Y * 0.85 + fwd * (len * 0.02), v(w * 0.9, 0.35, 0.05), v(yaw, -0.4, 0.0), [0.70, 0.85, 0.95], MaterialId::Glass, "riva windscreen");
        self.floats(first, Boat::Runabout, p, yaw, len.max(8.02));
    }
    /// Irregular rock: a rotated box + an ellipsoid (crag, shoreline). `s` = rough size.
    pub fn rock(&mut self, c: Vec3, s: Vec3, yaw: f32, col: [f32; 3]) {
        self.prop(PropShape::Box, c, s, v(yaw, 0.12, 0.08), col, MaterialId::Concrete, "rock");
        self.prop(PropShape::Sphere, c + v(s.x * 0.2, s.y * 0.25, -s.z * 0.15), s * 0.9, v(yaw + 0.7, 0.0, 0.0), [col[0] * 0.85, col[1] * 0.85, col[2] * 0.85], MaterialId::Concrete, "rock");
    }
    /// Flat horizontal plane prop (sea beyond the map, snowfields): `y` = top surface.
    pub fn sheet(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
        self.pbx(v(x0, y - 0.05, z0), v(x1, y, z1), col, m, tag)
    }
}

// ------------------------------------------------------------ painted lettering + period vehicles (SETS-A2, wave 3)
// DECORATION only (PropDef). Orientation (same as kit_c): a sign with yaw `t` faces n = (sin t, 0, cos t) and reads
// along r = (cos t, 0, -sin t); yaw 0 faces +Z (towards the start zone of a level).

type Seg = (f32, f32, f32, f32);

/// Stroke font for painted signs (unit cell, x right, y up). Latin capitals, digits and a few marks.
fn sign_glyph(c: char) -> &'static [Seg] {
    match c {
        'A' => &[(0.0, 0.0, 0.5, 1.0), (0.5, 1.0, 1.0, 0.0), (0.22, 0.38, 0.78, 0.38)],
        'B' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.8, 1.0), (0.8, 1.0, 0.8, 0.5), (0.0, 0.5, 1.0, 0.5), (1.0, 0.5, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'C' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        'D' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.7, 1.0), (0.7, 1.0, 1.0, 0.7), (1.0, 0.7, 1.0, 0.3), (1.0, 0.3, 0.7, 0.0), (0.7, 0.0, 0.0, 0.0)],
        'E' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (0.0, 0.5, 0.8, 0.5), (0.0, 0.0, 1.0, 0.0)],
        'F' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (0.0, 0.5, 0.8, 0.5)],
        'G' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 0.45), (1.0, 0.45, 0.5, 0.45)],
        'H' => &[(0.0, 0.0, 0.0, 1.0), (1.0, 0.0, 1.0, 1.0), (0.0, 0.5, 1.0, 0.5)],
        'I' => &[(0.5, 0.0, 0.5, 1.0)],
        'J' => &[(1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.3)],
        'K' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 0.45, 1.0, 1.0), (0.3, 0.6, 1.0, 0.0)],
        'L' => &[(0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        'M' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.5, 0.4), (0.5, 0.4, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0)],
        'N' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)],
        'O' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'P' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5)],
        'Q' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.6, 0.3, 1.05, -0.12)],
        'R' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5), (0.4, 0.5, 1.0, 0.0)],
        'S' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.5), (0.0, 0.5, 1.0, 0.5), (1.0, 0.5, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'T' => &[(0.0, 1.0, 1.0, 1.0), (0.5, 1.0, 0.5, 0.0)],
        'U' => &[(0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)],
        'V' => &[(0.0, 1.0, 0.5, 0.0), (0.5, 0.0, 1.0, 1.0)],
        'W' => &[(0.0, 1.0, 0.25, 0.0), (0.25, 0.0, 0.5, 0.6), (0.5, 0.6, 0.75, 0.0), (0.75, 0.0, 1.0, 1.0)],
        'X' => &[(0.0, 0.0, 1.0, 1.0), (0.0, 1.0, 1.0, 0.0)],
        'Y' => &[(0.0, 1.0, 0.5, 0.5), (1.0, 1.0, 0.5, 0.5), (0.5, 0.5, 0.5, 0.0)],
        'Z' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        '0' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.2, 0.2, 0.8, 0.8)],
        '1' => &[(0.55, 0.0, 0.55, 1.0), (0.55, 1.0, 0.2, 0.75)],
        '2' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5), (0.0, 0.5, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        '3' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.2, 0.5, 1.0, 0.5)],
        '4' => &[(0.0, 1.0, 0.0, 0.45), (0.0, 0.45, 1.0, 0.45), (0.75, 1.0, 0.75, 0.0)],
        '5' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.55), (0.0, 0.55, 1.0, 0.55), (1.0, 0.55, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        '6' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5)],
        '7' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.4, 0.0)],
        '8' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.0, 0.5, 1.0, 0.5)],
        '9' => &[(1.0, 0.5, 0.0, 0.5), (0.0, 0.5, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        '-' => &[(0.15, 0.5, 0.85, 0.5)],
        '+' => &[(0.1, 0.5, 0.9, 0.5), (0.5, 0.15, 0.5, 0.85)],
        '!' => &[(0.5, 1.0, 0.5, 0.3), (0.5, 0.06, 0.5, 0.0)],
        '.' => &[(0.5, 0.0, 0.5, 0.06)],
        ',' => &[(0.55, 0.08, 0.4, -0.15)],
        ':' => &[(0.5, 0.15, 0.5, 0.2), (0.5, 0.7, 0.5, 0.75)],
        '\'' => &[(0.5, 1.0, 0.45, 0.72)],
        '/' => &[(0.0, 0.0, 1.0, 1.0)],
        '<' => &[(0.0, 0.5, 1.0, 0.5), (0.0, 0.5, 0.42, 0.88), (0.0, 0.5, 0.42, 0.12)],
        '>' => &[(0.0, 0.5, 1.0, 0.5), (1.0, 0.5, 0.58, 0.88), (1.0, 0.5, 0.58, 0.12)],
        _ => &[],
    }
}

/// Accented capitals print as their base letter (+ umlaut dots / acute stroke).
fn sign_fold(c: char) -> (char, u8) {
    match c {
        'Ä' => ('A', 1),
        'Ö' => ('O', 1),
        'Ü' => ('U', 1),
        'É' => ('E', 2),
        'È' | 'Ê' => ('E', 0),
        'À' | 'Â' => ('A', 0),
        'Ô' => ('O', 0),
        'Ç' => ('C', 0),
        _ => (c, 0),
    }
}

/// Advance width of a glyph in units of the glyph height.
fn sign_glyph_w(c: char) -> f32 {
    match c {
        ' ' => 0.45,
        'I' | '1' | '!' | '.' | ',' | ':' | '\'' => 0.3,
        'M' | 'W' => 0.8,
        _ => 0.62,
    }
}

/// Width and height (metres) of a painted text block (`\n` = new line), glyph height `h`.
pub fn text_extent(text: &str, h: f32) -> (f32, f32) {
    let gap = h * 0.24;
    let mut w: f32 = 0.0;
    let mut lines = 0;
    for line in text.split('\n') {
        let chars: Vec<char> = line.to_uppercase().chars().map(|c| sign_fold(c).0).collect();
        let lw = chars.iter().map(|&c| sign_glyph_w(c) * h).sum::<f32>() + (chars.len() as f32 - 1.0).max(0.0) * gap;
        w = w.max(lw);
        lines += 1;
    }
    (w, h + (lines as f32 - 1.0).max(0.0) * h * 1.5)
}

/// Prefix the tag of every prop added since index `from` (e.g. `landmark` / `cablecar` for CAMERA3's intro search).
pub fn retag(k: &mut Kit, from: usize, prefix: &str) {
    for p in k.l.props.iter_mut().skip(from) {
        p.tag = format!("{prefix} {}", p.tag);
    }
}

impl Kit {
    /// One flat stroke from `a` to `b` in the vertical plane of yaw `yaw` (thickness `th`, depth `depth`).
    #[allow(clippy::too_many_arguments)]
    fn sign_stroke(&mut self, a: Vec3, b: Vec3, yaw: f32, th: f32, depth: f32, col: [f32; 3], glow: f32, tag: &str) -> usize {
        let r = v(yaw.cos(), 0.0, -yaw.sin());
        let d = b - a;
        let (dx, dy) = (d.dot(r), d.y);
        let len = (dx * dx + dy * dy).sqrt();
        let rot = v(yaw, 0.0, dy.atan2(dx));
        let size = v(len + th, th, depth);
        if glow > 0.0 {
            self.glow(PropShape::Box, (a + b) * 0.5, size, rot, col, glow, tag)
        } else {
            self.prop(PropShape::Box, (a + b) * 0.5, size, rot, col, MaterialId::SheetMetal, tag)
        }
    }

    /// Painted (or, with `glow` > 0, lit) capitals centred on `c`, facing yaw `yaw`, glyph height `h`, bold strokes
    /// (0.15 h). `\n` starts a new centred line. Returns the block size (width, height). Props tagged `tag`.
    #[allow(clippy::too_many_arguments)]
    pub fn letters(&mut self, text: &str, c: Vec3, yaw: f32, h: f32, col: [f32; 3], glow: f32, tag: &str) -> (f32, f32) {
        let (n, r) = (v(yaw.sin(), 0.0, yaw.cos()), v(yaw.cos(), 0.0, -yaw.sin()));
        let (bw, bh) = text_extent(text, h);
        let full = format!("{tag} sign:{}", text.replace('\n', " "));
        let tag = full.as_str();
        let th = (h * 0.15).max(0.03);
        let gap = h * 0.24;
        for (li, line) in text.split('\n').enumerate() {
            let chars: Vec<(char, u8)> = line.to_uppercase().chars().map(sign_fold).collect();
            let lw = chars.iter().map(|&(c, _)| sign_glyph_w(c) * h).sum::<f32>() + (chars.len() as f32 - 1.0).max(0.0) * gap;
            let base_y = c.y + bh * 0.5 - h - li as f32 * h * 1.5;
            let mut cur = -lw * 0.5;
            for &(ch, mark) in &chars {
                let gw = sign_glyph_w(ch) * h;
                // strokes are inset by half a stroke so the block edge = the ink edge
                let (iw, ih) = ((gw - th).max(th), h - th);
                let o = c + n * 0.05 + r * (cur + th * 0.5);
                let at = |x: f32, y: f32| o + r * (x * iw) + Vec3::Y * (base_y - c.y + th * 0.5 + y * ih);
                for &(x0, y0, x1, y1) in sign_glyph(ch) {
                    self.sign_stroke(at(x0, y0), at(x1, y1), yaw, th, 0.04, col, glow, tag);
                }
                match mark {
                    1 => {
                        for x in [0.25f32, 0.75] {
                            self.sign_stroke(at(x, 1.18), at(x, 1.22), yaw, th, 0.04, col, glow, tag);
                        }
                    }
                    2 => {
                        self.sign_stroke(at(0.4, 1.15), at(0.7, 1.32), yaw, th * 0.8, 0.04, col, glow, tag);
                    }
                    _ => {}
                }
                cur += gw + gap;
            }
        }
        (bw, bh)
    }

    /// A painted sign board: `board` panel (+ optional `frame` border) with `ink` capitals of height `h`, centred on
    /// `c`, facing yaw `yaw`. Margin 0.45 h. Returns the board size (width, height).
    #[allow(clippy::too_many_arguments)]
    pub fn sign(&mut self, text: &str, c: Vec3, yaw: f32, h: f32, ink: [f32; 3], board: [f32; 3], frame: Option<[f32; 3]>, tag: &str) -> (f32, f32) {
        let (tw, th) = text_extent(text, h);
        let m = h * 0.45;
        let (w, hh) = (tw + 2.0 * m, th + 2.0 * m);
        let n = v(yaw.sin(), 0.0, yaw.cos());
        let full = format!("{tag} sign:{}", text.replace('\n', " "));
        self.prop(PropShape::Box, c, v(w, hh, 0.06), v(yaw, 0.0, 0.0), board, MaterialId::Wood, &full);
        if let Some(fc) = frame {
            let r = v(yaw.cos(), 0.0, -yaw.sin());
            let t = (h * 0.12).max(0.04);
            let (a, b) = (w * 0.5 - t * 0.5, hh * 0.5 - t * 0.5);
            let o = c + n * 0.035;
            for (p, q) in [(v(-a, -b, 0.0), v(a, -b, 0.0)), (v(a, -b, 0.0), v(a, b, 0.0)), (v(a, b, 0.0), v(-a, b, 0.0)), (v(-a, b, 0.0), v(-a, -b, 0.0))] {
                self.sign_stroke(o + r * p.x + Vec3::Y * p.y, o + r * q.x + Vec3::Y * q.y, yaw, t, 0.02, fc, 0.0, tag);
            }
        }
        self.letters(text, c, yaw, h, ink, 0.0, tag);
        (w, hh)
    }

    /// Motorcycle (BMW R75 / Zuendapp style, 1940s-50s), optional sidecar on the right. Nose to -Z at yaw 0.
    pub fn motorcycle(&mut self, x: f32, y: f32, z: f32, yaw: f32, col: [f32; 3], sidecar: bool) {
        let n0 = self.l.props.len();
        use std::f32::consts::FRAC_PI_2;
        let (s, c) = yaw.sin_cos();
        let (f, r) = (v(-s, 0.0, -c), v(c, 0.0, -s));
        let p = v(x, y, z);
        let black = [0.07, 0.07, 0.08];
        let chrome = [0.80, 0.80, 0.82];
        let wheel = |k: &mut Kit, at: Vec3, d: f32| {
            k.prop(PropShape::Cylinder, at, v(d, 0.12, d), v(yaw, 0.0, FRAC_PI_2), black, MaterialId::Rubber, "moto wheel");
            k.prop(PropShape::Cylinder, at, v(d * 0.45, 0.14, d * 0.45), v(yaw, 0.0, FRAC_PI_2), chrome, MaterialId::Steel, "moto hub");
        };
        wheel(self, p + f * 0.72 + Vec3::Y * 0.34, 0.68);
        wheel(self, p - f * 0.68 + Vec3::Y * 0.34, 0.68);
        // mudguards, tank, saddle, boxer cylinders, fork, bars, headlamp
        self.prop(PropShape::Box, p + f * 0.72 + Vec3::Y * 0.72, v(0.16, 0.06, 0.62), v(yaw, -0.15, 0.0), col, MaterialId::SheetMetal, "moto mudguard");
        self.prop(PropShape::Box, p - f * 0.66 + Vec3::Y * 0.74, v(0.18, 0.06, 0.66), v(yaw, 0.2, 0.0), col, MaterialId::SheetMetal, "moto mudguard");
        self.prop(PropShape::Capsule, p + f * 0.12 + Vec3::Y * 0.86, v(0.32, 0.62, 0.28), v(yaw, FRAC_PI_2, 0.0), col, MaterialId::SheetMetal, "moto tank");
        self.prop(PropShape::Box, p - f * 0.32 + Vec3::Y * 0.9, v(0.26, 0.1, 0.36), v(yaw, 0.0, 0.0), black, MaterialId::Rubber, "moto saddle");
        self.prop(PropShape::Cylinder, p + f * 0.1 + Vec3::Y * 0.45, v(0.2, 0.8, 0.2), v(yaw, 0.0, FRAC_PI_2), [0.55, 0.55, 0.57], MaterialId::Steel, "moto engine");
        self.rod(p + f * 0.72 + Vec3::Y * 0.34, p + f * 0.5 + Vec3::Y * 1.02, 0.06, chrome, MaterialId::Steel, "moto fork");
        self.rod(p + f * 0.5 + Vec3::Y * 1.05 - r * 0.38, p + f * 0.5 + Vec3::Y * 1.05 + r * 0.38, 0.04, black, MaterialId::Steel, "moto bars");
        self.prop(PropShape::Sphere, p + f * 0.66 + Vec3::Y * 0.95, v(0.2, 0.2, 0.2), v(yaw, 0.0, 0.0), chrome, MaterialId::Steel, "moto headlamp");
        if sidecar {
            let q = p + r * 0.95;
            self.prop(PropShape::Capsule, q + Vec3::Y * 0.62, v(0.62, 1.7, 0.55), v(yaw, FRAC_PI_2, 0.0), col, MaterialId::SheetMetal, "sidecar");
            self.prop(PropShape::Box, q - f * 0.1 + Vec3::Y * 0.92, v(0.42, 0.06, 0.5), v(yaw, 0.0, 0.0), black, MaterialId::Rubber, "sidecar seat");
            wheel(self, q + r * 0.12 - f * 0.2 + Vec3::Y * 0.3, 0.6);
            self.rod(p + Vec3::Y * 0.45, q + Vec3::Y * 0.45, 0.06, black, MaterialId::Steel, "sidecar frame");
            self.prop(PropShape::Cylinder, q - f * 0.9 + Vec3::Y * 0.7, v(0.56, 0.12, 0.56), v(yaw, FRAC_PI_2, 0.0), black, MaterialId::Rubber, "sidecar spare");
        }
        retag(self, n0, "vehicle");
    }

    /// Riva Tritone / Aquarama style runabout (varnished mahogany, maple caulking, cream seats, chrome), waterline `y`,
    /// bow to -Z at yaw 0. `len` ~ 7-8.5 m.
    pub fn riva(&mut self, x: f32, y: f32, z: f32, yaw: f32, len: f32) {
        let n0 = self.l.props.len();
        use std::f32::consts::FRAC_PI_4;
        let (s, c) = yaw.sin_cos();
        let (f, r) = (v(-s, 0.0, -c), v(c, 0.0, -s));
        let p = v(x, y, z);
        let w = len * 0.3;
        let hull = [0.52, 0.20, 0.08];
        let deck = [0.62, 0.28, 0.11];
        let maple = [0.95, 0.88, 0.68];
        let chrome = [0.85, 0.86, 0.88];
        self.prop(PropShape::Box, p + Vec3::Y * 0.3 - f * (len * 0.08), v(w, 0.8, len * 0.78), v(yaw, 0.0, 0.0), hull, MaterialId::Wood, "riva hull");
        let b = w * 0.7071;
        self.prop(PropShape::Box, p + Vec3::Y * 0.3 + f * (len * 0.31), v(b, 0.8, b), v(yaw + FRAC_PI_4, 0.0, 0.0), hull, MaterialId::Wood, "riva bow");
        // rounded transom
        self.prop(PropShape::Cylinder, p + Vec3::Y * 0.3 - f * (len * 0.47), v(w, 0.8, w * 0.45), v(yaw, 0.0, 0.0), hull, MaterialId::Wood, "riva transom");
        // varnished deck + the maple caulking lines that make a Riva a Riva
        self.prop(PropShape::Box, p + Vec3::Y * 0.71 - f * (len * 0.08), v(w * 0.98, 0.02, len * 0.76), v(yaw, 0.0, 0.0), deck, MaterialId::Wood, "riva deck");
        for i in -2..=2 {
            let o = r * (i as f32 * w * 0.18);
            self.prop(PropShape::Box, p + o + Vec3::Y * 0.725 - f * (len * 0.1), v(0.05, 0.02, len * 0.74), v(yaw, 0.0, 0.0), maple, MaterialId::Wood, "riva caulking");
        }
        // white boot stripe at the waterline, cockpits (cream leather), windscreen, chrome bow fitting, ensign
        self.prop(PropShape::Box, p - f * (len * 0.08), v(w + 0.04, 0.12, len * 0.78), v(yaw, 0.0, 0.0), [0.95, 0.95, 0.92], MaterialId::Wood, "riva boot");
        for (k, d) in [(0.0f32, 0.9f32), (1.0, 0.75)] {
            let at = p - f * (len * (0.02 + k * 0.22)) + Vec3::Y * 0.82;
            self.prop(PropShape::Box, at, v(w * 0.8, 0.28, len * 0.13 * d), v(yaw, 0.0, 0.0), [0.93, 0.88, 0.76], MaterialId::Fabric, "riva seats");
        }
        self.prop(PropShape::Box, p + f * (len * 0.07) + Vec3::Y * 1.0, v(w * 0.9, 0.36, 0.05), v(yaw, -0.45, 0.0), [0.70, 0.85, 0.95], MaterialId::Glass, "riva windscreen");
        self.prop(PropShape::Box, p + f * (len * 0.07) + Vec3::Y * 1.18, v(w * 0.92, 0.04, 0.06), v(yaw, -0.45, 0.0), chrome, MaterialId::Steel, "riva chrome");
        self.prop(PropShape::Box, p + f * (len * 0.4) + Vec3::Y * 0.76, v(0.1, 0.08, len * 0.12), v(yaw, 0.0, 0.0), chrome, MaterialId::Steel, "riva chrome");
        self.rod(p - f * (len * 0.5) + Vec3::Y * 0.72, p - f * (len * 0.52) + Vec3::Y * 1.5, 0.04, chrome, MaterialId::Steel, "riva staff");
        self.prop(PropShape::Box, p - f * (len * 0.52) - r * 0.0 + Vec3::Y * 1.38 - f * 0.25, v(0.03, 0.3, 0.45), v(yaw, 0.0, 0.0), [0.85, 0.10, 0.15], MaterialId::Fabric, "riva ensign");
        retag(self, n0, "vehicle");
        self.floats(n0, Boat::Runabout, p, yaw, len.max(8.02));
    }

    /// Vespa 150 style scooter (1950s-60s): rounded rear cowl, leg shield, small wheels. Nose to -Z at yaw 0.
    pub fn vespa(&mut self, x: f32, y: f32, z: f32, yaw: f32, col: [f32; 3]) {
        let n0 = self.l.props.len();
        use std::f32::consts::FRAC_PI_2;
        let (s, c) = yaw.sin_cos();
        let (f, r) = (v(-s, 0.0, -c), v(c, 0.0, -s));
        let p = v(x, y, z);
        let black = [0.07, 0.07, 0.08];
        for d in [0.62f32, -0.6] {
            self.prop(PropShape::Cylinder, p + f * d + Vec3::Y * 0.22, v(0.44, 0.1, 0.44), v(yaw, 0.0, FRAC_PI_2), black, MaterialId::Rubber, "vespa wheel");
        }
        self.prop(PropShape::Sphere, p - f * 0.45 + Vec3::Y * 0.5, v(0.62, 0.55, 0.95), v(yaw, 0.0, 0.0), col, MaterialId::SheetMetal, "vespa cowl");
        self.prop(PropShape::Box, p + f * 0.1 + Vec3::Y * 0.3, v(0.42, 0.06, 0.8), v(yaw, 0.0, 0.0), col, MaterialId::SheetMetal, "vespa floor");
        self.prop(PropShape::Box, p + f * 0.52 + Vec3::Y * 0.62, v(0.48, 0.72, 0.08), v(yaw, -0.2, 0.0), col, MaterialId::SheetMetal, "vespa shield");
        self.prop(PropShape::Sphere, p + f * 0.62 + Vec3::Y * 0.38, v(0.3, 0.3, 0.45), v(yaw, 0.0, 0.0), col, MaterialId::SheetMetal, "vespa mudguard");
        self.rod(p + f * 0.55 + Vec3::Y * 0.95, p + f * 0.6 + Vec3::Y * 1.1, 0.07, col, MaterialId::Steel, "vespa column");
        self.rod(p + f * 0.6 + Vec3::Y * 1.1 - r * 0.32, p + f * 0.6 + Vec3::Y * 1.1 + r * 0.32, 0.04, [0.80, 0.80, 0.82], MaterialId::Steel, "vespa bars");
        self.prop(PropShape::Sphere, p + f * 0.66 + Vec3::Y * 1.12, v(0.16, 0.16, 0.1), v(yaw, 0.0, 0.0), [0.95, 0.93, 0.85], MaterialId::Glass, "vespa lamp");
        self.prop(PropShape::Box, p - f * 0.3 + Vec3::Y * 0.85, v(0.26, 0.1, 0.62), v(yaw, 0.0, 0.0), [0.30, 0.20, 0.14], MaterialId::Rubber, "vespa saddle");
        retag(self, n0, "vehicle");
    }

    /// Land Rover Series IIA 88 (1958-71): boxy body, bonnet, spare wheel on the bonnet, canvas tilt. Nose to -Z at yaw 0.
    pub fn land_rover(&mut self, x: f32, y: f32, z: f32, yaw: f32, col: [f32; 3], tilt: [f32; 3]) {
        let n0 = self.l.props.len();
        use std::f32::consts::FRAC_PI_2;
        let (s, c) = yaw.sin_cos();
        let (f, r) = (v(-s, 0.0, -c), v(c, 0.0, -s));
        let p = v(x, y, z);
        let black = [0.07, 0.07, 0.08];
        self.prop(PropShape::Box, p + Vec3::Y * 0.85 - f * 0.45, v(1.6, 0.75, 2.4), v(yaw, 0.0, 0.0), col, MaterialId::SheetMetal, "landrover body");
        self.prop(PropShape::Box, p + Vec3::Y * 0.9 + f * 1.15, v(1.3, 0.65, 1.1), v(yaw, 0.0, 0.0), col, MaterialId::SheetMetal, "landrover bonnet");
        self.prop(PropShape::Box, p + Vec3::Y * 1.55 - f * 0.95, v(1.56, 0.85, 1.6), v(yaw, 0.0, 0.0), tilt, MaterialId::Fabric, "landrover tilt");
        self.prop(PropShape::Box, p + Vec3::Y * 1.5 + f * 0.25, v(1.5, 0.5, 0.05), v(yaw, -0.12, 0.0), [0.70, 0.85, 0.95], MaterialId::Glass, "landrover windscreen");
        self.prop(PropShape::Box, p + Vec3::Y * 0.85 + f * 1.71, v(1.0, 0.45, 0.05), v(yaw, 0.0, 0.0), [0.75, 0.75, 0.72], MaterialId::Steel, "landrover grille");
        self.prop(PropShape::Cylinder, p + Vec3::Y * 1.27 + f * 1.15, v(0.7, 0.2, 0.7), v(yaw, 0.0, 0.0), black, MaterialId::Rubber, "landrover spare");
        for (df, dr) in [(1.1f32, -0.72f32), (1.1, 0.72), (-1.1, -0.72), (-1.1, 0.72)] {
            self.prop(PropShape::Cylinder, p + f * df + r * dr + Vec3::Y * 0.38, v(0.76, 0.24, 0.76), v(yaw, 0.0, FRAC_PI_2), black, MaterialId::Rubber, "landrover wheel");
        }
        for dr in [-0.42f32, 0.42] {
            self.prop(PropShape::Sphere, p + f * 1.72 + r * dr + Vec3::Y * 0.95, v(0.18, 0.18, 0.08), v(yaw, 0.0, 0.0), [0.95, 0.93, 0.85], MaterialId::Glass, "landrover lamp");
        }
        retag(self, n0, "vehicle");
    }
}

#[cfg(test)]
mod sets_a_tests {
    use super::*;
    use std::collections::BTreeMap;

    /// Print solids / props per tag for M1-M4 (`cargo test -p co_world sets_a_counts -- --nocapture`).
    #[test]
    fn sets_a_counts() {
        for id in 1..=4u32 {
            let l = crate::maps::level(id).unwrap();
            let mut tags: BTreeMap<String, usize> = BTreeMap::new();
            for s in &l.solids {
                *tags.entry(s.tag.clone()).or_default() += 1;
            }
            println!("M{id} {}: solids {} props {} lights {} | {:?}", l.name, l.solids.len(), l.props.len(), l.lights.len(), tags);
            let mut pt: BTreeMap<String, usize> = BTreeMap::new();
            for p in &l.props {
                *pt.entry(p.tag.clone()).or_default() += 1;
            }
            println!("M{id} props by tag: {:?}", pt);
        }
    }

    /// Goto waypoints of the CAMPAIGN scenario `mission_<id>_run.json` (deduplicated).
    fn route(id: u32) -> Vec<Vec3> {
        let p = format!("{}/../co_game/scenarios/mission_{id}_run.json", env!("CARGO_MANIFEST_DIR"));
        let Ok(txt) = std::fs::read_to_string(&p) else { return vec![] };
        let j: serde_json::Value = serde_json::from_str(&txt).unwrap();
        let mut out: Vec<Vec3> = vec![];
        for key in j["keys"].as_array().unwrap() {
            if let Some(g) = key.get("goto").and_then(|g| g.as_array()) {
                let q = v(g[0].as_f64().unwrap() as f32, g[1].as_f64().unwrap() as f32, g[2].as_f64().unwrap() as f32);
                if out.last() != Some(&q) {
                    out.push(q);
                }
            }
        }
        out
    }

    /// New set-dressing solids (tag "set ...") never block the scripted mission routes (M1 and M4 must still
    /// complete `mission_<id>_run`; M2/M3 routes are kept clear too).
    #[test]
    fn sets_a_solids_keep_mission_routes_clear() {
        let mut bad = vec![];
        for id in 1..=4u32 {
            let l = crate::maps::level(id).unwrap();
            let r = route(id);
            for w in r.windows(2) {
                let n = ((w[1] - w[0]).length() / 0.2).ceil().max(1.0) as usize;
                for k in 0..=n {
                    let p = w[0].lerp(w[1], k as f32 / n as f32);
                    for s in l.solids.iter().filter(|s| s.tag.starts_with("set ")) {
                        let h = s.size * 0.5 + v(0.4, 0.0, 0.4);
                        let lo = s.center.y - s.size.y * 0.5;
                        let hi = s.center.y + s.size.y * 0.5;
                        if (p.x - s.center.x).abs() < h.x && (p.z - s.center.z).abs() < h.z && lo < p.y + 1.8 && hi > p.y + 0.3 {
                            bad.push(format!("M{id} route {:?} blocked by {} at {:?}", p, s.tag, s.center));
                        }
                    }
                }
            }
        }
        bad.dedup();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// F12 closure number: along the scripted route of the pistol levels (M2, M4), the longest stretch with no
    /// cover solid (0.8-3.2 m tall, >= 0.2 m thick, base within 0.6 m of the walker's floor, within 4 m of the path)
    /// must stay under 15 m.
    #[test]
    fn sets_a_pistol_levels_have_mid_cover() {
        let mut fails = vec![];
        for id in [2u32, 4] {
            let l = crate::maps::level(id).unwrap();
            let r = route(id);
            let covers: Vec<&SolidDef> = l.solids.iter().filter(|s| (0.8..=3.2).contains(&s.size.y) && s.size.x.min(s.size.z) >= 0.2 && s.size.x.max(s.size.z) >= 0.8).collect();
            let (mut gap, mut worst, mut walked) = (0.0f32, 0.0f32, 0.0f32);
            let mut at = Vec3::ZERO;
            for w in r.windows(2) {
                let d = (w[1] - w[0]).length();
                let n = (d / 0.5).ceil().max(1.0) as usize;
                for k in 1..=n {
                    let p = w[0].lerp(w[1], k as f32 / n as f32);
                    let step = d / n as f32;
                    walked += step;
                    let near = covers.iter().any(|s| {
                        let lo = s.center.y - s.size.y * 0.5;
                        let dx = ((p.x - s.center.x).abs() - s.size.x * 0.5).max(0.0);
                        let dz = ((p.z - s.center.z).abs() - s.size.z * 0.5).max(0.0);
                        (lo - p.y).abs() < 0.6 && (dx * dx + dz * dz).sqrt() < 4.0
                    });
                    if near {
                        gap = 0.0;
                    } else {
                        gap += step;
                        if gap > worst {
                            worst = gap;
                            at = p;
                        }
                    }
                }
            }
            println!("M{id}: route {walked:.0} m, longest stretch without cover {worst:.1} m (ends near {at:?})");
            if worst >= 15.0 {
                fails.push(format!("M{id}: {worst:.1} m without cover near {at:?}"));
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }
}

#[cfg(test)]
mod sets_a_probe {
    /// Debug aid: `SETS_A_PROBE="4 1.5 3 -50 3 5 -48.5"` prints the solids/interactives overlapping a box (mission x0 y0 z0 x1 y1 z1).
    #[test]
    fn sets_a_probe_box() {
        let Ok(q) = std::env::var("SETS_A_PROBE") else { return };
        let n: Vec<f32> = q.split_whitespace().map(|t| t.parse().unwrap()).collect();
        let l = crate::maps::level(n[0] as u32).unwrap();
        let (lo, hi) = (co_core::Vec3::new(n[1], n[2], n[3]), co_core::Vec3::new(n[4], n[5], n[6]));
        for s in &l.solids {
            let (a, b) = (s.center - s.size * 0.5, s.center + s.size * 0.5);
            if a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y && a.z < hi.z && b.z > lo.z {
                println!("solid {} {:?} {:?}..{:?}", s.tag, s.material, a, b);
            }
        }
        for i in &l.interactives {
            let (a, b) = (i.center - i.size * 0.5, i.center + i.size * 0.5);
            if a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y && a.z < hi.z && b.z > lo.z {
                println!("inter {} {:?} {:?}..{:?}", i.id, i.kind, a, b);
            }
        }
    }
}

#[cfg(test)]
mod sets_a2_tests {
    /// G8 closure (wave 3, M1-M4): >= 3 distinct legible signs per level (prop tags `sign <name>`), >= 1 period vehicle
    /// prop group, CAMERA3 tags (`landmark` on M1-M4, `cablecar` on M1), M1 HUD name = dossier fortress, prop budget.
    /// `cargo test -p co_world sets_a2_g8 -- --nocapture` prints the numbers.
    #[test]
    fn sets_a2_g8_closure() {
        use std::collections::BTreeSet;
        let vehicles = ["moto ", "sidecar", "riva ", "vespa ", "landrover ", "jeep ", "ds19 ", "car body", "seaplane "];
        let mut fails = vec![];
        for id in 1..=4u32 {
            let l = crate::maps::level(id).unwrap();
            let signs: BTreeSet<String> = l
                .props
                .iter()
                .filter_map(|p| p.tag.split_whitespace().position(|w| w == "sign").map(|i| p.tag.split_whitespace().skip(i).take(2).collect::<Vec<_>>().join(" ")))
                .filter(|t| t != "sign" && t != "sign post" && t != "sign snow" && !t.ends_with("banner"))
                .collect();
            let veh: BTreeSet<&str> = vehicles.iter().copied().filter(|v| l.props.iter().any(|p| p.tag.contains(v))).collect();
            let lm = l.props.iter().filter(|p| p.tag.starts_with("landmark")).count();
            let cc = l.props.iter().filter(|p| p.tag.contains("cablecar")).count();
            println!("M{id} {}: props {} solids {} | signs {} {:?} | vehicle kinds {:?} | landmark props {lm} cablecar props {cc}", l.name, l.props.len(), l.solids.len(), signs.len(), signs, veh);
            if signs.len() < 3 {
                fails.push(format!("M{id}: {} signs", signs.len()));
            }
            if veh.is_empty() {
                fails.push(format!("M{id}: no period vehicle"));
            }
            if lm == 0 {
                fails.push(format!("M{id}: no landmark tag"));
            }
            if id == 1 && (cc == 0 || l.name != "Schloss Kraehenfels") {
                fails.push(format!("M1: cablecar {cc}, name {}", l.name));
            }
            // stroke lettering = one Box prop per stroke (shared mesh + material => instanced); wave-2 levels had ~610
            if l.props.len() > 1100 {
                fails.push(format!("M{id}: {} props", l.props.len()));
            }
        }
        assert!(fails.is_empty(), "{}", fails.join("\n"));
    }
}
