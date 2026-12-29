//! What a level has of water, found once at load: roof edges open to the sky, the beads on them, where their drops land,
//! puddles, wet strips, open water and the volumes that stay dry.
use bevy::prelude::*;
use co_core::water::{self as law, hash01, Around, Drip, Eave, Roof, WaterLaw};
use co_core::{Aabb, MaterialId};
use co_world::{InteractiveKind, LevelDef, PropDef, PropShape, Weather};

/// Water lying on something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pool {
    pub at: Vec3,
    /// Half axes and turn (like `rotation_y`). A `flat` pool is a rectangle.
    pub ab: Vec2,
    pub yaw: f32,
    pub flat: bool,
    /// Grows with the rain (one we made); a painted one keeps its size.
    pub fills: bool,
    /// Rain reaches it.
    pub open: bool,
    pub seed: f32,
}

impl Pool {
    pub fn local(&self, p: Vec3) -> Vec2 {
        let (d, (s, c)) = (p - self.at, self.yaw.sin_cos());
        Vec2::new(d.x * c - d.z * s, d.x * s + d.z * c)
    }
    /// Is this place on the water (`share` of the full size)?
    pub fn has(&self, p: Vec3, share: f32) -> bool {
        let q = self.local(p) / (self.ab * share).max(Vec2::splat(0.01));
        (p.y - self.at.y).abs() < 0.25 && if self.flat { q.abs().max_element() < 1.0 } else { q.length_squared() < 1.0 }
    }
    pub fn world(&self, q: Vec2) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        self.at + Vec3::new(q.x * c + q.y * s, 0.0, -q.x * s + q.y * c)
    }
}

/// Something that keeps the sky off.
#[derive(Clone, Copy, Debug)]
enum Cover {
    Box(Aabb),
    Disc(Vec3, f32),
}

/// The level as falling water sees it.
struct Site {
    solids: Vec<Aabb>,
    covers: Vec<Cover>,
    terrain: co_core::Terrain,
    /// Water sheets: x0, z0, x1, z1, surface.
    sheets: Vec<[f32; 5]>,
}

fn over(b: &Aabb, p: Vec3) -> bool {
    p.x >= b.min.x && p.x <= b.max.x && p.z >= b.min.z && p.z <= b.max.z
}

impl Around for Site {
    fn covered(&self, p: Vec3) -> bool {
        self.solids.iter().any(|b| b.max.y > p.y + 0.02 && over(b, p))
            || self.covers.iter().any(|c| match c {
                Cover::Box(b) => b.max.y > p.y + 0.02 && over(b, p),
                Cover::Disc(c, r) => c.y > p.y - 0.02 && (*c - p).with_y(0.0).length() < *r,
            })
    }
    fn filled(&self, p: Vec3) -> bool {
        self.solids.iter().any(|b| b.contains(p))
    }
    fn floor(&self, p: Vec3) -> f32 {
        let base = self.solids.iter().filter(|b| b.max.y < p.y && over(b, p)).map(|b| b.max.y).fold(self.terrain.base(p.x, p.z), f32::max);
        self.sheets.iter().filter(|w| p.x > w[0] && p.z > w[1] && p.x < w[2] && p.z < w[3] && w[4] < p.y).map(|w| w[4]).fold(base, f32::max)
    }
}

/// Rain on a level, mm/h; second value: share of the beads that are fed at all (melt and fog wet only some of them).
pub fn rain_of(mission: u32, w: Weather) -> (f32, f32) {
    match (mission, w) {
        (7, Weather::Rain) => (45.0, 1.0),
        (9, Weather::Rain) => (60.0, 1.0),
        (11, _) => (15.0, 0.8),
        (_, Weather::Storm) => (60.0, 1.0),
        (_, Weather::Rain) => (25.0, 1.0),
        (_, Weather::Fog) => (0.8, 0.35),
        (_, Weather::Snow) => (0.6, 0.35),
        _ => (0.0, 0.0),
    }
}

/// Roof behind a fascia or gutter, m. It only feeds the drips: such a piece keeps nothing dry.
const FASCIA_RUN: f32 = 2.5;
/// No edge gets the water of more than this much roof, m.
const GUTTER_M: f32 = 7.0;

fn has_word(tag: &str, words: &[&str]) -> bool {
    tag.split(|c: char| !c.is_alphanumeric()).any(|t| words.contains(&t))
}

