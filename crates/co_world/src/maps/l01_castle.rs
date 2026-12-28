//! Mission 1 — 1954, Werfen (Austria): mountain castle, winter night, snow.
//! South: snowy village + lower cable-car station (start). Middle: 6 m rock
//! plateau reached by a broad stair or an east ladder. North: walled castle
//! (gate, 7 m curtain walls with a wall-walk), keep (2 floors + roof), archive
//! tower (3 floors + roof sniper), upper cable-car station on the west ledge.
//! End: postern gate behind the castle.
//! Wave 2 (SETS-A): set dressing with `PropDef` — crag faces + scree, crenellations,
//! corner towers, gatehouse, round Bergfried (landmark), cable car (2 cables, pylon,
//! 2 cabins), snowy roofs, onion-dome church, snowy pines + forest, Alpine backdrop,
//! lit windows. Gameplay solids unchanged except the cube trees (now pines with a
//! trunk solid) and a few new `set ...` solids (towers, church, jeep, fountain).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::PI;

const STONE: [f32; 3] = [0.62, 0.60, 0.58];
const SNOW: [f32; 3] = [0.90, 0.92, 0.97];
const WARM: [f32; 3] = [1.0, 0.78, 0.45];
const ROCK: [f32; 3] = [0.42, 0.44, 0.50];
const ROOF: [f32; 3] = [0.36, 0.24, 0.20];
const WINDOW: [f32; 3] = [1.0, 0.72, 0.36];

/// Intro landmark (CAMERA2): the Bergfried, centre + height.
#[allow(dead_code)]
pub const LANDMARK: (f32, f32, f32, f32) = (-2.5, 18.0, -57.0, 31.0);

