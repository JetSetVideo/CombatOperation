//! Gate 8.2, lane R-SETS. What wave 8 changes in the finished levels themselves.
//! * Row F1: a door leaf stands in a wall. Gaps far wider than the leaf get wall beside and above it; the leaf moves to where the
//!   scripted route goes through.
//! * Row S2: one calm guard per mission walks through a door on his round, so that a player sees a guard open it and pull it
//!   shut behind him. His new stops keep away from the scripted route.
//! Row off = the level of wave 6. New solids go to the end of the list: no index and no id moves.
use super::kit::{v, Kit};
use crate::def::*;
use co_core::{MaterialId, Vec3};
use std::sync::atomic::{AtomicU8, Ordering};

static OFF: AtomicU8 = AtomicU8::new(0);

/// The game calls this once, before the first `level()` (`WorldPlugin::build`).
pub fn switch_rows_off(f1: bool, s2: bool) {
    OFF.store(f1 as u8 | (s2 as u8) << 1, Ordering::Relaxed);
}

/// A door hole as `Kit::wall` leaves it, metres.
const GAP_W: f32 = 1.3;
const GAP_H: f32 = 2.3;

/// Wall across the opening `span` (along the wall), from the floor `y0` to `top`, with one door hole around `at`.
struct Fill {
    /// Middle of the door hole on the floor.
    at: Vec3,
    along_x: bool,
    span: [f32; 2],
    top: f32,
    thick: f32,
    mat: MaterialId,
    color: Option<[f32; 3]>,
}

fn fill(k: &mut Kit, f: &Fill) {
    let mid = if f.along_x { f.at.x } else { f.at.z };
    let (y, h) = (f.at.y, GAP_W * 0.5);
    let mut put = |a: f32, b: f32, y0: f32, y1: f32, tag: &str| {
        if b - a < 0.02 || y1 - y0 < 0.02 {
            return;
        }
        let c = (a + b) * 0.5;
        let (center, size) = if f.along_x { (v(c, (y0 + y1) * 0.5, f.at.z), v(b - a, y1 - y0, f.thick)) } else { (v(f.at.x, (y0 + y1) * 0.5, c), v(f.thick, y1 - y0, b - a)) };
        k.l.solids.push(SolidDef { center, size, material: f.mat, color: f.color, tag: tag.into(), destructible: false });
    };
    put(f.span[0], mid - h, y, f.top, "wall");
    put(mid + h, f.span[1], y, f.top, "wall");
    put(mid - h, mid + h, y + GAP_H, f.top, "lintel");
}

/// Moves the leaf of a door along its wall.
fn move_leaf(k: &mut Kit, from: Vec3, to: Vec3) {
    if let Some(d) = k.l.interactives.iter_mut().find(|i| i.kind == InteractiveKind::Door && (i.center - from).with_y(0.0).length() < 0.1) {
        d.center += (to - from).with_y(0.0);
    }
}

/// Upright ribs on both faces of a sheet steel gate, a rail at half height: it reads as a gate, not as a blank board.
fn ribs(k: &mut Kit, f: &Fill, color: [f32; 3]) {
    let mid = f.at.x;
    for side in [-1.0f32, 1.0] {
        let z = f.at.z + side * (f.thick * 0.5 + 0.02);
        for (a, b) in [(f.span[0], mid - 0.9), (mid + 0.9, f.span[1])] {
            let n = ((b - a) / 0.6).floor() as i32;
            for i in 1..n {
                let x = a + (b - a) * i as f32 / n as f32;
                k.prop(PropShape::Box, v(x, f.top * 0.5, z), v(0.07, f.top - 0.1, 0.06), Vec3::ZERO, color, f.mat, "gate rib");
            }
            if b - a > 0.6 {
                k.prop(PropShape::Box, v((a + b) * 0.5, GAP_H + 0.2, z), v(b - a - 0.04, 0.12, 0.09), Vec3::ZERO, color, f.mat, "gate rail");
            }
        }
    }
}

/// Row F1: the walls beside the doors.
fn walls(k: &mut Kit) {
    use MaterialId::*;
    let gate = |x: f32, z: f32, top: f32, c: [f32; 3]| Fill { at: v(x, 0.0, z), along_x: true, span: [-3.0, 3.0], top, thick: 0.2, mat: SheetMetal, color: Some(super::kit::srgb(c[0], c[1], c[2])) };
    match k.l.mission_id {
        0 => {
            // brick house: a 2 m gap; the light switch that hung in it goes to the wall beside it
            fill(k, &Fill { at: v(-10.0, 0.0, -22.0), along_x: false, span: [-23.0, -21.0], top: 3.2, thick: 0.3, mat: Brick, color: None });
            for i in k.l.interactives.iter_mut().filter(|i| i.kind == InteractiveKind::LightSwitch && i.center.distance(v(-9.8, 1.4, -22.0)) < 0.1) {
                i.center.z = -20.6;
            }
            // the practice door stands in a piece of wall
            fill(k, &Fill { at: v(-9.0, 0.0, 12.0), along_x: true, span: [-10.8, -7.2], top: 2.9, thick: 0.24, mat: Concrete, color: None });
        }
        // back gate of the mall and north gate of the arena: 6 m wide, a man's door in a steel gate
        9 => {
            let f = gate(-1.2, -49.8, 4.5, [0.42, 0.48, 0.56]);
            fill(k, &f);
            ribs(k, &f, [0.34, 0.39, 0.46]);
            move_leaf(k, v(0.0, 0.0, -49.8), f.at);
        }
        11 => {
            let f = gate(0.7, -60.5, 4.2, [0.36, 0.40, 0.44]);
            fill(k, &f);
            ribs(k, &f, [0.28, 0.31, 0.35]);
            move_leaf(k, v(0.0, 0.0, -60.5), f.at);
        }
        _ => {}
    }
}