const ROOF_WORDS: [&str; 6] = ["thatch", "awning", "canopy", "eave", "eaves", "roof"];
const NO_ROOF: [&str; 14] = ["fringe", "crown", "trunk", "neon", "light", "garland", "tie", "post", "snow", "stripe", "vehicle", "sign", "ridge", "ladder"];

/// The roof piece a drawn prop is, if it is one (a fascia hangs both ways: only its open side will drip).
fn roof_props(p: &PropDef, out: &mut Vec<Roof>) -> Option<Cover> {
    if !has_word(&p.tag, &ROOF_WORDS) || has_word(&p.tag, &NO_ROOF) {
        return None;
    }
    let rot = Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
    let at = |v: Vec3| p.center + rot * (v * p.size);
    let up = rot * Vec3::Y;
    let level = |v: Vec3| v.with_y(0.0).normalize_or(Vec3::X);
    let corner = |k: u32| at(Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2 & 1) as f32) - 0.5);
    let (lo, hi) = (0..8).map(corner).fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), c| (a.min(c), b.max(c)));
    match p.shape {
        PropShape::Wedge if up.y > 0.999 => out.push(Roof::Slope { a: at(Vec3::new(0.5, -0.5, -0.5)), b: at(Vec3::new(0.5, -0.5, 0.5)), out: level(rot * Vec3::X), run: p.size.x }),
        PropShape::Cone if up.y > 0.999 && p.size.x > 1.0 => {
            let c = at(Vec3::Y * -0.5);
            out.push(Roof::Cone { c, r: p.size.x * 0.5 });
            return Some(Cover::Disc(c + Vec3::Y * 0.05, p.size.x * 0.5 - 0.01));
        }
        PropShape::Box if p.size.y > p.size.x.min(p.size.z) || has_word(&p.tag, &["eave", "edge"]) => {
            // a fascia, a gutter: a long thing with a lower edge
            let (ax, len) = if p.size.x >= p.size.z { (Vec3::X, p.size.x) } else { (Vec3::Z, p.size.z) };
            let (d, mid) = (rot * ax * len * 0.5, p.center.with_y(lo.y));
            let (n, half) = (level(d.cross(Vec3::Y)), p.size.x.min(p.size.z) * 0.5);
            for n in [n, -n] {
                out.push(Roof::Slope { a: mid - d + n * half, b: mid + d + n * half, out: n, run: FASCIA_RUN });
            }
        }
        PropShape::Box if up.y > 0.999 => out.push(Roof::Slab(Aabb::new(lo, hi))),
        PropShape::Box if up.y > 0.5 => {
            // the lowest of its four sides
            let side = |n: Vec3| {
                let t = Vec3::new(n.z.abs(), 0.0, n.x.abs()) * 0.5;
                let m = n * 0.5 - Vec3::Y * 0.5;
                (at(m - t), at(m + t), n, (n * p.size).length())
            };
            let (a, b, n, run) = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z].map(side).into_iter().min_by(|a, b| (a.0.y + a.1.y).total_cmp(&(b.0.y + b.1.y)))?;
            out.push(Roof::Slope { a, b, out: level(rot * n), run });
        }
        _ => return None,
    }
    Some(Cover::Box(Aabb::new(lo, hi)))
}

/// Everything about water that is known when a level is loaded.
#[derive(Default)]
pub struct Found {
    pub eaves: Vec<Eave>,
    pub drips: Vec<Drip>,
    /// Pool each drip lands in.
    pub in_pool: Vec<Option<u16>>,
    pub pools: Vec<Pool>,
    /// Wet strips: start, end, half width.
    pub strips: Vec<(Vec3, Vec3, f32)>,
    pub dry: Vec<Aabb>,
    /// The ones among them whose roof is only drawn (shed, awning, canopy): rays through the solids do not see it.
    pub tents: Vec<Aabb>,
    /// How many of the roof pieces are solids (the first ones; index = `WorldSolids` index).
    pub roof_solids: usize,
}