pub fn build() -> Kit {
    // Wave 3 (SETS-A2, J19): the HUD level name = the dossier's fortress (missions.rs: "above Werfen, the fortress
    // SCHLOSS KRAEHENFELS"); the intro recitatif keeps "WERFEN, AUSTRIA".
    let mut k = Kit::new(1, "Schloss Kraehenfels", 80.0, 90.0, 40.0);
    k.ground(Dirt, srgb(SNOW[0], SNOW[1], SNOW[2]));
    let p = 6.0; // plateau height

    // --- plateau + accesses
    k.cbx(v(-50.0, 0.0, -80.0), v(50.0, p, -10.0), Concrete, [0.80, 0.82, 0.86], "rock");
    k.steps(v(0.0, 0.0, -10.0 + 12.0 * 0.5), Dir::N, 4.0, p, 0.5, 0.5, Concrete, "stairs");
    k.ladder(v(45.0, 0.0, -10.0 + 12.0 * 0.4), Dir::N, p);
    // stair cheek walls (cover on the climb)
    k.cbx(v(-2.4, 0.0, -10.0), v(-2.0, 1.2, -4.0), Concrete, STONE, "wall");
    k.cbx(v(2.0, 0.0, -10.0), v(2.4, 1.2, -4.0), Concrete, STONE, "wall");

    // --- curtain walls (wall-walk on top at 13 m)
    let st = Some(srgb(STONE[0], STONE[1], STONE[2]));
    let gate = Gap { at: 35.0, w: 4.0, sill: 0.0, top: 4.5, glass: false };
    k.wall(-35.0, -25.75, 35.0, -25.75, p, 7.0, 1.5, Brick, st, &[gate]);
    k.wall(-35.0, -69.25, 35.0, -69.25, p, 7.0, 1.5, Brick, st, &[wide_door(35.0, 2.0)]);
    k.wall(-34.25, -68.5, -34.25, -26.5, p, 7.0, 1.5, Brick, st, &[]);
    k.wall(34.25, -68.5, 34.25, -26.5, p, 7.0, 1.5, Brick, st, &[]);
    // stairs up to the east wall-walk (inside, going north)
    k.steps(v(32.7, p, -30.0), Dir::N, 1.6, 7.0, 0.5, 0.5, Concrete, "stairs");
    // merlons on the south wall-walk (cover for the wall sentries)
    for i in 0..6 {
        let x = -30.0 + i as f32 * 12.0;
        k.cbx(v(x, 13.0, -25.2), v(x + 2.0, 14.0, -25.0), Brick, STONE, "merlon");
    }

    // --- keep (2 floors + roof), archive tower (3 floors + roof), cable-car station
    let keep_h = House { x0: -28.0, z0: -62.0, x1: -8.0, z1: -46.0, y0: p, floors: 2, floor_h: 3.2, color: Some(STONE), windows: 2, roof_access: true, tag: "keep", ..Default::default() };
    let tower_h = House { x0: 10.0, z0: -64.0, x1: 20.0, z1: -52.0, y0: p, floors: 3, floor_h: 3.2, color: Some(STONE), windows: 1, roof_access: true, tag: "tower", ..Default::default() };
    let station_h = House { x0: -48.0, z0: -40.0, x1: -40.0, z1: -30.0, y0: p, floors: 1, doors: vec![(Side::E, 0.5)], windows: 1, stairs: false, parapet: false, color: Some([0.55, 0.40, 0.30]), wall: Wood, slab: Wood, tag: "station", ..Default::default() };
    let keep = k.house(&keep_h);
    let tower = k.house(&tower_h);
    k.house(&station_h);
    k.inter(InteractiveKind::Vehicle, v(-44.0, p + 1.4, -27.5), v(2.4, 2.4, 3.0), SheetMetal, vec![]); // cable car cabin
    k.door_leaf(v(-18.0, p, -46.15), true);
    k.door_leaf(v(15.0, p, -52.15), true);
    k.curtain(v(-18.0, keep.floor_y[1] + 1.4, -46.6), true, 2.4);
    k.curtain(v(-12.0, keep.floor_y[0] + 1.4, -61.4), true, 2.0);

    // --- village (ground level)
    let inn_h = House { x0: -30.0, z0: 40.0, x1: -20.0, z1: 50.0, floors: 2, floor_h: 3.2, doors: vec![(Side::E, 0.5)], color: Some([0.86, 0.80, 0.66]), wall: Plaster, tag: "inn", ..Default::default() };
    let chalet_h = House { x0: 18.0, z0: 50.0, x1: 28.0, z1: 58.0, doors: vec![(Side::N, 0.5)], stairs: false, parapet: false, color: Some([0.70, 0.52, 0.36]), wall: Wood, tag: "chalet", ..Default::default() };
    let lower_h = House { x0: -45.0, z0: 15.0, x1: -35.0, z1: 25.0, doors: vec![(Side::E, 0.5)], stairs: false, parapet: false, color: Some(STONE), tag: "lower station", ..Default::default() };
    k.house(&inn_h);
    k.house(&chalet_h);
    k.house(&lower_h);
    // frozen pond (ice slab over water)
    k.cbx(v(2.0, 0.0, 20.0), v(12.0, 0.12, 30.0), Ice, [0.80, 0.92, 1.0], "ice");
    k.water(2.0, 20.0, 12.0, 30.0, 0.0);
    // snow drifts
    for (x, z, w, d) in [(-12.0, 62.0, 6.0, 1.5), (10.0, 66.0, 5.0, 1.5), (-6.0, 12.0, 4.0, 1.2), (14.0, 8.0, 4.0, 1.2), (-20.0, -2.0, 6.0, 1.4)] {
        k.cbx(v(x, 0.0, z), v(x + w, 0.8, z + d), Dirt, SNOW, "snowbank");
    }

    // --- power: generator in the courtyard -> switch -> castle lamps; alarm at the gate
    let mut castle_lamps = vec![];
    castle_lamps.push(k.lamp(v(-6.0, p + 4.0, -28.0), WARM, 140_000.0, 20.0, None, true, true));
    castle_lamps.push(k.lamp(v(6.0, p + 4.0, -28.0), WARM, 120_000.0, 18.0, None, false, false));
    castle_lamps.push(k.lamp(v(0.0, p + 3.5, -45.0), WARM, 120_000.0, 18.0, None, false, false));
    castle_lamps.push(k.lamp(v(-18.0, keep.floor_y[1] + 2.6, -54.0), WARM, 60_000.0, 10.0, None, false, false));
    castle_lamps.push(k.lamp(v(16.0, tower.floor_y[2] + 2.6, -58.0), WARM, 60_000.0, 10.0, None, false, false));
    k.circuit(v(26.0, p, -40.0), v(-8.3, p + 1.4, -50.0), &castle_lamps, Some(v(0.0, p + 4.8, -25.0)));
    // searchlight on the north-east corner of the wall-walk
    k.lamp(v(33.0, 14.5, -68.0), [0.85, 0.92, 1.0], 900_000.0, 60.0, Some(v(-0.4, -0.35, 1.0).normalize()), true, true);
    // village lamps (unswitched)
    k.lamp(v(-18.0, 3.5, 45.0), WARM, 100_000.0, 16.0, None, false, false);
    k.lamp(v(16.0, 3.5, 54.0), WARM, 100_000.0, 16.0, None, false, false);
    k.lamp(v(-34.0, 3.5, 20.0), WARM, 80_000.0, 14.0, None, false, false);
    for (x, y, z) in [(24.0, p, -44.0), (25.0, p, -45.0), (-38.0, p, -27.0), (-22.0, 0.0, 38.0)] {
        k.barrel(x, y, z);
    }
    k.inter(InteractiveKind::Radio, v(18.0, tower.floor_y[1] + 1.0, -62.5), v(0.6, 0.4, 0.4), SheetMetal, vec![]);
    k.inter(InteractiveKind::Safe, v(-26.5, p + 0.5, -60.0), v(0.8, 1.0, 0.8), Steel, vec![]);
    k.inter(InteractiveKind::Document, v(17.0, tower.floor_y[2] + 0.9, -56.0), v(0.3, 0.05, 0.4), Fabric, vec![]);

    // --- spawn, end, objectives (ids/kinds per MISSIONS-5)
    k.spawn(v(0.0, 0.0, 80.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, p, -76.0), v(4.0, 1.0, 3.0));
    k.objective(1, ObjectiveKind::Reach, v(-44.0, p, -35.0), "upper cable-car station", false, 100);
    k.objective(2, ObjectiveKind::Retrieve, v(17.0, tower.floor_y[2], -56.0), "archive tower microfilm", false, 200);
    k.objective(3, ObjectiveKind::Eliminate, v(-14.0, p, -54.0), "officer in the keep", true, 150);
    k.objective(4, ObjectiveKind::StayUndetected, v(0.0, p, -76.0), "stay undetected", true, 200);

    // --- bots
    k.bot(v(0.0, p, -20.0), PI, "guard", 1, &[v(-8.0, p, -20.0), v(8.0, p, -20.0)]);
    k.bot(v(0.0, p, -40.0), PI, "guard", 1, &[v(-5.0, p, -35.0), v(5.0, p, -42.0), v(28.0, p, -35.0)]);
    k.bot(v(34.25, 13.0, -40.0), PI, "sentry", 2, &[v(34.25, 13.0, -30.0), v(34.25, 13.0, -66.0)]);
    k.bot(v(15.0, tower.floor_y[3], -58.0), PI, "sniper", 4, &[]);
    k.bot(v(-14.0, p, -54.0), PI, "officer", 0, &[]);
    k.bot(v(-14.0, keep.floor_y[1], -50.0), PI, "guard", 1, &[v(-12.0, keep.floor_y[1], -56.0), v(-20.0, keep.floor_y[1], -50.0)]);
    k.bot(v(0.0, 0.0, 40.0), PI, "guard", 1, &[v(-10.0, 0.0, 40.0), v(10.0, 0.0, 35.0), v(10.0, 0.0, 55.0)]);
    k.bot(v(4.0, 0.0, 2.0), PI, "guard", 2, &[v(-6.0, 0.0, 2.0), v(6.0, 0.0, 2.0)]);
    k.bot(v(-38.0, p, -24.0), PI, "guard", 1, &[v(-38.0, p, -24.0), v(-38.0, p, -50.0)]);
    k.bot(v(-15.0, 0.0, 30.0), PI, "guard", 0, &[v(-15.0, 0.0, 30.0), v(-25.0, 0.0, 30.0)]);

    // F12: cover next to the patrol stops TACTICS reported in the open (crates / woodpiles)
    for q in [v(-5.0, p, -35.0), v(5.0, p, -42.0), v(34.25, 13.0, -66.0), v(-10.0, 0.0, 40.0), v(10.0, 0.0, 35.0), v(10.0, 0.0, 55.0), v(-6.0, 0.0, 2.0), v(6.0, 0.0, 2.0), v(-25.0, 0.0, 30.0)] {
        k.post_cover(q, [0.50, 0.36, 0.22], Wood);
    }
    dress(&mut k, p, &[&keep_h, &tower_h, &station_h], &[&inn_h, &chalet_h, &lower_h]);
    wave5(&mut k);
    k
}

