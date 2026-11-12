//! Mission 5 — 1972, East Berlin: rail yard, autumn night, fog.
//! Five tracks run north-south with box cars as moving-cover blocks. A 6 m
//! footbridge crosses the yard; the signal box (2 floors) stands east, a brick
//! warehouse west, a water tower with a ladder north-west. The border wall and
//! checkpoint close the north (end beyond the barrier).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const RUST: [f32; 3] = [0.50, 0.30, 0.20];
const GREY: [f32; 3] = [0.55, 0.56, 0.55];
const FLOOD: [f32; 3] = [0.85, 0.90, 1.0];

pub fn build() -> Kit {
    let mut k = Kit::new(5, "Rangierbahnhof Ost", 60.0, 90.0, 30.0);
    k.ground(Dirt, srgb(0.35, 0.32, 0.30));
    let tracks = [-24.0f32, -12.0, 0.0, 12.0, 24.0];
    for x in tracks {
        for s in [-0.75f32, 0.75] {
            k.cbx(v(x + s - 0.05, 0.0, -74.0), v(x + s + 0.05, 0.15, 88.0), Steel, [0.25, 0.22, 0.20], "rail");
        }
    }
    // box cars (cover blocks), colours alternate
    for (i, (x, z)) in [(-24.0, 40.0), (-24.0, 20.0), (-12.0, 30.0), (0.0, 10.0), (12.0, 45.0), (24.0, 25.0), (-24.0, -30.0), (0.0, -42.0), (24.0, -35.0), (-12.0, -55.0)].into_iter().enumerate() {
        let col = if i % 2 == 0 { RUST } else { [0.30, 0.38, 0.30] };
        k.cbx(v(x - 1.5, 0.0, z - 6.0), v(x + 1.5, 3.8, z + 6.0), SheetMetal, col, "wagon");
    }
    // tank wagon
    k.cbx(v(-13.4, 0.0, -10.0), v(-10.6, 3.2, 0.0), Steel, [0.12, 0.12, 0.12], "tank wagon");

    // --- wagon 7: enterable box car (floor 1.2, side door west, steps up)
    let (wx0, wx1, wz0, wz1) = (10.5, 13.5, -11.0, 1.0);
    let rust = Some(srgb(RUST[0], RUST[1], RUST[2]));
    k.cbx(v(wx0, 0.0, wz0), v(wx1, 1.2, wz1), SheetMetal, RUST, "wagon floor");
    k.wall(wx0 + 0.075, wz0, wx0 + 0.075, wz1, 1.2, 2.6, 0.15, SheetMetal, rust, &[Gap { at: 6.0, w: 2.0, sill: 0.0, top: 2.3, glass: false }]);
    k.wall(wx1 - 0.075, wz0, wx1 - 0.075, wz1, 1.2, 2.6, 0.15, SheetMetal, rust, &[]);
    k.wall(wx0 + 0.15, wz0 + 0.075, wx1 - 0.15, wz0 + 0.075, 1.2, 2.6, 0.15, SheetMetal, rust, &[]);
    k.wall(wx0 + 0.15, wz1 - 0.075, wx1 - 0.15, wz1 - 0.075, 1.2, 2.6, 0.15, SheetMetal, rust, &[]);
    k.slab(wx0, wz0, wx1, wz1, 4.0, 0.2, SheetMetal, "roof");
    k.steps(v(wx0 - 3.0 * STEP_RUN, 0.0, -5.0), Dir::E, 1.6, 1.2, STEP_RISE, STEP_RUN, Wood, "steps");
    k.inter(InteractiveKind::Door, v(wx0 - 0.05, 2.35, -5.0), v(0.08, 2.3, 2.0), SheetMetal, vec![]);
    k.inter(InteractiveKind::Document, v(12.5, 1.6, -8.0), v(0.6, 0.4, 0.4), Wood, vec![]);

    // --- footbridge at 6 m over the yard
    let fb = 6.0;
    k.slab(-30.0, -21.5, 30.0, -18.5, fb, 0.3, Steel, "footbridge");
    k.railing(-30.0, -21.45, 30.0, -21.45, fb, Steel);
    k.railing(-30.0, -18.55, 30.0, -18.55, fb, Steel);
    for x in [-18.0, -6.0, 6.0, 18.0] {
        k.cbx(v(x - 0.3, 0.0, -20.3), v(x + 0.3, fb - 0.3, -19.7), Steel, GREY, "pillar");
    }
    k.steps(v(-30.0 - 15.0 * STEP_RUN, 0.0, -20.0), Dir::E, 2.0, fb, STEP_RISE, STEP_RUN, Steel, "stairs");
    k.steps(v(30.0 + 15.0 * STEP_RUN, 0.0, -20.0), Dir::W, 2.0, fb, STEP_RISE, STEP_RUN, Steel, "stairs");

    // --- signal box (2 floors), warehouse, water tower
    let sig = k.house(&House { x0: 37.0, z0: -10.0, x1: 47.0, z1: 0.0, floors: 2, floor_h: 3.2, wall: Brick, color: Some([0.55, 0.35, 0.28]), doors: vec![(Side::S, 0.5)], windows: 2, tag: "signal box", ..Default::default() });
    let f1 = sig.floor_y[1];
    k.door_leaf(v(42.0, 0.0, -0.15), true);
    k.cbx(v(43.0, f1, -9.5), v(46.5, f1 + 1.0, -8.8), Steel, [0.30, 0.30, 0.25], "lever frame");
    let brick = Some(srgb(0.45, 0.28, 0.22));
    k.wall(-58.0, -45.0, -36.0, -45.0, 0.0, 6.0, 0.4, Brick, brick, &[window(5.0, 2.0), window(17.0, 2.0)]);
    k.wall(-58.0, -70.0, -36.0, -70.0, 0.0, 6.0, 0.4, Brick, brick, &[]);
    k.wall(-57.8, -69.8, -57.8, -45.2, 0.0, 6.0, 0.4, Brick, brick, &[]);
    k.wall(-36.2, -69.8, -36.2, -45.2, 0.0, 6.0, 0.4, Brick, brick, &[Gap { at: 12.0, w: 5.0, sill: 0.0, top: 4.5, glass: false }, door(3.0)]);
    k.slab(-58.0, -70.0, -36.0, -45.0, 6.3, 0.3, ReinforcedConcrete, "roof");
    k.crates(-55.0, -67.0, 5, 1.3, 2);
    k.crates(-52.0, -50.0, 3, 1.3, 1);
    k.cbx(v(-48.0, 0.0, -59.0), v(-46.0, 1.2, -57.0), Wood, [0.60, 0.45, 0.25], "rescue crate");
    for (dx, dz) in [(-1.8, -1.8), (1.8, -1.8), (-1.8, 1.8), (1.8, 1.8)] {
        k.solid(v(-45.0 + dx, 3.85, 30.0 + dz), v(0.3, 7.7, 0.3), Steel, "leg");
    }
    k.slab(-47.5, 27.5, -42.5, 32.5, 8.0, 0.3, Steel, "platform");
    k.cbx(v(-46.5, 8.0, 28.5), v(-43.5, 12.0, 31.5), Wood, [0.40, 0.30, 0.22], "tank");
    k.ladder(v(-45.0, 0.0, 32.5 + 16.0 * 0.4), Dir::N, 8.0);

    // --- border wall + checkpoint
    k.wall(-60.0, -75.0, 60.0, -75.0, 0.0, 4.0, 0.5, Concrete, Some(srgb(GREY[0], GREY[1], GREY[2])), &[wide_door(60.0, 4.0)]);
    k.house(&House { x0: 5.0, z0: -74.0, x1: 9.0, z1: -70.0, doors: vec![(Side::W, 0.5)], stairs: false, parapet: false, wall: Concrete, color: Some(GREY), windows: 1, floor_h: 2.8, tag: "booth", ..Default::default() });
    k.cbx(v(-2.0, 1.0, -73.0), v(2.0, 1.1, -72.9), Wood, [0.9, 0.2, 0.2], "barrier");
    for x in [-12.0, -8.0, 10.0, 14.0] {
        k.cbx(v(x, 0.0, -73.0), v(x + 1.5, 0.9, -72.0), Concrete, GREY, "block");
    }

    // --- lights: flood masts (spots, volumetric), booth, signal lamps; power from the signal box
    let mut lamps = vec![];
    for (i, (x, z)) in [(-36.0, 50.0), (36.0, 20.0), (-36.0, -10.0), (36.0, -50.0)].into_iter().enumerate() {
        k.cbx(v(x - 0.2, 0.0, z - 0.2), v(x + 0.2, 12.0, z + 0.2), Steel, GREY, "mast");
        let dir = v(-x.signum() * 0.6, -1.0, 0.0).normalize();
        lamps.push(k.lamp(v(x, 12.3, z), FLOOD, 1_200_000.0, 45.0, Some(dir), i < 2, true));
    }
    let (gen, _) = k.circuit(v(33.0, 0.0, 4.0), v(37.4, 1.4, -6.0), &lamps, Some(v(0.0, 4.4, -75.3)));
    let _ = gen;
    k.lamp(v(7.0, 2.6, -72.0), [1.0, 0.85, 0.6], 60_000.0, 12.0, None, false, false);
    k.lamp(v(42.0, f1 + 2.6, -5.0), [1.0, 0.85, 0.6], 50_000.0, 10.0, None, false, false);
    k.lamp(v(-47.0, 5.5, -57.0), [1.0, 0.85, 0.6], 60_000.0, 14.0, None, false, false);
    for z in [60.0, 0.0, -60.0] {
        k.lamp(v(-18.0, 3.0, z), [1.0, 0.15, 0.10], 15_000.0, 6.0, None, false, false);
    }
    for (x, z) in [(-9.0, -3.0), (-9.0, -4.0), (-38.0, -42.0), (30.0, 60.0)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::Radio, v(8.0, 1.0, -73.4), v(0.5, 0.3, 0.3), SheetMetal, vec![]);

    // --- spawn, end, objectives
    k.spawn(v(-6.0, 0.0, 80.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, 0.0, -84.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(44.0, f1, -4.0), "signal box", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(12.5, 1.2, -7.0), "wagon 7", false, 250);
    k.objective(3, ObjectiveKind::Rescue, v(-47.0, 0.0, -55.5), "crate", false, 200);
    k.objective(4, ObjectiveKind::StayUndetected, v(0.0, 0.0, -84.0), "stay undetected", true, 200);

    // --- bots
    k.bot(v(-6.0, 0.0, 40.0), PI, "guard", 1, &[v(-6.0, 0.0, 60.0), v(-6.0, 0.0, 0.0)]);
    k.bot(v(18.0, 0.0, 20.0), PI, "guard", 1, &[v(18.0, 0.0, 50.0), v(18.0, 0.0, -10.0)]);
    k.bot(v(44.0, f1, -6.0), PI, "guard", 1, &[v(44.0, f1, -3.0), v(45.0, f1, -7.5)]);
    k.bot(v(0.0, fb, -20.0), PI, "sentry", 2, &[v(-25.0, fb, -20.0), v(25.0, fb, -20.0)]);
    k.bot(v(-45.0, 8.0, 32.1), PI, "sniper", 3, &[]);
    k.bot(v(-47.0, 0.0, -50.0), PI, "guard", 1, &[v(-40.0, 0.0, -50.0), v(-55.0, 0.0, -62.0)]);
    k.bot(v(4.0, 0.0, -70.0), 0.0, "guard", 2, &[v(-8.0, 0.0, -70.0), v(3.0, 0.0, -70.0)]);
    k.bot(v(-4.0, 0.0, -71.0), PI, "officer", 0, &[]);
    k.bot(v(30.0, 0.0, -50.0), PI, "dog", 0, &[v(30.0, 0.0, -50.0), v(30.0, 0.0, -26.0)]);
    k.bot(v(8.0, 0.0, -5.0), PI, "guard", 1, &[v(8.0, 0.0, -15.0), v(8.0, 0.0, 5.0)]);
    k.bot(v(-28.0, 0.0, -10.0), PI, "guard", 1, &[v(-28.0, 0.0, 10.0), v(-28.0, 0.0, -40.0)]);
    k
}
