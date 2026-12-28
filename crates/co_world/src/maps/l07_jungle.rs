//! Mission 7 — 1985, Costa Sombra: jungle compound, dawn, rain.
//! South jungle (start). A river gorge between two 4 m ridges: the rope bridge
//! (stairs up, 15 m span) or the stepping-stone ford in the east ridge gap
//! (1 m jumps). North: the compound — command hut (2 floors), stilt hut with
//! the hostage, barracks, fuel depot, two ladder watchtowers, helipad (end).
//! Wave 2 (SETS-B): a LAYERED jungle — dark ground fronds and banana plants in front, mid trees
//! (bark trunk solids, buttress roots, clumped crowns, vines), a pale hazy far canopy ring outside
//! the bounds — plus thatched watchtowers, stilt huts, an old coffee plantation (drying sheds,
//! sacks, a secadero patio), mud and puddles (rainy season), and a UH-1 on the marked helipad.
use super::kit::*;
use super::kit_b as kb;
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

    // --- south jungle (mid layer: solid bark trunks, prop crowns; was cube trees)
    for (i, (x, z)) in [(-70.0f32, 80.0f32), (-50.0, 65.0), (-30.0, 75.0), (-12.0, 60.0), (12.0, 70.0), (30.0, 58.0), (50.0, 78.0), (72.0, 60.0), (-75.0, 50.0), (40.0, 46.0), (-40.0, 47.0), (80.0, 48.0)].into_iter().enumerate() {
        kb::jungle_tree(&mut k, x, z, 11.0 + 3.0 * kb::h01(i as u32 + 40), i as u32 + 1, true);
    }
    // --- compound trees (north edge + east)
    for (i, (x, z)) in [(-80.0f32, -20.0f32), (-75.0, -60.0), (80.0, -30.0), (75.0, -70.0), (70.0, 5.0), (-70.0, 5.0)].into_iter().enumerate() {
        kb::jungle_tree(&mut k, x, z, 12.0 + 2.0 * kb::h01(i as u32 + 70), i as u32 + 30, true);
    }
    let _ = (JUNGLE, DARK);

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
    // wave 5 (SETS5): a PROPS window pane in the north opening (cracks, shatters, shards crunch)
    super::kit_d::pane(&mut k, v(hx0 + 4.0, hy + 0.9, hz0 + 0.1), 1.5, 1.3, true, "hut pane");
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
    k.bot(v(17.0, 0.0, -10.0), PI, "guard", 0, &[v(17.0, 0.0, -10.0), v(17.0, 0.0, -50.0)]);
    dress(&mut k, t1, t2, hy);
    wave5(&mut k);
    k
}