/// Set dressing (props) + the few `set ...` solids. Kept out of the M1 run route (see kit tests).
fn dress(k: &mut Kit, p: f32, castle: &[&House], village: &[&House]) {
    // ---------------------------------------------------------------- crag
    // rock buttresses on the plateau faces (mostly embedded; tops stay under the plateau rim)
    let mut n = 0u32;
    let mut x: f32 = -47.0;
    while x < 48.0 {
        if x.abs() > 4.5 && !(41.0..=48.0).contains(&x) {
            let j = jitter(n);
            let h = 3.8 + j * 1.6;
            let col = if n % 2 == 0 { ROCK } else { [0.36, 0.38, 0.44] };
            k.rock(v(x, h * 0.5 - 0.3, -10.5), v(6.6 + j * 2.0, h, 2.4), (j - 0.5) * 0.3, col);
            if n % 3 == 0 {
                k.prop(PropShape::Sphere, v(x + 0.5, 0.25, -8.9), v(3.6, 0.9, 1.8), Vec3::ZERO, SNOW, Ice, "snowdrift");
            }
        }
        x += 6.0;
        n += 1;
    }
    for i in 0..7 {
        let z = -15.0 - i as f32 * 9.5;
        let j = jitter(100 + i);
        for (sx, base) in [(-1.0f32, -50.5f32), (1.0, 50.5)] {
            let h = 3.9 + j * 1.5;
            k.rock(v(base, h * 0.5 - 0.3, z), v(2.6, h, 5.0 + j * 2.0), j * 0.6, if i % 2 == 0 { ROCK } else { [0.36, 0.38, 0.44] });
            // snowy scree wedge falling away from the plateau foot
            let yaw = if sx > 0.0 { 0.0 } else { PI };
            k.prop(PropShape::Wedge, v(base + sx * 4.6, 1.6, z), v(8.0, 3.2, 7.2), v(yaw, 0.0, 0.0), if i % 2 == 0 { [0.80, 0.83, 0.90] } else { [0.70, 0.73, 0.80] }, Dirt, "scree");
        }
    }
    // south flanks of the crag (away from the village route)
    for (i, x) in [-44.0f32, -36.0, -28.0, 30.0, 38.0].into_iter().enumerate() {
        k.prop(PropShape::Wedge, v(x, 1.4, -6.2), v(7.2, 2.8, 8.0), v(-PI * 0.5, 0.0, 0.0), if i % 2 == 0 { [0.78, 0.81, 0.88] } else { [0.70, 0.73, 0.80] }, Dirt, "scree");
    }
    // the crag continues north beyond the castle, falling to the valley
    k.prop(PropShape::Wedge, v(0.0, 3.0, -86.0), v(12.0, 6.0, 104.0), v(-PI * 0.5, 0.0, 0.0), [0.50, 0.52, 0.58], Concrete, "crag");
    for i in 0..7 {
        let x = -42.0 + i as f32 * 14.0;
        k.rock(v(x, 2.5, -81.0), v(9.0, 5.4, 3.0), jitter(200 + i) * 0.6, ROCK);
    }

    // ---------------------------------------------------------------- castle
    // snow on the wall-walks + crenellations on the outer edges
    k.sheet(-35.0, -26.5, 35.0, -25.0, 13.04, SNOW, Ice, "snow");
    k.sheet(-35.0, -70.0, 35.0, -68.5, 13.04, SNOW, Ice, "snow");
    k.sheet(-35.0, -68.5, -33.5, -26.5, 13.04, SNOW, Ice, "snow");
    k.sheet(33.5, -68.5, 35.0, -26.5, 13.04, SNOW, Ice, "snow");
    k.merlons(-33.0, -24.9, 33.0, -24.9, 13.0, 0.5, 1.0, 1.1, 2.8, STONE);
    k.merlons(-33.0, -70.1, 33.0, -70.1, 13.0, 0.5, 1.0, 1.1, 2.8, STONE);
    k.merlons(-35.1, -66.0, -35.1, -29.0, 13.0, 0.5, 1.0, 1.1, 2.8, STONE);
    k.merlons(35.1, -66.0, 35.1, -29.0, 13.0, 0.5, 1.0, 1.1, 2.8, STONE);
    // corner towers (props; offsets keep the west ledge route clear)
    for (tx, tz) in [(-33.0f32, -27.0f32), (34.0, -26.5), (-33.0, -68.0), (34.0, -69.0)] {
        k.round_tower(tx, tz, p - 2.0, 2.6, 13.0, 5.5, STONE, ROOF);
        k.prop(PropShape::Cone, v(tx, p + 11.0 + 3.6, tz), v(3.6, 2.6, 3.6), Vec3::ZERO, SNOW, Ice, "roof snow");
        k.glow(PropShape::Box, v(tx, p + 8.0, tz + 2.62), v(0.35, 0.9, 0.06), Vec3::ZERO, WINDOW, 2.5, "lit slit");
    }
    // gatehouse over the south gate: block + snowy gable, two half-round flanking towers (solid cores)
    k.pbx(v(-4.6, 13.0, -27.2), v(4.6, 17.0, -24.3), [0.58, 0.56, 0.54], Brick, "gatehouse");
    k.gable_roof(-4.6, -27.2, 4.6, -24.3, 17.0, 3.0, 0.4, true, SNOW, "gatehouse roof");
    for sx in [-1.0f32, 1.0] {
        k.round_tower(sx * 4.2, -24.4, p, 1.8, 10.5, 3.6, STONE, ROOF);
        k.cbx(v(sx * 4.2 - 1.2, p, -25.6), v(sx * 4.2 + 1.2, p + 10.0, -23.2), Brick, STONE, "set gate tower");
        k.glow(PropShape::Box, v(sx * 4.2, p + 7.5, -22.58), v(0.3, 0.8, 0.06), Vec3::ZERO, WINDOW, 2.5, "lit slit");
    }
    for i in 0..9 {
        let x = -1.6 + i as f32 * 0.4;
        k.prop(PropShape::Box, v(x, p + 4.0, -25.75), v(0.08, 1.1, 0.08), Vec3::ZERO, [0.12, 0.12, 0.13], Steel, "portcullis");
    }
    k.prop(PropShape::Box, v(0.0, p + 4.4, -25.75), v(3.8, 0.12, 0.12), Vec3::ZERO, [0.12, 0.12, 0.13], Steel, "portcullis");
    k.pbx(v(-2.3, p + 4.5, -26.6), v(2.3, p + 5.1, -24.9), [0.48, 0.46, 0.45], Brick, "gate arch");
    k.prop(PropShape::Box, v(0.0, p + 5.7, -24.85), v(1.2, 1.3, 0.1), Vec3::ZERO, [0.70, 0.12, 0.10], Fabric, "coat of arms");
    // wave 3 (J19 "no legible signage"): the fortress name over the gate (between the flanking towers, 4.8 m), lit cream
    // capitals on an oxblood banner; reads from the foot of the stairs (the start-view name is on the Wegweiser)
    k.prop(PropShape::Box, v(0.0, 15.0, -24.26), v(4.7, 1.95, 0.06), Vec3::ZERO, [0.40, 0.08, 0.07], Fabric, "sign gate banner");
    k.letters("SCHLOSS\nKRAEHENFELS", v(0.0, 15.0, -24.26), 0.0, 0.45, [1.0, 0.90, 0.66], 1.6, "sign gate");
    // Bergfried: the round keep, landmark of the level (solid core inside the drum); props tagged `landmark` (CAMERA3)
    let lm0 = k.l.props.len();
    let (bx, bz) = (LANDMARK.0, LANDMARK.2);
    k.round_tower(bx, bz, p, 3.5, 24.0, 7.0, [0.66, 0.64, 0.61], ROOF);
    k.prop(PropShape::Cone, v(bx, p + 24.0 + 4.8, bz), v(4.0, 3.0, 4.0), Vec3::ZERO, SNOW, Ice, "roof snow");
    k.cbx(v(bx - 2.4, p, bz - 2.4), v(bx + 2.4, p + 24.0, bz + 2.4), Brick, [0.66, 0.64, 0.61], "set bergfried");
    for (i, a) in [0.0f32, 0.8, -0.9, 0.3, 2.2].into_iter().enumerate() {
        let y = p + 7.0 + i as f32 * 3.6;
        let d = v(a.sin(), 0.0, a.cos());
        k.glow(PropShape::Box, v(bx, y, bz) + d * 3.52, v(0.45, 1.0, 0.08), v(a, 0.0, 0.0), WINDOW, 2.8, "lit slit");
    }
    k.rod(v(bx, p + 31.0, bz), v(bx, p + 34.5, bz), 0.12, [0.15, 0.15, 0.15], Steel, "flagpole");
    k.prop(PropShape::Box, v(bx + 0.9, p + 33.8, bz), v(1.6, 1.0, 0.04), Vec3::ZERO, [0.85, 0.12, 0.12], Fabric, "flag");
    retag(k, lm0, "landmark");
    // keep + archive tower: crenellated parapets, snow on the roofs, lit windows
    for h in castle.iter().take(2) {
        let roof = h.y0 + h.floors as f32 * h.floor_h;
        k.sheet(h.x0 + 0.25, h.z0 + 0.25, h.x1 - 0.25, h.z1 - 0.25, roof + 0.03, SNOW, Ice, "roof snow");
        let y = roof + 0.9;
        k.merlons(h.x0 + 0.5, h.z0 + 0.12, h.x1 - 0.5, h.z0 + 0.12, y, 0.3, 0.6, 0.8, 2.4, STONE);
        k.merlons(h.x0 + 0.5, h.z1 - 0.12, h.x1 - 0.5, h.z1 - 0.12, y, 0.3, 0.6, 0.8, 2.4, STONE);
        k.merlons(h.x0 + 0.12, h.z0 + 0.5, h.x0 + 0.12, h.z1 - 0.5, y, 0.3, 0.6, 0.8, 2.4, STONE);
        k.merlons(h.x1 - 0.12, h.z0 + 0.5, h.x1 - 0.12, h.z1 - 0.5, y, 0.3, 0.6, 0.8, 2.4, STONE);
    }
    // archive tower: corner bartizan with a pointed roof (sniper roof stays free)
    k.round_tower(20.6, -64.6, p + 6.0, 1.3, 5.0, 3.2, STONE, ROOF);
    for (hi, h) in castle.iter().enumerate() {
        // castle windows: glow only on the lit ones (no frame props: budget)
        for (i, w) in house_windows(h).iter().enumerate() {
            if (i * 7 + w.floor as usize * 3 + hi) % 5 < 3 {
                let n = side_normal(w.side);
                let along = v(n.z.abs(), 0.0, n.x.abs());
                let sz = along * (w.w * 0.9) + Vec3::Y * (w.h * 0.6) + v(n.x.abs(), 0.0, n.z.abs()) * 0.05;
                k.glow(PropShape::Box, w.c + n * 0.03 + Vec3::Y * 0.2, sz, Vec3::ZERO, WINDOW, 2.4, "lit window");
            }
        }
    }
    // upper cable-car station: snowy gable roof + bullwheel housing
    {
        let h = castle[2];
        let roof = h.y0 + h.floor_h;
        k.gable_roof(h.x0, h.z0, h.x1, h.z1, roof, 2.6, 0.6, false, SNOW, "station roof");
        k.pbx(v(h.x0 - 0.6, roof - 0.25, h.z0 - 0.6), v(h.x1 + 0.6, roof, h.z1 + 0.6), ROOF, Wood, "eaves");
    }
    // wall lanterns at the courtyard lamps + a post lamp
    for x in [-6.0f32, 6.0] {
        k.glow(PropShape::Box, v(x, p + 4.0, -27.1), v(0.4, 0.55, 0.4), Vec3::ZERO, WARM, 3.0, "lantern");
        k.rod(v(x, p + 4.3, -26.45), v(x, p + 4.3, -27.1), 0.06, [0.1, 0.1, 0.1], Steel, "bracket");
    }
    k.lamp_post(0.0, p, -45.0, 3.2, WARM, 3.0);

    // ---------------------------------------------------------------- cable car (wave 3: high rope, visible from the start)
    // Valley station gantry tower (rope at 10 m) -> lattice pylon on the crag rim (21.5 m) -> upper station (10.8 m).
    // From the start zone the pylon and the red mid-span cabin stand above the inn roof line (J16/J19: "cable car
    // missing"). Every prop tag contains `cablecar` (CAMERA3 intro shot 2).
    let cc0 = k.l.props.len();
    let iron = [0.14, 0.14, 0.16];
    let rope = [0.05, 0.05, 0.06];
    let low = v(-41.0, 10.2, 18.6);
    let top = v(-41.4, 21.5, -14.0);
    let up = v(-44.0, 10.8, -30.2);
    for dx in [-0.6f32, 0.6] {
        let o = v(dx, 0.0, 0.0);
        k.rod(low + o, top + o, 0.16, rope, Steel, "cable");
        k.rod(top + o, up + o, 0.16, rope, Steel, "cable");
    }
    // valley station: timber gantry tower over the station roof + bullwheel
    for (dx, dz) in [(-1.6f32, -1.4f32), (1.6, -1.4), (-1.6, 1.4), (1.6, 1.4)] {
        k.rod(v(low.x + dx, 3.2, low.z + dz), v(low.x + dx * 0.6, low.y + 0.3, low.z + dz * 0.6), 0.28, [0.36, 0.26, 0.18], Wood, "gantry");
    }
    for y in [5.6f32, 8.0] {
        k.prop(PropShape::Box, v(low.x, y, low.z - 1.2), v(3.0, 0.2, 0.2), Vec3::ZERO, [0.36, 0.26, 0.18], Wood, "gantry brace");
    }
    k.prop(PropShape::Box, v(low.x, low.y + 0.4, low.z), v(3.4, 0.35, 2.4), Vec3::ZERO, iron, Steel, "gantry");
    k.prop(PropShape::Torus, v(low.x, low.y + 0.1, low.z + 0.3), v(3.0, 3.0, 3.0), Vec3::ZERO, [0.30, 0.30, 0.32], Steel, "bullwheel");
    // lattice pylon on the crag rim (off the M1 route: the plateau leg starts at z -22)
    let (px, pz, pb) = (top.x, top.z, p);
    for (dx, dz) in [(-1.7f32, -1.7f32), (1.7, -1.7), (-1.7, 1.7), (1.7, 1.7)] {
        k.rod(v(px + dx, pb, pz + dz), v(px + dx * 0.3, top.y - 0.5, pz + dz * 0.3), 0.22, iron, Steel, "pylon leg");
    }
    for (i, (y0, y1)) in [(pb + 0.5, pb + 5.0), (pb + 5.0, pb + 9.5), (pb + 9.5, pb + 14.0)].into_iter().enumerate() {
        let (s0, s1) = (1.7 - (y0 - pb) / (top.y - pb) * 1.2, 1.7 - (y1 - pb) / (top.y - pb) * 1.2);
        let flip = if i % 2 == 0 { 1.0 } else { -1.0 };
        k.rod(v(px - s0, y0, pz + s0 * flip), v(px + s1, y1, pz - s1 * flip), 0.09, iron, Steel, "pylon brace");
        k.rod(v(px + s0 * flip, y0, pz - s0), v(px - s1 * flip, y1, pz + s1), 0.09, iron, Steel, "pylon brace");
    }
    k.prop(PropShape::Box, v(px, top.y - 0.3, pz), v(3.4, 0.4, 0.6), Vec3::ZERO, iron, Steel, "pylon arm");
    for dx in [-0.6f32, 0.6] {
        k.prop(PropShape::Cylinder, v(px + dx, top.y + 0.05, pz), v(0.9, 0.15, 0.9), v(0.0, 0.0, std::f32::consts::FRAC_PI_2), [0.30, 0.30, 0.32], Steel, "sheave");
    }
    k.glow(PropShape::Sphere, v(px, top.y + 0.7, pz), Vec3::splat(0.35), Vec3::ZERO, [1.0, 0.2, 0.15], 3.5, "beacon");
    // cabins: the interactive one at the upper station + one high on the span in the start view
    let on_rope = |a: Vec3, b: Vec3, z: f32| -> Vec3 { a.lerp(b, (z - a.z) / (b.z - a.z)) };
    // `s` scales the cabin: the mid-span one is drawn 1.5x (a 40-passenger tram cabin) so it reads at ~95 m
    let cabin = |k: &mut Kit, c: Vec3, carriage: Vec3, s: f32| {
        k.pbx(c - v(1.3, 1.3, 1.6) * s, c + v(1.3, 1.3, 1.6) * s, [0.78, 0.14, 0.12], SheetMetal, "cabin");
        k.pbx(c + v(-1.45, 1.3, -1.75) * s, c + v(1.45, 1.55, 1.75) * s, [0.20, 0.20, 0.22], SheetMetal, "cabin roof");
        k.pbx(c + v(-1.32, -0.75, -1.62) * s, c + v(1.32, -0.45, 1.62) * s, [0.92, 0.88, 0.78], SheetMetal, "cabin stripe");
        k.glow(PropShape::Box, c + v(0.0, 0.35, 0.0) * s, v(2.66, 0.7, 2.7) * s, Vec3::ZERO, WINDOW, 2.0, "cabin windows");
        k.rod(c + v(0.0, 1.55 * s, 0.0), carriage, 0.12 * s, iron, Steel, "hanger");
        k.prop(PropShape::Box, carriage, v(1.6, 0.4, 1.4) * s, Vec3::ZERO, iron, Steel, "carriage");
    };
    let station = on_rope(top, up, -27.5);
    cabin(k, v(-44.0, p + 1.4, -27.5), station, 1.0);
    let mid = on_rope(top, up, -19.0);
    cabin(k, mid - v(0.0, 4.4, 0.0), mid, 1.5);
    retag(k, cc0, "cablecar");

    // ---------------------------------------------------------------- village
    for (hi, h) in village.iter().enumerate() {
        let roof = h.y0 + h.floors as f32 * h.floor_h;
        let along_x = (h.x1 - h.x0) >= (h.z1 - h.z0);
        k.gable_roof(h.x0, h.z0, h.x1, h.z1, roof + 0.02, 3.2, 0.8, along_x, SNOW, "snow roof");
        k.pbx(v(h.x0 - 0.8, roof - 0.2, h.z0 - 0.8), v(h.x1 + 0.8, roof + 0.05, h.z1 + 0.8), ROOF, Wood, "eaves");
        // chimney with a warm glow at the top
        let cx = h.x0 + (h.x1 - h.x0) * 0.7;
        let cz = h.z0 + (h.z1 - h.z0) * 0.35;
        k.pbx(v(cx - 0.4, roof, cz - 0.4), v(cx + 0.4, roof + 4.2, cz + 0.4), [0.55, 0.45, 0.40], Brick, "chimney");
        for (i, w) in house_windows(h).iter().enumerate() {
            let lit = if (i + hi) % 3 != 0 { 2.6 } else { 0.0 };
            k.dress_window(w, [0.95, 0.93, 0.88], lit, WINDOW, Some([0.20, 0.36, 0.24]));
        }
        // snow drift against the north wall
        k.prop(PropShape::Sphere, v((h.x0 + h.x1) * 0.5, 0.1, h.z0 - 0.6), v(h.x1 - h.x0, 0.9, 1.6), Vec3::ZERO, SNOW, Ice, "snowdrift");
    }
    // chalet balcony (props: deck + rail)
    k.pbx(v(17.2, 2.2, 49.0), v(28.8, 2.4, 50.0), [0.45, 0.30, 0.18], Wood, "balcony");
    k.balusters(17.2, 49.05, 28.8, 49.05, 2.4, 1.0, [0.45, 0.30, 0.18]);
    // onion-dome church (solid nave + tower, props for roof, dome, spire, windows)
    k.cbx(v(40.0, 0.0, 40.0), v(48.0, 7.0, 52.0), Plaster, [0.93, 0.90, 0.82], "set church");
    k.cbx(v(42.3, 0.0, 52.0), v(45.7, 15.0, 55.4), Plaster, [0.93, 0.90, 0.82], "set church tower");
    k.gable_roof(40.0, 40.0, 48.0, 52.0, 7.0, 4.0, 0.5, false, SNOW, "church roof");
    k.prop(PropShape::Sphere, v(44.0, 16.6, 53.7), v(3.6, 3.4, 3.6), Vec3::ZERO, [0.30, 0.45, 0.38], SheetMetal, "onion dome");
    k.prop(PropShape::Cone, v(44.0, 19.0, 53.7), v(1.6, 2.4, 1.6), Vec3::ZERO, [0.30, 0.45, 0.38], SheetMetal, "onion dome");
    k.rod(v(44.0, 19.8, 53.7), v(44.0, 22.0, 53.7), 0.1, [0.85, 0.70, 0.30], Steel, "cross");
    k.prop(PropShape::Box, v(44.0, 21.4, 53.7), v(0.8, 0.1, 0.1), Vec3::ZERO, [0.85, 0.70, 0.30], Steel, "cross");
    k.prop(PropShape::Cylinder, v(44.0, 12.5, 55.45), v(1.4, 1.4, 0.1), v(0.0, PI * 0.5, 0.0), [0.95, 0.92, 0.80], Plaster, "clock");
    for z in [42.5f32, 46.0, 49.5] {
        k.glow(PropShape::Box, v(39.96, 3.8, z), v(0.06, 2.2, 0.9), Vec3::ZERO, [1.0, 0.62, 0.30], 2.2, "lit church window");
    }
    // village square: frozen fountain (cover), US jeep (American zone 1954, cover), woodpile, lamp posts
    k.cbx(v(-5.2, 0.0, 58.8), v(-2.8, 0.7, 61.2), Concrete, [0.70, 0.70, 0.72], "set fountain");
    k.prop(PropShape::Cylinder, v(-4.0, 0.36, 60.0), v(3.4, 0.72, 3.4), Vec3::ZERO, [0.70, 0.70, 0.72], Concrete, "fountain basin");
    k.prop(PropShape::Cylinder, v(-4.0, 0.74, 60.0), v(3.0, 0.06, 3.0), Vec3::ZERO, [0.82, 0.92, 1.0], Ice, "fountain ice");
    k.prop(PropShape::Cylinder, v(-4.0, 1.5, 60.0), v(0.35, 1.8, 0.35), Vec3::ZERO, [0.62, 0.62, 0.64], Concrete, "fountain column");
    k.prop(PropShape::Sphere, v(-4.0, 2.5, 60.0), v(0.7, 0.4, 0.7), Vec3::ZERO, SNOW, Ice, "fountain snow");
    k.cbx(v(-13.7, 0.0, 51.2), v(-10.3, 1.0, 52.8), SheetMetal, [0.33, 0.36, 0.25], "set jeep");
    let olive = [0.33, 0.36, 0.25];
    k.pbx(v(-13.8, 0.45, 51.1), v(-10.2, 1.05, 52.9), olive, SheetMetal, "jeep body");
    k.pbx(v(-11.4, 1.05, 51.15), v(-11.3, 1.6, 52.85), olive, SheetMetal, "jeep windscreen");
    k.prop(PropShape::Cylinder, v(-10.6, 1.06, 52.0), v(0.6, 0.02, 0.6), Vec3::ZERO, [0.95, 0.95, 0.92], Plaster, "jeep star");
    for (wx, wz) in [(-13.0f32, 51.0f32), (-13.0, 53.0), (-10.9, 51.0), (-10.9, 53.0)] {
        k.prop(PropShape::Cylinder, v(wx, 0.38, wz), v(0.76, 0.3, 0.76), v(0.0, PI * 0.5, 0.0), [0.08, 0.08, 0.08], Rubber, "wheel");
    }
    k.prop(PropShape::Sphere, v(-12.0, 1.1, 52.0), v(3.0, 0.25, 1.6), Vec3::ZERO, SNOW, Ice, "snow");
    // ---------------------------------------------------------------- wave 3: period signs + the exfil motorcycle
    // (J19: 2-3 legible signs per level, "the promised cable car and motorcycle"). Props only, off the M1 route.
    // Wegweiser in the start view (yellow boards, black capitals), 14 m ahead-right of the spawn.
    let yel = [0.98, 0.80, 0.16];
    let ink = [0.06, 0.06, 0.07];
    k.rod(v(4.0, 0.0, 66.0), v(4.0, 3.1, 66.0), 0.12, [0.25, 0.22, 0.20], Steel, "sign post");
    k.sign("SCHLOSS\nKRAEHENFELS", v(4.0, 2.55, 66.08), 0.0, 0.22, ink, yel, Some(ink), "sign wegweiser");
    k.sign("< SEILBAHN", v(4.0, 1.78, 66.08), 0.0, 0.22, ink, yel, Some(ink), "sign wegweiser");
    k.sign("WERFEN 3 KM >", v(4.0, 1.22, 66.08), 0.0, 0.17, ink, [0.95, 0.94, 0.90], Some(ink), "sign wegweiser");
    k.prop(PropShape::Box, v(4.0, 3.12, 66.0), v(0.5, 0.12, 0.3), Vec3::ZERO, SNOW, Ice, "sign snow");
    // inn: gilt capitals on a green board between the floors (south face, towards the start)
    {
        let h = village[0];
        k.sign("GASTHOF ZUR POST", v(h.x1 - 4.4, 3.15, h.z1 + 0.04), 0.0, 0.5, [0.98, 0.80, 0.36], [0.12, 0.26, 0.17], Some([0.98, 0.80, 0.36]), "sign inn");
        // chalet = the pension (codename EDELWEISS), painted under the eaves
        let c = village[1];
        k.sign("PENSION EDELWEISS", v((c.x0 + c.x1) * 0.5, 2.78, c.z1 + 0.04), 0.0, 0.36, [0.30, 0.10, 0.06], [0.95, 0.91, 0.80], Some([0.30, 0.10, 0.06]), "sign pension");
        // valley station of the cable car: board on the gantry, facing the village
        k.sign("SEILBAHN", v(-41.0, 9.0, 20.1), 0.0, 0.6, [0.95, 0.93, 0.86], [0.55, 0.10, 0.08], Some([0.95, 0.93, 0.86]), "sign cablecar station");
    }
    // requisitioned BMW R75 with sidecar (field grey) waiting by the square: the exfil ride of the dossier
    k.motorcycle(-7.0, 0.0, 64.0, 0.45, [0.36, 0.38, 0.36], true);
    for i in 0..5 {
        k.prop(PropShape::Cylinder, v(-31.0, 0.25 + i as f32 * 0.0, 41.0 + i as f32 * 0.45), v(0.4, 2.0, 0.4), v(0.0, 0.0, PI * 0.5), [0.50, 0.34, 0.20], Wood, "logs");
    }
    for (x, z) in [(-18.0f32, 45.0f32), (16.0, 54.0), (-34.0, 20.0)] {
        k.lamp_post(x, 0.0, z, 3.0, WARM, 3.0);
    }
    // ---------------------------------------------------------------- trees
    // in-bounds pines: props + one thin trunk solid each (cover + no walk-through)
    for (i, (x, y, z, h)) in [
        (-60.0f32, 0.0f32, 70.0f32, 9.0f32),
        (-62.0, 0.0, 10.0, 8.5),
        (55.0, 0.0, 72.0, 9.5),
        (58.0, 0.0, 12.0, 8.0),
        (35.0, 0.0, 30.0, 8.0),
        (-10.0, 0.0, 30.0, 8.0),
        (-45.0, p, -15.0, 7.0),
        (40.0, p, -18.0, 7.0),
        (-68.0, 0.0, 42.0, 10.0),
        (-70.0, 0.0, -4.0, 9.0),
        (68.0, 0.0, -2.0, 10.0),
    ]
    .into_iter()
    .enumerate()
    {
        let _ = i;
        k.conifer(x, y, z, h, Some(SNOW));
        k.cbx(v(x - 0.2, y, z - 0.2), v(x + 0.2, y + h * 0.35, z + 0.2), Wood, [0.35, 0.25, 0.18], "set pine trunk");
    }
    // forest on the slopes outside the play area
    for i in 0..26u32 {
        let a = i as f32 / 26.0 * std::f32::consts::TAU + jitter(i) * 0.12;
        let r = 1.0 + jitter(i + 500) * 0.45;
        let (x, z) = (a.sin() * 95.0 * r, a.cos() * 108.0 * r);
        let h = 10.0 + jitter(i + 900) * 6.0;
        k.far_pine(x, 0.0, z, h, Some(SNOW));
    }
    // snowfield beyond the ground plane + Alpine backdrop (Tennengebirge / Hochkönig)
    k.sheet(-700.0, -700.0, 700.0, 700.0, -0.04, SNOW, Ice, "snowfield");
    for (i, (x, z, r, h)) in [
        (-210.0f32, -260.0f32, 110.0f32, 150.0f32),
        (-20.0, -300.0, 130.0, 190.0),
        (170.0, -260.0, 110.0, 160.0),
        (280.0, -110.0, 100.0, 140.0),
        (-290.0, -80.0, 100.0, 130.0),
        (-260.0, 170.0, 100.0, 110.0),
        (250.0, 190.0, 100.0, 120.0),
    ]
    .into_iter()
    .enumerate()
    {
        k.massif(x, z, r, h, i as u32 + 1, [0.14, 0.20, 0.22], [0.78, 0.82, 0.92]);
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 18.0;
    kd::belvedere(k, v(17.2, 15.6, -61.8), Dir::W, 2.4, co_core::MaterialId::Concrete, [0.62, 0.60, 0.58], [0.85, 0.15, 0.10], "castle flag tower");
    use crate::def::PropKind;
    kd::stepped_hill(k, -69.0, 71.0, 16.0, 3, 2.4, Dir::E, co_core::MaterialId::Concrete, [0.52, 0.52, 0.56], [0.92, 0.94, 0.98], Some([0.94, 0.96, 1.0]), "rock outcrop");
    kd::biome_layers(k, kd::Biome::Alpine, 223, 6, 3);
    kd::phys(k, PropKind::ExplosiveBarrel, v(-10.0, 0.0, 50.0), 1.80, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(26.0, 0.0, -8.0), 0.30, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(48.0, 0.0, 54.0), 0.20, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(60.0, 0.0, 10.0), 1.60, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-8.0, 0.0, 2.0), 1.20, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(48.0, 0.0, -8.0), 0.20, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-70.0, 0.0, 44.0), 1.40, "w5 explosivebarrel");
    kd::phys(k, PropKind::FuelTank, v(14.0, 0.0, 38.0), 0.0, "w5 fueltank");
}
