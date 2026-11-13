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

pub fn build() -> Kit {
    let mut k = Kit::new(3, "Kingfisher Cay", 90.0, 90.0, 40.0);
    k.ground(Sand, srgb(0.90, 0.82, 0.58));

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
    for (x, z) in [(-40.0, 45.0), (-12.0, 48.0), (-30.0, 33.0), (10.0, 42.0), (25.0, 50.0), (60.0, 40.0), (-60.0, 50.0)] {
        k.tree(x, z, 6.0, 3.0, [0.22, 0.40, 0.20]);
    }
    for (x, z) in [(-50.0, 70.0), (-20.0, 80.0), (20.0, 68.0), (55.0, 75.0), (75.0, 62.0), (-75.0, 64.0)] {
        k.tree(x, z, 7.0, 2.4, PALM);
    }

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
    k.bot(v(-20.0, 0.0, -62.0), PI, "dog", 0, &[v(-20.0, 0.0, -62.0), v(10.0, 0.0, -66.0)]);
    k
}
