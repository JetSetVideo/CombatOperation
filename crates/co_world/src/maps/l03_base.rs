//! Mission 3 — 1963, Kingfisher Cay (Jamaica): island secret base, spring day, clear.
//! South: beach (start) and a mangrove swamp crossed by boardwalks. Compound
//! wall with a gate, a breach and an east wicket. Inside: two-floor control
//! bunker, 12 m transmitter platform (ladder), hangar, fuel tanks, prisoner hut.
//! North: the quay (end).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const WHITE: [f32; 3] = [0.93, 0.93, 0.88];
const PALM: [f32; 3] = [0.30, 0.55, 0.25];
const LAMP: [f32; 3] = [1.0, 0.92, 0.75];

/// Intro landmarks (CAMERA2): the radar dish on the transmitter platform; the volcano backdrop.
#[allow(dead_code)]
pub const LANDMARK: (f32, f32, f32, f32) = (23.0, 15.0, -28.0, 17.0);
#[allow(dead_code)]
pub const VOLCANO: (f32, f32, f32, f32) = (80.0, 65.0, -250.0, 140.0);

pub fn build() -> Kit {
    let mut k = Kit::new(3, "Kingfisher Cay", 90.0, 90.0, 40.0);
    // wave 3 (J12: 38-60 % of M3 over luma 200, planes merge): sand one step darker, sea one step deeper
    k.ground(Sand, srgb(0.85, 0.76, 0.52));

    // --- mangrove swamp + boardwalks (top 0.5 over water at 0.35)
    k.water(-90.0, 30.0, -22.1, 56.0, 0.35);
    k.water(-22.1, 30.0, -20.0, 30.0, 0.35);
    k.water(1.1, 30.0, 39.9, 56.0, 0.35);
    k.water(42.1, 30.0, 90.0, 56.0, 0.35);
    k.water(-20.0, 38.1, 1.1, 56.0, 0.35);
    k.water(-20.0, 30.0, 1.1, 35.9, 0.35);
    let wood = [0.55, 0.40, 0.25];
    k.cbx(v(-1.0, 0.0, 38.0), v(1.0, 0.5, 56.0), Wood, wood, "boardwalk");
    k.cbx(v(-22.0, 0.0, 36.0), v(1.0, 0.5, 38.0), Wood, wood, "boardwalk");
    k.cbx(v(-22.0, 0.0, 30.0), v(-20.0, 0.5, 36.0), Wood, wood, "boardwalk");
    k.cbx(v(40.0, 0.0, 30.0), v(42.0, 0.5, 56.0), Wood, wood, "boardwalk");
    // mangroves (props; a trunk solid keeps their LOS/cover role) + beach palms (props + trunk solid)
    for (i, (x, z)) in [(-40.0f32, 45.0f32), (-12.0, 48.0), (-30.0, 33.0), (10.0, 42.0), (25.0, 50.0), (60.0, 40.0), (-60.0, 50.0)].into_iter().enumerate() {
        k.mangrove(x, 0.35, z, 6.5, i as u32);
        k.cbx(v(x - 0.35, 0.0, z - 0.35), v(x + 0.35, 3.2, z + 0.35), Wood, [0.36, 0.28, 0.22], "set mangrove trunk");
    }
    for (i, (x, z)) in [(-50.0f32, 70.0f32), (-20.0, 80.0), (20.0, 68.0), (55.0, 75.0), (75.0, 62.0), (-75.0, 64.0)].into_iter().enumerate() {
        k.palm(x, z, 8.0 + (i % 3) as f32, i as f32 * 1.7);
        k.cbx(v(x - 0.2, 0.0, z - 0.2), v(x + 0.2, 3.5, z + 0.2), Wood, [0.48, 0.36, 0.24], "set palm trunk");
    }
    let _ = PALM;

    // --- compound wall + guard tower outside the gate
    k.wall(-90.0, 10.0, 90.0, 10.0, 0.0, 2.5, 0.4, Concrete, Some(srgb(WHITE[0], WHITE[1], WHITE[2])), &[wide_door(90.0, 6.0), wide_door(40.0, 2.5), door(131.0)]);
    for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        k.solid(v(8.0 + dx, 3.0, 14.0 + dz), v(0.25, 6.0, 0.25), Wood, "post");
    }
    k.slab(6.5, 12.5, 9.5, 15.5, 6.0, 0.2, Wood, "deck");
    k.cbx(v(6.5, 6.0, 12.5), v(9.5, 7.0, 12.6), Wood, wood, "railing");
    k.ladder(v(8.0, 0.0, 15.5 + 12.0 * 0.4), Dir::N, 6.0);

    // --- control bunker (2 floors + roof)
    let bunker = k.house(&House {
        x0: -45.0,
        z0: -40.0,
        x1: -20.0,
        z1: -22.0,
        floors: 2,
        wall: ReinforcedConcrete,
        color: Some(WHITE),
        doors: vec![(Side::S, 0.5), (Side::E, 0.5)],
        windows: 2,
        roof_access: true,
        tag: "bunker",
        ..Default::default()
    });
    let f1 = bunker.floor_y[1];
    k.door_leaf(v(-32.5, 0.0, -22.15), true);
    k.door_leaf(v(-20.15, 0.0, -31.0), false);
    k.cbx(v(-34.0, 0.0, -38.0), v(-26.0, 1.0, -37.0), Steel, [0.85, 0.35, 0.20], "console");
    k.cbx(v(-34.0, f1, -38.0), v(-26.0, f1 + 1.0, -37.0), Steel, [0.20, 0.45, 0.70], "console");
    k.inter(InteractiveKind::Radio, v(-30.0, 1.2, -37.5), v(1.0, 0.4, 0.5), SheetMetal, vec![]);
    k.inter(InteractiveKind::Document, v(-30.0, f1 + 1.05, -37.5), v(0.5, 0.1, 0.5), Fabric, vec![]);

    // --- transmitter: 4 steel legs, platform at 12 m, ladder from the south, dish + mast
    for (x, z) in [(20.0, -30.0), (26.0, -30.0), (20.0, -24.0), (26.0, -24.0)] {
        k.solid(v(x, 6.0, z), v(0.4, 12.0, 0.4), Steel, "leg");
    }
    k.slab(19.5, -30.5, 26.5, -23.5, 12.0, 0.3, Steel, "platform");
    k.ladder(v(23.0, 0.0, -23.5 + 24.0 * 0.4), Dir::N, 12.0);
    k.cbx(v(21.0, 12.0, -29.5), v(25.0, 14.5, -28.8), SheetMetal, [0.95, 0.95, 0.95], "dish");
    k.solid(v(20.0, 17.0, -30.0), v(0.3, 10.0, 0.3), Steel, "mast");

    // --- hangar (8 m, wide south door, east wicket)
    let tin = Some(srgb(0.55, 0.60, 0.55));
    k.wall(30.0, -45.0, 65.0, -45.0, 0.0, 8.0, 0.4, SheetMetal, tin, &[Gap { at: 17.5, w: 8.0, sill: 0.0, top: 6.0, glass: false }]);
    k.wall(30.0, -75.0, 65.0, -75.0, 0.0, 8.0, 0.4, SheetMetal, tin, &[window(10.0, 3.0), window(25.0, 3.0)]);
    k.wall(30.2, -74.8, 30.2, -45.2, 0.0, 8.0, 0.4, SheetMetal, tin, &[]);
    k.wall(64.8, -74.8, 64.8, -45.2, 0.0, 8.0, 0.4, SheetMetal, tin, &[door(15.0)]);
    k.slab(30.0, -75.0, 65.0, -45.0, 8.3, 0.3, SheetMetal, "roof");
    k.inter(InteractiveKind::Vehicle, v(47.0, 1.2, -62.0), v(10.0, 2.4, 8.0), SheetMetal, vec![]); // seaplane
    k.crates(36.0, -70.0, 4, 1.2, 2);
    k.crates(52.0, -50.0, 3, 1.2, 0);

    // --- fuel tanks + barrels, blast walls
    k.cbx(v(-6.0, 0.0, -56.0), v(-1.0, 5.0, -51.0), Steel, [0.85, 0.20, 0.18], "tank");
    k.cbx(v(2.0, 0.0, -56.0), v(7.0, 5.0, -51.0), Steel, [0.95, 0.95, 0.92], "tank");
    for (x, z) in [(-2.0, -48.0), (-1.0, -48.0), (4.0, -48.5), (9.0, -54.0)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::GasCanister, v(8.0, 0.3, -48.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);
    for (x, z, w) in [(-10.0, -8.0, 6.0), (6.0, -12.0, 6.0), (-8.0, -30.0, 5.0), (8.0, -38.0, 5.0), (-30.0, -60.0, 8.0), (20.0, -65.0, 6.0)] {
        k.cbx(v(x, 0.0, z), v(x + w, 1.2, z + 0.8), Concrete, WHITE, "blast wall");
    }

    // --- prisoner hut
    k.house(&House { x0: -70.0, z0: -10.0, x1: -60.0, z1: -2.0, doors: vec![(Side::E, 0.5)], stairs: false, parapet: false, wall: Wood, slab: Wood, color: Some([0.60, 0.45, 0.30]), tag: "hut", ..Default::default() });
    k.door_leaf(v(-60.15, 0.0, -6.0), false);

    // --- quay (end) + sea
    k.cbx(v(-20.0, 0.0, -88.0), v(20.0, 1.0, -76.0), Concrete, [0.70, 0.70, 0.68], "quay");
    k.steps(v(0.0, 0.0, -76.0 + 3.0 * STEP_RUN), Dir::N, 4.0, 1.0, STEP_RISE, STEP_RUN, Concrete, "stairs");
    k.water(-90.0, -90.0, -20.1, -76.0, 0.4);
    k.water(20.1, -90.0, 90.0, -76.0, 0.4);
    k.water(-20.0, -90.0, 20.0, -88.1, 0.4);
    k.inter(InteractiveKind::Vehicle, v(28.0, 0.4, -83.0), v(3.0, 1.5, 9.0), SheetMetal, vec![]); // launch

    // --- lights + power
    let mut lamps = vec![];
    for (i, p) in [v(0.0, 4.0, 8.0), v(-32.0, 3.0, -30.0), v(-32.0, f1 + 2.6, -30.0), v(47.0, 7.5, -60.0), v(0.0, 4.0, -70.0)].into_iter().enumerate() {
        lamps.push(k.lamp(p, LAMP, 60_000.0, 14.0, None, i == 3, false));
    }
    k.circuit(v(12.0, 0.0, -52.0), v(-19.8, 1.4, -27.0), &lamps, Some(v(-32.0, f1 + 3.6, -22.0)));
    k.inter(InteractiveKind::Alarm, v(1.0, 3.0, 10.3), v(0.3, 0.3, 0.2), SheetMetal, vec![]);

    // --- spawn, end, objectives
    k.spawn(v(0.0, 0.0, 78.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, 1.0, -84.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(-21.0, 0.5, 33.0), "mangrove path", false, 100);
    k.objective(2, ObjectiveKind::Sabotage, v(23.0, 12.0, -26.0), "transmitter", false, 250);
    k.objective(3, ObjectiveKind::Retrieve, v(-30.0, f1, -36.0), "reels", true, 100);
    k.objective(4, ObjectiveKind::Rescue, v(-65.0, 0.0, -6.0), "surveyor", true, 150);

    // --- bots
    k.bot(v(8.0, 6.0, 14.0), PI, "sentry", 2, &[]);
    k.bot(v(0.0, 0.0, 6.0), PI, "guard", 1, &[v(-6.0, 0.0, 6.0), v(6.0, 0.0, 6.0)]);
    k.bot(v(0.0, 0.5, 45.0), PI, "guard", 1, &[v(0.0, 0.5, 52.0), v(0.0, 0.5, 39.0), v(-15.0, 0.5, 37.0)]);
    k.bot(v(0.0, 0.0, -15.0), PI, "guard", 1, &[v(-15.0, 0.0, -15.0), v(15.0, 0.0, -15.0), v(15.0, 0.0, -45.0), v(15.0, 0.0, -16.0)]);
    k.bot(v(-32.0, 0.0, -30.0), PI, "guard", 1, &[v(-28.0, 0.0, -26.0), v(-36.0, 0.0, -35.0)]);
    k.bot(v(-30.0, f1, -30.0), PI, "guard", 1, &[v(-26.0, f1, -26.0), v(-36.0, f1, -35.0)]);
    k.bot(v(24.0, 12.0, -25.0), PI, "guard", 2, &[]);
    k.bot(v(47.0, 0.0, -52.0), PI, "guard", 1, &[v(40.0, 0.0, -55.0), v(58.0, 0.0, -70.0)]);
    k.bot(v(-55.0, 0.0, -6.0), PI, "guard", 1, &[v(-55.0, 0.0, -15.0), v(-55.0, 0.0, 5.0)]);
    k.bot(v(23.0, 0.0, -36.0), PI, "civilian", 0, &[]);
    k.bot(v(0.0, 1.0, -80.0), PI, "guard", 2, &[v(-15.0, 1.0, -80.0), v(15.0, 1.0, -80.0)]);
    k.bot(v(-20.0, 0.0, -62.0), PI, "guard", 0, &[v(-20.0, 0.0, -62.0), v(10.0, 0.0, -66.0)]);
    // F12: cover next to the open patrol stops (sandbagged crates)
    for q in [v(-15.0, 0.0, -15.0), v(15.0, 0.0, -45.0), v(40.0, 0.0, -55.0), v(-55.0, 0.0, -15.0), v(-15.0, 1.0, -80.0), v(15.0, 1.0, -80.0), v(10.0, 0.0, -66.0)] {
        k.post_cover(q, [0.62, 0.56, 0.40], Wood);
    }
    dress(&mut k, f1);
    wave5(&mut k);
    k
}

/// Set dressing (SETS-A, wave 2): Kingfisher Cay 1963 — palms, mangroves, irregular shoreline + reef, volcano
/// backdrop, transmitter radar dish + lattice, Obsidian base details (tanks, hangar roof, seaplane, launch, signs,
/// searchlight, jeep), fishing canoes. Props only except a few `set ...` solids off the routes.
fn dress(k: &mut Kit, f1: f32) {
    use co_core::Vec3;
    use std::f32::consts::{FRAC_PI_2, PI};
    let white = [0.93, 0.93, 0.88];
    let steel = [0.42, 0.45, 0.48];
    // ------------------------------------------------------------ shoreline + sea
    let sea = [0.02, 0.36, 0.55];
    let lagoon = [0.30, 0.75, 0.72];
    k.sheet(-700.0, 96.0, 700.0, 700.0, 0.03, sea, Water, "sea");
    k.sheet(-700.0, -700.0, 700.0, -91.0, 0.03, sea, Water, "sea");
    k.sheet(-700.0, -91.0, -96.0, 96.0, 0.03, sea, Water, "sea");
    k.sheet(96.0, -91.0, 700.0, 96.0, 0.03, sea, Water, "sea");
    // shallow lagoon band + irregular sand spits and coves along the south beach
    for i in 0..12u32 {
        let x = -110.0 + i as f32 * 20.0 + jitter(i) * 6.0;
        let w = 16.0 + jitter(i + 30) * 14.0;
        let d = 6.0 + jitter(i + 60) * 8.0;
        if i % 2 == 0 {
            k.prop(PropShape::Sphere, v(x, 0.0, 95.0), v(w, 0.12, d), v(jitter(i + 90), 0.0, 0.0), lagoon, Water, "lagoon");
        } else {
            k.prop(PropShape::Sphere, v(x, 0.0, 97.0), v(w, 0.14, d * 1.4), v(jitter(i + 90), 0.0, 0.0), [0.88, 0.79, 0.55], Sand, "sand spit");
        }
        k.prop(PropShape::Box, v(x, 0.05, 99.5 + jitter(i + 7) * 3.0), v(w * 0.8, 0.04, 0.5), v(jitter(i + 3) * 0.4, 0.0, 0.0), [0.97, 0.98, 0.97], Water, "surf");
    }
    // reef + rocks off the beach and around the quay
    for i in 0..10u32 {
        let x = -85.0 + i as f32 * 19.0 + jitter(i + 200) * 6.0;
        let z = 104.0 + jitter(i + 210) * 10.0;
        let s = 1.2 + jitter(i + 220) * 2.2;
        k.rock(v(x, 0.2, z), v(s * 2.0, s, s * 1.5), jitter(i + 230) * 3.0, [0.55, 0.52, 0.46]);
    }
    for (x, z) in [(-24.0f32, -84.0f32), (24.5, -78.0), (-40.0, -80.0), (45.0, -86.0)] {
        k.rock(v(x, 0.3, z), v(3.0, 1.6, 2.2), x * 0.1, [0.50, 0.48, 0.44]);
    }
    // ------------------------------------------------------------ beach dressing: palms, canoes, nets
    for (i, (x, z)) in [(-82.0f32, 84.0f32), (-62.0, 86.0), (-36.0, 88.0), (-6.0, 89.0), (32.0, 86.0), (44.0, 66.0), (66.0, 86.0), (84.0, 72.0), (-86.0, 40.0), (86.0, 30.0), (-86.0, -20.0), (86.0, -30.0), (-70.0, 20.0), (70.0, 0.0), (-80.0, -60.0), (78.0, -64.0)].into_iter().enumerate() {
        k.palm(x, z, 7.5 + (i % 4) as f32 * 1.2, i as f32 * 2.3 + 0.4);
    }
    for (x, z, yaw) in [(-30.0f32, 86.0f32, 0.3f32), (-26.5, 87.0, 0.1), (48.0, 88.0, -0.4)] {
        k.prop(PropShape::Capsule, v(x, 0.35, z), v(1.1, 4.6, 0.8), v(yaw, FRAC_PI_2, 0.0), [0.55, 0.32, 0.18], Wood, "canoe");
        k.prop(PropShape::Capsule, v(x, 0.55, z), v(0.9, 4.2, 0.4), v(yaw, FRAC_PI_2, 0.0), [0.78, 0.25, 0.18], Wood, "canoe stripe");
    }
    k.rod(v(-36.0, 0.0, 82.0), v(-36.0, 2.2, 82.0), 0.12, [0.45, 0.32, 0.20], Wood, "net pole");
    k.rod(v(-42.0, 0.0, 82.0), v(-42.0, 2.2, 82.0), 0.12, [0.45, 0.32, 0.20], Wood, "net pole");
    k.prop(PropShape::Box, v(-39.0, 1.5, 82.0), v(5.8, 1.3, 0.04), Vec3::ZERO, [0.70, 0.62, 0.45], Fabric, "drying net");
    // ------------------------------------------------------------ mangrove swamp: extra trees + reeds in the water
    for (i, (x, z)) in [(-80.0f32, 40.0f32), (-70.0, 34.0), (-52.0, 38.0), (-46.0, 53.0), (-8.0, 34.0), (16.0, 52.0), (32.0, 38.0), (52.0, 52.0), (72.0, 46.0), (84.0, 36.0), (-86.0, 52.0), (-30.0, 52.0)].into_iter().enumerate() {
        k.mangrove(x, 0.35, z, 4.5 + jitter(i as u32 + 300) * 2.5, 10 + i as u32);
    }
    for i in 0..14u32 {
        let x = -84.0 + i as f32 * 12.5 + jitter(i + 400) * 4.0;
        if (-24.0..3.0).contains(&x) || (38.0..44.0).contains(&x) {
            continue;
        }
        k.prop(PropShape::Cone, v(x, 0.9, 31.5 + jitter(i + 410) * 3.0), v(1.6, 1.8, 1.4), Vec3::ZERO, [0.45, 0.58, 0.28], Wood, "reeds");
    }
    // irregular swamp shore on the beach side: sand lobes over the straight water edge (z 56) + mud on the far edge
    for i in 0..22u32 {
        let x = -88.0 + i as f32 * 8.4 + jitter(i + 700) * 3.0;
        if (-3.0..3.0).contains(&x) || (37.5..44.5).contains(&x) {
            continue;
        }
        let w = 7.0 + jitter(i + 710) * 6.0;
        k.prop(PropShape::Sphere, v(x, 0.36, 56.0 - jitter(i + 720) * 3.5), v(w, 0.08, 3.0 + jitter(i + 730) * 4.0), v(jitter(i + 740), 0.0, 0.0), [0.85, 0.76, 0.52], Sand, "sand lobe");
        if i % 2 == 0 {
            k.prop(PropShape::Sphere, v(x + 3.0, 0.36, 30.0 + jitter(i + 750) * 3.0), v(w * 0.8, 0.08, 3.0 + jitter(i + 760) * 3.0), v(jitter(i + 770), 0.0, 0.0), [0.52, 0.46, 0.32], Dirt, "mud lobe");
        }
    }
    // palms in the start view (props only)
    for (i, (x, z)) in [(-12.0f32, 66.0f32), (9.0, 62.0), (30.0, 64.0), (-34.0, 64.0), (-4.0, 60.0), (46.0, 60.0)].into_iter().enumerate() {
        k.palm(x, z, 7.0 + (i % 3) as f32 * 1.5, i as f32 * 2.1 + 1.0);
    }
    // boardwalk posts + rope rails (props)
    for z in [40.0f32, 44.0, 48.0, 52.0] {
        for x in [-1.1f32, 1.1] {
            k.rod(v(x, 0.0, z), v(x, 1.3, z), 0.14, [0.45, 0.32, 0.20], Wood, "post");
        }
    }
    // ------------------------------------------------------------ compound wall: barbed wire + warning signs
    for x0 in [-88.0f32, -30.0, 20.0, 60.0] {
        k.rod(v(x0, 2.75, 10.0), v(x0 + 22.0, 2.75, 10.0), 0.05, [0.20, 0.20, 0.20], Steel, "barbed wire");
        k.rod(v(x0, 3.0, 10.0), v(x0 + 22.0, 3.0, 10.0), 0.05, [0.20, 0.20, 0.20], Steel, "barbed wire");
    }
    for x in [-30.0f32, 20.0, 60.0] {
        k.pbx(v(x - 0.8, 1.2, 10.22), v(x + 0.8, 2.0, 10.27), [0.90, 0.15, 0.12], SheetMetal, "danger sign");
        k.pbx(v(x - 0.6, 1.5, 10.27), v(x + 0.6, 1.7, 10.29), [0.97, 0.95, 0.88], SheetMetal, "danger sign");
    }
    // watchtower roof
    k.prop(PropShape::Cone, v(8.0, 8.2, 14.0), v(4.6, 1.6, 4.6), v(PI * 0.25, 0.0, 0.0), [0.60, 0.48, 0.30], Wood, "thatch roof");
    for (dx, dz) in [(-1.3f32, -1.3f32), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
        k.rod(v(8.0 + dx, 6.0, 14.0 + dz), v(8.0 + dx, 7.5, 14.0 + dz), 0.12, [0.45, 0.32, 0.20], Wood, "post");
    }
    k.prop(PropShape::Cylinder, v(9.2, 7.0, 12.6), v(0.7, 0.6, 0.7), v(0.0, -1.2, 0.0), [0.85, 0.85, 0.80], Steel, "searchlight");
    // ------------------------------------------------------------ transmitter: lattice braces, radar dish, mast aerials
    for (a, b) in [((20.0f32, -30.0f32), (26.0f32, -30.0f32)), ((20.0, -24.0), (26.0, -24.0)), ((20.0, -30.0), (20.0, -24.0)), ((26.0, -30.0), (26.0, -24.0))] {
        for (y0, y1) in [(0.5f32, 6.0f32), (6.0, 11.5)] {
            k.rod(v(a.0, y0, a.1), v(b.0, y1, b.1), 0.12, steel, Steel, "lattice");
            k.rod(v(b.0, y0, b.1), v(a.0, y1, a.1), 0.12, steel, Steel, "lattice");
        }
    }
    let lm0 = k.l.props.len(); // radar dish props tagged `landmark` (CAMERA3)
    let dish_c = v(23.0, 15.4, -29.3);
    k.prop(PropShape::Sphere, dish_c, v(5.6, 5.6, 1.1), v(0.0, -0.45, 0.0), [0.95, 0.95, 0.93], SheetMetal, "radar dish");
    k.prop(PropShape::Cylinder, dish_c + v(0.0, 0.5, 1.1), v(0.5, 0.25, 0.5), v(0.0, -0.45 + FRAC_PI_2, 0.0), [0.20, 0.20, 0.22], Steel, "dish hub");
    k.rod(dish_c + v(0.0, 0.4, 0.5), dish_c + v(0.0, 1.6, 2.9), 0.1, steel, Steel, "feed horn");
    k.rod(dish_c + v(-1.8, 1.4, 0.3), dish_c + v(0.0, 1.6, 2.9), 0.06, steel, Steel, "feed strut");
    k.rod(dish_c + v(1.8, 1.4, 0.3), dish_c + v(0.0, 1.6, 2.9), 0.06, steel, Steel, "feed strut");
    k.rod(v(23.0, 12.0, -29.2), dish_c, 0.35, steel, Steel, "dish pedestal");
    retag(k, lm0, "landmark");
    for y in [16.0f32, 18.5, 21.0] {
        k.prop(PropShape::Box, v(20.0, y, -30.0), v(2.6, 0.08, 0.08), Vec3::ZERO, steel, Steel, "aerial");
    }
    k.glow(PropShape::Sphere, v(20.0, 22.2, -30.0), Vec3::splat(0.4), Vec3::ZERO, [1.0, 0.15, 0.1], 4.0, "beacon");
    for (dx, dz) in [(-4.0f32, 0.0f32), (4.0, 0.0), (0.0, 4.0)] {
        k.rod(v(20.0, 21.0, -30.0), v(20.0 + dx, 12.0, -30.0 + dz), 0.04, [0.15, 0.15, 0.15], Steel, "guy wire");
    }
    // ------------------------------------------------------------ bunker: roof radar + vents + stripes
    k.pbx(v(-45.05, 0.0, -22.1), v(-19.95, 0.5, -21.95), [0.90, 0.75, 0.10], Concrete, "hazard stripe");
    k.rod(v(-42.0, f1 + 3.4, -38.5), v(-42.0, f1 + 7.0, -38.5), 0.2, steel, Steel, "antenna");
    k.prop(PropShape::Box, v(-42.0, f1 + 7.2, -38.5), v(4.0, 0.6, 0.25), v(0.4, 0.0, 0.0), [0.85, 0.85, 0.82], SheetMetal, "radar antenna");
    for x in [-40.0f32, -26.0] {
        k.prop(PropShape::Cylinder, v(x, f1 + 3.8, -39.2), v(0.8, 0.9, 0.8), Vec3::ZERO, steel, Steel, "vent");
    }
    // ------------------------------------------------------------ fuel tanks (cylinders around the box solids)
    for (x, c) in [(-3.5f32, [0.85f32, 0.20, 0.18]), (4.5, [0.95, 0.95, 0.92])] {
        k.prop(PropShape::Cylinder, v(x, 2.55, -53.5), v(7.2, 5.1, 7.2), Vec3::ZERO, c, Steel, "fuel tank");
        k.prop(PropShape::Sphere, v(x, 5.1, -53.5), v(7.2, 1.4, 7.2), Vec3::ZERO, c, Steel, "tank roof");
        k.rod(v(x + 3.65, 0.0, -53.5), v(x + 3.65, 5.4, -53.5), 0.1, [0.25, 0.25, 0.25], Steel, "tank ladder");
    }
    k.rod(v(-3.5, 1.0, -49.9), v(4.5, 1.0, -49.9), 0.3, [0.30, 0.30, 0.32], Steel, "pipe");
    // ------------------------------------------------------------ hangar: low gable roof, doors, seaplane, sign
    k.gable_roof(30.0, -75.0, 65.0, -45.0, 8.3, 3.0, 0.6, false, [0.55, 0.60, 0.55], "hangar roof");
    k.pbx(v(34.0, 6.0, -44.9), v(43.6, 7.8, -44.7), [0.15, 0.15, 0.15], SheetMetal, "hangar sign");
    k.gbx(v(34.4, 6.5, -44.7), v(43.2, 7.3, -44.65), [0.95, 0.70, 0.20], 1.2, "hangar sign");
    let pc = v(47.0, 1.2, -62.0);
    k.prop(PropShape::Capsule, pc + v(0.0, 1.2, 0.0), v(1.6, 7.0, 1.6), v(0.0, FRAC_PI_2, 0.0), [0.85, 0.82, 0.70], SheetMetal, "seaplane fuselage");
    k.prop(PropShape::Box, pc + v(0.0, 2.1, -0.6), v(12.0, 0.15, 1.8), Vec3::ZERO, [0.80, 0.20, 0.15], SheetMetal, "seaplane wing");
    k.prop(PropShape::Box, pc + v(0.0, 1.2, 3.6), v(3.4, 0.12, 1.0), Vec3::ZERO, [0.80, 0.20, 0.15], SheetMetal, "seaplane tail");
    k.prop(PropShape::Box, pc + v(0.0, 1.9, 3.7), v(0.12, 1.4, 1.0), Vec3::ZERO, [0.80, 0.20, 0.15], SheetMetal, "seaplane fin");
    for sx in [-1.6f32, 1.6] {
        k.prop(PropShape::Capsule, pc + v(sx, -0.8, -0.3), v(0.6, 5.0, 0.6), v(0.0, FRAC_PI_2, 0.0), [0.30, 0.30, 0.32], SheetMetal, "seaplane float");
        k.rod(pc + v(sx, -0.6, -0.5), pc + v(sx * 0.4, 0.6, -0.5), 0.08, steel, Steel, "strut");
    }
    k.prop(PropShape::Cylinder, pc + v(0.0, 1.2, -3.6), v(1.8, 0.1, 1.8), v(0.0, FRAC_PI_2, 0.0), [0.20, 0.20, 0.22], Steel, "propeller");
    // launch at the quay
    let lc = v(28.0, 0.4, -83.0);
    k.prop(PropShape::Capsule, lc + v(0.0, 0.3, 0.0), v(2.8, 8.0, 1.6), v(0.0, FRAC_PI_2, 0.0), white, SheetMetal, "launch hull");
    k.pbx(lc + v(-1.0, 0.9, -1.0), lc + v(1.0, 2.2, 2.0), [0.88, 0.88, 0.84], SheetMetal, "launch cabin");
    k.gbx(lc + v(-1.02, 1.6, -0.6), lc + v(1.02, 2.0, 1.6), [0.60, 0.80, 0.90], 1.0, "launch windows");
    // quay bollards, crane and lamp heads
    for x in [-16.0f32, -6.0, 6.0, 16.0] {
        k.prop(PropShape::Cylinder, v(x, 1.3, -87.4), v(0.5, 0.6, 0.5), Vec3::ZERO, [0.15, 0.15, 0.18], Steel, "bollard");
    }
    k.rod(v(14.0, 1.0, -86.0), v(14.0, 7.0, -86.0), 0.4, [0.85, 0.65, 0.10], Steel, "crane");
    k.rod(v(14.0, 7.0, -86.0), v(21.0, 6.0, -86.0), 0.3, [0.85, 0.65, 0.10], Steel, "crane jib");
    k.rod(v(21.0, 6.0, -86.0), v(21.0, 2.5, -86.0), 0.03, [0.10, 0.10, 0.10], Steel, "crane hook");
    // ------------------------------------------------------------ base vehicles + oil drums (props)
    let olive = [0.36, 0.40, 0.28];
    let jc = v(-12.0, 0.0, -18.0);
    k.pbx(jc + v(-1.8, 0.45, -0.85), jc + v(1.8, 1.05, 0.85), olive, SheetMetal, "jeep body");
    k.pbx(jc + v(0.5, 1.05, -0.85), jc + v(0.6, 1.6, 0.85), olive, SheetMetal, "jeep windscreen");
    for (dx, dz) in [(-1.2f32, -0.95f32), (-1.2, 0.95), (1.2, -0.95), (1.2, 0.95)] {
        k.prop(PropShape::Cylinder, jc + v(dx, 0.38, dz), v(0.76, 0.3, 0.76), v(0.0, FRAC_PI_2, 0.0), [0.08, 0.08, 0.08], Rubber, "wheel");
    }
    // ------------------------------------------------------------ wave 3: period signs + a Land Rover (J19 G8)
    // landing board on the beach, turned to the start zone (white, red border, black capitals)
    {
        let (sx, sz) = (6.0f32, 67.0f32);
        let yaw = (-sx).atan2(81.5 - sz);
        let r = v(yaw.cos(), 0.0, -yaw.sin());
        for o in [-1.3f32, 1.3] {
            k.rod(v(sx, 0.0, sz) + r * o, v(sx, 2.6, sz) + r * o, 0.12, [0.45, 0.32, 0.20], Wood, "sign post");
        }
        k.sign("PRIVATE PROPERTY\nOBSIDIAN FOUNDATION\nNO LANDING", v(sx, 1.85, sz) + v(yaw.sin(), 0.0, yaw.cos()) * 0.08, yaw, 0.2, [0.06, 0.06, 0.07], [0.97, 0.96, 0.92], Some([0.82, 0.10, 0.12]), "sign landing");
    }
    // company board over the compound gate
    for x in [-4.0f32, 4.0] {
        k.rod(v(x, 2.5, 10.3), v(x, 4.4, 10.3), 0.14, [0.20, 0.20, 0.22], Steel, "sign post");
    }
    k.sign("OBSIDIAN FOUNDATION\nKINGFISHER CAY", v(0.0, 4.1, 10.4), 0.0, 0.42, [0.10, 0.10, 0.12], [0.96, 0.95, 0.90], Some([0.10, 0.10, 0.12]), "sign gate");
    // Esso roundel on the white fuel tank (1963 brand: red capitals in a blue-bordered white oval)
    k.prop(PropShape::Cylinder, v(4.5, 3.0, -49.86), v(5.0, 0.06, 2.4), v(0.0, FRAC_PI_2, 0.0), [0.05, 0.20, 0.60], SheetMetal, "sign esso");
    k.prop(PropShape::Cylinder, v(4.5, 3.0, -49.8), v(4.5, 0.06, 2.0), v(0.0, FRAC_PI_2, 0.0), [0.98, 0.98, 0.96], SheetMetal, "sign esso");
    k.letters("ESSO", v(4.5, 3.0, -49.78), 0.0, 1.2, [0.85, 0.08, 0.10], 0.0, "sign esso");
    // Land Rover Series IIA on the beach (British colony, 1963), angled towards the start
    k.land_rover(13.0, 0.0, 66.0, 0.8, [0.30, 0.40, 0.30], [0.80, 0.74, 0.58]);
    // ------------------------------------------------------------ backdrop: volcano + neighbouring cays
    k.volcano(80.0, -250.0, 150.0, 140.0);
    for (i, (x, z, r, h)) in [(-300.0f32, -260.0f32, 80.0f32, 40.0f32), (-380.0, 120.0, 90.0, 35.0), (330.0, 160.0, 70.0, 30.0)].into_iter().enumerate() {
        k.massif(x, z, r, h, 40 + i as u32, [0.18, 0.40, 0.22], [0.26, 0.48, 0.28]);
    }
    // jungle canopy on the island edges beyond the playable area
    for i in 0..24u32 {
        let a = i as f32 / 24.0 * std::f32::consts::TAU;
        let (x, z) = (a.sin() * 112.0, a.cos() * 112.0);
        if z > 80.0 || z < -80.0 {
            continue;
        }
        let r = 6.0 + jitter(i + 600) * 5.0;
        k.prop(PropShape::Sphere, v(x, r * 0.6, z), v(r * 2.2, r * 1.4, r * 2.0), Vec3::ZERO, if i % 2 == 0 { [0.16, 0.36, 0.18] } else { [0.22, 0.44, 0.22] }, Wood, "jungle canopy");
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 15.0;
    kd::belvedere(k, v(-39.2, 6.8, -38.8), Dir::S, 8.4, co_core::MaterialId::Concrete, [0.60, 0.60, 0.56], [0.95, 0.75, 0.10], "radar gantry");
    use crate::def::PropKind;
    kd::stepped_hill(k, -75.0, -35.0, 24.0, 4, 2.4, Dir::E, co_core::MaterialId::Concrete, [0.50, 0.50, 0.46], [0.95, 0.75, 0.10], Some([0.32, 0.50, 0.26]), "rocket bastion");
    kd::biome_layers(k, kd::Biome::Tropic, 822, 10, 14);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Tropic, crate::def::Weather::Clear, 912);
    kd::phys(k, PropKind::ExplosiveBarrel, v(22.0, 0.0, 66.0), 1.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(28.0, 0.0, -62.0), 1.00, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(12.0, 0.0, -74.0), 1.70, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-58.0, 0.0, -2.0), 2.20, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-74.0, 0.0, 12.0), 1.40, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(26.0, 0.0, 8.0), 2.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-16.0, 0.0, -74.0), 0.70, "w5 ammocrate");
    kd::phys(k, PropKind::FuelTank, v(50.0, 0.0, 12.0), 0.0, "w5 fueltank");
}