/// `roofs` gets every roof piece, the solids first.
fn site_of(def: &LevelDef, roofs: &mut Vec<Roof>) -> Site {
    let solids: Vec<Aabb> = def.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
    let sheet = |c: Vec3, h: Vec3| [c.x - h.x, c.z - h.z, c.x + h.x, c.z + h.z, c.y + h.y];
    let sheets = def.interactives.iter().filter(|i| i.kind == InteractiveKind::Water).map(|i| sheet(i.center, i.size * 0.5)).collect();
    roofs.extend(solids.iter().map(|b| Roof::Slab(*b)));
    let covers: Vec<Cover> = def.props.iter().filter_map(|p| roof_props(p, roofs)).collect();
    Site { solids, covers, terrain: def.terrain(), sheets }
}

pub fn survey(def: &LevelDef, l: &WaterLaw, rain: f32, fed: f32) -> Found {
    let mut roofs = vec![];
    let site = site_of(def, &mut roofs);
    let mut f = Found { roof_solids: site.solids.len(), ..default() };
    for (i, r) in roofs.iter().enumerate() {
        law::edges(i, r, &mut f.eaves);
    }
    for e in &mut f.eaves {
        e.strip = e.strip.min(GUTTER_M); // a deep roof has gutters inside
    }
    f.dry = dry_volumes(&roofs, &site);
    f.tents = dry_volumes(&roofs[f.roof_solids..], &site);
    let wet = rain > 3.0;
    lying_water(def, &site, wet, &mut f.pools);
    // ---- beads, wet strips and the puddles under long drip lines
    let mut line = Vec::with_capacity(64);
    for k in 0..f.eaves.len() {
        let e = f.eaves[k];
        line.clear();
        law::drips(l, &e, k as u32, &site, &mut line);
        line.retain(|d| hash01((d.seed * 1e6) as u32, 5) < fed);
        // stretches of the line that lie at one height
        let mut i = 0;
        while wet && i < line.len() {
            let mut j = i + 1;
            while j < line.len() && (line[j].land_y - line[i].land_y).abs() < 0.02 && line[j].at.distance(line[j - 1].at) < 3.0 * l.spacing {
                j += 1;
            }
            if j - i >= 3 {
                puddles_under(&site, &e, &line[i..j], (k as u32) << 8 | (i as u32) << 4, &mut f);
            }
            i = j;
        }
        f.drips.extend_from_slice(&line);
    }
    f.in_pool = f.drips.iter().map(|d| f.pools.iter().position(|p| p.has(d.at.with_y(d.land_y), if p.fills { 0.72 } else { 0.8 })).map(|i| i as u16)).collect();
    f
}

/// The volumes under a roof.
fn dry_volumes(roofs: &[Roof], site: &Site) -> Vec<Aabb> {
    let mut out = vec![];
    for r in roofs {
        let b = match *r {
            Roof::Slab(b) if b.max.y - b.min.y <= law::ROOF_THICK && b.max.x - b.min.x > 1.0 && b.max.z - b.min.z > 1.0 => b,
            Roof::Slope { a, b, out, run } if run > 1.6 && run != FASCIA_RUN => {
                let (c, d) = (a - out * run, b - out * run);
                Aabb::new(a.min(b).min(c).min(d), a.max(b).max(c).max(d))
            }
            Roof::Cone { c, r } => Aabb::from_center_half(c, Vec3::new(r * 0.8, 0.0, r * 0.8)),
            _ => continue,
        };
        // down to the lowest floor below it: a fountain or a kiosk in the middle is no floor
        let at = |i: usize| Vec3::new(b.min.x + (b.max.x - b.min.x) * ((i % 5) as f32 + 0.5) * 0.2, b.min.y - 0.01, b.min.z + (b.max.z - b.min.z) * ((i / 5) as f32 + 0.5) * 0.2);
        let floor = (0..25).map(|i| site.floor(at(i))).fold(f32::INFINITY, f32::min);
        if b.min.y - floor > 1.6 {
            out.push(Aabb::new(b.min.with_y(floor - 0.05), b.max));
        }
    }
    merge(&mut out);
    // The slabs of one house are one room. Only six volumes are handed over: cut into pieces, the seventh held the far wall of M1's inn.
    let mut b: Vec<_> = out.iter().map(|b| (b.min, b.max)).collect();
    let n = co_core::brush::rooms(&mut b);
    b[..n].iter().map(|b| Aabb::new(b.0, b.1)).collect()
}

