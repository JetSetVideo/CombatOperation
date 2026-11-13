//! Mission 7 — 1985, Costa Sombra: jungle compound, dawn, rain.
//! South jungle (start). A river gorge between two 4 m ridges: the rope bridge
//! (stairs up, 15 m span) or the stepping-stone ford in the east ridge gap
//! (1 m jumps). North: the compound — command hut (2 floors), stilt hut with
//! the hostage, barracks, fuel depot, two ladder watchtowers, helipad (end).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const JUNGLE: [f32; 3] = [0.18, 0.40, 0.20];
const DARK: [f32; 3] = [0.10, 0.28, 0.16];
const MUD: [f32; 3] = [0.45, 0.36, 0.25];
const WOOD: [f32; 3] = [0.50, 0.36, 0.22];
const FLOOD: [f32; 3] = [1.0, 0.92, 0.75];

fn watchtower(k: &mut Kit, x: f32, z: f32) -> f32 {
    let h = 6.0;
    for (dx, dz) in [(-1.2, -1.2), (1.2, -1.2), (-1.2, 1.2), (1.2, 1.2)] {
        k.cbx(v(x + dx - 0.12, 0.0, z + dz - 0.12), v(x + dx + 0.12, h + 2.5, z + dz + 0.12), Wood, WOOD, "post");
    }
    k.slab(x - 1.5, z - 1.5, x + 1.5, z + 1.5, h, 0.2, Wood, "deck");
    k.cbx(v(x - 1.5, h, z - 1.5), v(x + 1.5, h + 1.0, z - 1.4), Wood, WOOD, "railing");
    k.slab(x - 1.8, z - 1.8, x + 1.8, z + 1.8, h + 2.7, 0.2, Fabric, "roof");
    k.ladder(v(x, 0.0, z + 1.5 + 12.0 * 0.4), Dir::N, h);
    h
}

