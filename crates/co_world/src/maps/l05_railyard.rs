//! Mission 5 — 1972, East Berlin: rail yard, autumn night, fog.
//! Five tracks run north-south with box cars as moving-cover blocks. A 6 m
//! footbridge crosses the yard; the signal box (2 floors) stands east, a brick
//! warehouse west, a water tower with a ladder north-west. The border wall and
//! checkpoint close the north (end beyond the barrier).
//! Wave 2 (SETS-B): dressed as a Deutsche Reichsbahn yard, Nov 1972 — brown two-axle G wagons,
//! a V 100 diesel, a signal bridge with Hl signals, sodium yard lamps (orange pools), buffer stops
//! and sleeper stacks as mid-cover, and beyond the inner wall the death strip, the border wall
//! with its pipe top, BT-11 towers and Plattenbau blocks in the fog. No catenary: the Berlin
//! main lines were electrified only from 1984.
use super::kit::*;
use super::kit_b::{self as kb, Q};
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const RUST: [f32; 3] = [0.50, 0.30, 0.20];
const GREY: [f32; 3] = [0.55, 0.56, 0.55];
/// Low-pressure sodium yard floods (was a cold blue-white; F3/J2: sodium orange identity).
const FLOOD: [f32; 3] = [1.0, 0.66, 0.30];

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
        kb::wagon_solids(&mut k, x, z - 6.0, z + 6.0, 3.8, col);
        kb::dr_wagon(&mut k, x, z - 6.0, z + 6.0, 3.8, col, false);
    }
    // tank wagon (chassis + tank core, same footprint as before)
    kb::tank_wagon(&mut k, -12.0, -10.0, 0.0);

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
    kb::dr_wagon(&mut k, 12.0, wz0, wz1, 4.0, RUST, true);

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
    k.bot(v(30.0, 0.0, -50.0), PI, "guard", 0, &[v(30.0, 0.0, -50.0), v(30.0, 0.0, -26.0)]);
    k.bot(v(8.0, 0.0, -5.0), PI, "guard", 1, &[v(8.0, 0.0, -15.0), v(8.0, 0.0, 5.0)]);
    k.bot(v(-28.0, 0.0, -10.0), PI, "guard", 1, &[v(-28.0, 0.0, 10.0), v(-28.0, 0.0, -40.0)]);
    dress(&mut k);
    wave5(&mut k);
    k
}