/// SETS-B wave 2 set dressing. Props everywhere; solids only for trunks, logs, rocks, the drying
/// tables, sandbag nests and the Huey cabin (cover lines, F12). Checked with artifacts/sets-b/lvlcheck.
fn dress(k: &mut Kit, t1: f32, t2: f32, hy: f32) {
    // --- more mid trees (prop crowns; solid trunk where it stays off routes/patrols)
    let extra = [(-20.0f32, 86.0f32), (22.0, 84.0), (-22.0, 54.0), (24.0, 55.0), (-85.0, -82.0), (85.0, -85.0), (86.0, -50.0), (-88.0, -45.0)];
    for (i, (x, z)) in extra.into_iter().enumerate() {
        kb::jungle_tree(k, x, z, 10.0 + 4.0 * kb::h01(i as u32 + 90), i as u32 + 50, true);
    }
    // --- far canopy ring (background layer, outside the bounds)
    let mut seed = 200;
    for i in 0..5 {
        let t = -88.0 + i as f32 * 44.0;
        for (x, z) in [(t, -108.0f32), (108.0, t), (-108.0, t)] {
            kb::far_canopy(k, x, z, 46.0, 16.0 + 6.0 * kb::h01(seed), seed);
            seed += 1;
        }
    }
    // --- ground layer: fronds + banana plants along the paths and at tree feet
    let fr = [(-4.5f32, 76.0f32), (4.0, 73.0), (-4.0, 64.0), (4.5, 58.0), (-4.5, 47.0), (4.0, 46.5), (-62.0, -40.0)];
    for (i, (x, z)) in fr.into_iter().enumerate() {
        kb::fronds(k, x, z, 0.8 + 0.6 * kb::h01(i as u32 + 300), i as u32 + 7);
    }
    for (i, (x, z)) in [(-8.6f32, 71.8f32), (6.5, 61.0), (-38.0, -24.0), (65.0, -2.0)].into_iter().enumerate() {
        kb::banana(k, x, z, 2.6 + 1.2 * kb::h01(i as u32 + 400), i as u32);
    }
    // undergrowth mounds: the jungle floor south of the river (trail x≈0 kept clear) + compound edges
    // (wave 3: no mound on the Land Cruiser or the moved decor hut by the trail)
    let mut n = 0u32;
    for gz in 0..5 {
        for gx in 0..12 {
            let i = gz * 12 + gx;
            let x = -88.0 + gx as f32 * 16.0 + (kb::h01(i + 700) - 0.5) * 9.0;
            let z = 46.0 + gz as f32 * 10.0 + (kb::h01(i + 800) - 0.5) * 6.0;
            if x.abs() < 6.0 || CLEAR.iter().any(|&(cx, cz)| (x - cx).hypot(z - cz) < 6.5) {
                continue;
            }
            kb::undergrowth(k, x, z, 5.0 + 4.0 * kb::h01(i + 900), 1.3 + 1.4 * kb::h01(i + 950), i);
            n += 1;
        }
    }
    for (i, (x, z, w)) in [(-84.0f32, -10.0f32, 8.0f32), (-86.0, 8.0, 7.0), (86.0, 2.0, 8.0), (86.0, -20.0, 7.0), (84.0, -70.0, 8.0), (70.0, -86.0, 9.0), (40.0, -87.0, 8.0), (20.0, -88.0, 7.0), (-66.0, -88.0, 7.0), (-86.0, -34.0, 6.0), (-62.0, 9.0, 6.0), (62.0, 8.0, 6.0), (-86.0, -86.0, 7.0), (56.0, -40.0, 6.0), (-24.0, 8.0, 5.0), (24.0, 8.0, 5.0)].into_iter().enumerate() {
        kb::undergrowth(k, x, z, w, 1.8 + kb::h01(i as u32 + 990), n + i as u32);
    }
    // forest floor (leaf litter) sheets south of the river and on the ridge tops; the trail stays mud
    let litter = [0.24, 0.27, 0.13];
    kb::pbb(k, v(-90.0, -0.04, 40.0), v(-2.4, 0.01, 90.0), litter, Dirt, "leaf litter");
    kb::pbb(k, v(2.4, -0.04, 40.0), v(90.0, 0.01, 90.0), litter, Dirt, "leaf litter");
    for (x0, x1) in [(-90.0f32, 60.0f32), (66.0, 90.0)] {
        for (z0, z1) in [(35.0f32, 40.0f32), (15.0, 20.0)] {
            kb::pbb(k, v(x0, 4.0, z0), v(x1, 4.04, z1), [0.22, 0.34, 0.14], Dirt, "ridge moss");
        }
    }
    // earthen banks on the four ridge faces (steep wedge props) so the gorge stops reading as a wall;
    // gaps at the bridge stairs (x 0) and the ford (x 60..66)
    let bank = [0.32, 0.33, 0.18];
    for (x0, x1) in [(-90.0f32, -1.2f32), (1.2, 60.0), (66.0, 90.0)] {
        for (z, yaw) in [(40.75f32, -kb::Q), (34.25, kb::Q), (20.75, -kb::Q), (14.25, kb::Q)] {
            k.prop(kb::WEDGE, v((x0 + x1) * 0.5, 2.0, z), v(1.5, 4.0, x1 - x0), v(yaw, 0.0, 0.0), bank, Dirt, "earth bank");
        }
    }
    // shrubs along both ridge faces so the gorge reads as overgrown banks, not walls
    for i in 0..18 {
        let x = -86.0 + i as f32 * 10.0 + (kb::h01(i + 1100) - 0.5) * 4.0;
        if x.abs() < 4.0 || (58.0..68.0).contains(&x) {
            continue;
        }
        kb::undergrowth(k, x, 40.8, 6.0 + 3.0 * kb::h01(i + 1200), 2.4 + 1.2 * kb::h01(i + 1300), i + 1400);
        if (-6.0..38.0).contains(&(x + 5.0)) {
            continue;
        }
        kb::undergrowth(k, x + 5.0, 14.2, 6.0 + 3.0 * kb::h01(i + 1250), 2.0 + 1.2 * kb::h01(i + 1350), i + 1500);
    }
    // emergent canopy trees overhanging the trail and the compound edges (canopy layer)
    for (i, (x, z, h)) in [(-7.5f32, 75.0f32, 16.0f32), (8.0, 68.0, 17.0), (-8.0, 59.0, 15.0), (7.5, 50.0, 16.0), (-16.0, 84.0, 18.0), (17.0, 80.0, 15.0), (-36.0, 58.0, 18.0), (38.0, 66.0, 17.0), (-60.0, 52.0, 16.0), (58.0, 50.0, 18.0), (-80.0, 60.0, 17.0), (80.0, 84.0, 16.0), (-82.0, -60.0, 18.0), (82.0, -10.0, 17.0), (-60.0, -86.0, 16.0), (60.0, -60.0, 18.0)].into_iter().enumerate() {
        kb::canopy_tree(k, x, z, h, i as u32 + 1000);
    }
    // river rocks + rope bridge posts and sagging hand ropes
    for (i, (x, z)) in [(-30.0f32, 21.5f32), (-12.0, 33.5), (18.0, 22.0), (40.0, 33.0), (-55.0, 25.0), (75.0, 30.0)].into_iter().enumerate() {
        k.prop(kb::SPH, v(x, 0.3, z), v(2.2, 1.2, 1.6), v(kb::h01(i as u32) * 3.0, 0.0, 0.0), [0.40, 0.40, 0.36], Concrete, "river rock");
    }
    for (z, y) in [(20.0f32, r_top()), (35.0, r_top())] {
        for x in [-0.9f32, 0.9] {
            kb::rod(k, v(x, y, z), v(x, y + 1.6, z), 0.08, WOOD, Wood, "bridge post");
        }
    }
    for x in [-0.9f32, 0.9] {
        kb::rod(k, v(x, r_top() + 1.4, 20.0), v(x, r_top() + 0.9, 27.5), 0.03, [0.55, 0.45, 0.30], Fabric, "hand rope");
        kb::rod(k, v(x, r_top() + 0.9, 27.5), v(x, r_top() + 1.4, 35.0), 0.03, [0.55, 0.45, 0.30], Fabric, "hand rope");
    }

    // --- F12 cover: fallen logs, boulders, sandbag nests, drum stacks
    for (x0, z0, x1, z1) in [(3.0f32, 63.0f32, 4.0f32, 69.0f32), (-4.2, 52.0, -3.2, 57.0), (-72.0, -55.0, -71.0, -49.0)] {
        k.cbx(v(x0, 0.0, z0), v(x1, 0.9, z1), Wood, [0.36, 0.28, 0.20], "fallen log");
        let along_z = (z1 - z0) > (x1 - x0);
        let d = if along_z { v(0.0, 0.0, 1.0) } else { v(1.0, 0.0, 0.0) };
        k.prop(kb::CYL, v((x0 + x1) * 0.5, 0.48, (z0 + z1) * 0.5), v(1.05, (z1 - z0).max(x1 - x0) + 0.3, 1.0), kb::orient(d), [0.36, 0.28, 0.20], Wood, "log");
    }
    k.cbx(v(-84.5, 0.0, -57.0), v(-82.5, 1.4, -55.0), Concrete, [0.42, 0.42, 0.38], "boulder");
    // ammo crate stacks (US surplus olive crates)
    for (x0, z0) in [(-21.3f32, -31.3f32), (-53.0, -84.0)] {
        k.cbx(v(x0, 0.0, z0), v(x0 + 1.6, 1.0, z0 + 1.6), Wood, [0.32, 0.36, 0.22], "ammo crates");
        kb::pb(k, v(x0 + 0.8, 1.3, z0 + 0.8), v(1.0, 0.6, 0.7), [0.30, 0.34, 0.20], Wood, "ammo crate");
    }
    // firewood piles by the huts (cover on the hut / barracks walk)
    for (x0, z0, x1, z1) in [(-55.0f32, -34.0f32, -52.0f32, -32.5f32), (-66.0, -34.0, -63.5, -32.5), (-41.0, -25.0, -39.5, -23.0)] {
        k.cbx(v(x0, 0.0, z0), v(x1, 1.1, z1), Wood, [0.42, 0.30, 0.18], "firewood");
        let along_x = (x1 - x0) >= (z1 - z0);
        let d = if along_x { v(1.0, 0.0, 0.0) } else { v(0.0, 0.0, 1.0) };
        for (j, y) in [0.25f32, 0.6, 0.95].into_iter().enumerate() {
            let off = if along_x { v(0.0, 0.0, (j as f32 - 1.0) * 0.4) } else { v((j as f32 - 1.0) * 0.4, 0.0, 0.0) };
            k.prop(kb::CYL, v((x0 + x1) * 0.5, y, (z0 + z1) * 0.5) + off, v(0.4, (x1 - x0).max(z1 - z0) + 0.2, 0.4), kb::orient(d), [0.48, 0.34, 0.20], Wood, "firewood log");
        }
    }
    k.prop(kb::SPH, v(-83.5, 0.6, -56.0), v(2.6, 1.9, 2.5), v(0.4, 0.0, 0.0), [0.42, 0.42, 0.38], Concrete, "boulder");
    for (x, z, w) in [(-70.0f32, -78.5f32, 4.0f32), (-31.0, -82.9, 6.0)] {
        k.cbx(v(x, 0.0, z), v(x + w, 1.0, z + 0.9), Sand, [0.55, 0.50, 0.35], "sandbags");
    }
    for (x0, z0) in [(33.5f32, 1.0f32), (-17.0, -84.5)] {
        k.cbx(v(x0, 0.0, z0), v(x0 + 2.0, 1.0, z0 + 2.0), SheetMetal, [0.25, 0.32, 0.20], "drum stack");
        for (dx, dz) in [(0.5f32, 0.5f32), (1.5, 0.5), (0.5, 1.5), (1.5, 1.5)] {
            k.prop(kb::CYL, v(x0 + dx, 0.5, z0 + dz), v(0.9, 1.0, 0.9), v(0.0, 0.0, 0.0), [0.25, 0.32, 0.20], SheetMetal, "oil drum");
        }
    }
    // --- plantation: two coffee drying sheds (solid tables) + secadero patio + stilt huts
    kb::drying_shed(k, 22.0, -23.0, 34.0, -17.0, 3.2);
    kb::drying_shed(k, -40.0, -31.0, -28.0, -27.0, 3.0);
    kb::pbb(k, v(20.0, 0.0, -33.0), v(36.0, 0.04, -26.0), [0.72, 0.70, 0.64], Concrete, "secadero");
    for i in 0..2 {
        kb::pbb(k, v(21.0, 0.04, -31.0 + i as f32 * 2.8), v(35.0, 0.09, -30.2 + i as f32 * 2.8), [0.45, 0.22, 0.12], Wood, "drying beans");
    }
    kb::stilt_hut(k, -80.0, -8.0, 6.0, 5.0, 2.4, 1);
    kb::stilt_hut(k, 80.0, -12.0, 5.0, 6.0, 2.6, 2);
    let lm = k.l.props.len();
    // hostage hut: thatch gable over its roof slab, plank lines, lit window
    kb::gable(k, -51.0, -31.0, -41.0, -23.0, hy + 2.7, 1.8, false, [0.62, 0.52, 0.30], Fabric, "thatch");
    for i in 0..3 {
        let y = hy + 0.5 + i as f32 * 0.6;
        kb::pbb(k, v(-50.05, y, -30.05), v(-41.95, y + 0.05, -23.95), [0.38, 0.28, 0.18], Wood, "plank line");
    }
    kb::tag_landmark(k, lm);
    // watchtowers: thatch cone on the roof slab, X braces, searchlight
    for (x, z, h) in [(-30.0f32, -5.0f32, t1), (30.0, -60.0, t2)] {
        let lm = k.l.props.len();
        kb::thatch_cone(k, x, z, h + 2.7, 2.4, 1.8);
        for (a, b) in [((-1.2f32, -1.2f32), (1.2f32, -1.2f32)), ((-1.2, 1.2), (1.2, 1.2)), ((-1.2, -1.2), (-1.2, 1.2)), ((1.2, -1.2), (1.2, 1.2))] {
            kb::beam(k, v(x + a.0, 0.3, z + a.1), v(x + b.0, h - 0.3, z + b.1), 0.1, WOOD, Wood, "tower brace");
        }
        k.prop(kb::CYL, v(x, h + 1.4, z - 1.3), v(0.5, 0.45, 0.5), kb::orient(v(0.0, 0.0, -1.0)), kb::INKY, Steel, "searchlight");
        kb::tag_landmark(k, lm);
    }
    // --- TACTICS cover posts next to patrol stops (F12)
    let olive = [0.32, 0.36, 0.22];
    for (x, y, z) in [(-30.0f32, 0.0f32, 51.4f32), (30.0, 0.0, 51.4), (61.5, 0.0, -6.5), (-56.0, 0.0, -21.4), (-20.0, 0.0, -61.4), (-8.0, 0.3, -74.6), (8.0, 0.3, -74.6), (18.4, 0.0, -8.8), (18.4, 0.0, -50.0)] {
        kb::cover_crate(k, x, y, z, 1.2, 1.2, 1.0, olive, false);
    }
    // a stilt hut in the spawn sightline + emergent canopy over the north ridge (layers read from J2/J3)
    // (wave 3: moved from (-15, 70) to (-11.5, 66) so its painted sign sits inside the start frame)
    kb::stilt_hut(k, HUT.0, HUT.1, 5.0, 4.0, 2.2, 3);
    for (i, (x, z, h)) in [(-24.0f32, 8.0f32, 19.0f32), (-46.0, 7.0, 18.0), (46.0, 8.0, 20.0)].into_iter().enumerate() {
        kb::canopy_tree(k, x, z, h, i as u32 + 1100);
    }

    // --- mud and puddles (rainy season)
    for (i, (x, z, rx, rz)) in [(0.0f32, 60.0f32, 3.0f32, 2.0f32), (1.0, 47.5, 2.0, 1.5), (18.0, 10.0, 4.0, 2.0), (40.0, 1.0, 2.5, 3.0), (-12.0, -25.0, 2.0, 3.5), (-30.0, -37.0, 4.0, 2.0), (-60.0, -38.0, 3.0, 1.8), (-76.0, -55.0, 1.8, 3.5), (-20.0, -86.0, 4.0, 1.5), (5.0, -60.0, 3.0, 2.5), (48.0, -9.0, 3.0, 1.5), (-40.0, -66.0, 2.5, 2.0)].into_iter().enumerate() {
        kb::mud(k, x, z, rx, rz, i as u32);
    }
    // --- helipad: markings, Huey (cabin solid hides the Vehicle box), windsock
    kb::helipad_marks(k, 0.0, 0.3, -80.0);
    k.cbx(v(4.8, 0.3, -85.5), v(7.2, 2.5, -82.5), SheetMetal, [0.27, 0.30, 0.20], "huey");
    let lm = k.l.props.len();
    kb::huey(k, 6.0, 0.3, -84.0, std::f32::consts::PI);
    kb::tag_landmark(k, lm);
    kb::windsock(k, 12.5, -73.5);
    // command hut: tin roof gable + radio antenna; barracks roof
    kb::gable(k, -10.5, -50.5, 10.5, -37.5, 9.6, 1.5, false, [0.50, 0.42, 0.34], SheetMetal, "tin roof");
    kb::rod(k, v(8.0, 9.6, -48.0), v(8.0, 15.0, -48.0), 0.04, [0.6, 0.6, 0.6], Steel, "radio antenna");
    kb::gable(k, -60.5, -70.5, -39.5, -57.5, 3.4, 1.4, false, [0.50, 0.42, 0.34], SheetMetal, "tin roof");
    letter(k);
}