pub fn build() -> Kit {
    let mut k = Kit::new(7, "Costa Sombra Compound", 90.0, 90.0, 30.0);
    k.ground(Dirt, srgb(MUD[0], MUD[1], MUD[2]));
    let r = 4.0; // ridge height

    // --- river gorge: ridges with a gap at x 60..66 (ford), water between
    k.cbx(v(-90.0, 0.0, 35.0), v(60.0, r, 40.0), Dirt, [0.40, 0.33, 0.22], "ridge");
    k.cbx(v(66.0, 0.0, 35.0), v(90.0, r, 40.0), Dirt, [0.40, 0.33, 0.22], "ridge");
    k.cbx(v(-90.0, 0.0, 15.0), v(60.0, r, 20.0), Dirt, [0.40, 0.33, 0.22], "ridge");
    k.cbx(v(66.0, 0.0, 15.0), v(90.0, r, 20.0), Dirt, [0.40, 0.33, 0.22], "ridge");
    k.water(-90.0, 20.0, 90.0, 35.0, 0.4);
    // rope bridge: stairs up the south ridge, plank deck at ridge height, stairs down north
    k.steps(v(0.0, 0.0, 40.0 + 10.0 * STEP_RUN), Dir::N, 1.6, r, STEP_RISE, STEP_RUN, Dirt, "stairs");
    k.cbx(v(-0.8, r - 0.2, 20.0), v(0.8, r, 35.0), Wood, WOOD, "rope bridge");
    k.railing(-0.85, 20.0, -0.85, 35.0, r, Fabric);
    k.railing(0.85, 20.0, 0.85, 35.0, r, Fabric);
    k.steps(v(0.0, 0.0, 15.0 - 10.0 * STEP_RUN), Dir::S, 1.6, r, STEP_RISE, STEP_RUN, Dirt, "stairs");
    // stepping stones (1 m gaps = jumps)
    for i in 0..7 {
        let z1 = 35.0 - i as f32 * 2.2;
        k.cbx(v(62.4, 0.0, z1 - 1.2), v(63.6, 0.5, z1), Concrete, [0.45, 0.45, 0.42], "stone");
    }
    k.inter(InteractiveKind::Zipline, v(-40.0, r + 2.0, 27.5), v(0.1, 0.1, 15.0), Steel, vec![]);

    // --- south jungle
    for (x, z) in [(-70.0, 80.0), (-50.0, 65.0), (-30.0, 75.0), (-12.0, 60.0), (12.0, 70.0), (30.0, 58.0), (50.0, 78.0), (72.0, 60.0), (-75.0, 50.0), (40.0, 46.0), (-40.0, 47.0), (80.0, 48.0)] {
        k.tree(x, z, 10.0, 4.0, if (x as i32) % 2 == 0 { JUNGLE } else { DARK });
    }
    // --- compound trees (north edge + east)
    for (x, z) in [(-80.0, -20.0), (-75.0, -60.0), (80.0, -30.0), (75.0, -70.0), (70.0, 5.0), (-70.0, 5.0)] {
        k.tree(x, z, 10.0, 4.0, DARK);
    }

    // --- command hut (2 floors + roof), barracks, stilt hut
    let cmd = k.house(&House { x0: -10.0, z0: -50.0, x1: 10.0, z1: -38.0, floors: 2, floor_h: 3.2, wall: Wood, slab: Wood, color: Some(WOOD), doors: vec![(Side::S, 0.5)], windows: 2, glass: false, roof_access: true, tag: "command hut", ..Default::default() });
    let f1 = cmd.floor_y[1];
    k.door_leaf(v(0.0, 0.0, -38.15), true);
    k.cbx(v(2.0, f1, -48.0), v(6.0, f1 + 0.8, -47.0), Wood, [0.35, 0.25, 0.15], "map table");
    k.inter(InteractiveKind::Document, v(4.0, f1 + 0.85, -47.5), v(0.4, 0.05, 0.3), Fabric, vec![]);
    k.inter(InteractiveKind::Radio, v(-2.0, 1.0, -49.5), v(0.6, 0.4, 0.4), SheetMetal, vec![]);
    k.curtain(v(0.0, f1 + 1.4, -38.6), true, 2.2);
    k.house(&House { x0: -60.0, z0: -70.0, x1: -40.0, z1: -58.0, wall: Wood, slab: SheetMetal, color: Some([0.45, 0.42, 0.30]), doors: vec![(Side::E, 0.5)], windows: 2, glass: false, stairs: false, parapet: false, tag: "barracks", ..Default::default() });
    // stilt hut: floor at 2.4 on posts, walls, roof, ladder from the south
    let (hx0, hz0, hx1, hz1, hy) = (-50.0, -30.0, -42.0, -24.0, 2.4);
    for (x, z) in [(hx0, hz0), (hx1 - 0.2, hz0), (hx0, hz1 - 0.2), (hx1 - 0.2, hz1 - 0.2)] {
        k.cbx(v(x, 0.0, z), v(x + 0.2, hy, z + 0.2), Wood, WOOD, "stilt");
    }
    k.slab(hx0, hz0, hx1, hz1, hy, 0.2, Wood, "floor");
    let wcol = Some(srgb(0.55, 0.42, 0.28));
    k.wall(hx0, hz1 - 0.1, hx1, hz1 - 0.1, hy, 2.4, 0.2, Wood, wcol, &[door(4.0)]);
    k.wall(hx0, hz0 + 0.1, hx1, hz0 + 0.1, hy, 2.4, 0.2, Wood, wcol, &[opening(4.0, 1.5)]);
    k.wall(hx0 + 0.1, hz0 + 0.2, hx0 + 0.1, hz1 - 0.2, hy, 2.4, 0.2, Wood, wcol, &[]);
    k.wall(hx1 - 0.1, hz0 + 0.2, hx1 - 0.1, hz1 - 0.2, hy, 2.4, 0.2, Wood, wcol, &[window(2.8, 1.2)]);
    k.slab(hx0 - 0.5, hz0 - 0.5, hx1 + 0.5, hz1 + 0.5, hy + 2.7, 0.3, Fabric, "thatch");
    // 5 steps x 0.4 m run (rise 2.4 / 0.5 max) end flush with the floor slab edge at hz1
    // (was 6 x 0.4: a 0.4 m gap the agent fell through, CAMPAIGN r10m7).
    k.ladder(v(-46.0, 0.0, hz1 + 5.0 * 0.4), Dir::N, hy);

    // --- fuel depot + generator, sandbags, watchtowers
    k.cbx(v(40.0, 0.0, -20.0), v(46.0, 4.0, -14.0), Steel, [0.25, 0.35, 0.22], "fuel tank");
    k.cbx(v(50.0, 0.0, -20.0), v(56.0, 4.0, -14.0), Steel, [0.25, 0.35, 0.22], "fuel tank");
    for (x, z) in [(44.0, -11.0), (45.0, -11.0), (48.0, -10.5), (52.0, -11.0), (53.0, -11.0), (58.0, -16.0)] {
        k.barrel(x, 0.0, z);
    }
    k.inter(InteractiveKind::GasCanister, v(47.0, 0.3, -21.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);
    for (x, z, w) in [(-20.0, 5.0, 6.0), (14.0, 5.0, 6.0), (-6.0, -20.0, 5.0), (20.0, -30.0, 5.0), (-30.0, -45.0, 6.0), (30.0, -70.0, 6.0)] {
        k.cbx(v(x, 0.0, z), v(x + w, 0.9, z + 0.9), Sand, [0.55, 0.50, 0.35], "sandbags");
    }
    let t1 = watchtower(&mut k, -30.0, -5.0);
    let t2 = watchtower(&mut k, 30.0, -60.0);

    // --- helipad (end)
    k.cbx(v(-10.0, 0.0, -88.0), v(10.0, 0.3, -72.0), Concrete, [0.50, 0.50, 0.48], "helipad");
    k.inter(InteractiveKind::Vehicle, v(6.0, 1.5, -84.0), v(3.0, 3.0, 10.0), SheetMetal, vec![]);

    // --- lights (dawn rain): floods on the towers + hut lamps, all on the generator
    let mut lamps = vec![];
    lamps.push(k.lamp(v(-30.0, t1 + 2.2, -5.0), FLOOD, 400_000.0, 35.0, Some(v(0.3, -0.6, -1.0).normalize()), true, true));
    lamps.push(k.lamp(v(30.0, t2 + 2.2, -60.0), FLOOD, 400_000.0, 35.0, Some(v(-0.3, -0.6, 1.0).normalize()), false, true));
    lamps.push(k.lamp(v(0.0, 2.8, -44.0), [1.0, 0.75, 0.45], 50_000.0, 12.0, None, false, false));
    lamps.push(k.lamp(v(0.0, f1 + 2.6, -44.0), [1.0, 0.75, 0.45], 40_000.0, 10.0, None, false, false));
    lamps.push(k.lamp(v(-46.0, hy + 2.2, -27.0), [1.0, 0.75, 0.45], 30_000.0, 8.0, None, false, false));
    lamps.push(k.lamp(v(0.0, 4.0, -74.0), FLOOD, 80_000.0, 18.0, None, false, false));
    k.circuit(v(60.0, 0.0, -8.0), v(-9.6, 1.4, -44.0), &lamps, Some(v(0.0, 3.0, -37.9)));

    // --- spawn, end, objectives
    k.spawn(v(0.0, 0.0, 80.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, 0.3, -80.0), v(4.0, 1.0, 4.0));
    k.objective(1, ObjectiveKind::Reach, v(0.0, r, 27.5), "rope bridge", false, 100);
    k.objective(2, ObjectiveKind::Sabotage, v(48.0, 0.0, -12.0), "fuel depot", false, 250);
    k.objective(3, ObjectiveKind::Rescue, v(-46.0, hy, -27.0), "hostage in the stilt hut", false, 200);
    k.objective(4, ObjectiveKind::Retrieve, v(4.0, f1, -46.0), "codebook", true, 100);
    k.objective(5, ObjectiveKind::Eliminate, v(-4.0, 0.0, -44.0), "colonel", true, 150);

    // --- bots
    k.bot(v(0.0, 0.0, 50.0), PI, "guard", 1, &[v(-30.0, 0.0, 50.0), v(30.0, 0.0, 50.0)]);
    k.bot(v(0.0, 0.0, 8.0), PI, "guard", 2, &[v(-15.0, 0.0, 10.0), v(15.0, 0.0, 10.0)]);
    k.bot(v(63.0, 0.0, 12.0), PI, "guard", 1, &[v(63.0, 0.0, 12.0), v(63.0, 0.0, -5.0)]);
    k.bot(v(-30.0, t1, -5.4), PI, "sentry", 3, &[]);
    k.bot(v(30.0, t2, -60.4), 0.0, "sentry", 3, &[]);
    k.bot(v(-4.0, 0.0, -44.0), PI, "officer", 0, &[]);
    k.bot(v(4.0, f1, -42.0), PI, "guard", 1, &[v(7.0, f1, -40.0), v(8.0, f1, -45.0)]);
    k.bot(v(48.0, 0.0, -24.0), PI, "guard", 1, &[v(38.0, 0.0, -24.0), v(60.0, 0.0, -24.0), v(60.0, 0.0, -8.0), v(60.0, 0.0, -24.0)]);
    k.bot(v(-46.0, 0.0, -20.0), PI, "guard", 1, &[v(-56.0, 0.0, -20.0), v(-36.0, 0.0, -20.0)]);
    k.bot(v(-50.0, 0.0, -55.0), PI, "guard", 2, &[v(-50.0, 0.0, -55.0), v(-20.0, 0.0, -60.0)]);
    k.bot(v(0.0, 0.3, -76.0), PI, "guard", 2, &[v(-8.0, 0.3, -76.0), v(8.0, 0.3, -76.0)]);
    k.bot(v(17.0, 0.0, -10.0), PI, "dog", 0, &[v(17.0, 0.0, -10.0), v(17.0, 0.0, -50.0)]);
    k
}
