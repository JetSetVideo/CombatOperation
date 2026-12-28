//! Mission 6 — 1977, Marseille: docks, autumn day, overcast.
//! South gate (start) -> container stacks (climbable rows, 2 high) -> warehouse
//! 14 with a mezzanine floor, warehouse 12, a 3-floor shipping office. East:
//! quay edge, gantry crane (machinery deck 10 m by ladder) and a moored freighter
//! (deck 6 m, gangway). North: the fence gate (end).
//! Wave 2 (SETS-B): dressed as La Joliette, Oct 1977 — a portal crane with A-frame, ties and a
//! slung load, ribbed containers (the dossier: "containers are changing the docks"), Peugeot 504s
//! and a Renault Estafette, pointus and a trawler on the quay, bollards, a freighter with bow,
//! funnel and derricks; on the skyline La Major's striped domes (next to the Joliette basin) and
//! Notre-Dame-de-la-Garde on its hill with the gilded Virgin.
use super::kit::*;
use crate::grown::boats::Boat;
use super::kit_b::{self as kb, Q};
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
    k.house(&House { x0: -75.0, z0: -50.0, x1: -50.0, z1: -20.0, floor_h: 7.0, wall: Brick, color: Some([0.55, 0.38, 0.28]), doors: vec![(Side::E, 0.5)], windows: 0, stairs: false, parapet: false, tag: "warehouse 12", ..Default::default() });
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
            kb::container_dress(&mut k, x, 0.0, z, c, i as u32);
            if i % 3 == 0 {
                k.cbx(v(x, 2.6, z), v(x + 6.0, 5.2, z + 2.6), SheetMetal, cols[(i + 1) % 4], "container");
                kb::container_dress(&mut k, x, 2.6, z, cols[(i + 1) % 4], i as u32 + 1);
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
    // Peugeot 504 saloons (body solid + Vehicle interactive hidden inside it)
    for (x, z, ax, col) in [(-50.0f32, 60.0f32, true, [0.86, 0.84, 0.76]), (0.0, 30.0, false, [0.16, 0.20, 0.34])] {
        kb::saloon(&mut k, x, z, ax, 4.49, 1.69, 1.0, 0.48, col, true, "peugeot 504");
        let s = if ax { v(4.49, 1.5, 1.69) } else { v(1.69, 1.5, 4.49) };
        k.inter(InteractiveKind::Vehicle, v(x, 0.75, z), s, SheetMetal, vec![]);
    }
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
    k.bot(v(-64.0, 0.0, 0.0), PI, "guard", 0, &[v(-64.0, 0.0, -10.0), v(-64.0, 0.0, 50.0)]);
    dress(&mut k);
    wave5(&mut k);
    k
}