/// Decor stilt hut by the trail and the parked Land Cruiser (both kept free of undergrowth mounds).
const HUT: (f32, f32) = (-11.5, 66.0);
const CRUISER: (f32, f32) = (7.0, 71.0);
const CLEAR: [(f32, f32); 2] = [HUT, CRUISER];

/// SETS-B2 wave 3 (G8, J19): hand-painted Spanish signs (plantation gate, hut, command post) and a period
/// vehicle — a 1970s Toyota Land Cruiser FJ40, the workhorse of Central American fincas and armies in 1985.
fn letter(k: &mut Kit) {
    let (cream, green, red) = ([0.84, 0.78, 0.60], [0.10, 0.26, 0.12], [0.62, 0.10, 0.07]);
    let post = [0.40, 0.30, 0.20];
    // plantation sign right of the trail, turned toward the start
    let (c, yaw) = (v(3.9, 1.75, 70.8), -0.35);
    let (bw, bh) = kb::sign(k, &[("FINCA SANTA ROSA", 0.24), ("CAFÉ DE ALTURA", 0.17)], c, yaw, green, cream, 0.0, "finca sign");
    kb::sign_posts(k, c, yaw, bw, bh, post);
    // decor stilt hut by the trail: a no-trespassing board on a stake at its path (left of the start frame;
    // on the hut wall it sat under the HUD objective panel)
    let (c, yaw) = (v(-5.0, 1.35, 71.0), 0.35);
    let (bw, bh) = kb::sign(k, &[("PROHIBIDO", 0.26), ("EL PASO", 0.26)], c, yaw, red, cream, 0.0, "hut sign");
    kb::sign_posts(k, c, yaw, bw, bh, post);
    // command hut: COMANDANCIA over the door (south face z -38)
    kb::sign(k, &[("COMANDANCIA", 0.3)], v(0.0, 2.78, -37.98), 0.0, cream, [0.30, 0.20, 0.12], 0.0, "hut sign");
    // the Land Cruiser parked by the finca sign, nose to the start (cover solid, off the trail)
    kb::land_cruiser(k, CRUISER.0, CRUISER.1, true, [0.55, 0.50, 0.34]);
}

