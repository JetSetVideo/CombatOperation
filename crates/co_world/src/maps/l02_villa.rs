//! Mission 2 — 1959, Cap Ferrat (France): Riviera villa, summer dusk, clear.
//! South: coastal road + garden wall (start). Terrace A (+1.5 m): gardens,
//! hedges, cypresses, pool + pool house. Terrace B (+3 m): the villa (2 floors +
//! roof terrace). North: cliff stair down to the jetty and the speedboat (end).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const CREAM: [f32; 3] = [0.95, 0.90, 0.78];
const STONE: [f32; 3] = [0.85, 0.80, 0.68];
const HEDGE: [f32; 3] = [0.25, 0.45, 0.22];
const CYPRESS: [f32; 3] = [0.15, 0.32, 0.20];
const LANTERN: [f32; 3] = [1.0, 0.80, 0.50];

pub fn build() -> Kit {
    let mut k = Kit::new(2, "Villa Les Mouettes", 70.0, 80.0, 30.0);
    k.ground(Dirt, srgb(0.78, 0.72, 0.58));
    let (a, b) = (1.5, 3.0); // terrace heights

    // --- road + garden wall
    k.car(-20.0, 0.0, 70.0, true, [0.75, 0.15, 0.12]);
    k.car(25.0, 0.0, 72.0, true, [0.20, 0.35, 0.55]);
    k.wall(-70.0, 58.5, 70.0, 58.5, 0.0, 2.2, 0.4, Plaster, Some(srgb(CREAM[0], CREAM[1], CREAM[2])), &[wide_door(70.0, 3.0), door(20.0)]);
    k.door_leaf(v(-50.0, 0.0, 58.5), true);

    // --- terrace A with the pool basin, terrace B under the villa
    k.slab_hole([-70.0, -20.0, 70.0, 55.0], [-30.0, 0.0, -10.0, 10.0], a, a, Concrete, Some(srgb(STONE[0], STONE[1], STONE[2])), "terrace");
    k.water(-30.0, 0.0, -10.0, 10.0, 1.2);
    k.cbx(v(-70.0, 0.0, -55.0), v(70.0, b, -20.0), Concrete, STONE, "terrace");
    k.steps(v(0.0, 0.0, 55.0 + 4.0 * STEP_RUN), Dir::N, 3.0, a, STEP_RISE, STEP_RUN, Concrete, "stairs");
    k.steps(v(-50.0, 0.0, 55.0 + 4.0 * STEP_RUN), Dir::N, 1.5, a, STEP_RISE, STEP_RUN, Concrete, "stairs");
    k.steps(v(0.0, a, -20.0 + 4.0 * STEP_RUN), Dir::N, 3.0, b - a, STEP_RISE, STEP_RUN, Concrete, "stairs");
    k.steps(v(45.0, a, -20.0 + 4.0 * STEP_RUN), Dir::N, 2.0, b - a, STEP_RISE, STEP_RUN, Concrete, "stairs");
    // balustrade on terrace B (gaps at the stairs)
    k.railing(-70.0, -20.1, -2.0, -20.1, b, Plaster);
    k.railing(2.0, -20.1, 43.5, -20.1, b, Plaster);
    k.railing(46.5, -20.1, 70.0, -20.1, b, Plaster);

    // --- villa: 2 floors + roof terrace
    let villa = k.house(&House {
        x0: -20.0,
        z0: -50.0,
        x1: 20.0,
        z1: -30.0,
        y0: b,
        floors: 2,
        floor_h: 3.4,
        wall: Plaster,
        color: Some(CREAM),
        doors: vec![(Side::S, 0.3), (Side::S, 0.7), (Side::N, 0.5)],
        windows: 2,
        roof_access: true,
        tag: "villa",
        ..Default::default()
    });
    let f1 = villa.floor_y[1];
    let roof = villa.floor_y[2];
    k.door_leaf(v(-8.0, b, -30.15), true);
    k.door_leaf(v(8.0, b, -30.15), true);
    k.door_leaf(v(0.0, b, -49.85), true);
    k.curtain(v(-10.0, b + 1.4, -30.6), true, 2.4);
    k.curtain(v(10.0, f1 + 1.4, -30.6), true, 2.4);
    k.curtain(v(-10.0, f1 + 1.4, -49.4), true, 2.4);
    // interior cover: sofa + bed + study desk
    k.cbx(v(-4.0, b, -42.0), v(2.0, b + 0.8, -41.0), Fabric, [0.70, 0.25, 0.25], "sofa");
    k.cbx(v(6.0, f1, -48.0), v(10.0, f1 + 0.6, -45.5), Fabric, [0.90, 0.85, 0.80], "bed");
    k.cbx(v(-14.0, b, -47.0), v(-10.0, b + 0.8, -46.0), Wood, [0.45, 0.28, 0.16], "desk");
    k.inter(InteractiveKind::Safe, v(14.0, f1 + 0.5, -49.2), v(0.8, 1.0, 0.6), Steel, vec![]);
    k.inter(InteractiveKind::Document, v(-12.0, b + 0.85, -46.5), v(0.4, 0.05, 0.3), Fabric, vec![]);

    // --- pool house (generator) + garden
    k.house(&House { x0: 25.0, z0: 0.0, x1: 33.0, z1: 8.0, y0: a, doors: vec![(Side::W, 0.5)], stairs: false, parapet: false, wall: Plaster, color: Some(CREAM), tag: "pool house", ..Default::default() });
    for (x0, x1, z) in [(-60.0, -35.0, 35.0), (-25.0, -4.0, 35.0), (4.0, 30.0, 35.0), (38.0, 60.0, 35.0), (-60.0, -36.0, 18.0), (8.0, 20.0, 18.0), (36.0, 60.0, 18.0)] {
        k.cbx(v(x0, a, z), v(x1, a + 0.9, z + 0.8), Fabric, HEDGE, "hedge");
    }
    for z in [50.0, 30.0, 10.0, -10.0] {
        k.tree(-62.0, z, 9.0, 1.4, CYPRESS);
        k.tree(62.0, z, 9.0, 1.4, CYPRESS);
    }
    k.tree(-40.0, -40.0, 8.0, 3.0, [0.30, 0.42, 0.22]); // umbrella pine
    k.tree(40.0, -40.0, 8.0, 3.0, [0.30, 0.42, 0.22]);
    // loungers by the pool (low cover)
    for x in [-28.0, -22.0, -16.0] {
        k.cbx(v(x, a, 12.0), v(x + 0.8, a + 0.4, 14.0), Wood, [0.95, 0.95, 0.90], "lounger");
    }

    // --- cliff stair, beach strip, jetty, sea
    k.steps(v(35.0, 0.0, -55.0 - 8.0 * STEP_RUN), Dir::S, 2.0, b, STEP_RISE, STEP_RUN, Concrete, "stairs");
    k.cbx(v(33.0, 0.0, -78.0), v(37.0, 0.6, -58.2), Wood, [0.55, 0.38, 0.22], "jetty");
    k.water(-70.0, -80.0, 32.9, -58.2, 0.4);
    k.water(37.1, -80.0, 70.0, -58.2, 0.4);
    k.water(32.9, -80.0, 37.1, -78.0, 0.4);
    k.inter(InteractiveKind::Vehicle, v(40.0, 0.6, -72.0), v(2.2, 1.2, 6.0), Wood, vec![]); // speedboat

    // --- lights (dusk: lanterns on), power circuit, alarm, barrels
    let mut lamps = vec![];
    for (i, p) in [v(0.0, a + 2.5, 40.0), v(-20.0, a + 2.5, 20.0), v(20.0, a + 2.5, 0.0), v(0.0, b + 2.5, -22.0), v(-6.0, b + 2.6, -40.0), v(8.0, f1 + 2.6, -40.0)].into_iter().enumerate() {
        lamps.push(k.lamp(p, LANTERN, 70_000.0, 14.0, None, i == 3, false));
    }
    k.circuit(v(29.0, a, 4.0), v(19.6, b + 1.4, -36.0), &lamps, Some(v(0.0, b + 3.0, -29.7)));
    k.lamp(v(35.0, 3.0, -76.0), LANTERN, 60_000.0, 12.0, None, false, false);
    k.lamp(v(0.0, 2.8, 60.0), LANTERN, 60_000.0, 12.0, None, false, false);
    k.barrel(34.0, a, 2.0);
    k.barrel(34.0, a, 3.0);
    k.barrel(-10.0, 0.0, 64.0);
    k.inter(InteractiveKind::GasCanister, v(26.0, a + 0.3, 9.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);

    // --- spawn, end, objectives (MISSIONS-5 ids)
    k.spawn(v(0.0, 0.0, 74.0), 0.0, v(5.0, 1.0, 4.0));
    k.end(v(35.0, 0.6, -74.0), v(2.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(0.0, roof, -40.0), "roof terrace", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(14.0, f1, -48.0), "necklace in the bedroom safe", false, 250);
    k.objective(3, ObjectiveKind::Retrieve, v(-12.0, b, -45.0), "study ledger", true, 100);
    k.objective(4, ObjectiveKind::StayUndetected, v(35.0, 0.6, -74.0), "stay undetected", true, 200);

    // --- bots
    k.bot(v(0.0, 0.0, 62.0), PI, "guard", 1, &[v(-8.0, 0.0, 62.0), v(8.0, 0.0, 62.0)]);
    k.bot(v(0.0, a, 28.0), PI, "guard", 1, &[v(-40.0, a, 28.0), v(40.0, a, 28.0)]);
    k.bot(v(-20.0, a, 15.0), PI, "guard", 1, &[v(-35.0, a, 15.0), v(-5.0, a, -5.0)]);
    k.bot(v(0.0, b, -24.0), PI, "guard", 2, &[v(-10.0, b, -24.0), v(10.0, b, -24.0)]);
    k.bot(v(0.0, b, -36.0), PI, "guard", 1, &[v(-6.0, b, -36.0), v(14.0, b, -46.0)]);
    k.bot(v(10.0, f1, -36.0), PI, "guard", 1, &[v(10.0, f1, -36.0), v(-6.0, f1, -46.0)]);
    k.bot(v(0.0, roof, -48.0), PI, "sniper", 4, &[v(-12.0, roof, -48.0), v(15.0, roof, -34.0)]);
    k.bot(v(35.0, 0.6, -66.0), 0.0, "guard", 2, &[v(35.0, 0.6, -62.0), v(35.0, 0.6, -76.0)]);
    k.bot(v(34.0, a, 40.0), PI, "dog", 0, &[v(34.0, a, 40.0), v(34.0, a, -5.0)]);
    k.bot(v(-8.0, b, -42.5), 0.0, "civilian", 0, &[]);
    k
}