/// The six volumes that fill most of the view: distance over size, nearest first.
pub fn nearest_dry(dry: &[Aabb], eye: Vec3, best: &mut [(f32, usize); 6]) {
    for (i, b) in dry.iter().enumerate() {
        let d = eye.distance(eye.clamp(b.min, b.max));
        let v = d / (b.max - b.min).with_y(0.0).length().max(0.1);
        if d < 70.0 && v < best[5].0 {
            best[5] = (v, i);
            best.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }
    }
}

/// Boxes that share a whole side, storeys too, become one.
fn merge(v: &mut Vec<Aabb>) {
    let near = |a: f32, b: f32| (a - b).abs() < 0.06;
    let mut i = 0;
    while i < v.len() {
        let a = v[i];
        let j = (0..v.len()).filter(|j| *j != i).find(|&j| {
            let b = v[j];
            let same = |k: usize| near(a.min[k], b.min[k]) && near(a.max[k], b.max[k]);
            let touch = |k: usize| near(a.max[k], b.min[k]) || near(a.min[k], b.max[k]);
            same(1) && (same(0) && touch(2) || same(2) && touch(0)) || same(0) && same(2) && b.min.y < a.max.y + 0.5 && a.min.y < b.max.y + 0.5
        });
        match j {
            Some(j) => {
                v[i] = Aabb::new(a.min.min(v[j].min), a.max.max(v[j].max));
                v.swap_remove(j);
                i = 0;
            }
            None => i += 1,
        }
    }
}

/// Pools the level already has, open water, low spots of the ground.
fn lying_water(def: &LevelDef, site: &Site, wet: bool, pools: &mut Vec<Pool>) {
    let painted = |p: &PropDef| p.material == MaterialId::Water && has_word(&p.tag, &["puddle"]) && p.size.y < 0.1;
    for (k, p) in def.props.iter().enumerate().filter(|(_, p)| painted(p)) {
        let at = p.center + Vec3::Y * (p.size.y * 0.5 + 0.004);
        // same outline as the prop (no lobes: seed < 0)
        pools.push(Pool { at, ab: Vec2::new(p.size.x, p.size.z) * 0.53, yaw: p.rot.x, flat: false, fills: false, open: !site.covered(at), seed: -0.01 - hash01(k as u32, 77) });
    }
    for (k, w) in site.sheets.iter().enumerate() {
        let at = Vec3::new((w[0] + w[2]) * 0.5, w[4] + 0.008, (w[1] + w[3]) * 0.5);
        // a bridge over the middle does not roof a river
        let spot = |i: usize| Vec3::new(w[0] + (w[2] - w[0]) * (i % 5 * 2 + 1) as f32 * 0.1, at.y, w[1] + (w[3] - w[1]) * (i / 5 * 2 + 1) as f32 * 0.1);
        let open = (0..25).filter(|i| !site.covered(spot(*i))).count() > 8;
        pools.push(Pool { at, ab: Vec2::new(w[2] - w[0], w[3] - w[1]) * 0.5, yaw: 0.0, flat: true, fills: false, open, seed: hash01(k as u32, 78) });
    }
    for (k, p) in def.height_patches.iter().enumerate().filter(|_| wet) {
        for iz in 1..p.nz.saturating_sub(1) {
            for ix in 1..p.nx.saturating_sub(1) {
                let c = p.point(ix, iz);
                let low = (0..9).filter(|n| *n != 4).all(|n| p.at(ix + n % 3 - 1, iz + n / 3 - 1) > c.y + 0.01);
                // not a hollow in a river bed, and nothing standing in it
                let dry = (site.floor(c + Vec3::Y * 1.0) - c.y).abs() < 0.03;
                if low && dry && !site.covered(c + Vec3::Y * 0.05) {
                    let ab = (Vec2::new(p.cell[0], p.cell[1]) * 0.7).min(Vec2::new(1.5, 1.2));
                    pools.push(Pool { at: c + Vec3::Y * 0.03, ab, yaw: 0.0, flat: false, fills: true, open: true, seed: hash01((ix * 97 + iz) as u32, k as u32) });
                }
            }
        }
    }
}

