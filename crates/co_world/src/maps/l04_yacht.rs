//! Mission 4 — 1968, Monaco: yacht in the harbour, summer night, clear.
//! South quay (start) with the casino and a café; west quay with the harbour
//! office and lighthouse; east quay leads to the pontoon and gangway onto the
//! yacht (hull deck 3 m, cabin + stateroom, sundeck 6 m, bridge). End at the
//! north end of the east quay.
use super::kit::*;
use crate::grown::boats::Boat;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const WHITE: [f32; 3] = [0.96, 0.96, 0.94];
const QUAY: [f32; 3] = [0.72, 0.70, 0.66];
const SODIUM: [f32; 3] = [1.0, 0.75, 0.40];
/// Casino portico light: warm incandescent (wave 3, J19: pink neon read "1980s synthwave", not 1968 Monaco).
const NEON: [f32; 3] = [1.0, 0.78, 0.48];
/// The Calypso Nera is black-hulled.
const HULL: [f32; 3] = [0.09, 0.09, 0.12];
const TEAK: [f32; 3] = [0.62, 0.44, 0.27];
const GOLD: [f32; 3] = [0.92, 0.72, 0.30];
const LAMPLIGHT: [f32; 3] = [1.0, 0.80, 0.45];

/// Intro landmark (CAMERA2): the yacht Calypso Nera (centre, height to the masthead).
#[allow(dead_code)]
pub const LANDMARK: (f32, f32, f32, f32) = (1.0, 6.0, -40.0, 16.0);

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
    let casino_h = House { x0: -30.0, z0: 70.0, x1: 0.0, z1: 86.0, y0: q, floors: 2, floor_h: 3.6, wall: Plaster, color: Some([0.95, 0.88, 0.70]), doors: vec![(Side::N, 0.5)], windows: 3, roof_access: true, tag: "casino", ..Default::default() };
    let cafe_h = House { x0: 15.0, z0: 74.0, x1: 30.0, z1: 86.0, y0: q, doors: vec![(Side::N, 0.5)], stairs: false, parapet: false, wall: Plaster, color: Some([0.85, 0.55, 0.45]), windows: 2, tag: "cafe", ..Default::default() };
    let casino = k.house(&casino_h);
    k.house(&cafe_h);
    k.door_leaf(v(-15.0, q, 70.15), true);
    k.car(-40.0, q, 55.0, true, [0.85, 0.10, 0.15]);
    k.car(30.0, q, 52.0, true, [0.95, 0.80, 0.10]);
    k.car(10.0, q, 55.0, false, [0.10, 0.50, 0.85]);

    // --- west quay: harbour office (2 floors) + lighthouse
    let office_h = House { x0: -58.0, z0: -20.0, x1: -46.0, z1: -8.0, y0: q, floors: 2, doors: vec![(Side::E, 0.5)], windows: 1, roof_access: true, wall: Brick, color: Some([0.75, 0.55, 0.40]), tag: "office", ..Default::default() };
    k.house(&office_h);
    k.cbx(v(-52.0, q, -86.0), v(-48.0, 18.0, -82.0), Concrete, WHITE, "lighthouse");

    // --- yacht: hull deck at 3 m, gangway from the pontoon
    let d = 3.0;
    k.cbx(v(-8.0, 0.0, -70.0), v(10.0, d, -10.0), SheetMetal, HULL, "hull");
    k.cbx(v(12.0, 0.0, -42.0), v(40.0, 1.2, -38.0), Wood, [0.55, 0.40, 0.25], "pontoon");
    k.steps(v(12.0, 1.2, -40.0), Dir::W, 2.0, d - 1.2, STEP_RISE, STEP_RUN, Wood, "gangway");
    k.railing(-7.9, -70.0, -7.9, -10.0, d, Steel);
    k.railing(9.9, -70.0, 9.9, -42.0, d, Steel);
    k.railing(9.9, -38.0, 9.9, -10.0, d, Steel);
    k.railing(-8.0, -10.1, 10.0, -10.1, d, Steel);
    k.railing(-8.0, -69.9, 10.0, -69.9, d, Steel);
    let cabin_h = House {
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
    };
    let cabin = k.house(&cabin_h);
    let sun = cabin.floor_y[1];
    k.house(&House { x0: -3.0, z0: -50.0, x1: 5.0, z1: -45.0, y0: sun, floor_h: 2.6, doors: vec![(Side::S, 0.5)], stairs: false, parapet: false, wall: Wood, slab: Wood, color: Some(WHITE), tag: "bridge", ..Default::default() });
    k.door_leaf(v(1.0, d, -30.15), true);
    // stateroom curtain on the east wall (was across the safe -> north door path at z -49.4; the scripted run snagged on it)
    k.curtain(v(6.55, d + 1.4, -42.0), false, 2.0);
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
    k.bot(v(30.0, q, 62.0), PI, "guard", 0, &[v(30.0, q, 62.0), v(-30.0, q, 62.0)]);
    // F12: cover next to the open patrol stops (crates)
    for p in [v(-25.0, q, 50.0), v(50.0, q, 30.0), v(-43.0, q, 20.0), v(-43.0, q, -40.0), v(56.0, q, -60.0), v(-30.0, q, 62.0)] {
        k.post_cover(p, [0.55, 0.40, 0.24], Wood);
    }
    dress(&mut k, q, d, sun, &[&casino_h, &cafe_h, &office_h, &cabin_h]);
    wave5(&mut k);
    k
}

