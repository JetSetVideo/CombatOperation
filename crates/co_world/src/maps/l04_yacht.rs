//! Mission 4 — 1968, Monaco: yacht in the harbour, summer night, clear.
//! South quay (start) with the casino and a café; west quay with the harbour
//! office and lighthouse; east quay leads to the pontoon and gangway onto the
//! yacht (hull deck 3 m, cabin + stateroom, sundeck 6 m, bridge). End at the
//! north end of the east quay.
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const WHITE: [f32; 3] = [0.96, 0.96, 0.94];
const QUAY: [f32; 3] = [0.72, 0.70, 0.66];
const SODIUM: [f32; 3] = [1.0, 0.75, 0.40];
const NEON: [f32; 3] = [1.0, 0.30, 0.65];

pub fn build() -> Kit {
    let mut k = Kit::new(4, "Port Hercule", 60.0, 90.0, 30.0);
    k.ground(Concrete, srgb(0.30, 0.32, 0.36));
    let q = 1.5;

    // --- quays + basin
    k.cbx(v(-60.0, 0.0, 40.0), v(60.0, q, 90.0), Concrete, QUAY, "quay");
    k.cbx(v(-60.0, 0.0, -90.0), v(-40.0, q, 40.0), Concrete, QUAY, "quay");
    k.cbx(v(40.0, 0.0, -90.0), v(60.0, q, 40.0), Concrete, QUAY, "quay");
    k.water(-40.0, -90.0, 40.0, 40.0, 0.8);
    // bollards along the quay edges (low cover)
    for z in [30.0, 0.0, -30.0, -60.0] {
        k.cbx(v(40.3, q, z), v(40.8, q + 0.6, z + 0.5), Steel, [0.15, 0.15, 0.18], "bollard");
        k.cbx(v(-40.8, q, z), v(-40.3, q + 0.6, z + 0.5), Steel, [0.15, 0.15, 0.18], "bollard");
    }

    // --- town front: casino (2 floors + roof) + café
    let casino = k.house(&House { x0: -30.0, z0: 70.0, x1: 0.0, z1: 86.0, y0: q, floors: 2, floor_h: 3.6, wall: Plaster, color: Some([0.95, 0.88, 0.70]), doors: vec![(Side::N, 0.5)], windows: 3, roof_access: true, tag: "casino", ..Default::default() });
    k.house(&House { x0: 15.0, z0: 74.0, x1: 30.0, z1: 86.0, y0: q, doors: vec![(Side::N, 0.5)], stairs: false, parapet: false, wall: Plaster, color: Some([0.85, 0.55, 0.45]), windows: 2, tag: "cafe", ..Default::default() });
    k.door_leaf(v(-15.0, q, 70.15), true);
    k.car(-40.0, q, 55.0, true, [0.85, 0.10, 0.15]);
    k.car(30.0, q, 52.0, true, [0.95, 0.80, 0.10]);
    k.car(10.0, q, 55.0, false, [0.10, 0.50, 0.85]);

    // --- west quay: harbour office (2 floors) + lighthouse
    k.house(&House { x0: -58.0, z0: -20.0, x1: -46.0, z1: -8.0, y0: q, floors: 2, doors: vec![(Side::E, 0.5)], windows: 1, roof_access: true, wall: Brick, color: Some([0.75, 0.55, 0.40]), tag: "office", ..Default::default() });
    k.cbx(v(-52.0, q, -86.0), v(-48.0, 18.0, -82.0), Concrete, WHITE, "lighthouse");

    // --- yacht: hull deck at 3 m, gangway from the pontoon
    let d = 3.0;
    k.cbx(v(-8.0, 0.0, -70.0), v(10.0, d, -10.0), SheetMetal, WHITE, "hull");
    k.cbx(v(12.0, 0.0, -42.0), v(40.0, 1.2, -38.0), Wood, [0.55, 0.40, 0.25], "pontoon");
    k.steps(v(12.0, 1.2, -40.0), Dir::W, 2.0, d - 1.2, STEP_RISE, STEP_RUN, Wood, "gangway");
    k.railing(-7.9, -70.0, -7.9, -10.0, d, Steel);
    k.railing(9.9, -70.0, 9.9, -42.0, d, Steel);
    k.railing(9.9, -38.0, 9.9, -10.0, d, Steel);
    k.railing(-8.0, -10.1, 10.0, -10.1, d, Steel);
    k.railing(-8.0, -69.9, 10.0, -69.9, d, Steel);
    let cabin = k.house(&House {
        x0: -5.0,
        z0: -50.0,
        x1: 7.0,
        z1: -30.0,
        y0: d,
        floors: 1,
        floor_h: 3.0,
        wall: Wood,
        slab: Wood,
        color: Some(WHITE),
        doors: vec![(Side::S, 0.5), (Side::N, 0.5)],
        windows: 2,
        roof_access: true,
        tag: "cabin",
        ..Default::default()
    });
    let sun = cabin.floor_y[1];
    k.house(&House { x0: -3.0, z0: -50.0, x1: 5.0, z1: -45.0, y0: sun, floor_h: 2.6, doors: vec![(Side::S, 0.5)], stairs: false, parapet: false, wall: Wood, slab: Wood, color: Some(WHITE), tag: "bridge", ..Default::default() });
    k.door_leaf(v(1.0, d, -30.15), true);
    k.curtain(v(4.0, d + 1.4, -49.4), true, 2.0);
    k.curtain(v(-1.0, d + 1.4, -30.6), true, 2.0);
    k.cbx(v(-4.0, d, -24.0), v(-1.0, d + 0.5, -20.0), Fabric, [0.95, 0.30, 0.35], "deck chair");
    k.cbx(v(3.0, d, -24.0), v(6.0, d + 0.5, -20.0), Fabric, [0.95, 0.30, 0.35], "deck chair");
    k.cbx(v(-2.0, d, -64.0), v(4.0, d + 1.0, -60.0), Steel, [0.30, 0.30, 0.32], "winch");
    k.inter(InteractiveKind::Safe, v(5.6, d + 0.5, -49.2), v(0.8, 1.0, 0.6), Steel, vec![]);
    k.inter(InteractiveKind::Vehicle, v(-11.0, 0.8, -60.0), v(2.0, 1.0, 5.0), Wood, vec![]); // tender
    k.inter(InteractiveKind::Vehicle, v(-45.0, 0.8, -45.0), v(2.4, 1.2, 7.0), Wood, vec![]); // speedboat (moored, west)
    for (x, z) in [(-6.0, -12.0), (-6.0, -13.0)] {
        k.inter(InteractiveKind::GasCanister, v(x, d + 0.3, z), v(0.3, 0.6, 0.3), SheetMetal, vec![]);
    }

    // --- lights: quay lamps, yacht string lights, casino neon, lighthouse beam
    let mut yacht = vec![];
    yacht.push(k.lamp(v(1.0, d + 3.0, -18.0), [1.0, 0.85, 0.60], 90_000.0, 14.0, None, true, false));
    yacht.push(k.lamp(v(1.0, d + 2.6, -40.0), [1.0, 0.85, 0.60], 50_000.0, 10.0, None, false, false));
    yacht.push(k.lamp(v(1.0, d + 2.0, -62.0), [1.0, 0.85, 0.60], 70_000.0, 12.0, None, false, false));
    k.circuit(v(55.0, q, 0.0), v(6.8, d + 1.4, -36.0), &yacht, Some(v(1.0, sun + 2.4, -45.2)));
    for (i, (x, z)) in [(42.0, 20.0), (42.0, -10.0), (42.0, -40.0), (42.0, -70.0), (-20.0, 45.0), (20.0, 45.0), (-42.0, 0.0)].into_iter().enumerate() {
        k.cbx(v(x - 0.1, q, z - 0.1), v(x + 0.1, q + 4.0, z + 0.1), Steel, [0.10, 0.10, 0.12], "lamp post");
        k.lamp(v(x, q + 4.2, z), SODIUM, 110_000.0, 18.0, None, i == 2, false);
    }
    k.lamp(v(-15.0, q + 4.0, 69.0), NEON, 80_000.0, 14.0, None, false, false);
    k.lamp(v(-15.0, casino.floor_y[1] + 2.6, 78.0), [1.0, 0.85, 0.6], 50_000.0, 12.0, None, false, false);
    k.lamp(v(-50.0, 19.0, -84.0), [1.0, 0.95, 0.8], 600_000.0, 70.0, Some(v(0.8, -0.25, 0.5).normalize()), false, true);
    for (x, z) in [(45.0, -36.0), (46.0, -35.0), (52.0, 20.0)] {
        k.barrel(x, q, z);
    }

    // --- spawn, end, objectives
    k.spawn(v(0.0, q, 62.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(50.0, q, -84.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(25.0, 1.2, -40.0), "pontoon boarding", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(5.0, d, -47.0), "stateroom safe", false, 250);
    k.objective(3, ObjectiveKind::Eliminate, v(0.0, d, -18.0), "officer on the aft deck", true, 150);
    k.objective(4, ObjectiveKind::StayUndetected, v(50.0, q, -84.0), "stay undetected", true, 200);

    // --- bots
    k.bot(v(0.0, q, 50.0), PI, "guard", 1, &[v(-25.0, q, 50.0), v(25.0, q, 50.0)]);
    k.bot(v(-15.0, q, 66.0), PI, "guard", 0, &[]);
    k.bot(v(50.0, q, 10.0), PI, "guard", 1, &[v(50.0, q, 30.0), v(50.0, q, -30.0)]);
    k.bot(v(30.0, 1.2, -40.0), -PI * 0.5, "guard", 1, &[v(36.0, 1.2, -40.0), v(16.0, 1.2, -40.0)]);
    k.bot(v(0.0, d, -18.0), PI, "officer", 0, &[]);
    k.bot(v(4.0, d, -22.0), PI, "guard", 1, &[v(4.0, d, -26.0), v(-5.0, d, -14.0)]);
    k.bot(v(2.0, d, -40.0), PI, "guard", 1, &[v(2.0, d, -34.0), v(2.0, d, -46.0)]);
    k.bot(v(0.0, sun, -38.0), PI, "sniper", 4, &[]);
    k.bot(v(-5.0, d, -56.0), PI, "guard", 1, &[v(-5.0, d, -67.0), v(7.0, d, -67.0), v(7.0, d, -56.0)]);
    k.bot(v(-43.0, q, 0.0), PI, "guard", 2, &[v(-43.0, q, 20.0), v(-43.0, q, -40.0)]);
    k.bot(v(50.0, q, -70.0), PI, "guard", 2, &[v(46.0, q, -75.0), v(56.0, q, -60.0)]);
    k.bot(v(30.0, q, 62.0), PI, "dog", 0, &[v(30.0, q, 62.0), v(-30.0, q, 62.0)]);
    k
}