/// SETS-B wave 2 set dressing (props; solids only for the van + car mid-cover).
fn dress(k: &mut Kit) {
    let lm = k.l.props.len();
    // --- portal crane: crane rails, bogies, X-braces above the portal, A-frame, ties, cab, load
    for x in [40.0f32, 48.0] {
        kb::pbb(k, v(x - 0.08, 0.0, -78.0), v(x + 0.08, 0.08, 22.0), [0.25, 0.24, 0.22], Steel, "crane rail");
    }
    for (x, z) in [(40.0f32, -60.0f32), (48.0, -60.0), (40.0, -50.0), (48.0, -50.0)] {
        kb::pb(k, v(x, 0.5, z), v(1.0, 0.9, 2.4), [0.20, 0.20, 0.20], Steel, "crane bogie");
        for dz in [-0.8f32, 0.8] {
            kb::disc(k, v(x, 0.35, z + dz), 0.35, 1.1, true, kb::STEEL_D, "crane wheel");
        }
        kb::pb(k, v(x, 1.4, z), v(0.86, 0.5, 0.86), [0.95, 0.80, 0.10], Steel, "hazard collar");
    }
    for (a, b) in [((40.0f32, -60.0f32), (40.0f32, -50.0f32)), ((48.0, -60.0), (48.0, -50.0)), ((40.0, -60.0), (48.0, -60.0)), ((40.0, -50.0), (48.0, -50.0))] {
        kb::beam(k, v(a.0, 10.4, a.1), v(b.0, 16.0, b.1), 0.25, ORANGE, Steel, "crane brace");
        kb::beam(k, v(b.0, 10.4, b.1), v(a.0, 16.0, a.1), 0.25, ORANGE, Steel, "crane brace");
        kb::beam(k, v(a.0, 6.0, a.1), v(b.0, 6.0, b.1), 0.3, ORANGE, Steel, "portal beam");
    }
    let apex = v(44.0, 26.0, -55.0);
    for (x, z) in [(40.0f32, -60.0f32), (48.0, -60.0), (40.0, -50.0), (48.0, -50.0)] {
        kb::beam(k, v(x, 16.0, z), apex, 0.3, ORANGE, Steel, "a-frame");
    }
    kb::rod(k, apex, v(75.0, 17.6, -55.0), 0.07, kb::INKY, Steel, "boom tie");
    kb::rod(k, apex, v(66.0, 17.6, -55.0), 0.07, kb::INKY, Steel, "boom tie");
    kb::rod(k, apex, v(36.5, 17.6, -55.0), 0.07, kb::INKY, Steel, "back tie");
    kb::pbb(k, v(34.0, 14.5, -56.5), v(38.0, 17.5, -53.5), [0.30, 0.30, 0.30], Concrete, "counterweight");
    for i in 0..9 {
        let x = 38.0 + i as f32 * 4.5;
        kb::beam(k, v(x, 16.0, -55.0), v(x + 4.5, 17.5, -55.0), 0.12, ORANGE, Steel, "boom lattice");
    }
    kb::pbb(k, v(49.0, 13.6, -56.4), v(51.6, 16.0, -53.6), ORANGE, SheetMetal, "crane cab");
    kb::pbb(k, v(48.95, 14.6, -56.45), v(51.65, 15.5, -53.55), kb::GLASS_C, Glass, "cab glass");
    kb::pb(k, v(64.0, 15.6, -55.0), v(2.0, 0.8, 2.4), [0.20, 0.20, 0.20], Steel, "trolley");
    for dz in [-0.5f32, 0.5] {
        kb::rod(k, v(64.0, 15.4, -55.0 + dz), v(64.0, 9.6, -55.0 + dz), 0.03, kb::INKY, Steel, "hoist cable");
    }
    kb::pb(k, v(64.0, 9.3, -55.0), v(1.0, 0.6, 1.4), [0.95, 0.80, 0.10], Steel, "hook block");
    for t in [-1.0f32, 1.0] {
        kb::rod(k, v(64.0, 9.0, -55.0), v(64.0 + t * 2.6, 7.6, -55.0), 0.02, kb::INKY, Steel, "sling");
    }
    kb::pbb(k, v(61.0, 5.0, -56.3), v(67.0, 7.6, -53.7), TEAL, SheetMetal, "slung container");
    kb::tag_landmark(k, lm);

    // --- freighter: bow, boot-topping, funnel, derricks, lifeboats, portholes
    let hull = [0.25, 0.30, 0.35];
    let first = k.l.props.len();
    k.prop(kb::WEDGE, v(59.25, 3.0, -44.0), v(8.5, 8.0, 6.0), v(std::f32::consts::PI, Q, 0.0), hull, Steel, "bow");
    k.prop(kb::WEDGE, v(67.75, 3.0, -44.0), v(8.0, 8.5, 6.0), v(Q, Q, 0.0), hull, Steel, "bow");
    // wave 6 (I2): one lofted hull, z -78..25; the deck solid stays the collider
    k.floats(first, Boat::Freighter, v(63.5, 0.2, -10.0), 0.0, 103.0);
    kb::pbb(k, v(54.95, 0.0, -40.0), v(72.05, 0.9, 20.0), [0.55, 0.14, 0.10], Steel, "boot topping");
    kb::pbb(k, v(54.95, 5.6, -40.0), v(72.05, 5.9, 20.0), [0.90, 0.90, 0.85], Steel, "sheer stripe");
    k.prop(kb::CYL, v(63.5, 13.5, 12.0), v(2.4, 5.0, 3.0), v(0.0, 0.0, 0.0), [0.85, 0.20, 0.12], Steel, "funnel");
    k.prop(kb::CYL, v(63.5, 15.7, 12.0), v(2.45, 0.7, 3.05), v(0.0, 0.0, 0.0), kb::INKY, Steel, "funnel band");
    for z in [-28.0f32, -12.0] {
        kb::rod(k, v(63.5, 6.0, z), v(63.5, 15.0, z), 0.2, [0.85, 0.82, 0.70], Steel, "derrick post");
        kb::rod(k, v(63.5, 7.0, z), v(63.5, 13.5, z - 6.0), 0.12, [0.85, 0.82, 0.70], Steel, "derrick boom");
        kb::rod(k, v(63.5, 15.0, z), v(63.5, 13.5, z - 6.0), 0.03, kb::INKY, Steel, "topping lift");
    }
    for z in [10.5f32, 15.5] {
        k.prop(kb::CAP, v(57.3, 9.0, z), v(1.4, 3.6, 1.4), v(0.0, Q, 0.0), [0.95, 0.45, 0.12], Wood, "lifeboat");
    }
    for i in 0..5 {
        k.prop(kb::CYL, v(57.95, 9.5, 9.5 + i as f32 * 2.0), v(0.5, 0.06, 0.5), kb::orient(v(1.0, 0.0, 0.0)), kb::GLASS_C, Glass, "porthole");
    }
    kb::pbb(k, v(57.5, 11.0, 7.5), v(69.5, 11.3, 18.5), [0.30, 0.30, 0.30], Steel, "bridge roof");
    kb::rod(k, v(63.5, 11.3, 14.0), v(63.5, 17.0, 14.0), 0.08, [0.85, 0.82, 0.70], Steel, "radio mast");

    // --- quay: bollards, fishing boats, nets, dock lamps
    for i in 0..12 {
        kb::bollard(k, 49.4, -70.0 + i as f32 * 11.0);
    }
    kb::fishing_boat(k, 53.2, 31.0, 7.0, [0.20, 0.45, 0.75], false, 1);
    kb::fishing_boat(k, 53.6, 41.0, 10.0, [0.85, 0.85, 0.80], true, 2);
    kb::fishing_boat(k, 56.5, 51.0, 7.5, [0.80, 0.25, 0.15], false, 3);
    kb::fishing_boat(k, 53.6, 62.0, 9.0, [0.25, 0.55, 0.40], false, 4);
    k.prop(kb::SPH, v(47.5, 0.3, 40.0), v(2.4, 0.6, 1.6), v(0.3, 0.0, 0.0), [0.55, 0.30, 0.20], Fabric, "nets");
    for z in [-30.0f32, 0.0, 30.0, 55.0] {
        kb::sodium_lamp(k, 47.0, z, 9.0, v(1.0, 0.0, 0.0));
    }

    // --- vehicles: Estafette + a third 504 as mid-cover on the west walk (F12)
    kb::estafette(k, -15.0, 38.5, true, [0.82, 0.80, 0.62], [0.30, 0.42, 0.55]);
    kb::saloon(k, -30.0, 26.0, false, 4.49, 1.69, 1.0, 0.48, [0.70, 0.62, 0.40], true, "peugeot 504");

    // --- TACTICS cover posts next to patrol stops (F12): crates ~1.4 m off each stop, off the legs
    let wood = [0.58, 0.44, 0.26];
    for (x, y, z, w, d) in [(-30.0f32, 0.0f32, 63.4f32, 1.2f32, 1.2f32), (-45.0, 0.0, 8.4, 1.2, 1.2), (-38.2, 5.2, 2.25, 0.8, 0.7), (-30.0, 0.0, -66.6, 1.2, 1.2), (-10.0, 0.0, -66.6, 1.2, 1.2), (-62.6, 0.0, -10.0, 1.2, 1.2), (-62.6, 0.0, 50.0, 1.2, 1.2)] {
        kb::cover_crate(k, x, y, z, w, d, 1.0, wood, true);
    }

    // --- warehouses: pitched roof on 12 (+ window props), roller doors, loading canopy
    kb::gable(k, -75.5, -50.5, -49.5, -19.5, 7.0, 3.0, false, [0.45, 0.30, 0.24], SheetMetal, "warehouse roof");
    for (x, z0, z1) in [(-75.08f32, -48.0f32, -22.0f32), (-49.92, -48.0, -22.0)] {
        for i in 0..4 {
            let z = z0 + 3.0 + i as f32 * 6.5;
            kb::pbb(k, v(x - 0.06, 4.2, z), v(x + 0.06, 6.0, z + 3.2), [0.20, 0.22, 0.24], Glass, "high window");
        }
        let _ = z1;
    }
    kb::pbb(k, v(-29.0, 4.4, -20.0), v(-21.0, 4.6, -17.0), [0.40, 0.40, 0.42], SheetMetal, "loading canopy");
    for x in [-29.0f32, -21.0] {
        kb::rod(k, v(x, 4.4, -20.0), v(x, 5.6, -20.1), 0.03, kb::INKY, Steel, "canopy tie");
    }
    kb::pbb(k, v(-38.0, 0.0, -20.1), v(-33.0, 3.4, -19.9), [0.30, 0.34, 0.36], SheetMetal, "roller door");
    kb::pbb(k, v(-38.0, 6.0, -20.15), v(-12.0, 7.0, -19.95), [0.90, 0.86, 0.72], Plaster, "painted sign band");

    // --- skyline: La Major (striped Byzantine domes) west, Notre-Dame-de-la-Garde south-west on its hill
    let (cream, green) = ([0.88, 0.82, 0.68], [0.36, 0.44, 0.36]);
    kb::pbb(k, v(-128.0, 0.0, -52.0), v(-100.0, 16.0, -36.0), cream, Brick, "la major");
    for i in 0..4 {
        let y = 3.0 + i as f32 * 3.6;
        kb::pbb(k, v(-128.1, y, -52.1), v(-99.9, y + 1.2, -35.9), green, Brick, "la major stripe");
    }
    k.prop(kb::CYL, v(-114.0, 19.0, -44.0), v(11.0, 6.0, 11.0), v(0.0, 0.0, 0.0), cream, Brick, "la major drum");
    k.prop(kb::SPH, v(-114.0, 22.0, -44.0), v(11.0, 11.0, 11.0), v(0.0, 0.0, 0.0), green, Brick, "la major dome");
    for x in [-125.0f32, -103.0] {
        kb::pbb(k, v(x - 2.5, 0.0, -38.0), v(x + 2.5, 26.0, -33.0), cream, Brick, "la major tower");
        k.prop(kb::SPH, v(x, 27.0, -35.5), v(4.6, 4.6, 4.6), v(0.0, 0.0, 0.0), green, Brick, "la major cupola");
    }
    let lm2 = k.l.props.len();
    let (hx, hz) = (-100.0f32, 160.0f32);
    // the hill: a wide scrubby foot (cone) and a stepped limestone crag with a flat top for the basilica
    let rock = [0.66, 0.64, 0.54];
    k.prop(kb::CONE, v(hx, 18.0, hz + 10.0), v(230.0, 40.0, 170.0), v(0.2, 0.0, 0.0), [0.46, 0.50, 0.38], Concrete, "garde hill");
    k.prop(kb::BX, v(hx + 4.0, 14.0, hz + 6.0), v(90.0, 28.0, 64.0), v(0.25, 0.0, 0.06), rock, Concrete, "garde crag");
    k.prop(kb::BX, v(hx - 2.0, 34.0, hz + 2.0), v(58.0, 22.0, 42.0), v(-0.15, 0.04, -0.05), [0.70, 0.68, 0.58], Concrete, "garde crag");
    k.prop(kb::BX, v(hx, 47.0, hz), v(40.0, 14.0, 30.0), v(0.1, 0.0, 0.0), [0.72, 0.70, 0.60], Concrete, "garde crag");
    for (i, (dx, dy, dz)) in [(-30.0f32, 22.0f32, -30.0f32), (28.0, 18.0, -26.0), (-12.0, 40.0, -20.0), (14.0, 8.0, -36.0)].into_iter().enumerate() {
        k.prop(kb::BX, v(hx + dx, dy, hz + dz), v(18.0, 12.0, 8.0), v(0.3 * i as f32 - 0.4, 0.2, 0.12), [0.78, 0.76, 0.68], Concrete, "garde cliff");
    }
    for i in 0..7 {
        let a = i as f32 * 0.9;
        let (px, pz) = (hx + a.sin() * 48.0, hz + a.cos() * 34.0 - 8.0);
        k.prop(kb::CONE, v(px, 12.0 + 5.0 * (i % 3) as f32, pz), v(12.0, 14.0, 12.0), v(0.0, 0.0, 0.0), [0.24, 0.34, 0.22], Wood, "pine scrub");
    }
    let top = 54.0;
    kb::pbb(k, v(hx - 16.0, top - 4.0, hz - 9.0), v(hx + 16.0, top + 5.0, hz + 9.0), cream, Brick, "garde fort");
    kb::pbb(k, v(hx - 4.0, top + 5.0, hz - 10.0), v(hx + 4.0, top + 15.0, hz + 12.0), cream, Brick, "garde nave");
    for i in 0..3 {
        let y = top + 7.0 + i as f32 * 2.8;
        kb::pbb(k, v(hx - 4.1, y, hz - 10.1), v(hx + 4.1, y + 0.9, hz + 12.1), green, Brick, "garde stripe");
    }
    for dz in [0.0f32, 7.0] {
        k.prop(kb::SPH, v(hx, top + 16.0, hz + dz), v(6.0, 7.0, 6.0), v(0.0, 0.0, 0.0), [0.80, 0.74, 0.58], Brick, "garde dome");
    }
    kb::pbb(k, v(hx - 4.0, top + 5.0, hz - 18.0), v(hx + 4.0, top + 34.0, hz - 10.0), cream, Brick, "garde bell tower");
    for i in 0..5 {
        let y = top + 8.0 + i as f32 * 5.0;
        kb::pbb(k, v(hx - 4.1, y, hz - 18.1), v(hx + 4.1, y + 1.4, hz - 9.9), green, Brick, "garde stripe");
    }
    kb::pbb(k, v(hx - 4.15, top + 27.0, hz - 18.15), v(hx + 4.15, top + 31.0, hz - 9.85), kb::INKY, Brick, "belfry");
    k.prop(kb::CYL, v(hx, top + 37.0, hz - 14.0), v(3.0, 6.0, 3.0), v(0.0, 0.0, 0.0), cream, Brick, "statue pedestal");
    k.glow(kb::CAP, v(hx, top + 44.0, hz - 14.0), v(2.6, 9.0, 2.6), v(0.0, 0.0, 0.0), [1.0, 0.80, 0.30], 1.4, "gilded virgin");
    kb::tag_landmark(k, lm2);
    letter(k);
}

