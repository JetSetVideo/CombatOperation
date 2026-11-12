//! Mission 1 — 1954, Werfen (Austria): mountain castle, winter night, snow.
//! South: snowy village + lower cable-car station (start). Middle: 6 m rock
//! plateau reached by a broad stair or an east ladder. North: walled castle
//! (gate, 7 m curtain walls with a wall-walk), keep (2 floors + roof), archive
//! tower (3 floors + roof sniper), upper cable-car station on the west ledge.
//! End: postern gate behind the castle.
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const STONE: [f32; 3] = [0.62, 0.60, 0.58];
const SNOW: [f32; 3] = [0.90, 0.92, 0.97];
const PINE: [f32; 3] = [0.16, 0.30, 0.24];
const WARM: [f32; 3] = [1.0, 0.78, 0.45];

pub fn build() -> Kit {
    let mut k = Kit::new(1, "Werfen Castle", 80.0, 90.0, 40.0);
    k.ground(Dirt, srgb(SNOW[0], SNOW[1], SNOW[2]));
    let p = 6.0; // plateau height

    // --- plateau + accesses
    k.cbx(v(-50.0, 0.0, -80.0), v(50.0, p, -10.0), Concrete, [0.80, 0.82, 0.86], "rock");
    k.steps(v(0.0, 0.0, -10.0 + 12.0 * 0.5), Dir::N, 4.0, p, 0.5, 0.5, Concrete, "stairs");
    k.ladder(v(45.0, 0.0, -10.0 + 12.0 * 0.4), Dir::N, p);
    // stair cheek walls (cover on the climb)
    k.cbx(v(-2.4, 0.0, -10.0), v(-2.0, 1.2, -4.0), Concrete, STONE, "wall");
    k.cbx(v(2.0, 0.0, -10.0), v(2.4, 1.2, -4.0), Concrete, STONE, "wall");

    // --- curtain walls (wall-walk on top at 13 m)
    let st = Some(srgb(STONE[0], STONE[1], STONE[2]));
    let gate = Gap { at: 35.0, w: 4.0, sill: 0.0, top: 4.5, glass: false };
    k.wall(-35.0, -25.75, 35.0, -25.75, p, 7.0, 1.5, Brick, st, &[gate]);
    k.wall(-35.0, -69.25, 35.0, -69.25, p, 7.0, 1.5, Brick, st, &[wide_door(35.0, 2.0)]);
    k.wall(-34.25, -68.5, -34.25, -26.5, p, 7.0, 1.5, Brick, st, &[]);
    k.wall(34.25, -68.5, 34.25, -26.5, p, 7.0, 1.5, Brick, st, &[]);
    // stairs up to the east wall-walk (inside, going north)
    k.steps(v(32.7, p, -30.0), Dir::N, 1.6, 7.0, 0.5, 0.5, Concrete, "stairs");
    // merlons on the south wall-walk (cover for the wall sentries)
    for i in 0..6 {
        let x = -30.0 + i as f32 * 12.0;
        k.cbx(v(x, 13.0, -25.2), v(x + 2.0, 14.0, -25.0), Brick, STONE, "merlon");
    }

    // --- keep (2 floors + roof), archive tower (3 floors + roof), cable-car station
    let keep = k.house(&House { x0: -28.0, z0: -62.0, x1: -8.0, z1: -46.0, y0: p, floors: 2, floor_h: 3.2, color: Some(STONE), windows: 2, roof_access: true, tag: "keep", ..Default::default() });
    let tower = k.house(&House { x0: 10.0, z0: -64.0, x1: 20.0, z1: -52.0, y0: p, floors: 3, floor_h: 3.2, color: Some(STONE), windows: 1, roof_access: true, tag: "tower", ..Default::default() });
    k.house(&House { x0: -48.0, z0: -40.0, x1: -40.0, z1: -30.0, y0: p, floors: 1, doors: vec![(Side::E, 0.5)], windows: 1, stairs: false, parapet: false, color: Some([0.55, 0.40, 0.30]), wall: Wood, slab: Wood, tag: "station", ..Default::default() });
    k.inter(InteractiveKind::Vehicle, v(-44.0, p + 1.4, -27.5), v(2.4, 2.4, 3.0), SheetMetal, vec![]); // cable car cabin
    k.door_leaf(v(-18.0, p, -46.15), true);
    k.door_leaf(v(15.0, p, -52.15), true);
    k.curtain(v(-18.0, keep.floor_y[1] + 1.4, -46.6), true, 2.4);
    k.curtain(v(-12.0, keep.floor_y[0] + 1.4, -61.4), true, 2.0);

    // --- village (ground level)
    k.house(&House { x0: -30.0, z0: 40.0, x1: -20.0, z1: 50.0, floors: 2, floor_h: 3.2, doors: vec![(Side::E, 0.5)], color: Some([0.86, 0.80, 0.66]), wall: Plaster, tag: "inn", ..Default::default() });
    k.house(&House { x0: 18.0, z0: 50.0, x1: 28.0, z1: 58.0, doors: vec![(Side::N, 0.5)], stairs: false, parapet: false, color: Some([0.70, 0.52, 0.36]), wall: Wood, tag: "chalet", ..Default::default() });
    k.house(&House { x0: -45.0, z0: 15.0, x1: -35.0, z1: 25.0, doors: vec![(Side::E, 0.5)], stairs: false, parapet: false, color: Some(STONE), tag: "lower station", ..Default::default() });
    // frozen pond (ice slab over water)
    k.cbx(v(2.0, 0.0, 20.0), v(12.0, 0.12, 30.0), Ice, [0.80, 0.92, 1.0], "ice");
    k.water(2.0, 20.0, 12.0, 30.0, 0.0);
    // snow drifts + pines
    for (x, z, w, d) in [(-12.0, 62.0, 6.0, 1.5), (10.0, 66.0, 5.0, 1.5), (-6.0, 12.0, 4.0, 1.2), (14.0, 8.0, 4.0, 1.2), (-20.0, -2.0, 6.0, 1.4)] {
        k.cbx(v(x, 0.0, z), v(x + w, 0.8, z + d), Dirt, SNOW, "snowbank");
    }
    for (x, z) in [(-60.0, 70.0), (-62.0, 10.0), (55.0, 72.0), (58.0, 12.0), (35.0, 30.0), (-10.0, 30.0)] {
        k.tree(x, z, 8.0, 3.0, PINE);
    }
    for (x, z) in [(-45.0, -15.0), (40.0, -18.0)] {
        k.tree(x, z, 7.0, 2.6, PINE);
    }

    // --- power: generator in the courtyard -> switch -> castle lamps; alarm at the gate
    let mut castle_lamps = vec![];
    castle_lamps.push(k.lamp(v(-6.0, p + 4.0, -28.0), WARM, 140_000.0, 20.0, None, true, true));
    castle_lamps.push(k.lamp(v(6.0, p + 4.0, -28.0), WARM, 120_000.0, 18.0, None, false, false));
    castle_lamps.push(k.lamp(v(0.0, p + 3.5, -45.0), WARM, 120_000.0, 18.0, None, false, false));
    castle_lamps.push(k.lamp(v(-18.0, keep.floor_y[1] + 2.6, -54.0), WARM, 60_000.0, 10.0, None, false, false));
    castle_lamps.push(k.lamp(v(16.0, tower.floor_y[2] + 2.6, -58.0), WARM, 60_000.0, 10.0, None, false, false));
    k.circuit(v(26.0, p, -40.0), v(-8.3, p + 1.4, -50.0), &castle_lamps, Some(v(0.0, p + 4.8, -25.0)));
    // searchlight on the north-east corner of the wall-walk
    k.lamp(v(33.0, 14.5, -68.0), [0.85, 0.92, 1.0], 900_000.0, 60.0, Some(v(-0.4, -0.35, 1.0).normalize()), true, true);
    // village lamps (unswitched)
    k.lamp(v(-18.0, 3.5, 45.0), WARM, 100_000.0, 16.0, None, false, false);
    k.lamp(v(16.0, 3.5, 54.0), WARM, 100_000.0, 16.0, None, false, false);
    k.lamp(v(-34.0, 3.5, 20.0), WARM, 80_000.0, 14.0, None, false, false);
    for (x, y, z) in [(24.0, p, -44.0), (25.0, p, -45.0), (-38.0, p, -27.0), (-22.0, 0.0, 38.0)] {
        k.barrel(x, y, z);
    }
    k.inter(InteractiveKind::Radio, v(18.0, tower.floor_y[1] + 1.0, -62.5), v(0.6, 0.4, 0.4), SheetMetal, vec![]);
    k.inter(InteractiveKind::Safe, v(-26.5, p + 0.5, -60.0), v(0.8, 1.0, 0.8), Steel, vec![]);
    k.inter(InteractiveKind::Document, v(17.0, tower.floor_y[2] + 0.9, -56.0), v(0.3, 0.05, 0.4), Fabric, vec![]);

    // --- spawn, end, objectives (ids/kinds per MISSIONS-5)
    k.spawn(v(0.0, 0.0, 80.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, p, -76.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(-44.0, p, -35.0), "upper cable-car station", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(17.0, tower.floor_y[2], -56.0), "archive tower microfilm", false, 200);
    k.objective(3, ObjectiveKind::Eliminate, v(-14.0, p, -54.0), "officer in the keep", true, 150);
    k.objective(4, ObjectiveKind::StayUndetected, v(0.0, p, -76.0), "stay undetected", true, 200);

    // --- bots
    k.bot(v(0.0, p, -20.0), PI, "guard", 1, &[v(-8.0, p, -20.0), v(8.0, p, -20.0)]);
    k.bot(v(0.0, p, -40.0), PI, "guard", 1, &[v(-5.0, p, -35.0), v(5.0, p, -42.0), v(28.0, p, -35.0)]);
    k.bot(v(34.25, 13.0, -40.0), PI, "sentry", 2, &[v(34.25, 13.0, -30.0), v(34.25, 13.0, -66.0)]);
    k.bot(v(15.0, tower.floor_y[3], -58.0), PI, "sniper", 4, &[]);
    k.bot(v(-14.0, p, -54.0), PI, "officer", 0, &[]);
    k.bot(v(-14.0, keep.floor_y[1], -50.0), PI, "guard", 1, &[v(-12.0, keep.floor_y[1], -56.0), v(-20.0, keep.floor_y[1], -50.0)]);
    k.bot(v(0.0, 0.0, 40.0), PI, "guard", 1, &[v(-10.0, 0.0, 40.0), v(10.0, 0.0, 35.0), v(10.0, 0.0, 55.0)]);
    k.bot(v(4.0, 0.0, 2.0), PI, "guard", 2, &[v(-6.0, 0.0, 2.0), v(6.0, 0.0, 2.0)]);
    k.bot(v(-38.0, p, -24.0), PI, "guard", 1, &[v(-38.0, p, -24.0), v(-38.0, p, -50.0)]);
    k.bot(v(-15.0, 0.0, 30.0), PI, "dog", 0, &[v(-15.0, 0.0, 30.0), v(-25.0, 0.0, 30.0)]);
    k
}