/// Set dressing (SETS-A, wave 2): the Calypso Nera, Riva runabouts and sailing yachts, Belle-Epoque quay lamps,
/// casino silhouette, cafe terrace, lighthouse, hillside lights of Monaco, breakwater + open sea, and F12 mid-cover
/// (`set cover ...` solids every 10-15 m along the scripted route, clear of patrol legs).
fn dress(k: &mut Kit, q: f32, d: f32, sun: f32, houses: &[&House]) {
    use co_core::Vec3;
    let (casino, cafe, office, cabin) = (houses[0], houses[1], houses[2], houses[3]);
    // ------------------------------------------------------------ the yacht (props tagged `landmark`, CAMERA3)
    let lm0 = k.l.props.len();
    k.sheet(-7.9, -69.9, 9.9, -10.1, d + 0.03, TEAK, Wood, "teak deck");
    // pointed bow + rounded stern (props; railings close the deck)
    let first = k.l.props.len();
    k.prop(PropShape::Box, v(1.0, d * 0.5, -70.0), v(12.73, d, 12.73), v(std::f32::consts::FRAC_PI_4, 0.0, 0.0), HULL, SheetMetal, "bow");
    k.prop(PropShape::Box, v(1.0, d + 0.02, -70.0), v(12.6, 0.04, 12.6), v(std::f32::consts::FRAC_PI_4, 0.0, 0.0), TEAK, Wood, "bow deck");
    k.prop(PropShape::Cylinder, v(1.0, d * 0.5, -10.0), v(18.0, d, 7.0), Vec3::ZERO, HULL, SheetMetal, "stern");
    k.prop(PropShape::Cylinder, v(1.0, d + 0.02, -10.0), v(17.8, 0.04, 6.8), Vec3::ZERO, TEAK, Wood, "stern deck");
    // wave 6 (I2): one lofted hull, bow at z -88, stern at +6; the deck solid stays the collider
    k.floats(first, Boat::CalypsoNera, v(1.0, 0.8, -40.0), 0.0, 94.0);
    for x in [-8.04f32, 10.04] {
        k.pbx(v(x - 0.04, d - 0.45, -70.0), v(x + 0.04, d - 0.3, -10.0), GOLD, Steel, "gold stripe");
        k.pbx(v(x - 0.04, 0.8, -70.0), v(x + 0.04, 1.05, -10.0), [0.70, 0.10, 0.10], SheetMetal, "boot top");
        let mut z = -66.0;
        while z < -12.0 {
            // the bow name (wave 3) sits at z -61.7..-56.3: no portholes there
            if (-63.0..-55.0).contains(&z) {
                z += 3.4;
                continue;
            }
            k.glow(PropShape::Cylinder, v(x, 1.9, z), v(0.45, 0.06, 0.45), v(0.0, 0.0, std::f32::consts::FRAC_PI_2), LAMPLIGHT, 2.2, "porthole");
            z += 3.4;
        }
    }
    // superstructure: lit windows, dark trim band, funnel, mast with radar and lights
    for (i, w) in house_windows(cabin).iter().enumerate() {
        let _ = i;
        let n = side_normal(w.side);
        let along = v(n.z.abs(), 0.0, n.x.abs());
        k.glow(PropShape::Box, w.c + n * 0.03, along * (w.w * 0.95) + Vec3::Y * (w.h * 0.8) + v(n.x.abs(), 0.0, n.z.abs()) * 0.05, Vec3::ZERO, LAMPLIGHT, 2.4, "lit window");
    }
    k.pbx(v(cabin.x0 - 0.1, sun - 0.35, cabin.z0 - 0.1), v(cabin.x1 + 0.1, sun, cabin.z1 + 0.1), [0.15, 0.17, 0.22], Wood, "cabin trim");
    k.prop(PropShape::Capsule, v(1.0, sun + 2.0, -42.5), v(3.0, 4.2, 4.4), v(0.0, -0.25, 0.0), HULL, SheetMetal, "funnel");
    k.prop(PropShape::Box, v(1.0, sun + 3.1, -42.8), v(3.05, 0.5, 2.9), v(0.0, -0.25, 0.0), GOLD, SheetMetal, "funnel band");
    let mast_base = v(1.0, sun + 2.6, -47.5);
    let mast_top = v(1.0, 16.0, -47.8);
    k.rod(mast_base, mast_top, 0.18, [0.85, 0.85, 0.82], Steel, "mast");
    k.prop(PropShape::Box, v(1.0, 13.0, -47.7), v(4.0, 0.14, 0.14), Vec3::ZERO, [0.85, 0.85, 0.82], Steel, "yard");
    k.prop(PropShape::Box, v(1.0, 11.6, -47.6), v(1.8, 0.25, 0.5), Vec3::ZERO, [0.20, 0.20, 0.22], Steel, "radar");
    k.glow(PropShape::Sphere, mast_top + Vec3::Y * 0.2, Vec3::splat(0.35), Vec3::ZERO, [1.0, 1.0, 0.92], 4.0, "masthead light");
    k.glow(PropShape::Sphere, v(-1.0, 13.0, -47.7), Vec3::splat(0.25), Vec3::ZERO, [1.0, 0.15, 0.10], 3.5, "port light");
    k.glow(PropShape::Sphere, v(3.0, 13.0, -47.7), Vec3::splat(0.25), Vec3::ZERO, [0.15, 1.0, 0.35], 3.5, "starboard light");
    // dressing lights: bow -> masthead -> stern
    let bulbs = [[1.0, 0.86, 0.55], [1.0, 0.96, 0.85], [1.0, 0.55, 0.35]];
    k.string_lights(v(1.0, d + 1.5, -78.5), v(1.0, 13.0, -47.7), 12, 0.6, &bulbs, 3.0);
    k.string_lights(v(1.0, 13.0, -47.7), v(1.0, d + 1.6, -7.0), 16, 1.0, &bulbs, 3.0);
    k.rod(v(1.0, d, -78.6), v(1.0, d + 1.8, -78.4), 0.08, [0.85, 0.85, 0.82], Steel, "jackstaff");
    k.rod(v(1.0, d, -6.8), v(1.0, d + 2.2, -6.6), 0.08, [0.85, 0.85, 0.82], Steel, "ensign staff");
    k.pbx(v(1.05, d + 1.6, -6.6), v(1.1, d + 2.0, -5.4), [0.85, 0.10, 0.15], Fabric, "ensign");
    k.pbx(v(1.05, d + 1.2, -6.6), v(1.1, d + 1.6, -5.4), [0.97, 0.97, 0.95], Fabric, "ensign");
    // tender on the port side (dressing the Vehicle interactive) + cushions on the deck chairs
    k.runabout(-11.0, 0.8, -60.0, 0.0, 5.2, [0.92, 0.88, 0.78]);
    for x in [-2.5f32, 4.5] {
        k.pbx(v(x - 1.4, d + 0.5, -23.8), v(x + 1.4, d + 0.62, -20.2), [0.97, 0.95, 0.90], Fabric, "cushion");
    }
    // wave 3 (J19): a squared transom facing the start quay with the gilt name + port of registry, and the name on
    // both bows (starboard reads from the east-quay route, port from the casino side)
    let first = k.l.props.len();
    k.pbx(v(-4.6, 0.8, -7.4), v(6.6, d - 0.02, -6.5), HULL, SheetMetal, "transom");
    k.pbx(v(-4.6, d - 0.48, -6.49), v(6.6, d - 0.33, -6.45), GOLD, Steel, "gold stripe");
    // gold leaf catches the deck lights: a faint glow keeps the name above the night ink/halftone (3x crop read it faint)
    k.letters("CALYPSO NERA", v(1.0, 2.15, -6.47), 0.0, 0.85, GOLD, 1.3, "sign transom name");
    k.letters("MONACO", v(1.0, 1.2, -6.47), 0.0, 0.42, GOLD, 1.3, "sign transom port");
    k.gone_with_boats(first);
    let first = k.l.props.len();
    k.letters("CALYPSO NERA", v(1.0, 2.65, 6.06), 0.0, 0.72, GOLD, 1.3, "sign transom name");
    k.letters("MONACO", v(1.0, 1.75, 6.06), 0.0, 0.40, GOLD, 1.3, "sign transom port");
    k.only_with_boats(first);
    k.letters("CALYPSO NERA", v(10.06, 1.95, -59.0), std::f32::consts::FRAC_PI_2, 0.5, GOLD, 1.3, "sign bow name");
    k.letters("CALYPSO NERA", v(-8.06, 1.95, -59.0), -std::f32::consts::FRAC_PI_2, 0.5, GOLD, 1.3, "sign bow name");
    retag(k, lm0, "landmark");
    // ------------------------------------------------------------ boats in the basin
    for (x, z, yaw) in [(-36.5f32, 22.0f32, 0.0f32), (-36.5, 9.0, 0.0), (-36.5, -4.0, 0.0), (-36.5, -17.0, 0.0), (-22.0, 36.0, std::f32::consts::PI), (-9.0, 36.0, std::f32::consts::PI), (22.0, 36.0, std::f32::consts::PI), (36.0, 14.0, 0.0)] {
        k.riva(x, 0.8, z, yaw, 7.5);
    }
    k.riva(-37.0, 0.8, -45.0, 0.0, 8.0); // the moored speedboat (Riva Aquarama, 1962-)
    for (i, (x, z)) in [(26.0f32, 8.0f32), (28.0, -16.0), (-24.0, -32.0), (-26.0, -60.0), (26.0, -70.0)].into_iter().enumerate() {
        let len = 10.0 + i as f32;
        let first = k.l.props.len();
        k.prop(PropShape::Capsule, v(x, 1.1, z), v(2.8, len * 0.7, 2.0), v(0.0, std::f32::consts::FRAC_PI_2, 0.0), [0.95, 0.95, 0.93], Wood, "sailboat hull");
        k.rod(v(x, 1.5, z), v(x, 1.5 + len * 1.3, z + 0.3), 0.14, [0.80, 0.78, 0.72], Wood, "sailboat mast");
        k.rod(v(x, 3.0, z + 0.2), v(x, 3.0, z + len * 0.4), 0.1, [0.80, 0.78, 0.72], Wood, "boom");
        k.floats(first, Boat::Sloop, v(x, 0.8, z), 0.0, 10.0 + i as f32 * 0.6);
        k.glow(PropShape::Sphere, v(x, 1.7 + len * 1.3, z + 0.3), Vec3::splat(0.25), Vec3::ZERO, [1.0, 0.95, 0.85], 3.0, "anchor light");
    }
    // ------------------------------------------------------------ quay lamps (existing posts + glow-only rows)
    for (x, z) in [(42.0f32, 20.0f32), (42.0, -10.0), (42.0, -40.0), (42.0, -70.0), (-20.0, 45.0), (20.0, 45.0), (-42.0, 0.0)] {
        k.lamp_post(x, q, z, 3.9, LAMPLIGHT, 3.2);
    }
    // (wave 3: the quay-edge post moved 0 -> -6 m: it stood in front of the CALYPSO NERA transom from the start)
    for (x, z) in [(42.0f32, 5.0f32), (42.0, -25.0), (42.0, -55.0), (-42.0, -30.0), (-6.0, 42.0)] {
        k.lamp_post(x, q, z, 3.9, LAMPLIGHT, 3.2);
    }
    // ------------------------------------------------------------ casino (Beaux-Arts silhouette)
    let cream = [0.95, 0.88, 0.70];
    let copper = [0.36, 0.58, 0.50];
    let roof = q + 2.0 * casino.floor_h;
    for x in [casino.x0 + 1.6, casino.x1 - 1.6] {
        k.cbx(v(x - 1.6, roof, 70.0), v(x + 1.6, roof + 5.5, 73.2), Plaster, cream, "set casino tower");
        k.prop(PropShape::Cone, v(x, roof + 5.5 + 2.2, 71.6), v(3.6, 4.4, 3.6), Vec3::ZERO, copper, SheetMetal, "tower roof");
        k.glow(PropShape::Box, v(x, roof + 3.2, 69.97), v(1.2, 1.8, 0.06), Vec3::ZERO, LAMPLIGHT, 2.6, "lit window");
        k.glow(PropShape::Sphere, v(x, roof + 10.0, 71.6), Vec3::splat(0.35), Vec3::ZERO, LAMPLIGHT, 3.0, "finial light");
    }
    k.prop(PropShape::Cylinder, v(-15.0, roof + 1.0, 78.0), v(6.0, 2.0, 6.0), Vec3::ZERO, cream, Plaster, "dome drum");
    k.prop(PropShape::Sphere, v(-15.0, roof + 2.2, 78.0), v(6.4, 5.0, 6.4), Vec3::ZERO, copper, SheetMetal, "dome");
    k.prop(PropShape::Cone, v(-15.0, roof + 5.4, 78.0), v(1.2, 1.8, 1.2), Vec3::ZERO, copper, SheetMetal, "lantern");
    k.gable_roof(-21.0, 69.6, -9.0, 70.4, roof - 0.1, 2.6, 0.2, true, cream, "pediment");
    k.prop(PropShape::Cylinder, v(-15.0, roof + 0.9, 69.4), v(1.5, 1.5, 0.12), v(0.0, std::f32::consts::FRAC_PI_2, 0.0), [0.98, 0.95, 0.82], Plaster, "clock");
    k.pbx(v(casino.x0 - 0.2, roof - 0.5, casino.z0 - 0.3), v(casino.x1 + 0.2, roof - 0.1, casino.z0 + 0.1), [0.85, 0.76, 0.55], Plaster, "cornice");
    for x in [-19.0f32, -17.0, -13.0, -11.0] {
        k.prop(PropShape::Cylinder, v(x, q + 2.6, 69.2), v(0.6, 5.2, 0.6), Vec3::ZERO, cream, Plaster, "column");
    }
    k.pbx(v(-20.0, q + 5.2, 68.6), v(-10.0, q + 5.6, 70.0), [0.85, 0.76, 0.55], Plaster, "portico");
    k.gbx(v(-19.6, q + 4.9, 68.7), v(-10.4, q + 5.2, 68.8), [1.0, 0.85, 0.5], 3.0, "portico lights");
    for w in house_windows(casino).iter() {
        k.dress_window(w, [0.85, 0.76, 0.55], 2.6, LAMPLIGHT, None);
    }
    // ------------------------------------------------------------ cafe terrace
    k.prop(PropShape::Box, v(22.5, q + 2.9, 73.2), v(15.0, 0.12, 1.8), v(0.0, -0.3, 0.0), [0.85, 0.15, 0.12], Fabric, "awning");
    for i in 0..7 {
        k.prop(PropShape::Box, v(16.2 + i as f32 * 2.1, q + 2.92, 73.2), v(0.9, 0.13, 1.82), v(0.0, -0.3, 0.0), [0.97, 0.95, 0.90], Fabric, "awning stripe");
    }
    for w in house_windows(cafe).iter() {
        k.dress_window(w, [0.95, 0.90, 0.80], 2.6, LAMPLIGHT, Some([0.20, 0.35, 0.50]));
    }
    // ------------------------------------------------------------ harbour office + lighthouse
    for w in house_windows(office).iter() {
        k.dress_window(w, [0.92, 0.88, 0.80], if w.floor == 1 { 2.4 } else { 0.0 }, LAMPLIGHT, Some([0.25, 0.40, 0.30]));
    }
    k.prop(PropShape::Cylinder, v(-50.0, 9.0, -84.0), v(5.0, 18.0, 5.0), Vec3::ZERO, WHITE, Concrete, "lighthouse");
    k.prop(PropShape::Cylinder, v(-50.0, 18.2, -84.0), v(6.2, 0.4, 6.2), Vec3::ZERO, [0.15, 0.15, 0.17], Steel, "gallery");
    k.glow(PropShape::Cylinder, v(-50.0, 19.4, -84.0), v(2.6, 2.0, 2.6), Vec3::ZERO, [1.0, 0.95, 0.75], 3.5, "lantern room");
    k.prop(PropShape::Cone, v(-50.0, 21.2, -84.0), v(3.4, 1.8, 3.4), Vec3::ZERO, [0.80, 0.12, 0.12], SheetMetal, "lighthouse cap");
    // ------------------------------------------------------------ cars (1968): chrome, wheels, headlights
    for (x, z, ax, col) in [(-40.0f32, 55.0f32, true, [0.85f32, 0.10, 0.15]), (30.0, 52.0, true, [0.95, 0.80, 0.10]), (10.0, 55.0, false, [0.10, 0.50, 0.85])] {
        let (sx, sz) = if ax { (4.2, 1.8) } else { (1.8, 4.2) };
        k.prop(PropShape::Sphere, v(x, q + 0.95, z), v(sx * 0.9, 0.5, sz * 0.9), Vec3::ZERO, col, SheetMetal, "car body");
        for (dx, dz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (wx, wz) = if ax { (x + dx * 1.4, z + dz * 0.92) } else { (x + dx * 0.92, z + dz * 1.4) };
            let _ = (sx, sz);
            k.prop(PropShape::Cylinder, v(wx, q + 0.35, wz), v(0.7, 0.25, 0.7), if ax { v(0.0, std::f32::consts::FRAC_PI_2, 0.0) } else { v(0.0, 0.0, std::f32::consts::FRAC_PI_2) }, [0.06, 0.06, 0.06], Rubber, "wheel");
        }
        let front = if ax { v(x - sx * 0.5 - 0.04, q + 0.7, z) } else { v(x, q + 0.7, z - sz * 0.5 - 0.04) };
        let side = if ax { v(0.0, 0.0, 0.55) } else { v(0.55, 0.0, 0.0) };
        k.glow(PropShape::Sphere, front + side, Vec3::splat(0.2), Vec3::ZERO, [1.0, 0.95, 0.8], 2.5, "headlight");
        k.glow(PropShape::Sphere, front - side, Vec3::splat(0.2), Vec3::ZERO, [1.0, 0.95, 0.8], 2.5, "headlight");
    }
    // ------------------------------------------------------------ palms on the boulevard (trunk solids)
    for x in [-52.0f32, -32.0, -8.0, 8.0, 30.0] {
        k.palm(x, 47.0, 7.5, 0.4 + x * 0.01);
        k.cbx(v(x - 0.2, q, 46.8), v(x + 0.2, q + 3.0, 47.2), Wood, [0.48, 0.36, 0.24], "set palm trunk");
    }
    // ------------------------------------------------------------ F12 mid-cover along the route
    let crate_c = [0.55, 0.40, 0.24];
    let cover = |k: &mut Kit, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, h: f32, kind: &str| {
        let col = match kind {
            "crates" => crate_c,
            "planter" => [0.80, 0.74, 0.62],
            "drums" => [0.20, 0.30, 0.45],
            _ => [0.45, 0.42, 0.38],
        };
        k.cbx(v(x0, y, z0), v(x1, y + h, z1), if kind == "planter" { Concrete } else { Wood }, col, &format!("set cover {kind}"));
        match kind {
            "planter" => {
                k.bush((x0 + x1) * 0.5, y + h, (z0 + z1) * 0.5, ((x1 - x0).max(z1 - z0)) * 0.4, [0.25, 0.42, 0.22]);
            }
            "crates" => {
                k.pbx(v(x0 + 0.1, y + h, z0 + 0.1), v(x0 + (x1 - x0) * 0.5, y + h + 0.6, z1 - 0.1), crate_c, Wood, "crate");
            }
            "drums" => {
                for i in 0..3 {
                    let t = (i as f32 + 0.5) / 3.0;
                    let (cx, cz) = if x1 - x0 > z1 - z0 { (x0 + (x1 - x0) * t, (z0 + z1) * 0.5) } else { ((x0 + x1) * 0.5, z0 + (z1 - z0) * t) };
                    k.prop(PropShape::Cylinder, v(cx, y + h * 0.5, cz), v(0.62, h + 0.02, 0.62), Vec3::ZERO, [0.20, 0.30, 0.45], SheetMetal, "drum");
                }
            }
            _ => {
                k.prop(PropShape::Torus, v((x0 + x1) * 0.5, y + h + 0.05, (z0 + z1) * 0.5), v(1.2, 1.2, 1.2), Vec3::ZERO, [0.78, 0.70, 0.52], Fabric, "rope coil");
            }
        }
    };
    // south quay, in front of the cafe (route z 71-73)
    for (x, kind) in [(5.0f32, "planter"), (17.0, "planter"), (29.0, "planter")] {
        cover(k, x - 1.0, 67.4, x + 1.0, 68.4, q, 1.0, kind);
    }
    cover(k, 46.5, 58.0, 48.0, 60.0, q, 1.1, "crates");
    cover(k, 41.5, 70.5, 43.0, 72.2, q, 1.1, "drums");
    cover(k, 44.0, 46.5, 45.6, 48.2, q, 1.0, "drums");
    cover(k, 55.5, 47.0, 57.0, 48.6, q, 1.1, "crates");
    // east quay (route x 58, guard patrol x 50): cover between them, every ~12 m
    for (i, z) in [36.0f32, 24.0, 12.0, 0.0, -12.0, -24.0, -34.0].into_iter().enumerate() {
        let kind = ["crates", "nets", "drums", "crates", "nets", "drums", "crates"][i];
        cover(k, 54.2, z - 1.0, 55.8, z + 1.0, q, 1.1, kind);
    }
    // pontoon: crates on the south edge (route + guard walk z = -40)
    for x in [33.0f32, 23.0] {
        cover(k, x - 0.9, -42.0, x + 0.9, -41.1, 1.2, 1.0, "crates");
    }
    // east quay north of the pontoon (route x 42-44 to the end zone)
    for z in [-50.0f32, -60.0] {
        cover(k, 46.6, z - 1.0, 48.0, z + 1.0, q, 1.1, "nets");
    }
    cover(k, 46.6, -46.5, 48.0, -45.0, q, 1.1, "drums");
    cover(k, 44.6, -70.0, 46.0, -68.0, q, 1.1, "nets");
    cover(k, 44.2, -78.0, 45.6, -76.5, q, 1.1, "crates");
    cover(k, 53.5, -81.0, 55.0, -79.0, q, 1.1, "drums");
    // ------------------------------------------------------------ breakwater, open sea, hillsides of Monaco
    k.sheet(-700.0, -700.0, 700.0, -90.0, 0.78, [0.04, 0.13, 0.18], Water, "sea");
    k.pbx(v(-60.0, 0.0, -100.0), v(-14.0, 2.6, -94.0), [0.55, 0.53, 0.50], Concrete, "breakwater");
    k.pbx(v(14.0, 0.0, -100.0), v(60.0, 2.6, -94.0), [0.55, 0.53, 0.50], Concrete, "breakwater");
    k.glow(PropShape::Cylinder, v(-15.5, 4.2, -97.0), v(0.7, 3.2, 0.7), Vec3::ZERO, [0.2, 1.0, 0.35], 3.0, "harbour light");
    k.glow(PropShape::Cylinder, v(15.5, 4.2, -97.0), v(0.7, 3.2, 0.7), Vec3::ZERO, [1.0, 0.15, 0.10], 3.0, "harbour light");
    let hill = [0.10, 0.14, 0.15];
    let pastel = [[0.95, 0.80, 0.62], [0.95, 0.72, 0.62], [0.97, 0.93, 0.82], [0.92, 0.85, 0.55]];
    // hill masses (ellipsoids): La Condamine (south, behind the start), Monte-Carlo (north-east), Le Rocher (north-west);
    // the harbour mouth stays open to the sea in the north.
    let hills = [(v(0.0, -10.0, 175.0), v(170.0, 55.0, 65.0)), (v(150.0, -8.0, -95.0), v(95.0, 60.0, 130.0)), (v(-150.0, -6.0, -105.0), v(85.0, 42.0, 100.0))];
    for (c, r) in hills {
        k.prop(PropShape::Sphere, c, r * 2.0, Vec3::ZERO, hill, Concrete, "hill");
    }
    let ground_y = |x: f32, z: f32| -> f32 {
        let mut y: f32 = -2.0;
        for (c, r) in hills {
            let t = 1.0 - ((x - c.x) / r.x).powi(2) - ((z - c.z) / r.z).powi(2);
            if t > 0.0 {
                y = y.max(c.y + r.y * t.sqrt());
            }
        }
        y
    };
    // Prince's palace on the Rock
    let py = ground_y(-104.0, -80.0) - 3.0;
    k.pbx(v(-112.0, py, -95.0), v(-96.0, py + 10.0, -65.0), [0.93, 0.86, 0.72], Plaster, "palace");
    k.round_tower(-104.0, -97.0, py, 2.5, 14.0, 0.0, [0.93, 0.86, 0.72], [0.5, 0.3, 0.2]);
    for i in 0..5 {
        k.glow(PropShape::Box, v(-95.9, py + 5.0, -91.0 + i as f32 * 5.5), v(0.1, 1.6, 1.0), Vec3::ZERO, LAMPLIGHT, 2.6, "lit window");
    }
    // terraced town blocks with lit windows facing the harbour
    let mut n = 0u32;
    let spots: Vec<(f32, f32)> = (0..14)
        .map(|i| (-150.0 + i as f32 * 23.0, 128.0 + (i % 3) as f32 * 14.0))
        .chain((0..13).map(|i| (78.0 + (i % 3) as f32 * 22.0, 10.0 - (i / 3) as f32 * 30.0 - (i % 3) as f32 * 9.0)))
        .chain((0..8).map(|i| (-82.0 - (i % 2) as f32 * 22.0, -30.0 - (i / 2) as f32 * 26.0)))
        .collect();
    for (x, z) in spots {
        let j = jitter(n * 3 + 1);
        let y = ground_y(x, z);
        let (w, h, dd) = (9.0 + j * 7.0, 8.0 + jitter(n * 3 + 2) * 9.0, 9.0);
        let c = pastel[(n % 4) as usize];
        k.pbx(v(x - w * 0.5, y - 5.0, z - dd * 0.5), v(x + w * 0.5, y + h, z + dd * 0.5), c, Plaster, "hillside block");
        let to_c = v(-x, 0.0, -z).normalize_or_zero();
        let face = if to_c.x.abs() > to_c.z.abs() { v(to_c.x.signum() * (w * 0.5 + 0.05), 0.0, 0.0) } else { v(0.0, 0.0, to_c.z.signum() * (dd * 0.5 + 0.05)) };
        for r in 0..2 {
            let yy = y + 2.0 + r as f32 * 3.5;
            let sz = if face.x != 0.0 { v(0.1, 1.4, dd * 0.6) } else { v(w * 0.6, 1.4, 0.1) };
            if (n + r) % 3 != 2 {
                k.glow(PropShape::Box, v(x, yy, z) + face, sz, Vec3::ZERO, if r == 0 { LAMPLIGHT } else { [1.0, 0.9, 0.7] }, 2.4, "hillside lights");
            }
        }
        n += 1;
    }
    // ------------------------------------------------------------ wave 3: period signs (J19: 2-3 legible signs)
    // quay name plate in the start view (white enamel, red border, navy capitals), 24 m ahead-right of the spawn
    for x in [6.9f32, 10.1] {
        k.rod(v(x, q, 41.2), v(x, q + 2.3, 41.2), 0.1, [0.12, 0.12, 0.14], Steel, "sign post");
    }
    k.sign("QUAI ALBERT 1ER\nPORT HERCULE", v(8.5, q + 1.75, 41.27), 0.0, 0.3, [0.08, 0.14, 0.38], [0.97, 0.96, 0.92], Some([0.80, 0.10, 0.14]), "sign quay");
    // harbour master's office: rooftop board facing the start quay
    {
        let (ox, oz, top) = ((office.x0 + office.x1) * 0.5, office.z1 - 0.3, q + office.floors as f32 * office.floor_h);
        for dx in [-3.5f32, 3.5] {
            k.rod(v(ox + dx, top, oz), v(ox + dx, top + 1.2, oz), 0.14, [0.12, 0.12, 0.14], Steel, "sign post");
        }
        k.sign("CAPITAINERIE", v(ox, top + 1.9, oz + 0.1), 0.0, 0.7, [0.08, 0.14, 0.38], [0.97, 0.96, 0.92], Some([0.80, 0.10, 0.14]), "sign capitainerie");
    }
    // Monte-Carlo: lit rooftop letters of the Hotel de Paris (Place du Casino, north-east of the port), facing the start
    {
        let (hx, hz) = (88.0f32, -40.0f32);
        let gy = ground_y(hx, hz) + 11.0;
        let yaw = (-hx).atan2(65.0 - hz);
        k.letters("HOTEL DE PARIS", v(hx, gy, hz), yaw, 1.8, [1.0, 0.86, 0.55], 2.6, "sign hotel");
    }
    let _ = SODIUM;
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 8.0;
    kd::belvedere(k, v(-24.8, 8.7, 71.2), Dir::S, 2.4, co_core::MaterialId::Plaster, [0.95, 0.92, 0.84], [0.85, 0.20, 0.15], "harbour roof terrace");
    kd::biome_layers(k, kd::Biome::Riviera, 996, 8, 12);
}