type Stop = [f32; 3];

/// (mission, bot, his round). M0 has none: its script (`mission_0_run`, keys without `goto`) walks through the door of its only
/// house, and a guard on a round there met him in the doorway and killed him. M3, M4 and M7 need none: the cover posts the game picks for their guards already lie on both sides of
/// a door (`co_ai/tests/rounds82.rs`). A round walks each stop in a straight line to the next one and from the last to the first.
pub const ROUNDS: &[(u32, usize, &[Stop])] = &[
    (1, 1, &[[-5.0, 6.0, -35.0], [-18.0, 6.0, -41.5], [-18.0, 6.0, -50.5], [-18.0, 6.0, -41.5], [5.0, 6.0, -42.0], [28.0, 6.0, -35.0]]),
    (2, 8, &[[34.0, 1.5, 40.0], [34.0, 1.5, -5.0], [21.0, 1.5, -5.0], [21.0, 1.5, 4.0], [27.3, 1.5, 4.0], [21.0, 1.5, 4.0], [21.0, 1.5, -5.0], [34.0, 1.5, -5.0]]),
    (5, 6, &[[-8.0, 0.0, -70.0], [2.5, 0.0, -72.0], [7.0, 0.0, -72.0], [2.5, 0.0, -72.0]]),
    (6, 3, &[[-15.0, 0.0, -24.0], [-15.0, 0.0, -41.0], [-5.5, 0.0, -41.0], [-15.0, 0.0, -41.0], [-30.0, 0.0, -40.0]]),
    (8, 1, &[[-10.0, 0.0, -12.0], [8.0, 0.0, -12.0], [8.0, 0.0, -1.0], [8.0, 0.0, -12.0], [14.0, 0.0, -12.0]]),
    (9, 3, &[[-30.0, 0.0, -4.0], [-30.0, 0.0, -18.0], [-33.6, 0.0, -18.0], [-33.6, 0.0, -26.5], [-33.6, 0.0, -18.0]]),
    (10, 8, &[[-60.0, 0.0, 0.0], [-49.75, 0.0, 0.0], [-49.75, 0.0, -12.25], [-49.75, 0.0, 0.0], [30.0, 0.0, 0.0]]),
    (11, 3, &[[11.0, 2.4, 35.0], [10.0, 2.4, 33.0], [1.5, 2.4, 33.0], [10.0, 2.4, 33.0]]),
];

/// Row S2.
fn rounds(k: &mut Kit) {
    let m = k.l.mission_id;
    if m == 10 {
        // The medina has no house door away from the route: a lane between two houses gets one, as lanes there have.
        fill(k, &Fill { at: v(-49.75, 0.0, -6.0), along_x: true, span: [-50.5, -49.0], top: 3.1, thick: 0.3, mat: MaterialId::Plaster, color: None });
    }
    for (_, bot, stops) in ROUNDS.iter().filter(|r| r.0 == m) {
        k.l.bots[*bot].patrol = stops.iter().map(|p| Vec3::from_array(*p)).collect();
    }
}

/// Changes a level that is otherwise finished.
pub fn add(k: &mut Kit) {
    let off = OFF.load(Ordering::Relaxed);
    if off & 1 == 0 {
        walls(k);
    }
    if off & 2 == 0 {
        rounds(k);
    }
}

#[cfg(test)]
mod tests {
    use crate::maps::{all_level_ids, level, switches8::doors};
    use co_core::{Aabb, Vec3};

    /// Every leaf has wall within a hand's breadth on both sides and over it. Exempt by name: the sliding wagon door of M5
    /// (its wagon is a prop) and the garden gate of M2, which is a gate in a garden wall and has none above.
    #[test]
    fn every_leaf_stands_in_a_wall() {
        let mut bad = vec![];
        for id in all_level_ids() {
            let l = level(id).unwrap();
            let boxes: Vec<Aabb> = l.solids.iter().map(|s| Aabb::from_center_half(s.center, s.size * 0.5)).collect();
            for d in doors(&l).iter().filter(|d| d.size.max_element() < 2.3 && d.size.x.max(d.size.z) < 1.6) {
                let u = if d.size.x > d.size.z { Vec3::X } else { Vec3::Z };
                let solid = |p: Vec3| boxes.iter().any(|b| b.contains(p));
                let half = d.size.dot(u) * 0.5;
                for (what, dir, far) in [("low side", -u, half), ("high side", u, half), ("top", Vec3::Y, d.size.y * 0.5)] {
                    let garden = id == 2 && what == "top" && (d.center.x + 50.0).abs() < 0.1;
                    if !garden && !solid(d.center + dir * (far + 0.15)) {
                        bad.push(format!("M{id} door {} at {}: air at its {what}", d.id, d.center));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
