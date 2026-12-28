//! Mission 10 — 2010, Tangier: medina rooftops, spring day, clear.
//! A 12 x 12 grid of whitewashed / blue-washed house blocks with 1.5 m alleys, a 4 m main
//! street (N-S) and a 4 m cross street (E-W). South roofs sit at ~4 m, north roofs at
//! ~6.5 m; tall towers (+3 m) break the sightlines. Real interiors: the café on the market
//! square and the 2-floor safe house with the hard drive. End: the north rooftop terrace.
//! THREE ROUTES north (F12, test `m10_three_routes_reach_the_end`):
//!  - STREET: the main street under horseshoe-arch gates, cover every ~12 m (carts, crates,
//!    scooters), a ladder at the north end up to the terrace;
//!  - WEST ROOFS: street stairs near the start, then plank bridges over every alley of
//!    column 5, the ladder + bridge over the cross street, planks to the end;
//!  - EAST ROOFS: street stairs at the café crossing, planks along column 6, a second
//!    ladder + bridge over the cross street, and the north gate bridge over the main street.
//! Gate bridges at z 68 / 31 / -31 also link the two rooftop routes (switching lanes).
//! Dressing (props): tiled horseshoe doorways, blue dados, striped awnings, satellite
//! dishes, laundry lines, TV aerials, market goods, the minaret landmark (courtyard 9,1).
use super::kit::*;
use super::kit_c::*;
use crate::def::PropShape::*;
use crate::def::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

const LIME: [[f32; 3]; 4] = [[0.95, 0.94, 0.90], [0.92, 0.89, 0.82], [0.78, 0.86, 0.93], [0.94, 0.93, 0.88]];
const BLUE: [f32; 3] = [0.20, 0.42, 0.78];
const DOORS: [[f32; 3]; 4] = [[0.12, 0.32, 0.70], [0.10, 0.48, 0.42], [0.85, 0.65, 0.20], [0.55, 0.20, 0.15]];
const TILES: [[f32; 3]; 3] = [[0.15, 0.55, 0.45], [0.92, 0.92, 0.88], [0.20, 0.40, 0.75]];

/// Block intervals along one axis (index 0 = most negative). Gaps 1.5 m, street at index 5|6.
const SPANS: [(f32, f32); 12] = [
    (-74.0, -63.0),
    (-61.5, -50.5),
    (-49.0, -38.0),
    (-36.5, -25.5),
    (-24.0, -13.0),
    (-11.5, -2.0),
    (2.0, 11.5),
    (13.0, 24.0),
    (25.5, 36.5),
    (38.0, 49.0),
    (50.5, 61.5),
    (63.0, 74.0),
];

/// South face of blocks (5,10) / (6,10): the side passages off the start street are z WIDE_ALLEY_Z..63 (wave 3).
const WIDE_ALLEY_Z: f32 = 59.5;
/// Wave 4 (H9): spawn x = centre line of the west street stair (x -2.0..-0.4); terrace walk z WALK_Z0..57, x -2..WALK_X1.
const START_X: f32 = -1.2;
const WALK_Z0: f32 = 50.5;
const WALK_X1: f32 = -0.4;
const CEDAR: [f32; 3] = [0.55, 0.36, 0.22];

fn mid(i: usize) -> f32 {
    (SPANS[i].0 + SPANS[i].1) * 0.5
}

/// Roof height of block (cx, rz); None = open square / courtyard.
pub fn roof_h(cx: usize, rz: usize) -> Option<f32> {
    if matches!((cx, rz), (4, 8) | (4, 9) | (8, 9) | (2, 4) | (9, 1)) {
        return None;
    }
    let north = rz <= 5;
    let base = if north { 6.5 } else { 4.0 };
    // the climbing / bridge / route blocks keep the base height
    let fixed = matches!((cx, rz), (5, _) | (9, 5) | (9, 6) | (3, 8) | (8, 3) | (6, 2));
    if fixed {
        return Some(base);
    }
    if (cx + 2 * rz) % 7 == 3 {
        return Some(base + 3.0); // tower
    }
    Some(base + if (cx * 7 + rz * 3) % 5 == 0 { 0.3 } else { 0.0 })
}

/// Plank bridge over the alley between blocks (cx, rz) and (cx, rz - 1) (north neighbour).
fn plank_n(k: &mut Kit, cx: usize, rz: usize) {
    let (a, b) = (roof_h(cx, rz).unwrap(), roof_h(cx, rz - 1).unwrap());
    debug_assert!((a - b).abs() <= 0.5, "plank {cx},{rz}: {a} vs {b}");
    let top = a.max(b);
    let x = mid(cx);
    let (zs, zn) = (SPANS[rz].0, SPANS[rz - 1].1);
    k.cbx(v(x - 0.6, top - 0.15, zn - 0.3), v(x + 0.6, top, zs + 0.3), Wood, [0.50, 0.36, 0.22], "plank bridge");
}