/// SETS-B wave 2 set dressing: props everywhere, solids only for the new mid-cover (buffer stops,
/// sleeper stacks, the loco, two parked cars). Routes checked with artifacts/sets-b/lvlcheck.
fn dress(k: &mut Kit) {
    let tracks = [-24.0f32, -12.0, 0.0, 12.0, 24.0];
    // ballast beds; sleepers on the two tracks the spawn looks down
    for x in tracks {
        let sl: &[(f32, f32)] = &[];
        kb::ballast(k, x, -74.0, 88.0, sl);
        kb::buffer_stop(k, x, 87.0, 1.0);
    }
    // a two-wagon string on track 0 right of the spawn view (SETS-A review note: F3 in the J2/J3 frame)
    for (z0, col) in [(61.0f32, RUST), (73.6, [0.30, 0.38, 0.30])] {
        kb::wagon_solids(k, 0.0, z0, z0 + 12.0, 3.8, col);
        kb::dr_wagon(k, 0.0, z0, z0 + 12.0, 3.8, col, false);
    }
    // V 100 diesel on track -12, nose toward the spawn
    let lm = k.l.props.len();
    kb::v100(k, -12.0, 50.0);
    // signal bridge in the spawn view + a short one by the warehouse; Hl signals on posts
    let (r, g, y) = ([1.0, 0.12, 0.08], [0.25, 1.0, 0.45], [1.0, 0.75, 0.15]);
    kb::signal_gantry(k, -30.0, 30.0, 66.0, 7.0, &[(-24.0, r), (-12.0, g), (0.0, r), (12.0, y), (24.0, r)]);
    kb::tag_landmark(k, lm);
    kb::signal_gantry(k, -30.0, -6.0, -50.0, 6.5, &[(-24.0, g), (-12.0, r)]);
    for z in [60.0, 0.0, -60.0] {
        kb::hl_signal(k, -18.0, z, 2.3, r);
    }
    // flood mast heads (the real spot lights sit at y 12.3)
    for (x, z) in [(-36.0f32, 50.0f32), (36.0, 20.0), (-36.0, -10.0), (36.0, -50.0)] {
        let s = -x.signum();
        kb::pb(k, v(x + s * 0.3, 12.2, z), v(0.9, 0.5, 1.6), [0.25, 0.25, 0.25], Steel, "flood head");
        k.glow(kb::BX, v(x + s * 0.78, 12.1, z), v(0.06, 0.4, 1.4), v(0.0, 0.0, 0.0), kb::SODIUM, 6.0, "sodium lamp");
    }
    // sodium yard lamps between the tracks (4 of them carry a real point light for the pools)
    for (i, (x, z)) in [(-18.0f32, 76.0f32), (6.0, 76.0), (-6.0, 30.0), (18.0, 4.0), (-18.0, -30.0), (6.0, -40.0), (30.0, 40.0), (-30.0, 20.0)].into_iter().enumerate() {
        let arm = if x < 0.0 { v(1.0, 0.0, 0.0) } else { v(-1.0, 0.0, 0.0) };
        let lens = kb::sodium_lamp(k, x, z, 8.0, arm);
        if i % 2 == 0 {
            k.lamp(lens - v(0.0, 0.3, 0.0), FLOOD, 32_000.0, 15.0, None, false, false);
        }
    }
    // F12 mid-cover: concrete sleeper stacks along the east approach and the bridge crossing
    for (x, z, ax, n) in [(30.6f32, 76.0f32, false, 5u32), (29.5, 66.0, false, 4), (29.0, 45.0, false, 5), (35.5, 58.0, true, 4), (31.0, 12.0, true, 5), (0.0, -28.0, true, 4), (-5.5, -35.0, false, 5)] {
        kb::sleeper_stack(k, x, z, ax, n);
    }
    // parked Trabant 601 + Wartburg 353 by the checkpoint road (low cover)
    kb::saloon(k, 22.0, -66.0, true, 3.56, 1.5, 0.95, 0.5, [0.62, 0.72, 0.68], true, "trabant");
    kb::saloon(k, 26.0, -60.5, false, 4.22, 1.63, 0.95, 0.52, [0.76, 0.62, 0.38], true, "wartburg");
    // inner wall (Hinterlandmauer) pipe top, strip lamps, hedgehogs, border wall, towers, blocks
    for (a, b) in [(-60.0f32, -2.0f32), (2.0, 60.0)] {
        kb::rod(k, v(a, 4.25, -75.0), v(b, 4.25, -75.0), 0.3, [0.80, 0.79, 0.74], Concrete, "wall pipe");
    }
    for x in [-45.0f32, -15.0, 15.0, 45.0] {
        kb::sodium_lamp(k, x, -79.0, 7.0, v(0.0, 0.0, -1.0));
    }
    for (i, x) in [-28.0f32, -16.0, 22.0].into_iter().enumerate() {
        kb::hedgehog(k, x, -86.5, i as f32 * 0.7);
    }
    kb::pbb(k, v(-60.0, 0.0, -84.5), v(60.0, 0.03, -83.0), [0.45, 0.45, 0.43], Concrete, "kolonnenweg");
    kb::border_wall(k, -60.0, 60.0, -89.5, 3.6);
    kb::gdr_tower(k, -36.0, -95.0, 9.0);
    kb::gdr_tower(k, 30.0, -97.0, 9.0);
    kb::plattenbau(k, -75.0, -140.0, 40.0, 12.0, 10, 1);
    kb::plattenbau(k, -15.0, -132.0, 52.0, 12.0, 11, 2);
    kb::plattenbau(k, 45.0, -145.0, 30.0, 12.0, 8, 3);
    // yard clutter: oil drums, a brake van shed lamp, telephone box by the signal box
    kb::pb(k, v(35.6, 1.1, 3.0), v(0.9, 2.2, 0.9), [0.85, 0.75, 0.25], SheetMetal, "phone box");
    let _ = Q;
    letter(k);
}