/// SETS-B2 wave 3 (G8, J19 #5): legible 1977 port signage at the start gate (the spawn looks through it)
/// and on warehouse 14. The Port Autonome de Marseille ran La Joliette from 1966.
fn letter(k: &mut Kit) {
    let (white, blue, red, cream) = ([0.93, 0.92, 0.88], [0.10, 0.20, 0.46], [0.66, 0.10, 0.08], [0.90, 0.88, 0.80]);
    // one sign gantry 23 m inside the start gate, right of the walk: seen through the gate opening from the
    // spawn and in every frame of the walk in (boards beside the gate were hidden by the fence / the player)
    let post = [0.30, 0.30, 0.32];
    let (c, yaw) = (v(-16.0, 2.6, 47.0), -0.12);
    let (bw, _) = kb::sign(k, &[("PORT AUTONOME", 0.4), ("DE MARSEILLE", 0.4)], c, yaw, white, blue, 0.0, "port sign");
    kb::sign(k, &[("DOUANE", 0.34)], c - v(0.0, 1.32, 0.0), yaw, white, [0.12, 0.30, 0.22], 0.0, "customs sign");
    let plate = c + v(0.0, 1.05, 0.0);
    let (_, ph) = kb::sign(k, &[("QUAI DE LA JOLIETTE", 0.2)], plate, yaw, white, blue, 0.0, "street plate");
    kb::sign_posts(k, plate, yaw, bw, ph, post);
    let _ = (red, cream);
    // warehouse 14: the painted sign band over the loading canopy (face z -19.95)
    kb::letters(k, "HANGAR 14", v(-25.0, 6.5, -19.94), 0.0, 0.85, [0.50, 0.10, 0.08], 0.0, "hangar lettering");
    kb::letters(k, "P.A.M.", v(-35.0, 6.5, -19.94), 0.0, 0.6, [0.12, 0.20, 0.42], 0.0, "hangar lettering");
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 14.0;
    kd::belvedere(k, v(14.2, 9.6, 31.2), Dir::S, 4.8, co_core::MaterialId::Steel, [0.48, 0.52, 0.56], [0.85, 0.65, 0.15], "crane walkway");
    use crate::def::PropKind;
    kd::stepped_hill(k, 31.0, 55.0, 20.0, 4, 2.4, Dir::N, co_core::MaterialId::Concrete, [0.58, 0.56, 0.52], [0.85, 0.65, 0.15], None, "quay bastion");
    kd::biome_layers(k, kd::Biome::Industrial, 996, 16, 24);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Industrial, crate::def::Weather::Overcast, 296);
    kd::phys(k, PropKind::ExplosiveBarrel, v(32.0, 0.0, -24.0), 2.80, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(6.0, 0.0, 72.0), 1.00, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-32.0, 0.0, 26.0), 0.90, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(30.0, 0.0, 72.0), 2.30, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-48.0, 0.0, -18.0), 1.30, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(48.0, 0.0, -8.0), 0.20, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-56.0, 0.0, 18.0), 0.30, "w5 ammocrate");
    kd::phys(k, PropKind::FuelTank, v(-28.0, 0.0, -64.0), 0.0, "w5 fueltank");
}