/// Horseshoe-arch gate over the main street at `z`: a plaster band whose top is a walkable
/// bridge between the roofs of (5, rz) and (6, rz), pillars, tiled arch outline both faces.
fn gate(k: &mut Kit, rz: usize, z: f32) {
    let (a, b) = (roof_h(5, rz).unwrap(), roof_h(6, rz).unwrap());
    debug_assert!((a - b).abs() <= 0.5);
    let top = a.max(b);
    k.cbx(v(-2.05, top - 0.35, z - 1.0), v(2.05, top, z + 1.0), Plaster, [0.95, 0.94, 0.90], "gate bridge");
    // band under the bridge (decor), pillars flush with the block walls
    let band_lo = 2.9;
    k.prop(Box, v(0.0, (band_lo + top - 0.35) * 0.5, z), v(4.0, top - 0.35 - band_lo, 1.9), Vec3::ZERO, [0.95, 0.94, 0.90], Plaster, "gate band");
    for x in [-1.8f32, 1.8] {
        k.prop(Box, v(x, band_lo * 0.5, z), v(0.4, band_lo, 1.9), Vec3::ZERO, [0.95, 0.94, 0.90], Plaster, "gate pillar");
        k.prop(Box, v(x, 0.6, z), v(0.44, 1.2, 1.94), Vec3::ZERO, BLUE, Plaster, "gate dado");
    }
    // horseshoe arch outline (more than a half circle) on both faces
    let (c, r) = (v(0.0, band_lo - 0.3, 0.0), 1.55);
    for face in [-1.0f32, 1.0] {
        let zf = z + face * 0.97;
        let yaw = if face > 0.0 { 0.0 } else { PI };
        let n = 7;
        for i in 0..n {
            let a0 = -0.45 + (PI + 0.9) * i as f32 / n as f32;
            let a1 = -0.45 + (PI + 0.9) * (i + 1) as f32 / n as f32;
            let p0 = v(c.x + r * a0.cos(), c.y + r * a0.sin(), zf);
            let p1 = v(c.x + r * a1.cos(), c.y + r * a1.sin(), zf);
            bar(k, p0, p1, yaw, 0.22, 0.04, TILES[i % 2], 0.0, "arch tiles");
        }
    }
}

