//! MAPS builder kit: compact helpers so each level reads like a floor plan.
//! Everything ends up as `SolidDef` AABBs (ballistics/LOS/sound share them),
//! `InteractiveDef`s, `LightDef`s, bots and objectives inside one `LevelDef`.
//!
//! Conventions: +Y up, yaw 0 faces -Z. Maps start in the south (+Z) and end in
//! the north (-Z). Steps rise <= `STEP_RISE` (controller climbs <= 0.55 m).
//! Colours are authored in perceptual sRGB and stored LINEAR (def.rs contract).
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
            },
            next_id: mission_id * 1000 + 1,
        }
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
        let (sy, cy) = lean_yaw.sin_cos();
        let lean = v(sy, 0.0, cy) * (h * 0.15);
        self.prop(PropShape::Cylinder, v(x, 0.0, z) + v(0.0, h * 0.5, 0.0) + lean * 0.5, v(0.35, h, 0.35), v(lean_yaw, 0.15, 0.0), [0.48, 0.36, 0.24], MaterialId::Wood, "palm trunk");
        let top = v(x, h, z) + lean;
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            let d = v(a.sin(), 0.0, a.cos());
            self.prop(PropShape::Sphere, top + d * 1.1 - v(0.0, 0.25, 0.0), v(0.5, 0.18, 2.4), v(a, 0.35, 0.0), [0.30, 0.55, 0.22], MaterialId::Wood, "palm frond");
        }
    }
    /// Conifer: trunk + three stacked cones (Alpine / Berlin park). Decoration only.
    pub fn pine(&mut self, x: f32, z: f32, h: f32) {
        self.prop(PropShape::Cylinder, v(x, h * 0.15, z), v(0.3, h * 0.3, 0.3), Vec3::ZERO, [0.35, 0.25, 0.18], MaterialId::Wood, "pine trunk");
        for (i, f) in [(0, 0.55f32), (1, 0.42), (2, 0.28)] {
            let y = h * (0.35 + 0.22 * i as f32);
            self.prop(PropShape::Cone, v(x, y, z), v(h * f, h * 0.38, h * f), Vec3::ZERO, [0.16, 0.32, 0.24], MaterialId::Wood, "pine crown");
        }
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
        self.l.lights.push(LightDef { pos, color: srgb(col[0], col[1], col[2]), intensity, range, spot_dir: spot, shadows, powered_by: Some(id), volumetric });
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
        self.l.bots.push(BotSpawnDef { pos, yaw, patrol: patrol.to_vec(), role: role.into(), weapon_slot: slot });
    }
    /// Objective with id `mission*10 + k`. Label is a placeholder; MISSIONS owns the text.
    pub fn objective(&mut self, k: u32, kind: ObjectiveKind, pos: Vec3, label: &str, optional: bool, score: u32) {
        let id = self.l.mission_id * 10 + k;
        self.l.objectives.push(ObjectiveDef { id, kind, pos, radius: 2.0, label: format!("PLACEHOLDER {label}"), optional, score });
    }
}