/// SETS-B2 wave 3 (G8, J19 #4): legible DDR lettering in the spawn sightline and along the yard.
/// Paint at night is drawn unlit at a low level (`PAINT_LIT`) so it reads in the fog like lamp-lit enamel.
fn letter(k: &mut Kit) {
    const IVORY: [f32; 3] = [0.80, 0.77, 0.66];
    const ENAMEL: [f32; 3] = [0.74, 0.73, 0.68];
    const PAINT_LIT: f32 = 1.0;
    let west = -PI * 0.5; // faces -X, reads toward +Z
    // track-0 wagon B (z 61-73, west side, white paint): "DEUTSCHE REICHSBAHN" on the south panel (seen
    // broadside in the reel's J8 pan), a big "DR" on the north panel (spawn view). Wagon A's side is under the
    // HUD radar / grazing in the start frame, so it keeps only its placard.
    kb::letters(k, "DEUTSCHE", v(-1.58, 2.42, 63.6), west, 0.42, IVORY, PAINT_LIT, "DR lettering");
    kb::letters(k, "REICHSBAHN", v(-1.58, 1.72, 63.6), west, 0.42, IVORY, PAINT_LIT, "DR lettering");
    kb::letters(k, "DR", v(-1.58, 2.3, 70.35), west, 0.7, IVORY, PAINT_LIT, "DR lettering");
    // DR yard board ("Rbf" = Rangierbahnhof, DR abbreviation) between tracks -12 and 0, facing the spawn (centre-right of the start frame)
    let c = v(-3.3, 1.85, 58.5);
    let (bw, bh) = kb::sign(k, &[("DEUTSCHE REICHSBAHN", 0.27), ("RBF OST", 0.27)], c, 0.0, kb::INKY, ENAMEL, PAINT_LIT, "DR warning sign");
    kb::sign_posts(k, c, 0.0, bw, bh, [0.30, 0.30, 0.30]);
    // yard service road between the walk lane and track 0: a Trabant 601 (staff car, nose to the spawn, ~16 deg
    // right of the start view, SETS-A2 review) and an East Berlin street sign (Markgrafendamm runs along the
    // Rummelsburg yard by Ostkreuz)
    kb::pbb(k, v(-4.4, 0.0, 61.0), v(-2.0, 0.035, 80.0), [0.40, 0.39, 0.37], Concrete, "yard road");
    kb::saloon(k, -3.1, 73.5, false, 3.56, 1.5, 0.95, 0.5, [0.80, 0.78, 0.66], true, "trabant");
    let post = v(-9.9, 0.0, 67.5);
    kb::rod(k, post, post + v(0.0, 2.8, 0.0), 0.05, [0.30, 0.30, 0.30], Steel, "sign post");
    kb::sign(k, &[("MARKGRAFENDAMM", 0.15)], post + v(0.0, 2.55, 0.06), 0.0, kb::INKY, ENAMEL, PAINT_LIT, "street sign");
    // signal box name board on the parapet over the door (enamel, black on white) + a gooseneck lamp
    kb::sign(k, &[("RANGIERBAHNHOF OST", 0.36)], v(42.0, 6.9, 0.04), 0.0, kb::INKY, ENAMEL, PAINT_LIT, "signal box sign");
    kb::rod(k, v(42.0, 7.5, 0.02), v(42.0, 7.9, 0.5), 0.03, [0.30, 0.30, 0.30], Steel, "sign lamp arm");
    k.glow(kb::CONE, v(42.0, 7.8, 0.55), v(0.35, 0.22, 0.35), v(0.0, 0.0, 0.0), kb::SODIUM, 3.0, "sign lamp");
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 10.0;
    kd::stepped_hill(k, 43.0, 71.0, 20.0, 4, 2.5, Dir::N, co_core::MaterialId::Dirt, [0.26, 0.24, 0.22], [0.16, 0.15, 0.14], None, "slag heap");
    use crate::def::PropKind;
    kd::stepped_hill(k, -49.0, 69.0, 16.0, 3, 2.4, Dir::N, co_core::MaterialId::Dirt, [0.30, 0.28, 0.26], [0.18, 0.17, 0.16], None, "coal tip");
    kd::biome_layers(k, kd::Biome::Industrial, 907, 14, 22);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Industrial, crate::def::Weather::Fog, 537);
    kd::phys(k, PropKind::ExplosiveBarrel, v(10.0, 0.0, -68.0), 2.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(28.0, 0.0, 14.0), 2.10, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-34.0, 0.0, 48.0), 3.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-6.0, 0.0, -38.0), 3.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(34.0, 0.0, -48.0), 0.10, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(38.0, 0.0, 18.0), 1.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-34.0, 0.0, -12.0), 0.50, "w5 ammocrate");
    kd::phys(k, PropKind::FuelTank, v(-8.0, 0.0, -78.0), 0.0, "w5 fueltank");
}
