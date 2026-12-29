//! Wave 8, lane SWITCH. Switches, fuse boxes, siren cut-offs and door leaves, per level.
//!
//! `level(id)` stays as it was: `boxes(&level)` and `doors(&level)` say what `plugins/switches.rs` and `plugins/doors.rs`
//! add at run time. Lamps and sirens are found by place, never by number, because numbers move when a level gains a pane.
use crate::def::{InteractiveKind as K, LevelDef};
use co_core::{MaterialId, Vec3};

/// Ids of what this file adds. A level's own ids are `mission * 1000 + n`, props' are 8900..9999.
pub const BOX_ID: u32 = 80_000;
pub const DOOR_ID: u32 = 80_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxKind {
    /// Lamps of one room or corner.
    Wall,
    /// Every switched lamp of the building and its sirens.
    Fuse,
    /// One siren.
    Siren,
}

impl BoxKind {
    pub fn size(self) -> [f32; 3] {
        match self {
            BoxKind::Wall => [0.14, 0.20, 0.08],
            BoxKind::Fuse => [0.46, 0.62, 0.14],
            BoxKind::Siren => [0.22, 0.30, 0.12],
        }
    }
}

/// A box on a wall, ready to spawn. `pos` = its centre, `out` = away from the wall.
#[derive(Clone, Debug, PartialEq)]
pub struct Box8 {
    pub id: u32,
    pub kind: BoxKind,
    pub pos: Vec3,
    pub out: Vec3,
    /// Interactives it commands.
    pub links: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Door8 {
    pub id: u32,
    pub center: Vec3,
    pub size: Vec3,
    pub material: MaterialId,
    /// Starts open: a scripted route goes through.
    pub ajar: bool,
    pub locked: bool,
    /// Not in `LevelDef.interactives`: doors.rs draws it.
    pub added: bool,
}

type P = [f32; 3];
enum Cmd {
    Siren,
    /// The lamps of the level's circuit, all sirens, and lamps at these places.
    House(&'static [P]),
    Lamps(&'static [P]),
}
use Cmd::*;

/// (mission, hand point on the wall, out of the wall, what it commands)
const BOXES: &[(u32, P, P, Cmd)] = &[
    (0, [-14.25, 1.35, -25.79], [0.0, 0.0, 1.0], Siren),
    (0, [-9.79, 1.35, -24.75], [1.0, 0.0, 0.0], House(&[])),
    (0, [-14.25, 1.35, -17.79], [0.0, 0.0, 1.0], Lamps(&[[-14.0, 3.0, -17.5]])),
    (1, [1.94, 7.35, -25.75], [-1.0, 0.0, 0.0], Siren),
    (1, [-7.94, 7.35, -46.75], [1.0, 0.0, 0.0], House(&[[33.0, 14.5, -68.0]])),
    (1, [-19.94, 1.35, 43.75], [1.0, 0.0, 0.0], Lamps(&[[-18.0, 3.5, 45.0]])),
    (2, [1.25, 4.35, -30.36], [0.0, 0.0, -1.0], Siren),
    (2, [6.75, 4.35, -49.64], [0.0, 0.0, 1.0], House(&[])),
    (2, [3.75, 1.35, 58.76], [0.0, 0.0, 1.0], Lamps(&[[0.0, 2.8, 60.0]])),
    (3, [-33.75, 1.35, -22.36], [0.0, 0.0, -1.0], Siren),
    (3, [3.75, 1.35, 10.26], [0.0, 0.0, 1.0], Siren),
    (3, [-30.25, 1.35, -39.64], [0.0, 0.0, 1.0], House(&[])),
    (4, [2.25, 7.35, -45.36], [0.0, 0.0, -1.0], Siren),
    (4, [-4.64, 4.35, -40.25], [1.0, 0.0, 0.0], House(&[])),
    (4, [-21.25, 2.85, 69.94], [0.0, 0.0, -1.0], Lamps(&[[-15.0, 5.5, 69.0], [-15.0, 7.7, 78.0], [-20.0, 5.7, 45.0]])),
    (5, [2.75, 1.35, -75.31], [0.0, 0.0, -1.0], Siren),
    (5, [36.94, 1.35, -4.25], [-1.0, 0.0, 0.0], House(&[[42.0, 5.8, -5.0]])),
    (5, [5.36, 1.35, -70.75], [1.0, 0.0, 0.0], Lamps(&[[7.0, 2.2, -72.0]])),
    (6, [-26.25, 1.35, -19.94], [0.0, 0.0, 1.0], Siren),
    (6, [-23.75, 1.35, -20.36], [0.0, 0.0, -1.0], House(&[])),
    (6, [-16.25, 1.35, -74.79], [0.0, 0.0, 1.0], Lamps(&[[-20.0, 4.0, -73.0]])),
    (7, [1.75, 1.35, -37.94], [0.0, 0.0, 1.0], Siren),
    (7, [1.75, 1.35, -49.64], [0.0, 0.0, 1.0], House(&[])),
    (7, [-44.75, 3.75, -29.74], [0.0, 0.0, 1.0], Lamps(&[[-46.0, 4.6, -27.0]])),
    (8, [-0.25, 1.35, -5.36], [0.0, 0.0, -1.0], Siren),
    (8, [1.75, 1.35, -5.36], [0.0, 0.0, -1.0], House(&[[0.0, 3.0, -15.0], [0.0, 6.6, -15.0], [0.0, 10.2, -15.0], [0.0, 13.8, -15.0], [0.0, 17.4, -15.0]])),
    (8, [-0.25, 4.95, -5.36], [0.0, 0.0, -1.0], Lamps(&[[0.0, 6.6, -15.0]])),
    (8, [-0.25, 12.15, -5.36], [0.0, 0.0, -1.0], Lamps(&[[0.0, 13.8, -15.0]])),
    (9, [-3.75, 1.35, -49.54], [0.0, 0.0, 1.0], Siren),
    (9, [3.75, 1.35, -50.06], [0.0, 0.0, -1.0], House(&[])),
    (9, [-20.14, 1.35, -10.25], [-1.0, 0.0, 0.0], Lamps(&[[-26.0, 4.4, -10.0]])),
    (9, [20.14, 1.35, -10.25], [1.0, 0.0, 0.0], Lamps(&[[26.0, 4.4, -10.0]])),
    (9, [23.25, 1.35, 30.06], [0.0, 0.0, 1.0], Lamps(&[[26.0, 5.0, 31.0]])),
    (10, [30.75, 4.6, -25.86], [0.0, 0.0, -1.0], Siren),
    (10, [25.44, 1.35, -30.25], [-1.0, 0.0, 0.0], House(&[])),
    (10, [-36.14, 1.35, 30.75], [1.0, 0.0, 0.0], Lamps(&[[-31.0, 3.4, 31.0]])),
    (11, [14.25, 3.75, 27.79], [0.0, 0.0, -1.0], Siren),
    (11, [12.75, 3.75, 39.79], [0.0, 0.0, -1.0], House(&[[13.0, 5.9, 34.0]])),
    (11, [-18.25, 3.75, 39.79], [0.0, 0.0, -1.0], Lamps(&[[-18.0, 6.4, 33.0]])),
    (11, [4.75, 1.35, -59.94], [0.0, 0.0, 1.0], Lamps(&[[0.0, 5.0, -65.0]])),
];

/// Leaves for doorways that had none: (mission, middle of the threshold, wall runs along X). M0's is the practice door; its
/// wall comes from `sets82` (with row F1 off it stands free, and doors.rs draws two posts and a head for it).
const ADDED: &[(u32, P, bool)] = &[
    (0, [-9.0, 0.0, 12.0], true),
    (7, [-40.15, 0.0, -64.0], false),
    // gate 8.2: doors on the rounds of `sets82::ROUNDS`
    (2, [25.15, 1.5, 4.0], false),
    (5, [5.15, 0.0, -72.0], false),
    (6, [-10.15, 0.0, -41.0], false),
    (9, [-33.6, 0.0, -22.0], true),
    (10, [-49.75, 0.0, -6.0], true),
];

/// Doors a scripted route walks through (`mission_<id>_run`): they start open. (mission, centre x, centre z)
const AJAR: &[(u32, f32, f32)] = &[
    (1, 15.0, -52.15),
    (2, -50.0, 58.5),
    (2, -8.0, -30.15),
    (2, 0.0, -49.85),
    (5, 10.45, -5.0),
    (5, 42.0, -0.15),
    (6, -25.0, -20.15),
    (6, 18.0, 30.15),
    (8, -8.0, -5.15),
    (9, 20.0, -31.0),
    (9, 0.0, -49.8),
    (10, -25.65, 31.0),
    (10, 31.0, -25.65),
    (11, -16.0, 40.0),
    (11, -10.0, 0.0),
    (11, 0.0, -60.5),
];

/// Locked for the agent (guards carry the key). A kick, a shot at the lock or a blast opens it.
const LOCKED: &[(u32, f32, f32)] = &[(3, -60.15, -6.0), (8, 8.0, -5.15), (9, -20.0, -7.0), (11, 13.0, 28.0)];

fn v(p: P) -> Vec3 {
    Vec3::from_array(p)
}

/// Two gates of `sets82` move their leaf up to 1.2 m along the wall; no level has two doors that close together.
fn listed(list: &[(u32, f32, f32)], m: u32, c: Vec3) -> bool {
    list.iter().any(|d| d.0 == m && (d.1 - c.x).abs() < 1.25 && (d.2 - c.z).abs() < 0.3)
}

fn ids(l: &LevelDef, kind: K) -> impl Iterator<Item = (u32, Vec3)> + '_ {
    l.interactives.iter().filter(move |i| i.kind == kind).map(|i| (i.id, i.center))
}

fn nearest(l: &LevelDef, kind: K, p: Vec3, max: f32) -> Option<u32> {
    // World hangs some lamps up to 0.9 m aside on an arm, after the level is built.
    ids(l, kind).map(|(id, c)| (id, c.distance(p))).filter(|x| x.1 < max).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// Boxes of a level, their wires resolved.
pub fn boxes(l: &LevelDef) -> Vec<Box8> {
    let mine = BOXES.iter().filter(|b| b.0 == l.mission_id).enumerate();
    mine.map(|(i, (_, p, out, cmd))| {
        let lamps = |at: &[P]| at.iter().filter_map(|a| nearest(l, K::Lamp, v(*a), 1.2)).collect::<Vec<_>>();
        let (kind, mut links) = match cmd {
            Siren => (BoxKind::Siren, nearest(l, K::Alarm, v(*p), 12.0).into_iter().collect()),
            Lamps(at) => (BoxKind::Wall, lamps(at)),
            House(at) => {
                let wired = l.interactives.iter().filter(|s| s.kind == K::LightSwitch).flat_map(|s| s.links.iter().copied());
                (BoxKind::Fuse, wired.chain(ids(l, K::Alarm).map(|a| a.0)).chain(lamps(at)).collect())
            }
        };
        links.sort_unstable();
        links.dedup();
        // The hand point stands 6 cm out of the wall; the box hangs on it.
        let pos = v(*p) - v(*out) * (0.06 - kind.size()[2] * 0.5);
        Box8 { id: BOX_ID + i as u32, kind, pos, out: v(*out), links }
    })
    .collect()
}

/// Every leaf of a level: the drawn doors it has always had, and `ADDED`.
pub fn doors(l: &LevelDef) -> Vec<Door8> {
    let m = l.mission_id;
    let own = l.interactives.iter().filter(|i| i.kind == K::Door).map(|i| (i.id, i.center, i.size, i.material, false));
    let more = ADDED.iter().filter(|d| d.0 == m).enumerate().map(|(i, d)| {
        let size = if d.2 { Vec3::new(1.2, 2.2, 0.08) } else { Vec3::new(0.08, 2.2, 1.2) };
        (DOOR_ID + i as u32, v(d.1) + Vec3::Y * 1.1, size, MaterialId::Wood, true)
    });
    own.chain(more).map(|(id, center, size, material, added)| Door8 { id, center, size, material, added, ajar: listed(AJAR, m, center), locked: listed(LOCKED, m, center) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::WalkGrid;
    use crate::maps::*;
    use co_core::{Aabb, Quat, Ray};

    /// A place to stand from where a hand reaches `p`: walkable from the spawn, within 1.6 m, clear line from the eye.
    fn stand(l: &LevelDef, g: &WalkGrid, f: &[bool], p: Vec3) -> Option<Vec3> {
        let walls: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).filter(|b| p.distance(p.clamp(b.min, b.max)) < 2.5).collect();
        (0..g.nodes.len()).filter(|n| f[*n]).map(|n| g.pos(n as u32)).find(|q| {
            let eye = *q + Vec3::Y * 1.62;
            let d = p - eye;
            (p - *q).with_y(0.0).length() <= 1.6 && (0.2..2.0).contains(&(p.y - q.y)) && !walls.iter().any(|b| b.ray(&Ray::new(eye, d.normalize()), d.length() - 0.03).is_some())
        })
    }

    /// Row S1: every level that has lamps has a working switch group and a siren that a hand can end.
    #[test]
    fn every_box_can_be_reached_and_commands_real_things() {
        for id in all_level_ids() {
            let l = level(id).unwrap();
            let b = boxes(&l);
            if ids(&l, K::Lamp).next().is_none() {
                assert!(b.is_empty(), "M{id}");
                continue;
            }
            let g = WalkGrid::build(&l);
            let f = g.flood(g.nearest(l.player_spawn).unwrap());
            for kind in [BoxKind::Wall, BoxKind::Fuse, BoxKind::Siren] {
                assert!(id == 3 && kind == BoxKind::Wall || b.iter().any(|x| x.kind == kind), "M{id} has no {kind:?}");
            }
            for x in &b {
                let front = x.pos + x.out * (x.kind.size()[2] * 0.5 + 0.02);
                assert!(stand(&l, &g, &f, front).is_some(), "M{id} {x:?}: no place to stand");
                let behind = Ray::new(front, -x.out);
                assert!(l.solids.iter().any(|s| Aabb::from_center_half(s.center, s.size * 0.5).ray(&behind, 0.3).is_some()), "M{id} {x:?} hangs in the air");
                let kinds: Vec<K> = x.links.iter().map(|k| l.interactives.iter().find(|i| i.id == *k).unwrap().kind).collect();
                let (lamps, sirens) = (kinds.iter().filter(|k| **k == K::Lamp).count(), kinds.iter().filter(|k| **k == K::Alarm).count());
                assert_eq!(lamps + sirens, kinds.len());
                match x.kind {
                    BoxKind::Wall => assert!(lamps > 0 && sirens == 0, "M{id} {x:?}"),
                    BoxKind::Siren => assert!(lamps == 0 && sirens == 1, "M{id} {x:?}"),
                    BoxKind::Fuse => assert!(lamps >= 3 && sirens == ids(&l, K::Alarm).count(), "M{id} {x:?}"),
                }
                for k in x.links.iter().filter(|_| x.kind != BoxKind::Siren) {
                    let lamp = l.interactives.iter().any(|i| i.id == *k && i.kind == K::Lamp);
                    assert!(!lamp || l.lights.iter().any(|w| w.powered_by == Some(*k)), "M{id}: lamp {k} gives no light");
                }
            }
            // Each siren has its own cut-off, and the old switch of the circuit is in reach too.
            for (a, _) in ids(&l, K::Alarm) {
                assert!(b.iter().any(|x| x.kind == BoxKind::Siren && x.links == [a]), "M{id} siren {a}");
            }
            for (s, p) in ids(&l, K::LightSwitch) {
                assert!((0..g.nodes.len()).any(|n| f[n] && (g.pos(n as u32) - p).with_y(0.0).length() < 1.6 && (0.2..2.0).contains(&(p.y - g.pos(n as u32).y))), "M{id} switch {s}");
            }
        }
    }

    /// Shutters, casings and skirtings of `kit_f` leave the face of every box free. (M10's fuse box once hung behind a shutter.)
    #[test]
    fn nothing_of_the_trim_covers_a_box() {
        for id in all_level_ids() {
            let l = level(id).unwrap();
            let t = kit_f::trim(&l, kit_f::Rows { f1: true, f2: true, f3: true });
            for b in boxes(&l) {
                let face = Aabb::from_center_half(b.pos + b.out * (b.kind.size()[2] * 0.5 + 0.1), Vec3::splat(0.05));
                for p in t.iter().filter(|p| p.prop.center.distance(b.pos) < 2.0 && p.prop.size.max_element() < 4.0) {
                    let r = p.prop.size.length() * 0.5;
                    let q = Quat::from_rotation_y(p.prop.rot.x) * Quat::from_rotation_x(p.prop.rot.y) * Quat::from_rotation_z(p.prop.rot.z);
                    let h = p.prop.size * 0.5;
                    let half = ((q * Vec3::X).abs() * h.x + (q * Vec3::Y).abs() * h.y + (q * Vec3::Z).abs() * h.z).min(Vec3::splat(r));
                    assert!(!Aabb::from_center_half(p.prop.center, half).intersects(&face), "M{id} {b:?} behind {} at {}", p.prop.tag, p.prop.center);
                }
            }
        }
    }

    /// Row S2: two leaves per level with buildings; one stands on each side of a leaf; what a route crosses starts open.
    #[test]
    fn every_level_has_two_doors_and_no_route_meets_a_shut_one() {
        for id in all_level_ids() {
            let l = level(id).unwrap();
            let d = doors(&l);
            if ids(&l, K::Lamp).next().is_none() {
                continue;
            }
            assert!(d.len() >= 2, "M{id}: {}", d.len());
            assert!(!d.iter().any(|x| x.ajar && x.locked));
            let g = WalkGrid::build(&l);
            let f = g.flood(g.nearest(l.player_spawn).unwrap());
            let route = crate::maps::tests::run_route(id);
            for x in &d {
                let n = if x.size.x > x.size.z { Vec3::Z } else { Vec3::X };
                for side in [n, -n] {
                    let at = x.center.with_y(x.center.y - x.size.y * 0.5) + side * 0.7;
                    assert!((0..g.nodes.len()).any(|k| f[k] && g.pos(k as u32).distance(at) < 0.9), "M{id} {x:?}: nobody can stand at {at}");
                }
                let half = x.size * 0.5 + Vec3::new(0.35, 0.0, 0.35);
                let near = |p: Vec3| (p.x - x.center.x).abs() < half.x && (p.z - x.center.z).abs() < half.z && (p.y + 1.1 - x.center.y).abs() < 1.6;
                let on = route.windows(2).any(|w| (0..=300).any(|i| near(w[0].lerp(w[1], i as f32 / 300.0))));
                assert_eq!(on, x.ajar, "M{id} {x:?}");
            }
            assert_eq!(AJAR.iter().filter(|a| a.0 == id).count(), d.iter().filter(|x| x.ajar).count(), "M{id}");
            assert_eq!(LOCKED.iter().filter(|a| a.0 == id).count(), d.iter().filter(|x| x.locked).count(), "M{id}");
            // An added leaf fills a real gap: walls beside it, nothing in it.
            for x in d.iter().filter(|x| x.added) {
                let b = Aabb::from_center_half(x.center, x.size * 0.5 - Vec3::splat(0.03));
                let along = if x.size.x > x.size.z { Vec3::X } else { Vec3::Z };
                let solid = |p: Vec3| l.solids.iter().any(|s| Aabb::from_center_half(s.center, s.size * 0.5).contains(p));
                assert!(!l.solids.iter().any(|s| Aabb::from_center_half(s.center, s.size * 0.5).intersects(&b)), "M{id} {x:?} stands in something");
                assert!(solid(x.center + along * 0.8) && solid(x.center - along * 0.8), "M{id} {x:?} has no jambs");
            }
        }
    }
}