/// A wet strip under one stretch of a drip line, and a puddle every few metres where the ground lies level.
fn puddles_under(site: &Site, e: &Eave, line: &[Drip], key: u32, f: &mut Found) {
    let along = (e.b - e.a).normalize_or(Vec3::X);
    let y = line[0].land_y;
    let (a, b) = (line[0].at.with_y(y), line[line.len() - 1].at.with_y(y));
    if site.sheets.iter().any(|w| (w[4] - y).abs() < 0.02) {
        return; // it falls into open water
    }
    f.strips.push((a - along * 0.3, b + along * 0.3, 0.20));
    let n = (a.distance(b) / 4.5).round().max(1.0) as u32;
    for m in 0..n {
        let key = key | m;
        let at = a.lerp(b, (m as f32 + 0.5 + (hash01(key, 1) - 0.5) * 0.5) / n as f32) + Vec3::Y * 0.012;
        let ab = Vec2::new(0.55 + 0.6 * hash01(key, 2), 0.26 + 0.16 * hash01(key, 3));
        let p = Pool { at, ab, yaw: (-along.z).atan2(along.x), flat: false, fills: true, open: true, seed: hash01(key, 4) };
        // level ground all round, nothing standing in it, no other puddle there
        let good = (0..8).all(|q| {
            let w = p.world(Vec2::from_angle(q as f32 * 0.785) * ab) + Vec3::Y * 0.1;
            !site.filled(w) && (site.floor(w) - y).abs() < 0.02
        });
        if good && f.pools.iter().filter(|o| !o.flat).all(|o| o.at.distance(p.at) > o.ab.max_element() + ab.x) {
            f.pools.push(p);
        }
    }
}