fn r_top() -> f32 {
    4.0
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 16.0;
    // the shrine on the temple top (12 -> 16 m)
    kd::belvedere(k, v(50.0, 12.0, 58.3), Dir::S, 4.0, co_core::MaterialId::Concrete, [0.46, 0.48, 0.40], [0.30, 0.42, 0.24], "temple shrine");
    use crate::def::PropKind;
    kd::stepped_hill(k, 50.0, 62.0, 30.0, 5, 2.4, Dir::N, co_core::MaterialId::Concrete, [0.50, 0.52, 0.44], [0.30, 0.42, 0.24], Some([0.22, 0.42, 0.18]), "temple ruin");
    kd::biome_layers(k, kd::Biome::Jungle, 257, 10, 16);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Jungle, crate::def::Weather::Rain, 567);
    kd::phys(k, PropKind::ExplosiveBarrel, v(-46.0, 0.0, 42.0), 2.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-20.0, 0.0, 54.0), 2.20, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(8.0, 0.0, 42.0), 2.70, "w5 explosivebarrel");
    kd::phys(k, PropKind::ExplosiveBarrel, v(68.0, 0.0, 4.0), 2.30, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(14.0, 0.0, 68.0), 2.30, "w5 ammocrate");
    kd::phys(k, PropKind::FuelTank, v(-28.0, 0.0, 54.0), 0.0, "w5 fueltank");
}
