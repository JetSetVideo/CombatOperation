//! Mission 10 — 2010, Tangier: medina rooftops, spring day, clear.
//! A 12 x 12 grid of house blocks with 1.5 m alleys (jumpable gaps between
//! roofs), a 4 m main street (N-S) and a 4 m cross street (E-W). South roofs sit
//! at ~4 m, north roofs at ~6.5 m; ladders + plank bridges cross the cross street.
//! Tall towers (+3 m) break the sightlines. Real interiors: the café on the
//! market square and the 2-floor safe house with the hard drive. End: the north
//! rooftop terrace.
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const LIME: [[f32; 3]; 4] = [[0.92, 0.90, 0.84], [0.86, 0.82, 0.74], [0.80, 0.84, 0.86], [0.88, 0.80, 0.70]];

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

pub fn build() -> Kit {
    let mut k = Kit::new(10, "Tangier Medina", 80.0, 80.0, 30.0);
    k.ground(Dirt, srgb(0.78, 0.72, 0.62));

    // --- blocks (cafe at (3,8) and the safe house at (8,3) get real interiors)
    for (cx, &(x0, x1)) in SPANS.iter().enumerate() {
        for (rz, &(z0, z1)) in SPANS.iter().enumerate() {
            if matches!((cx, rz), (3, 8) | (8, 3)) {
                continue;
            }
            if let Some(h) = roof_h(cx, rz) {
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
    k.steps(v(-1.4, 0.0, (b0 + b1) * 0.5 + 5.0), Dir::N, 1.2, 4.0, STEP_RISE, STEP_RUN, Plaster, "stairs");
    let (e0, e1) = SPANS[7];
    k.steps(v(1.4, 0.0, (e0 + e1) * 0.5 + 5.0), Dir::N, 1.2, 4.0, STEP_RISE, STEP_RUN, Plaster, "stairs");
    for cx in [5usize, 9] {
        let (x0, x1) = SPANS[cx];
        let x = (x0 + x1) * 0.5;
        k.ladder(v(x, 4.0, 2.0 + 5.0 * 0.4), Dir::N, 2.5);
        k.cbx(v(x - 1.0, 6.2, -2.0), v(x + 1.0, 6.5, 2.0), Wood, [0.50, 0.36, 0.22], "plank bridge");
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
            let c = v((SPANS[cx].0 + SPANS[cx].1) * 0.5 + dx, h, (SPANS[rz].0 + SPANS[rz].1) * 0.5 + dz);
            k.cbx(c - v(0.8, 0.0, 0.8), c + v(0.8, 1.6, 0.8), SheetMetal, [0.85, 0.85, 0.82], "water tank");
            k.cbx(c + v(2.0, 0.0, 0.0), c + v(2.15, 1.1, 0.9), SheetMetal, [0.60, 0.60, 0.62], "satellite dish");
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

    // --- lights (day): cafe + alley lanterns on a rooftop generator, alarm at the safe house
    let mut lamps = vec![];
    lamps.push(k.lamp(v(-31.0, 3.4, 31.0), [1.0, 0.85, 0.6], 40_000.0, 10.0, None, true, false));
    lamps.push(k.lamp(v(0.0, 3.5, 30.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    lamps.push(k.lamp(v(0.0, 3.5, -20.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    lamps.push(k.lamp(v(31.0, safe.floor_y[1] + 2.6, -31.0), [1.0, 0.85, 0.6], 30_000.0, 10.0, None, false, false));
    let gen_roof = roof_h(6, 6).unwrap();
    k.circuit(v(7.0, gen_roof, 7.0), v(sx1 - 0.4, 1.4, -30.0), &lamps, Some(v(31.0, safe.floor_y[2] - 0.6, sz1 + 0.05)));

    // --- spawn, end, objectives
    let rc = |cx: usize, rz: usize| v((SPANS[cx].0 + SPANS[cx].1) * 0.5, roof_h(cx, rz).unwrap_or(0.0), (SPANS[rz].0 + SPANS[rz].1) * 0.5);
    k.spawn(v(0.0, 0.0, 74.0), 0.0, v(1.8, 1.0, 4.0));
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
    k.bot(v(0.0, 0.0, 50.0), PI, "guard", 1, &[v(0.0, 0.0, 60.0), v(0.0, 0.0, 6.0)]);
    k.bot(v(-30.0, 0.0, 0.0), PI, "guard", 2, &[v(-60.0, 0.0, 0.0), v(30.0, 0.0, 0.0)]);
    k.bot(v(-16.0, 0.0, 27.0), PI, "civilian", 0, &[v(-16.0, 0.0, 27.0), v(-16.0, 0.0, 47.0)]);
    k.bot(v(31.0, 0.0, -31.0), PI, "guard", 1, &[]);
    k
}