pub fn build() -> Kit {
    let mut k = Kit::new(10, "Tangier Medina", 80.0, 80.0, 30.0);
    // R5 (wave 5, SETS5): a hot spring day on the sun-baked roofs, >= 38 C (the hottest level; barrels cool slowest).
    k.l.ambient_c = 38.0;
    k.ground(Dirt, srgb(0.78, 0.72, 0.62));

    // --- blocks (cafe at (3,8) and the safe house at (8,3) get real interiors)
    for (cx, &(x0, x1)) in SPANS.iter().enumerate() {
        for (rz, &(z0, z1)) in SPANS.iter().enumerate() {
            if matches!((cx, rz), (3, 8) | (8, 3)) {
                continue;
            }
            if let Some(h) = roof_h(cx, rz) {
                // wave 3 (G8, J20 #2): blocks (5,10) and (6,10) stop 2 m short so the side passages at the stair
                // foot are 3.5 m wide (z 59.5..63) and read as lanes from the spawn, not as 1.5 m door slots (the
                // over-the-shoulder camera hides the west one behind the agent, so the east one matters most)
                let z1 = if matches!((cx, rz), (5, 10) | (6, 10)) { WIDE_ALLEY_Z } else { z1 };
                k.cbx(v(x0, 0.0, z0), v(x1, h, z1), Plaster, LIME[(cx + rz) % 4], "house");
            }
        }
    }
    let (cx0, cx1) = SPANS[3];
    let (cz0, cz1) = SPANS[8];
    let cafe = k.house(&House { x0: cx0, z0: cz0, x1: cx1, z1: cz1, floors: 1, floor_h: 4.0, wall: Plaster, color: Some([0.95, 0.85, 0.65]), doors: vec![(Side::E, 0.5)], windows: 2, roof_access: true, parapet: false, tag: "cafe", ..Default::default() });
    let (sx0, sx1) = SPANS[8];
    let (sz0, sz1) = SPANS[3];
    let safe = k.house(&House { x0: sx0, z0: sz0, x1: sx1, z1: sz1, floors: 2, floor_h: 3.25, wall: Plaster, color: Some([0.80, 0.84, 0.86]), doors: vec![(Side::S, 0.5)], windows: 2, roof_access: true, parapet: false, tag: "safe house", ..Default::default() });
    k.door_leaf(v(cx1 - 0.15, 0.0, (cz0 + cz1) * 0.5), false);
    k.door_leaf(v((sx0 + sx1) * 0.5, 0.0, sz1 - 0.15), true);
    k.curtain(v((sx0 + sx1) * 0.5 + 2.0, safe.floor_y[1] + 1.4, sz1 - 0.6), true, 2.0);
    k.cbx(v(30.0, safe.floor_y[1], -35.0), v(33.0, safe.floor_y[1] + 0.8, -34.0), Wood, [0.45, 0.30, 0.20], "desk");
    k.inter(InteractiveKind::Document, v(31.5, safe.floor_y[1] + 0.85, -34.5), v(0.3, 0.1, 0.2), Steel, vec![]);
    k.inter(InteractiveKind::Safe, v(35.5, 0.5, -35.5), v(0.8, 1.0, 0.6), Steel, vec![]);
    for x in [-34.0, -30.0] {
        k.cbx(v(x, 0.0, 28.0), v(x + 1.0, 0.75, 29.0), Wood, [0.55, 0.35, 0.20], "table");
    }

    // --- climbs: street stairs onto the south roofs, ladders + plank bridges over the cross street
    let (b0, b1) = SPANS[10];
    // wave 4 (H9, J30 #5 "the rooftops mission stays on the ground"): the west street stair sits ON the spawn line
    // (spawn x = START_X) and is 1.6 m wide, so walking straight ahead from the start climbs it; its top runs on as
    // a 1.6 m cedar terrace walk along the west face of block (5,10) (y 4 = that roof), railed on the street side
    // and at its north end. The jury reel's J4-J9 now play at roof height; the street keeps 2 m under the walk.
    k.steps(v(START_X, 0.0, (b0 + b1) * 0.5 + 5.0), Dir::N, 1.6, 4.0, STEP_RISE, STEP_RUN, Plaster, "stairs");
    k.cbx(v(-2.0, 3.7, WALK_Z0), v(WALK_X1, 4.0, 57.0), Wood, CEDAR, "terrace walk");
    k.railing(WALK_X1 - 0.05, WALK_Z0, WALK_X1 - 0.05, 57.0, 4.0, Steel);
    k.railing(-2.0, WALK_Z0 + 0.05, WALK_X1 - 0.05, WALK_Z0 + 0.05, 4.0, Steel);
    let (e0, e1) = SPANS[7];
    k.steps(v(1.4, 0.0, (e0 + e1) * 0.5 + 5.0), Dir::N, 1.2, 4.0, STEP_RISE, STEP_RUN, Plaster, "stairs");
    for cx in [5usize, 9] {
        let (x0, x1) = SPANS[cx];
        let x = (x0 + x1) * 0.5;
        k.ladder(v(x, 4.0, 2.0 + 5.0 * 0.4), Dir::N, 2.5);
        k.cbx(v(x - 1.0, 6.2, -2.0), v(x + 1.0, 6.5, 2.0), Wood, [0.50, 0.36, 0.22], "plank bridge");
    }
    // F12 routes: WEST roofs (column 5) and EAST roofs (column 6) bridged over every alley
    for rz in [10usize, 9, 8, 7, 5, 4, 3, 2, 1] {
        plank_n(&mut k, 5, rz);
    }
    for rz in [7usize, 5, 4, 3, 2, 1] {
        plank_n(&mut k, 6, rz);
    }
    // Gate 6.0 (VERIFY3-8): planks from the cafe roof to the west roofs. The 1.5 m gaps could only be jumped from a
    // run-up, and whoever fell had to walk the whole street back. (x0, x1, z0, z1), all between 4 m roofs.
    for (x0, x1, z0, z1) in [
        (-32.45f32, -31.05f32, 36.2f32, 38.3f32),
        (-28.45, -27.05, 48.7, 50.8),
        (-26.9, -25.5, 61.2, 63.3),
        (-25.8, -23.7, 63.0, 64.4),
        (-13.3, -11.2, 63.0, 64.4),
        (-11.5, -10.1, WIDE_ALLEY_Z - 0.3, 63.3),
    ] {
        k.cbx(v(x0, 3.85, z0), v(x1, 4.0, z1), Wood, [0.50, 0.36, 0.22], "plank bridge");
    }
    let e6 = roof_h(6, 6).unwrap();
    let x6 = mid(6);
    k.ladder(v(x6, e6, 2.0 + 5.0 * 0.4), Dir::N, 6.5 - e6);
    k.cbx(v(x6 - 1.0, 6.2, -2.0), v(x6 + 1.0, 6.5, 2.0), Wood, [0.50, 0.36, 0.22], "plank bridge");
    // gates over the main street = rooftop cross-links (and the north link to the end terrace)
    for (rz, z) in [(11usize, 68.0f32), (8, 31.0), (3, -31.0), (0, -68.0)] {
        gate(&mut k, rz, z);
    }
    // STREET route: ladder from the main street up to the north terrace roofs
    k.ladder(v(-1.4, 0.0, -51.0), Dir::N, roof_h(5, 1).unwrap());
    // street cover every ~12 m (carts, crates, scooters), clear of the patrol line x = 0
    for (i, z) in [62.0f32, 47.0, 36.0, 21.0, 9.0, -9.0, -22.0, -40.0].into_iter().enumerate() {
        let x = if i % 2 == 0 { 1.45 } else { -1.45 };
        let (col, tag) = [([0.55, 0.38, 0.22], "handcart"), ([0.62, 0.48, 0.30], "crates"), ([0.75, 0.20, 0.18], "scooter"), ([0.35, 0.45, 0.60], "gas cylinders")][i % 4];
        k.cbx(v(x - 0.5, 0.0, z - 0.8), v(x + 0.5, 1.05, z + 0.8), if i % 4 == 1 { Wood } else { SheetMetal }, col, tag);
    }

    // --- market square stalls, scooters, rooftop clutter
    let (q0, q1) = SPANS[4];
    for (i, z) in [27.0f32, 32.0, 40.0, 45.0].into_iter().enumerate() {
        let col = [[0.75, 0.30, 0.25], [0.30, 0.45, 0.60], [0.80, 0.65, 0.30], [0.40, 0.55, 0.35]][i];
        k.cbx(v(q0 + 2.0, 0.0, z), v(q0 + 5.0, 0.9, z + 2.0), Wood, [0.55, 0.40, 0.25], "stall");
        k.cbx(v(q0 + 1.8, 2.2, z - 0.2), v(q0 + 5.2, 2.3, z + 2.2), Fabric, col, "awning");
    }
    let _ = q1;
    k.inter(InteractiveKind::Vehicle, v(1.3, 0.5, 40.0), v(0.7, 1.0, 1.8), SheetMetal, vec![]);
    k.cbx(v(0.95, 0.0, 39.1), v(1.65, 1.0, 40.9), SheetMetal, [0.70, 0.15, 0.15], "scooter");
    for (cx, rz, dx, dz) in [(6usize, 7usize, 2.0, 2.0), (2, 9, 3.0, -2.0), (10, 4, -2.0, 2.0), (7, 1, 2.0, -3.0), (1, 2, 0.0, 0.0), (11, 9, 0.0, 0.0)] {
        if let Some(h) = roof_h(cx, rz) {
            let c = v(mid(cx) + dx, h, mid(rz) + dz);
            k.cbx(c - v(0.8, 0.0, 0.8), c + v(0.8, 1.6, 0.8), SheetMetal, [0.85, 0.85, 0.82], "water tank");
            sat_dish(&mut k, c + v(2.1, 0.0, 0.5), 0.6, 1.1);
        }
    }
    // laundry lines over alleys (curtains), gas cylinders
    for (x, z) in [(-12.25, 20.0), (12.25, -20.0), (-37.25, -30.0), (37.25, 45.0)] {
        k.inter(InteractiveKind::Curtain, v(x, 4.8, z), v(1.5, 1.2, 0.05), Fabric, vec![]);
    }
    for (x, z) in [(-20.0, 30.0), (1.2, 30.0), (-1.0, -6.0)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::GasCanister, v(-1.5, 0.3, 20.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);

    // --- minaret (courtyard 9,1): solid shaft + dressed top (intro landmark)
    let mc = v(mid(9), 0.0, mid(1));
    k.cbx(mc - v(2.0, 0.0, 2.0), mc + v(2.0, 22.0, 2.0), Plaster, [0.93, 0.90, 0.82], "minaret");

    // --- lights (day): cafe + alley lanterns on a rooftop generator, alarm at the safe house
    let mut lamps = vec![];
    lamps.push(k.lamp(v(-31.0, 3.4, 31.0), [1.0, 0.85, 0.6], 40_000.0, 10.0, None, true, false));
    lamps.push(k.lamp(v(0.0, 3.5, 30.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    lamps.push(k.lamp(v(0.0, 3.5, -20.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    lamps.push(k.lamp(v(31.0, safe.floor_y[1] + 2.6, -31.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    let gen_roof = roof_h(6, 6).unwrap();
    k.circuit(v(7.0, gen_roof, 7.0), v(sx1 - 0.4, 1.4, -30.0), &lamps, Some(v(31.0, safe.floor_y[2] - 0.6, sz1 + 0.05)));

    // --- spawn, end, objectives
    let rc = |cx: usize, rz: usize| v(mid(cx), roof_h(cx, rz).unwrap_or(0.0), mid(rz));
    // wave 4 (H9): 2 m closer to the stair foot (z 61) so the reel's walk + sprint end ON the terrace walk
    k.spawn(v(START_X, 0.0, 72.0), 0.0, v(1.8, 1.0, 4.0));
    let end = rc(5, 0);
    k.end(end, v(3.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(-29.0, cafe.floor_y[1], 31.0), "rooftop over the cafe", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(31.5, safe.floor_y[1], -33.0), "hard drive", false, 250);
    let off = rc(6, 2);
    k.objective(3, ObjectiveKind::Eliminate, off, "the handler", true, 150);
    k.objective(4, ObjectiveKind::StayUndetected, end, "stay undetected", true, 200);

    // --- bots: rooftop watchers, street patrols, the handler
    k.bot(off, PI, "officer", 1, &[]);
    for (i, (cx, rz)) in [(5usize, 8usize), (7, 4), (3, 2), (10, 7), (1, 10), (9, 0)].into_iter().enumerate() {
        let c = rc(cx, rz);
        let role = if i % 3 == 1 { "sniper" } else { "guard" };
        k.bot(c, PI, role, if role == "sniper" { 4 } else { 1 }, &[c + v(-3.0, 0.0, 0.0), c + v(3.0, 0.0, 0.0)]);
    }
    // roof cover posts (TACTICS F12): a 1 m parapet on the street side of every roof bot; the
    // blocks the rooftop routes cross (5,8) and (6,2) get two parapets with a 3 m gap in the middle
    for (cx, rz) in [(5usize, 8usize), (7, 4), (3, 2), (10, 7), (1, 10), (9, 0), (6, 2)] {
        let c = rc(cx, rz);
        let z = c.z + 1.2;
        if matches!((cx, rz), (5, 8) | (6, 2)) {
            for sx in [-1.0f32, 1.0] {
                k.cbx(v(c.x + sx * 1.5, c.y, z - 0.2), v(c.x + sx * 3.7, c.y + 1.0, z + 0.2), Plaster, [0.93, 0.92, 0.88], "parapet");
            }
        } else {
            k.cbx(v(c.x - 3.6, c.y, z - 0.2), v(c.x + 3.6, c.y + 1.0, z + 0.2), Plaster, [0.93, 0.92, 0.88], "parapet");
        }
    }
    k.bot(v(0.0, 0.0, 50.0), PI, "guard", 1, &[v(0.0, 0.0, 60.0), v(0.0, 0.0, 6.0)]);
    k.bot(v(-30.0, 0.0, 0.0), PI, "guard", 2, &[v(-60.0, 0.0, 0.0), v(30.0, 0.0, 0.0)]);
    k.bot(v(-16.0, 0.0, 27.0), PI, "civilian", 0, &[v(-16.0, 0.0, 27.0), v(-16.0, 0.0, 47.0)]);
    k.bot(v(31.0, 0.0, -31.0), PI, "guard", 1, &[]);

    // ================================================================ set dressing (props)
    street_faces(&mut k);
    start_reads(&mut k);
    rooftops(&mut k);
    market(&mut k);
    minaret(&mut k, mc);
    wave5(&mut k);
    k
}

/// Main-street and cross-street faces: blue dados, tiled horseshoe doorways, awnings,
/// wall lanterns, laundry lines across the alleys, potted plants.
fn street_faces(k: &mut Kit) {
    let mut seed = 0u32;
    for rz in 0..12usize {
        if rz == 6 || rz == 5 {
            // cross street rows keep their corners clean; doors still go on the long faces
        }
        for (cx, face_x, yaw) in [(5usize, -2.0f32, FRAC_PI_2), (6, 2.0, -FRAC_PI_2)] {
            if roof_h(cx, rz).is_none() {
                continue;
            }
            let (z0, z1) = SPANS[rz];
            let z1 = if matches!((cx, rz), (5, 10) | (6, 10)) { WIDE_ALLEY_Z } else { z1 };
            let zc = (z0 + z1) * 0.5;
            // blue dado along the whole face
            k.prop(Box, v(face_x + frame(yaw).0.x * 0.03, 0.6, zc), v(0.04, 1.2, z1 - z0), Vec3::ZERO, BLUE, Plaster, "blue dado");
            seed += 1;
            // doorway (skip the faces carrying stairs / ladders)
            let busy = (cx == 5 && matches!(rz, 10 | 1)) || (cx == 6 && rz == 7);
            if !busy {
                let dz = (hash(seed * 5) - 0.5) * (z1 - z0 - 4.0);
                arch_door(k, v(face_x, 0.0, zc + dz), yaw, 1.1, 2.4, DOORS[seed as usize % 4], TILES[seed as usize % 3]);
                if seed % 3 == 0 {
                    awning(k, v(face_x, 2.9, zc - dz * 0.5), yaw, 2.6, 1.1, &[[0.85, 0.25, 0.20], [0.95, 0.90, 0.80]]);
                }
            }
            if seed % 2 == 0 {
                // brass wall lantern
                let p = v(face_x + frame(yaw).0.x * 0.35, 3.0, z0 + 1.0);
                k.prop(Box, p, v(0.25, 0.4, 0.25), Vec3::ZERO, [0.80, 0.60, 0.25], Steel, "wall lantern");
                k.prop(Cone, p + Vec3::Y * 0.3, v(0.3, 0.2, 0.3), Vec3::ZERO, [0.80, 0.60, 0.25], Steel, "wall lantern");
            }
        }
    }
    // laundry lines across alleys (high, under the roof line)
    for (i, (x, z0, z1)) in [(-6.75f32, 49.0f32, 50.5f32), (6.75, 24.0, 25.5), (-19.0, 36.5, 38.0), (-31.0, 11.5, 13.0), (18.5, -13.0, -11.5), (30.0, -49.0, -50.5), (-44.0, -25.5, -24.0), (43.5, 11.5, 13.0)].into_iter().enumerate() {
        laundry(k, v(x - 2.0, 3.2, (z0 + z1) * 0.5), v(x + 2.0, 3.3, (z0 + z1) * 0.5), i as u32 + 3);
    }
    for (i, (x0, x1, z)) in [(-13.0f32, -11.5f32, 30.0f32), (11.5, 13.0, -40.0), (-38.0, -36.5, 55.0), (36.5, 38.0, 5.0)].into_iter().enumerate() {
        laundry(k, v((x0 + x1) * 0.5, 3.4, z - 2.0), v((x0 + x1) * 0.5, 3.3, z + 2.0), i as u32 + 20);
    }
    // potted geraniums on the doorsteps of the main street
    for (i, z) in [56.0f32, 28.0, 16.0, -18.0, -45.0, -58.0].into_iter().enumerate() {
        let x = if i % 2 == 0 { -1.75 } else { 1.75 };
        pot_plant(k, v(x, 0.0, z), 0.9, [0.70, 0.40, 0.25], [0.25, 0.55, 0.25]);
    }
}

/// Wave 3 (G8, J20 #2): make the routes off the start street READABLE from the spawn (z 74, looking north
/// through the z 68 gate). Props only (the geometry already exists; M10 sits at 395/400 solids):
///  - the west street stair (10 steps, z 61 -> 57, up onto the 4 m roofs of block (5,10)): zellige risers
///    alternating blue / green, a blue sloped balustrade + black iron handrail, geranium pots, a red
///    parasol + chair on the roof terrace it lands on;
///  - the two side alleys at z 61.5..63 (west = blue-washed "Chefchaouen" passage, east = ochre): painted
///    walls for the first 5 m, a tiled lintel + brass lantern over each mouth, a terracotta paving band
///    across the street linking both mouths;
///  - a blue enamel street plaque "RUE SIAGHINE" (the medina's jewellers' street) on the gate band, white letters.
fn start_reads(k: &mut Kit) {
    let (x, z0) = (START_X, 61.0f32);
    for i in 0..10 {
        let col = if i % 2 == 0 { BLUE } else { TILES[0] };
        k.prop(Box, v(x, 0.4 * i as f32 + 0.2, z0 - 0.4 * i as f32 + 0.012), v(1.62, 0.4, 0.02), Vec3::ZERO, col, Plaster, "stair riser");
        // wave 4: terracotta treads so the flight reads as stripes (riser / tread) from the spawn, end-on
        k.prop(Box, v(x, 0.4 * (i + 1) as f32 + 0.012, z0 - 0.4 * i as f32 - 0.2), v(1.62, 0.02, 0.4), Vec3::ZERO, [0.78, 0.42, 0.26], Plaster, "stair tread");
    }
    let ang = std::f32::consts::FRAC_PI_4;
    let len = (32.0f32).sqrt();
    let bx = WALK_X1 + 0.06;
    k.prop(Box, v(bx, 2.0 + 0.45, z0 - 2.0), v(len, 0.9, 0.12), v(FRAC_PI_2, 0.0, ang), BLUE, Plaster, "stair balustrade");
    k.prop(Box, v(bx, 2.0 + 0.97, z0 - 2.0), v(len + 0.4, 0.06, 0.06), v(FRAC_PI_2, 0.0, ang), [0.08, 0.08, 0.09], Steel, "stair handrail");
    for i in [2usize, 6] {
        pot_plant(k, v(-1.85, 0.4 * (i + 1) as f32, z0 - 0.4 * i as f32 - 0.2), 0.6, [0.72, 0.38, 0.22], [0.75, 0.15, 0.25]);
    }
    // wave 4 (H9): the terrace walk the stair lands on — blue wrought-iron rail over the solid railings, zellige
    // edge strip, potted palms and a lantern; a painted TERRASSE board over the stair foot faces the spawn (Tangier
    // roof cafés sign their terraces in French), white on blue, 0.26 m letters (~13 m from the J2 camera).
    let wz = (WALK_Z0 + 57.0) * 0.5;
    let wl = 57.0 - WALK_Z0;
    k.prop(Box, v(WALK_X1 - 0.05, 4.98, wz), v(0.09, 0.06, wl), Vec3::ZERO, BLUE, Steel, "terrace rail");
    k.prop(Box, v((WALK_X1 - 2.0) * 0.5, 4.98, WALK_Z0 + 0.05), v(WALK_X1 + 2.0, 0.06, 0.09), Vec3::ZERO, BLUE, Steel, "terrace rail");
    k.prop(Box, v(WALK_X1 + 0.01, 3.85, wz), v(0.04, 0.3, wl), Vec3::ZERO, TILES[0], Plaster, "terrace zellige");
    for (i, zz) in [55.6f32, 52.0].into_iter().enumerate() {
        pot_plant(k, v(-1.75, 4.0, zz), 0.8, [0.72, 0.38, 0.22], if i == 0 { [0.25, 0.55, 0.25] } else { [0.75, 0.15, 0.25] });
    }
    k.prop(Box, v(WALK_X1 - 0.05, 5.35, WALK_Z0 + 0.6), v(0.25, 0.4, 0.25), Vec3::ZERO, [0.80, 0.60, 0.25], Steel, "terrace lantern");
    // board at 3.2-3.7 m: above the agent's head on the first steps, below the gate band's sight line from the spawn,
    // and clear of the lower and middle steps (they read as stripes through the arch)
    k.prop(Cylinder, v(WALK_X1 + 0.35, 1.85, 61.45), v(0.07, 3.7, 0.07), Vec3::ZERO, [0.10, 0.10, 0.11], Steel, "sign post");
    neon(k, "TERRASSE", v(START_X, 3.45, 61.5), 0.0, 0.26, [0.97, 0.97, 0.95], 0.0, false, Some([0.10, 0.28, 0.62]));
    // a zellige skirting climbing the wall beside the flight (x -2.0 face of block (5,10)): the stair's slope reads
    // on the wall even where the flight is seen end-on
    // (the wall only exists north of the side passage, z <= WIDE_ALLEY_Z: band over z 57..59.5, 0.25-0.75 m above the nosings)
    let sk = WIDE_ALLEY_Z - 57.0;
    k.prop(Box, v(-1.97, z0 - (57.0 + sk * 0.5) + 0.5, 57.0 + sk * 0.5), v(sk * std::f32::consts::SQRT_2 + 0.3, 0.5, 0.04), v(FRAC_PI_2, 0.0, ang), TILES[2], Plaster, "stair skirting");
    let t = v(-5.0, 4.0, 57.8);
    k.prop(Cylinder, t + Vec3::Y * 1.1, v(0.07, 2.2, 0.07), Vec3::ZERO, [0.9, 0.9, 0.88], Steel, "parasol");
    k.prop(Cone, t + Vec3::Y * 2.3, v(2.6, 0.55, 2.6), Vec3::ZERO, [0.85, 0.22, 0.18], Fabric, "parasol");
    k.prop(Box, t + v(1.0, 0.25, 0.4), v(0.5, 0.5, 0.5), Vec3::ZERO, [0.95, 0.95, 0.95], Rubber, "plastic chair");
    // side alleys (z 61.5..63): painted walls, tiled lintel + lantern at the mouth, paving band across the street
    for (sx, wall) in [(-1.0f32, [0.22f32, 0.45, 0.85]), (1.0, [0.88, 0.66, 0.30])] {
        // the whole 9.5 m passage + the wall facing its far end are washed, so it reads as a lane, not a door
        let zs = WIDE_ALLEY_Z;
        for zf in [zs + 0.03, 62.97] {
            k.prop(Box, v(sx * 6.75, 1.9, zf), v(9.5, 3.8, 0.04), Vec3::ZERO, wall, Plaster, "alley wash");
        }
        k.prop(Box, v(sx * 12.97, 1.9, (zs + 63.0) * 0.5), v(0.04, 3.8, 63.0 - zs), Vec3::ZERO, wall, Plaster, "alley wash");
        laundry(k, v(sx * 2.4, 3.3, zs), v(sx * 2.4, 3.2, 63.0), 31 + sx as u32);
        k.prop(Box, v(sx * 2.25, 2.6, zs - 0.25), v(0.25, 0.4, 0.25), Vec3::ZERO, [0.80, 0.60, 0.25], Steel, "alley lantern");
        k.prop(Cone, v(sx * 2.25, 2.9, zs - 0.25), v(0.3, 0.2, 0.3), Vec3::ZERO, [0.80, 0.60, 0.25], Steel, "alley lantern");
        // terracotta paving runs from the street centre into the passage
        let w = 63.0 - zs - 0.1;
        k.prop(Box, v(sx * 6.0, 0.012, (zs + 63.0) * 0.5), v(12.0, 0.02, w), Vec3::ZERO, [0.74, 0.40, 0.25], Plaster, "paving band");
    }
    // blue enamel street plaque on the south face of the z 68 gate band (faces the spawn), white letters
    neon(k, "RUE SIAGHINE", v(0.0, 3.25, 68.0 + 1.0), 0.0, 0.24, [0.97, 0.97, 0.95], 0.0, false, Some([0.10, 0.28, 0.62]));
    // painted blade sign projecting over the EAST passage mouth (faces the spawn) + the café's name over its door
    k.prop(Box, v(1.4, 3.48, 63.1), v(1.25, 0.04, 0.04), Vec3::ZERO, [0.10, 0.10, 0.10], Steel, "sign bracket");
    neon(k, "HAMMAM", v(1.4, 3.25, 63.1), 0.0, 0.22, [0.10, 0.28, 0.62], 0.0, false, Some([0.95, 0.92, 0.82]));
    neon(k, "CAFE", v(-25.35, 3.1, 31.0), FRAC_PI_2, 0.4, [0.95, 0.92, 0.82], 0.0, false, Some([0.10, 0.45, 0.38]));
}

/// Roofscape: satellite dish clusters, TV aerials, laundry, plastic chairs, terrace rugs.
fn rooftops(k: &mut Kit) {
    let mut n = 0u32;
    for cx in 0..12usize {
        for rz in 0..12usize {
            let Some(h) = roof_h(cx, rz) else { continue };
            if matches!((cx, rz), (3, 8) | (8, 3)) {
                continue;
            }
            n += 1;
            let r = hash(n * 13 + 1);
            let c = v(mid(cx), h, mid(rz));
            if r < 0.24 {
                let yaw = 0.6 + (hash(n * 3) - 0.5) * 0.6; // they all look at the same satellite (SSE)
                sat_dish(k, c + v((hash(n * 7) - 0.5) * 7.0, 0.0, (hash(n * 11) - 0.5) * 7.0), yaw, 0.9 + hash(n) * 0.5);
                if r < 0.09 {
                    sat_dish(k, c + v(3.0, 0.0, -3.5), yaw, 0.8);
                }
            } else if r < 0.32 {
                // TV aerial
                let p = c + v(-3.0, 0.0, 2.5);
                k.prop(Cylinder, p + Vec3::Y * 1.2, v(0.05, 2.4, 0.05), Vec3::ZERO, [0.5, 0.5, 0.52], Steel, "aerial");
                k.prop(Box, p + Vec3::Y * 2.2, v(1.4, 0.04, 0.04), v(0.4, 0.0, 0.0), [0.5, 0.5, 0.52], Steel, "aerial");
            } else if r < 0.38 {
                laundry(k, c + v(-3.5, 1.6, 1.0), c + v(3.5, 1.6, 1.0), n);
                k.prop(Cylinder, c + v(-3.5, 0.8, 1.0), v(0.06, 1.6, 0.06), Vec3::ZERO, [0.4, 0.4, 0.4], Steel, "laundry pole");
                k.prop(Cylinder, c + v(3.5, 0.8, 1.0), v(0.06, 1.6, 0.06), Vec3::ZERO, [0.4, 0.4, 0.4], Steel, "laundry pole");
            } else if r < 0.42 {
                let col = [[0.70, 0.20, 0.18], [0.20, 0.35, 0.65], [0.85, 0.65, 0.25]][n as usize % 3];
                k.prop(Box, c + v(1.0, 0.02, -1.0), v(2.4, 0.03, 1.6), v(hash(n * 2), 0.0, 0.0), col, Fabric, "rug");
                k.prop(Box, c + v(2.6, 0.25, -1.0), v(0.5, 0.5, 0.5), Vec3::ZERO, [0.95, 0.95, 0.95], Rubber, "plastic chair");
            }
        }
    }
}

/// Market square (4,8)/(4,9): goods on the stalls, spice cones, hanging carpets, a palm.
fn market(k: &mut Kit) {
    let (q0, _) = SPANS[4];
    for (i, z) in [27.0f32, 32.0, 40.0, 45.0].into_iter().enumerate() {
        for j in 0..3 {
            let p = v(q0 + 2.6 + j as f32 * 0.9, 0.98, z + 1.0);
            match i {
                0 => {
                    k.prop(Sphere, p, v(0.7, 0.18, 0.7), Vec3::ZERO, [0.95, 0.55, 0.12], Wood, "oranges");
                }
                1 => {
                    k.prop(Cone, p + Vec3::Y * 0.15, v(0.6, 0.45, 0.6), Vec3::ZERO, [[0.85, 0.35, 0.12], [0.90, 0.75, 0.15], [0.55, 0.25, 0.12]][j], Sand, "spice cone");
                }
                2 => {
                    k.prop(Cylinder, p + Vec3::Y * 0.12, v(0.45, 0.25, 0.45), Vec3::ZERO, [0.20, 0.45, 0.70], Plaster, "pottery");
                }
                _ => {
                    k.prop(Sphere, p, v(0.6, 0.2, 0.6), Vec3::ZERO, [0.35, 0.55, 0.20], Wood, "mint bunches");
                }
            }
        }
    }
    // carpets hanging on the square's walls
    for (i, z) in [30.0f32, 36.0, 43.0].into_iter().enumerate() {
        let col = [[0.70, 0.15, 0.15], [0.20, 0.30, 0.60], [0.80, 0.55, 0.20]][i];
        k.prop(Box, v(-24.05, 2.2, z), v(0.04, 2.6, 1.6), Vec3::ZERO, col, Fabric, "carpet");
        k.prop(Box, v(-24.08, 2.2, z), v(0.03, 1.8, 0.9), Vec3::ZERO, [0.95, 0.85, 0.55], Fabric, "carpet");
    }
    k.palm(-18.5, 37.0, 9.0, 0.8);
    // café terrace (cafe roof): mint tea tables
    for (x, z) in [(-33.0f32, 28.0f32), (-28.0, 33.0)] {
        k.prop(Cylinder, v(x, 4.0 + 0.7, z), v(0.8, 0.05, 0.8), Vec3::ZERO, [0.25, 0.45, 0.40], Steel, "tea table");
        k.prop(Cylinder, v(x, 4.0 + 0.35, z), v(0.08, 0.7, 0.08), Vec3::ZERO, [0.25, 0.45, 0.40], Steel, "tea table");
        k.prop(Sphere, v(x, 4.0 + 0.82, z), v(0.2, 0.18, 0.2), Vec3::ZERO, [0.85, 0.80, 0.70], Steel, "teapot");
    }
}

/// The minaret: square whitewashed shaft (solid) with green tile bands, blind arches,
/// crenellations, the lantern, dome and the three-ball finial (jamour).
fn minaret(k: &mut Kit, c: Vec3) {
    let s = 4.0;
    let n0 = k.l.props.len();
    for (y, hgt) in [(7.0f32, 0.5f32), (14.0, 0.5), (21.0, 0.9)] {
        k.prop(Box, c + Vec3::Y * y, v(s + 0.1, hgt, s + 0.1), Vec3::ZERO, [0.10, 0.50, 0.40], Plaster, "tile band");
    }
    for (dx, dz, yaw) in [(0.0f32, 1.0f32, 0.0f32), (0.0, -1.0, PI), (1.0, 0.0, FRAC_PI_2), (-1.0, 0.0, -FRAC_PI_2)] {
        let f = c + v(dx, 0.0, dz) * (s * 0.5 + 0.03);
        arch_door(k, f + Vec3::Y * 16.0, yaw, 1.2, 3.0, [0.12, 0.20, 0.30], [0.10, 0.50, 0.40]);
        for m in [-1.4f32, 0.0, 1.4] {
            let r = frame(yaw).1;
            k.prop(Box, c + Vec3::Y * 22.35 + v(dx, 0.0, dz) * (s * 0.5 - 0.2) + r * m, v(0.6, 0.7, 0.4), v(yaw, 0.0, 0.0), [0.93, 0.90, 0.82], Plaster, "merlon");
        }
    }
    k.prop(Box, c + Vec3::Y * 24.0, v(2.0, 3.2, 2.0), Vec3::ZERO, [0.93, 0.90, 0.82], Plaster, "lantern");
    k.prop(Box, c + Vec3::Y * 24.6, v(2.1, 0.4, 2.1), Vec3::ZERO, [0.10, 0.50, 0.40], Plaster, "tile band");
    k.prop(Sphere, c + Vec3::Y * 25.9, v(1.6, 1.2, 1.6), Vec3::ZERO, [0.10, 0.50, 0.40], Plaster, "dome");
    for (i, r) in [0.5f32, 0.38, 0.26].into_iter().enumerate() {
        k.prop(Sphere, c + Vec3::Y * (26.8 + i as f32 * 0.6), Vec3::splat(r), Vec3::ZERO, [0.90, 0.72, 0.25], Steel, "jamour");
    }
    k.prop(Cylinder, c + Vec3::Y * 27.4, v(0.06, 2.6, 0.06), Vec3::ZERO, [0.90, 0.72, 0.25], Steel, "jamour");
    for p in &mut k.l.props[n0..] {
        p.tag = format!("{} minaret landmark", p.tag);
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    use crate::def::PropKind;
    // D1: the tower of block (4,3) (roof 9.5) made reachable from the west-roof route block (5,3) (roof 6.5): a flight
    // over the alley onto it, then a belvedere (14.0) with a kiosk on the tower roof.
    let lime = [0.95, 0.94, 0.90];
    // (the flight overhangs the 1.5 m alley and lands on the tower roof edge; it keeps 0.65 m off the x -9.25 route leg)
    kd::flight(k, v(-9.9, 6.5, -31.0), Dir::W, 1.2, 3.0, Plaster, [0.90, 0.86, 0.78], BLUE, "d1 medina tower");
    kd::flight(k, v(-14.0, 9.5, -31.0), Dir::W, 1.2, 4.5, Plaster, [0.90, 0.86, 0.78], BLUE, "d1 medina belvedere");
    kd::terrace(k, -22.8, -33.0, -18.8, -29.0, 9.5, 14.0, Plaster, lime, BLUE, "belvedere");
    for (a, b) in [(v(-22.7, 14.0, -32.9), v(-18.9, 14.0, -32.9)), (v(-22.7, 14.0, -29.1), v(-18.9, 14.0, -29.1)), (v(-22.7, 14.0, -32.9), v(-22.7, 14.0, -29.1))] {
        kd::rail_props(k, a, b, CEDAR);
    }
    for (x, z) in [(-22.4f32, -32.6f32), (-19.2, -32.6), (-22.4, -29.4), (-19.2, -29.4)] {
        k.prop(Cylinder, v(x, 15.2, z), v(0.18, 2.4, 0.18), Vec3::ZERO, CEDAR, Wood, "kiosk post landmark");
    }
    k.prop(Sphere, v(-20.8, 16.5, -31.0), v(4.4, 1.6, 4.4), Vec3::ZERO, TILES[0], Plaster, "kiosk dome landmark");
    k.prop(Cylinder, v(-20.8, 17.5, -31.0), v(0.12, 0.8, 0.12), Vec3::ZERO, [0.85, 0.70, 0.25], Steel, "kiosk finial");
    k.l.altitude_hint = 14.0;
    kd::biome_layers(k, kd::Biome::Desert, 981, 16, 24);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Desert, crate::def::Weather::Clear, 391);
    kd::phys(k, PropKind::ExplosiveBarrel, v(76.0, 0.0, -58.0), 1.70, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-42.0, 0.0, 76.0), 2.70, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-62.0, 0.0, 76.0), 1.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-70.0, 0.0, 0.0), 0.60, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(70.0, 0.0, 0.0), 2.50, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(76.0, 0.0, -42.0), 0.30, "w5 explosivebarrel");
}