/// Metres along an upward ray to a roof that is only drawn.
pub fn tent_hit(tents: &[Aabb], o: Vec3, d: Vec3, far: f32) -> Option<f32> {
    if d.y < 0.3 {
        return None;
    }
    let hit = |b: &Aabb| {
        let t = (b.max.y - o.y) / d.y;
        (t > 0.0 && t < far && over(b, o + d * t)).then_some(t)
    };
    tents.iter().filter_map(hit).min_by(f32::total_cmp)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A dry volume must really lie under something (a fascia is no roof), and deep in the mall the six chosen ones must
    /// cover the whole hall.
    #[test]
    fn water_dry_places_are_dry_and_only_they() {
        for id in 0..=12 {
            let (def, f) = with_trim(id);
            let site = site_of(&def, &mut vec![]);
            for b in &f.dry {
                let n = (0..100).filter(|i| {
                    let u = Vec3::new((i % 10) as f32 + 0.5, 0.0, (i / 10) as f32 + 0.5) * 0.1;
                    site.covered((b.min + (b.max - b.min) * u).with_y(b.max.y - 0.5))
                });
                let n = n.count();
                assert!(n >= 75, "M{id}: {b:?} has a roof over {n} % of it");
            }
        }
        let (_, f) = with_trim(9);
        let eye = Vec3::new(1.0, 1.8, 25.0);
        let mut six = [(f32::INFINITY, usize::MAX); 6];
        nearest_dry(&f.dry, eye, &mut six);
        for to in [Vec3::new(-30.0, 1.0, -20.0), Vec3::new(30.0, 1.0, -20.0), Vec3::new(0.0, 0.2, -20.0), Vec3::new(25.0, 8.0, 10.0)] {
            for k in 0..=50 {
                let p = eye.lerp(to, k as f32 * 0.02);
                assert!(six.iter().any(|s| s.1 != usize::MAX && f.dry[s.1].contains(p)), "rain in the mall at {p}");
            }
        }
    }

    fn with_trim(id: u32) -> (LevelDef, Found) {
        let mut def = co_world::maps::level(id).unwrap();
        let trim = co_world::maps::kit_f::trim(&def, co_world::maps::kit_f::ALL_ROWS);
        def.props.extend(trim.into_iter().map(|t| t.prop));
        let f = survey(&def, &WaterLaw::default(), 60.0, 1.0);
        (def, f)
    }

    /// The two M11 halls have drawn roofs only: with the rays of the game they are inside, without the drawn ones not.
    #[test]
    fn water_the_halls_of_m11_are_inside() {
        use co_core::enclosure::{EnclosureLaw, Probe, RAYS};
        let (def, f) = with_trim(11);
        let site = site_of(&def, &mut vec![]);
        let level = |at: Vec3, tents: &[Aabb]| {
            Probe::default().step(&EnclosureLaw::default(), at, RAYS, 0.0, |o, d, m| {
                let hit = site.solids.iter().filter_map(|b| b.ray(&co_core::Ray::new(o, d), m)).map(|h| h.t_enter).filter(|t| *t >= 0.0);
                hit.chain(tent_hit(tents, o, d, m)).min_by(f32::total_cmp)
            })
        };
        for (x, z) in [(-24.0, 38.5), (-16.0, 38.5), (-10.0, 38.5), (7.5, 33.0), (7.5, 37.5), (10.0, 38.5), (16.0, 38.5)] {
            let at = Vec3::new(x, 3.8, z);
            let (with, without) = (level(at, &f.tents), level(at, &[]));
            assert!(with > 0.6 && without < 0.3, "{at}: {with} with the drawn roof, {without} without");
        }
    }

    #[test]
    fn water_a_drawn_roof_is_a_roof() {
        let def = co_world::maps::level(7).unwrap();
        let f = survey(&def, &WaterLaw::default(), 45.0, 1.0);
        // the coffee shed of Costa Sombra: posts and a tin gable, no solid overhead
        let up = |x: f32, z: f32| tent_hit(&f.tents, Vec3::new(x, 1.6, z), Vec3::Y, 25.0);
        assert!(up(28.0, -20.0).is_some_and(|t| (1.0..4.0).contains(&t)), "{:?}", up(28.0, -20.0));
        assert_eq!(up(28.0, -13.0), None, "beside it");
        assert_eq!(tent_hit(&f.tents, Vec3::new(28.0, 9.0, -20.0), Vec3::Y, 25.0), None, "above it");
    }

    #[test]
    fn water_every_level_has_what_its_weather_says() {
        for id in 0..=12 {
            let def = co_world::maps::level(id).unwrap();
            let w = co_world::CANON.iter().find(|c| c.0 == id).map_or(Weather::Clear, |c| c.7);
            let (rain, fed) = rain_of(id, w);
            // the level as `world.rs` spawns it: with FRAME's roof edges, copings and gutters
            let mut def = def;
            let trim = co_world::maps::kit_f::trim(&def, co_world::maps::kit_f::ALL_ROWS);
            def.props.extend(trim.into_iter().map(|t| t.prop));
            let f = survey(&def, &WaterLaw::default(), rain, fed);
            let sheets: Vec<_> = f.pools.iter().filter(|p| p.flat).collect();
            assert!(f.pools.iter().filter(|p| p.fills).all(|p| sheets.iter().all(|s| !s.has(p.at.with_y(s.at.y), 1.0) || p.at.y > s.at.y)), "M{id}: no puddle on the bed of a river");
            let made = f.pools.iter().filter(|p| p.fills).count();
            println!("M{id}: rain {rain}, {} edges, {} beads ({} in puddles), {} pools ({made} made), {} strips, {} dry", f.eaves.len(), f.drips.len(), f.in_pool.iter().flatten().count(), f.pools.len(), f.strips.len(), f.dry.len());
            if let (Some(d), true) = (f.drips.iter().min_by(|a, b| a.at.distance(def.player_spawn).total_cmp(&b.at.distance(def.player_spawn))), rain > 0.0) {
                println!("    nearest bead to the spawn {:?}: {:?} lands {}", def.player_spawn, d.at, d.land_y);
            }
            assert_eq!(f.in_pool.len(), f.drips.len());
            assert!(f.drips.iter().all(|d| d.at.is_finite() && d.at.y - d.land_y >= law::FALL_MIN));
            match id {
                7 | 9 | 11 => assert!(f.drips.len() > 60 && made > 0, "M{id}"),
                1 | 5 => assert!(f.drips.len() > 10, "M{id}"),
                _ => assert!(f.drips.is_empty() || rain > 0.0, "M{id} is dry"),
            }
        }
    }

    #[test]
    fn water_puddle_frame_turns_like_a_prop() {
        let p = Pool { at: Vec3::new(3.0, 0.0, 5.0), ab: Vec2::new(2.0, 0.5), yaw: 0.7, flat: false, fills: false, open: true, seed: 0.0 };
        let q = Vec2::new(1.3, -0.2);
        assert!((p.local(p.world(q)) - q).length() < 1e-5);
        assert!((p.world(q) - (p.at + Quat::from_rotation_y(0.7) * Vec3::new(q.x, 0.0, q.y))).length() < 1e-5);
        assert!(p.has(p.world(Vec2::new(1.9, 0.0)), 1.0) && !p.has(p.world(Vec2::new(0.0, 0.6)), 1.0));
    }
}
