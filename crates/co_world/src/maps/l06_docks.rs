//! Mission 6 — 1977, Marseille: docks, autumn day, overcast.
//! South gate (start) -> container stacks (climbable rows, 2 high) -> warehouse
//! 14 with a mezzanine floor, warehouse 12, a 3-floor shipping office. East:
//! quay edge, gantry crane (machinery deck 10 m by ladder) and a moored freighter
//! (deck 6 m, gangway). North: the fence gate (end).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const BRICK: [f32; 3] = [0.62, 0.42, 0.30];
const ORANGE: [f32; 3] = [0.85, 0.45, 0.12];
const BROWN: [f32; 3] = [0.50, 0.32, 0.18];
const TEAL: [f32; 3] = [0.20, 0.45, 0.45];
const WORK: [f32; 3] = [1.0, 0.85, 0.65];

pub fn build() -> Kit {
    let mut k = Kit::new(6, "La Joliette", 80.0, 80.0, 30.0);
    k.ground(Concrete, srgb(0.58, 0.56, 0.52));

    // --- sea + quay curb + freighter
    k.water(50.6, -80.0, 80.0, 80.0, 0.2);
    k.cbx(v(50.0, 0.0, -80.0), v(50.6, 0.7, 80.0), Concrete, [0.45, 0.45, 0.45], "curb");
    k.cbx(v(55.0, 0.0, -40.0), v(72.0, 6.0, 20.0), Steel, [0.25, 0.30, 0.35], "hull");
    k.cbx(v(58.0, 6.0, 8.0), v(69.0, 11.0, 18.0), SheetMetal, [0.90, 0.90, 0.85], "bridge house");
    for z in [-30.0, -15.0] {
        k.cbx(v(58.0, 6.0, z), v(69.0, 7.2, z + 8.0), SheetMetal, BROWN, "hatch");
    }
    k.steps(v(44.0, 0.0, -11.0), Dir::E, 2.0, 6.0, STEP_RISE, STEP_RUN, Steel, "gangway");
    k.slab(50.0, -12.0, 55.0, -10.0, 6.0, 0.2, Steel, "gangway");
    k.railing(55.0, -39.9, 72.0, -39.9, 6.0, Steel);
    k.railing(71.9, -40.0, 71.9, 20.0, 6.0, Steel);

    // --- gantry crane: 4 legs, machinery deck at 10 m (ladder), boom over the water
    for (x, z) in [(40.0, -60.0), (48.0, -60.0), (40.0, -50.0), (48.0, -50.0)] {
        k.cbx(v(x - 0.4, 0.0, z - 0.4), v(x + 0.4, 16.0, z + 0.4), Steel, ORANGE, "crane leg");
    }
    k.slab(39.5, -60.5, 48.5, -49.5, 10.0, 0.4, Steel, "machinery deck");
    k.cbx(v(42.0, 10.0, -58.0), v(46.0, 12.5, -55.0), SheetMetal, ORANGE, "winch house");
    k.cbx(v(36.0, 16.0, -56.0), v(76.0, 17.5, -54.0), Steel, ORANGE, "boom");
    k.ladder(v(44.0, 0.0, -49.5 + 20.0 * 0.4), Dir::N, 10.0);

    // --- warehouse 14 (mezzanine) + warehouse 12 + shipping office
    let w14 = k.house(&House { x0: -40.0, z0: -50.0, x1: -10.0, z1: -20.0, floors: 2, floor_h: 4.0, wall: Brick, color: Some(BRICK), doors: vec![(Side::S, 0.5), (Side::E, 0.3)], windows: 2, tag: "warehouse 14", ..Default::default() });
    k.door_leaf(v(-25.0, 0.0, -20.15), true);
    k.crates(-36.0, -46.0, 5, 1.4, 2);
    k.crates(-24.0, -30.0, 4, 1.4, 1);
    k.house(&House { x0: -75.0, z0: -50.0, x1: -50.0, z1: -20.0, floor_h: 7.0, wall: Brick, color: Some([0.55, 0.38, 0.28]), doors: vec![(Side::E, 0.5)], windows: 2, stairs: false, parapet: false, tag: "warehouse 12", ..Default::default() });
    let off = k.house(&House { x0: 10.0, z0: 30.0, x1: 26.0, z1: 42.0, floors: 3, floor_h: 3.2, wall: Plaster, color: Some([0.85, 0.78, 0.62]), doors: vec![(Side::N, 0.5)], windows: 2, roof_access: true, tag: "office", ..Default::default() });
    k.door_leaf(v(18.0, 0.0, 30.15), true);
    k.curtain(v(20.0, off.floor_y[2] + 1.4, 41.4), true, 2.0);
    k.cbx(v(18.0, off.floor_y[2], 38.0), v(22.0, off.floor_y[2] + 0.8, 39.0), Wood, BROWN, "desk");
    k.inter(InteractiveKind::Safe, v(24.5, off.floor_y[2] + 0.5, 41.2), v(0.8, 1.0, 0.6), Steel, vec![]);

    // --- container yard: rows of 2.6 x 2.6 x 6 boxes, some stacked, stairs up one stack
    let cols = [ORANGE, TEAL, BROWN, [0.70, 0.18, 0.12]];
    let mut i = 0;
    for z in [0.0f32, 12.0] {
        for x in [-40.0f32, -32.0, -24.0, -8.0, 0.0, 8.0, 24.0, 32.0] {
            let c = cols[i % 4];
            k.cbx(v(x, 0.0, z), v(x + 6.0, 2.6, z + 2.6), SheetMetal, c, "container");
            if i % 3 == 0 {
                k.cbx(v(x, 2.6, z), v(x + 6.0, 5.2, z + 2.6), SheetMetal, cols[(i + 1) % 4], "container");
            }
            i += 1;
        }
    }
    // stairs: ground -> container top (2.6, x -32..-26) -> stacked pair (5.2, x -40..-34)
    k.steps(v(-29.0, 0.0, 2.6 + 7.0 * STEP_RUN), Dir::N, 1.4, 2.6, STEP_RISE, STEP_RUN, Steel, "stairs");
    k.steps(v(-31.2, 2.6, 1.3), Dir::W, 1.4, 2.6, STEP_RISE, STEP_RUN, Steel, "stairs");
    for (x, z) in [(-60.0, 10.0), (-60.0, 30.0), (40.0, 30.0), (-10.0, 50.0)] {
        k.cbx(v(x, 0.0, z), v(x + 2.6, 2.6, z + 6.0), SheetMetal, cols[(x.abs() as usize) % 4], "container");
    }
    k.car(-50.0, 0.0, 60.0, true, [0.80, 0.75, 0.55]);
    k.car(0.0, 0.0, 30.0, false, [0.25, 0.25, 0.30]);
    k.inter(InteractiveKind::Vehicle, v(30.0, 1.5, -30.0), v(2.6, 3.0, 8.0), SheetMetal, vec![]); // truck
    k.cbx(v(28.7, 0.0, -34.0), v(31.3, 3.0, -26.0), SheetMetal, [0.30, 0.40, 0.30], "truck");

    // --- perimeter fence (north gate = end, south gate = start)
    let fence = Some(srgb(0.40, 0.40, 0.42));
    k.wall(-80.0, -75.0, 50.0, -75.0, 0.0, 3.0, 0.3, SheetMetal, fence, &[wide_door(60.0, 6.0)]);
    k.wall(-80.0, 70.0, 50.0, 70.0, 0.0, 3.0, 0.3, SheetMetal, fence, &[wide_door(60.0, 6.0)]);

    // --- lights (overcast day: work lamps), power at the crane, alarm on warehouse 14
    let mut lamps = vec![];
    for (i, p) in [v(-25.0, 3.6, -35.0), v(-25.0, w14.floor_y[1] + 3.4, -35.0), v(18.0, off.floor_y[2] + 2.8, 36.0), v(44.0, 15.0, -55.0)].into_iter().enumerate() {
        lamps.push(k.lamp(p, WORK, 50_000.0, 16.0, None, i == 0, false));
    }
    k.circuit(v(36.0, 0.0, -56.0), v(39.0, 1.4, -50.0), &lamps, Some(v(-25.0, 4.5, -19.8)));
    k.lamp(v(-20.0, 4.0, -73.0), WORK, 40_000.0, 14.0, None, false, false);
    for (x, z) in [(36.0, -45.0), (37.0, -45.0), (36.5, -44.0), (-8.0, -15.0), (20.0, 5.0), (46.0, 0.0)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::GasCanister, v(-12.0, 0.3, -17.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);

    // --- spawn, end, objectives
    k.spawn(v(-20.0, 0.0, 75.0), 0.0, v(5.0, 1.0, 4.0));
    k.end(v(-20.0, 0.0, -78.0), v(4.0, 1.0, 2.0));
    k.objective(1, ObjectiveKind::Reach, v(-25.0, 0.0, -26.0), "warehouse 14", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(23.0, off.floor_y[2], 39.5), "the case", false, 250);
    k.objective(3, ObjectiveKind::Eliminate, v(63.0, 6.0, 0.0), "dealer on the freighter", true, 150);
    k.objective(4, ObjectiveKind::Sabotage, v(44.0, 10.0, -52.0), "gantry crane", true, 150);

    // --- bots
    k.bot(v(-20.0, 0.0, 62.0), PI, "guard", 1, &[v(-30.0, 0.0, 62.0), v(-10.0, 0.0, 62.0)]);
    k.bot(v(-16.0, 0.0, 7.0), PI, "guard", 1, &[v(-45.0, 0.0, 7.0), v(40.0, 0.0, 7.0)]);
    k.bot(v(-37.0, 5.2, 1.3), PI, "sniper", 3, &[]);
    k.bot(v(-15.0, 0.0, -35.0), PI, "guard", 1, &[v(-15.0, 0.0, -24.0), v(-15.0, 0.0, -40.0), v(-30.0, 0.0, -40.0)]);
    k.bot(v(-20.0, w14.floor_y[1], -40.0), PI, "guard", 2, &[v(-14.0, w14.floor_y[1], -45.0), v(-30.0, w14.floor_y[1], -25.0)]);
    k.bot(v(18.0, off.floor_y[1], 36.0), PI, "guard", 1, &[v(15.0, off.floor_y[1], 34.0), v(23.0, off.floor_y[1], 40.0)]);
    k.bot(v(63.0, 6.0, 0.0), PI, "officer", 0, &[]);
    k.bot(v(56.5, 6.0, -8.0), PI, "guard", 1, &[v(56.5, 6.0, 4.0), v(56.5, 6.0, -36.0)]);
    k.bot(v(44.0, 10.0, -51.0), PI, "guard", 2, &[]);
    k.bot(v(40.0, 0.0, -20.0), PI, "guard", 1, &[v(40.0, 0.0, 20.0), v(40.0, 0.0, -40.0)]);
    k.bot(v(-20.0, 0.0, -68.0), 0.0, "guard", 2, &[v(-30.0, 0.0, -68.0), v(-10.0, 0.0, -68.0)]);
    k.bot(v(-64.0, 0.0, 0.0), PI, "dog", 0, &[v(-64.0, 0.0, -10.0), v(-64.0, 0.0, 50.0)]);
    k
}
