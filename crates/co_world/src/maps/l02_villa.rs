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
const TERRACOTTA: [f32; 3] = [0.80, 0.40, 0.24];
const SHUTTER: [f32; 3] = [0.30, 0.52, 0.48];

/// Intro landmark (CAMERA2): the villa, centre + height (roof terrace 9.8 m).
#[allow(dead_code)]
pub const LANDMARK: (f32, f32, f32, f32) = (0.0, 7.0, -40.0, 10.0);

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
    let villa_h = House {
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
    };
    let villa = k.house(&villa_h);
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
    let pool_h = House { x0: 25.0, z0: 0.0, x1: 33.0, z1: 8.0, y0: a, doors: vec![(Side::W, 0.5)], stairs: false, parapet: false, wall: Plaster, color: Some(CREAM), tag: "pool house", ..Default::default() };
    k.house(&pool_h);
    for (x0, x1, z) in [(-60.0, -35.0, 35.0), (-25.0, -4.0, 35.0), (4.0, 30.0, 35.0), (38.0, 60.0, 35.0), (-60.0, -36.0, 18.0), (8.0, 20.0, 18.0), (36.0, 60.0, 18.0)] {
        k.cbx(v(x0, a, z), v(x1, a + 0.9, z + 0.8), Fabric, HEDGE, "hedge");
    }
    // cypress rows (props) on a thin trunk solid; umbrella pines (props + trunk solid) in dress()
    for z in [50.0f32, 30.0, 10.0, -10.0] {
        for x in [-62.0f32, 62.0] {
            k.cypress(x, z, 9.0);
            k.cbx(v(x - 0.2, a, z - 0.2), v(x + 0.2, a + 2.0, z + 0.2), Wood, [0.38, 0.28, 0.20], "set cypress trunk");
        }
    }
    let _ = CYPRESS;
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
    k.bot(v(34.0, a, 40.0), PI, "guard", 0, &[v(34.0, a, 40.0), v(34.0, a, -5.0)]);
    k.bot(v(-8.0, b, -42.5), 0.0, "civilian", 0, &[]);
    // F12: cover next to the open patrol stops (stone planters)
    for q in [v(-40.0, a, 28.0), v(40.0, a, 28.0), v(-5.0, a, -5.0)] {
        k.post_cover(q, [0.86, 0.80, 0.68], Concrete);
    }
    dress(&mut k, a, b, &villa_h, &pool_h);
    wave5(&mut k);
    k
}

/// Set dressing (SETS-A, wave 2): Riviera villa 1959 — terracotta eaves and roofs, shutters, balustrades, pergola,
/// garden-party string lights and lanterns, umbrella pines, palms, DS19, the sea and the Cap Ferrat headlands;
/// F12 mid-cover (`set cover ...` urns/planters/benches every 10-15 m along the scripted route).
fn dress(k: &mut Kit, a: f32, b: f32, villa: &House, pool: &House) {
    let lm0 = k.l.props.len(); // villa props are tagged `landmark` (CAMERA3)
    use co_core::Vec3;
    use std::f32::consts::{FRAC_PI_2, PI};
    let roof = villa.y0 + villa.floors as f32 * villa.floor_h;
    // ------------------------------------------------------------ villa: tiled eaves skirt, cornice, shutters
    // tiled eaves band: wedges high against the parapet, falling outward (hides the flat roof from below)
    let (o, ey) = (1.6, roof + 0.3);
    k.prop(PropShape::Wedge, v(villa.x0 - o * 0.5, ey, (villa.z0 + villa.z1) * 0.5), v(o, 1.2, villa.z1 - villa.z0 + 2.0 * o), v(PI, 0.0, 0.0), TERRACOTTA, Brick, "tile eaves");
    k.prop(PropShape::Wedge, v(villa.x1 + o * 0.5, ey, (villa.z0 + villa.z1) * 0.5), v(o, 1.2, villa.z1 - villa.z0 + 2.0 * o), v(0.0, 0.0, 0.0), TERRACOTTA, Brick, "tile eaves");
    k.prop(PropShape::Wedge, v((villa.x0 + villa.x1) * 0.5, ey, villa.z1 + o * 0.5), v(o, 1.2, villa.x1 - villa.x0), v(-FRAC_PI_2, 0.0, 0.0), TERRACOTTA, Brick, "tile eaves");
    k.prop(PropShape::Wedge, v((villa.x0 + villa.x1) * 0.5, ey, villa.z0 - o * 0.5), v(o, 1.2, villa.x1 - villa.x0), v(FRAC_PI_2, 0.0, 0.0), TERRACOTTA, Brick, "tile eaves");
    // belvedere: open loggia with a terracotta roof over the roof-stair arrival (columns only, walkable)
    for (x, z) in [(-19.6f32, -35.6f32), (-14.4, -35.6), (-19.6, -30.4), (-14.4, -30.4)] {
        k.prop(PropShape::Cylinder, v(x, roof + 1.3, z), v(0.32, 2.6, 0.32), Vec3::ZERO, [0.96, 0.94, 0.88], Plaster, "loggia column");
    }
    k.pbx(v(-20.0, roof + 2.6, -36.0), v(-14.0, roof + 2.9, -30.0), [0.96, 0.94, 0.88], Plaster, "loggia beam");
    k.gable_roof(-20.0, -36.0, -14.0, -30.0, roof + 2.9, 1.6, 0.5, true, TERRACOTTA, "terracotta roof");
    k.pbx(v(villa.x0 - 0.15, roof + 0.9, villa.z0 - 0.15), v(villa.x1 + 0.15, roof + 1.05, villa.z1 + 0.15), [0.93, 0.88, 0.76], Plaster, "parapet cap");
    k.pbx(v(villa.x0 - 0.2, b + villa.floor_h - 0.35, villa.z1 - 0.05), v(villa.x1 + 0.2, b + villa.floor_h - 0.05, villa.z1 + 0.25), [0.93, 0.88, 0.76], Plaster, "string course");
    for (i, w) in house_windows(villa).iter().enumerate() {
        let lit = if (i + w.floor as usize) % 3 == 0 { 2.2 } else { 0.0 };
        k.dress_window(w, [0.96, 0.94, 0.88], lit, LANTERN, Some(SHUTTER));
    }
    // first-floor balcony over the south doors (props) + bougainvillea
    k.pbx(v(-12.0, b + villa.floor_h - 0.05, villa.z1), v(12.0, b + villa.floor_h + 0.15, villa.z1 + 1.4), [0.93, 0.88, 0.76], Plaster, "balcony");
    k.balusters(-11.8, villa.z1 + 1.3, 11.8, villa.z1 + 1.3, b + villa.floor_h + 0.15, 0.7, [0.96, 0.94, 0.88]);
    for (x, z, s) in [(-19.0f32, villa.z1 + 0.4, 2.2f32), (19.0, villa.z1 + 0.4, 2.0), (-14.0, villa.z1 + 0.3, 1.4), (20.5, -40.0, 2.4), (-20.5, -36.0, 2.0)] {
        k.prop(PropShape::Sphere, v(x, b + 2.0, z), v(s, 3.2, s * 0.6), Vec3::ZERO, [0.82, 0.22, 0.52], Fabric, "bougainvillea");
    }
    retag(k, lm0, "landmark");
    // roof terrace pergola (east end, clear of the sniper walk) with a vine
    for (x, z) in [(12.5f32, -48.5f32), (18.5, -48.5), (12.5, -42.5), (18.5, -42.5)] {
        k.prop(PropShape::Cylinder, v(x, roof + 1.25, z), v(0.3, 2.5, 0.3), Vec3::ZERO, [0.95, 0.93, 0.88], Plaster, "pergola column");
    }
    for i in 0..5 {
        let x = 12.2 + i as f32 * 1.6;
        k.prop(PropShape::Box, v(x, roof + 2.6, -45.5), v(0.18, 0.18, 7.0), Vec3::ZERO, [0.55, 0.40, 0.26], Wood, "pergola beam");
    }
    k.prop(PropShape::Sphere, v(15.5, roof + 2.8, -45.5), v(7.0, 0.6, 6.4), Vec3::ZERO, [0.30, 0.48, 0.24], Wood, "vine");
    // ------------------------------------------------------------ pool house: terracotta gable + shutters
    k.gable_roof(pool.x0, pool.z0, pool.x1, pool.z1, a + pool.floor_h, 1.8, 0.6, true, TERRACOTTA, "terracotta roof");
    for w in house_windows(pool).iter() {
        k.dress_window(w, [0.96, 0.94, 0.88], 0.0, LANTERN, Some(SHUTTER));
    }
    // pool: tiled rim, diving board, parasols
    k.pbx(v(-30.4, a, -0.4), v(-9.6, a + 0.08, 0.0), [0.92, 0.92, 0.90], Concrete, "pool rim");
    k.pbx(v(-30.4, a, 10.0), v(-9.6, a + 0.08, 10.4), [0.92, 0.92, 0.90], Concrete, "pool rim");
    k.pbx(v(-30.4, a, 0.0), v(-30.0, a + 0.08, 10.0), [0.92, 0.92, 0.90], Concrete, "pool rim");
    k.pbx(v(-10.0, a, 0.0), v(-9.6, a + 0.08, 10.0), [0.92, 0.92, 0.90], Concrete, "pool rim");
    k.pbx(v(-20.5, a + 0.4, 10.0), v(-19.5, a + 0.5, 12.5), [0.95, 0.95, 0.92], Wood, "diving board");
    for (i, x) in [-25.6f32, -19.6].into_iter().enumerate() {
        k.rod(v(x, a, 15.2), v(x, a + 2.4, 15.2), 0.07, [0.9, 0.9, 0.9], Steel, "parasol pole");
        let c = if i == 0 { [0.95, 0.85, 0.20] } else { [0.20, 0.55, 0.85] };
        k.prop(PropShape::Cone, v(x, a + 2.5, 15.2), v(2.8, 0.7, 2.8), Vec3::ZERO, c, Fabric, "parasol");
    }
    // ------------------------------------------------------------ terrace B balustrade (villa frontage)
    k.balusters(-26.0, -20.1, -2.2, -20.1, b, 0.8, [0.95, 0.92, 0.84]);
    k.balusters(2.2, -20.1, 26.0, -20.1, b, 0.8, [0.95, 0.92, 0.84]);
    // ------------------------------------------------------------ garden-party: string lights, lanterns, tables
    let bulbs = [[1.0, 0.85, 0.45], [1.0, 0.45, 0.35], [0.55, 0.85, 1.0], [1.0, 0.95, 0.75]];
    for (x0, x1) in [(-24.0f32, -2.0f32), (2.0, 24.0)] {
        for xx in [x0, x1] {
            k.rod(v(xx, b, -21.0), v(xx, b + 3.4, -21.0), 0.08, [0.15, 0.15, 0.15], Steel, "light pole");
        }
    }
    k.string_lights(v(-24.0, b + 3.3, -21.0), v(-2.0, b + 3.3, -21.0), 10, 0.6, &bulbs, 3.0);
    k.string_lights(v(2.0, b + 3.3, -21.0), v(24.0, b + 3.3, -21.0), 10, 0.6, &bulbs, 3.0);
    k.string_lights(v(-20.0, b + 3.3, -29.8), v(-24.0, b + 3.3, -21.2), 5, 0.4, &bulbs, 3.0);
    k.string_lights(v(20.0, b + 3.3, -29.8), v(24.0, b + 3.3, -21.2), 5, 0.4, &bulbs, 3.0);
    for (x0, x1) in [(-30.0f32, -6.0f32), (6.0, 30.0)] {
        k.rod(v(x0, a, 30.5), v(x0, a + 3.2, 30.5), 0.08, [0.15, 0.15, 0.15], Steel, "light pole");
        k.rod(v(x1, a, 30.5), v(x1, a + 3.2, 30.5), 0.08, [0.15, 0.15, 0.15], Steel, "light pole");
        k.string_lights(v(x0, a + 3.1, 30.5), v(x1, a + 3.1, 30.5), 10, 0.7, &bulbs, 3.0);
    }
    for (x, z) in [(-16.0f32, -27.0f32), (-6.0, -27.5), (14.0, -27.0)] {
        k.prop(PropShape::Cylinder, v(x, b + 0.4, z), v(1.6, 0.8, 1.6), Vec3::ZERO, [0.98, 0.97, 0.94], Fabric, "party table");
        k.glow(PropShape::Cylinder, v(x, b + 0.95, z), v(0.15, 0.3, 0.15), Vec3::ZERO, [1.0, 0.75, 0.35], 3.0, "candle");
    }
    for p in [v(0.0, a, 40.0), v(-20.0, a, 20.0), v(20.0, a, 0.0), v(0.0, b, -22.0)] {
        k.lamp_post(p.x + 0.6, p.y, p.z, 2.2, LANTERN, 3.0);
    }
    k.lamp_post(35.0 + 1.6, 0.6, -76.0, 2.2, LANTERN, 3.0);
    // gate: pillars with urns, terracotta coping on the garden wall, gate lantern
    k.pbx(v(-70.0, 2.2, 58.2), v(70.0, 2.35, 58.8), TERRACOTTA, Brick, "wall coping");
    for x in [-2.0f32, 2.0, -51.0, -49.0] {
        k.pbx(v(x - 0.4, 0.0, 58.0), v(x + 0.4, 2.8, 59.0), [0.93, 0.88, 0.76], Plaster, "gate pillar");
        k.prop(PropShape::Sphere, v(x, 3.1, 58.5), v(0.6, 0.6, 0.6), Vec3::ZERO, [0.85, 0.80, 0.68], Concrete, "urn");
    }
    k.glow(PropShape::Box, v(0.0, 2.8, 58.0), v(0.4, 0.5, 0.4), Vec3::ZERO, LANTERN, 3.0, "lantern");
    // wave 3 (J19 signage): wrought-iron name arch over the gate (black capitals against the dusk sky)
    let iron = [0.07, 0.07, 0.08];
    for x in [-2.0f32, 2.0] {
        k.rod(v(x, 3.35, 58.5), v(x, 4.65, 58.5), 0.08, iron, Steel, "sign arch");
    }
    k.prop(PropShape::Box, v(0.0, 4.62, 58.5), v(4.1, 0.07, 0.06), Vec3::ZERO, iron, Steel, "sign arch");
    k.prop(PropShape::Box, v(0.0, 3.42, 58.5), v(4.1, 0.07, 0.06), Vec3::ZERO, iron, Steel, "sign arch");
    k.letters("VILLA\nLES MOUETTES", v(0.0, 4.02, 58.47), 0.0, 0.3, iron, 0.0, "sign arch");
    // French town-entry sign (white, red border) by the road, turned to the start zone
    {
        let (sx, sz) = (6.5f32, 63.5f32);
        let yaw = (-sx).atan2(77.5 - sz);
        let r = v(yaw.cos(), 0.0, -yaw.sin());
        for o in [-1.2f32, 1.2] {
            k.rod(v(sx, 0.0, sz) + r * o, v(sx, 2.2, sz) + r * o, 0.08, [0.55, 0.55, 0.57], Steel, "sign post");
        }
        k.sign("SAINT-JEAN\nCAP-FERRAT", v(sx, 1.65, sz) + v(yaw.sin(), 0.0, yaw.cos()) * 0.06, yaw, 0.3, [0.06, 0.06, 0.07], [0.97, 0.97, 0.95], Some([0.82, 0.10, 0.12]), "sign town");
    }
    // blue enamel street plate on the garden wall, left of the gate
    k.sign("AVENUE\nDES MOUETTES", v(-5.6, 1.75, 58.74), 0.0, 0.2, [0.97, 0.97, 0.95], [0.10, 0.22, 0.55], Some([0.97, 0.97, 0.95]), "sign street");
    // a guest's Vespa parked against the wall right of the gate
    k.vespa(4.2, 0.0, 60.2, -1.25, [0.62, 0.80, 0.74]);
    // paper lanterns over the gate (garden party) + gate lodge with a terracotta roof
    let paper = [[1.0, 0.55, 0.30], [1.0, 0.85, 0.40], [0.95, 0.40, 0.45]];
    k.string_lights(v(-2.0, 3.3, 58.5), v(-24.0, 3.0, 58.5), 7, 0.5, &paper, 3.2);
    k.string_lights(v(2.0, 3.3, 58.5), v(24.0, 3.0, 58.5), 7, 0.5, &paper, 3.2);
    k.cbx(v(10.0, 0.0, 60.0), v(15.0, 3.0, 65.0), Plaster, [0.95, 0.88, 0.74], "set lodge");
    k.gable_roof(10.0, 60.0, 15.0, 65.0, 3.0, 1.6, 0.5, true, TERRACOTTA, "terracotta roof");
    for (x, z, sx) in [(12.5f32, 65.03f32, true), (10.0 - 0.03, 62.5, false)] {
        let size = if sx { v(1.0, 1.2, 0.06) } else { v(0.06, 1.2, 1.0) };
        k.glow(PropShape::Box, v(x, 1.7, z), size, Vec3::ZERO, LANTERN, 2.4, "lit window");
        let off = if sx { v(0.85, 0.0, 0.0) } else { v(0.0, 0.0, 0.85) };
        let ss = if sx { v(0.6, 1.4, 0.08) } else { v(0.08, 1.4, 0.6) };
        k.prop(PropShape::Box, v(x, 1.7, z) + off, ss, Vec3::ZERO, SHUTTER, Wood, "shutter");
        k.prop(PropShape::Box, v(x, 1.7, z) - off, ss, Vec3::ZERO, SHUTTER, Wood, "shutter");
    }
    // ------------------------------------------------------------ trees: umbrella pines, palms, oleander
    for (x, y, z, h, lean) in [(-40.0f32, b, -40.0f32, 9.0f32, 0.6f32), (40.0, b, -40.0, 9.5, -0.5), (-48.0, a, 30.0, 10.0, 1.2), (52.0, a, 22.0, 10.0, -1.0), (-58.0, 0.0, 70.0, 11.0, 0.3), (58.0, 0.0, 68.0, 10.0, -0.4), (-55.0, b, -47.0, 8.0, 2.0)] {
        let base = k.l.props.len();
        k.umbrella_pine(x, z, h, lean);
        for pp in &mut k.l.props[base..] {
            pp.center.y += y;
        }
        k.cbx(v(x - 0.25, y, z - 0.25), v(x + 0.25, y + 2.2, z + 0.25), Wood, [0.42, 0.30, 0.22], "set pine trunk");
    }
    for (x, y, z, h) in [(-8.0f32, a, 13.0f32, 7.0f32), (-34.0, a, 12.0, 7.5), (24.0, b, -24.5, 8.0), (-24.0, b, -24.5, 8.0), (7.0, 0.0, 64.0, 7.0), (-7.0, 0.0, 64.0, 7.5), (22.0, 0.0, 63.0, 8.0)] {
        let base = k.l.props.len();
        k.palm(x, z, h, (x * 0.1).sin());
        for pp in &mut k.l.props[base..] {
            pp.center.y += y;
        }
    }
    for (x, z) in [(-45.0f32, 46.0f32), (40.0, 46.0), (-30.0, 22.0), (14.0, 22.0), (44.0, 4.0)] {
        k.bush(x, a, z, 1.3, [0.30, 0.48, 0.26]);
        k.prop(PropShape::Sphere, v(x + 0.3, a + 1.2, z), v(1.6, 0.6, 1.4), Vec3::ZERO, [0.92, 0.45, 0.60], Fabric, "oleander flowers");
    }
    // ------------------------------------------------------------ cars: DS19 (cover) + chrome on the parked ones
    k.cbx(v(-38.9, 0.0, 65.6), v(-34.1, 1.0, 67.4), SheetMetal, [0.22, 0.24, 0.30], "set car ds19");
    k.prop(PropShape::Sphere, v(-36.5, 0.75, 66.5), v(5.2, 1.0, 1.95), Vec3::ZERO, [0.22, 0.24, 0.30], SheetMetal, "ds19 body");
    k.prop(PropShape::Sphere, v(-36.2, 1.3, 66.5), v(2.6, 0.75, 1.6), Vec3::ZERO, [0.88, 0.86, 0.80], SheetMetal, "ds19 roof");
    for (x, z, col) in [(-20.0f32, 70.0f32, [0.75f32, 0.15, 0.12]), (25.0, 72.0, [0.20, 0.35, 0.55]), (-36.5, 66.5, [0.22, 0.24, 0.30])] {
        for (dx, dz) in [(-1.4f32, -0.92f32), (1.4, -0.92), (-1.4, 0.92), (1.4, 0.92)] {
            k.prop(PropShape::Cylinder, v(x + dx, 0.35, z + dz), v(0.7, 0.25, 0.7), v(0.0, FRAC_PI_2, 0.0), [0.06, 0.06, 0.06], Rubber, "wheel");
        }
        k.pbx(v(x - 2.2, 0.35, z - 0.85), v(x - 2.1, 0.5, z + 0.85), [0.85, 0.86, 0.88], Steel, "bumper");
        k.pbx(v(x + 2.1, 0.35, z - 0.85), v(x + 2.2, 0.5, z + 0.85), [0.85, 0.86, 0.88], Steel, "bumper");
        let _ = col;
    }
    // ------------------------------------------------------------ F12 mid-cover along the route
    let cover = |k: &mut Kit, x: f32, y: f32, z: f32, sx: f32, sz: f32, kind: &str| {
        let h = if kind == "bench" { 0.85 } else { 1.05 };
        k.cbx(v(x - sx * 0.5, y, z - sz * 0.5), v(x + sx * 0.5, y + h, z + sz * 0.5), Concrete, [0.88, 0.84, 0.72], &format!("set cover {kind}"));
        match kind {
            "urn" => {
                k.prop(PropShape::Sphere, v(x, y + h + 0.35, z), v(sx * 0.8, 0.8, sz * 0.8), Vec3::ZERO, [0.82, 0.48, 0.32], Brick, "urn");
                k.bush(x, y + h + 0.5, z, sx * 0.45, [0.28, 0.46, 0.24]);
            }
            "planter" => {
                k.bush(x, y + h, z, sx.max(sz) * 0.42, [0.26, 0.44, 0.22]);
                k.prop(PropShape::Sphere, v(x, y + h + 0.5, z), v(sx * 0.6, 0.4, sz * 0.6), Vec3::ZERO, [0.95, 0.80, 0.25], Fabric, "lemons");
            }
            _ => {
                k.pbx(v(x - sx * 0.5, y + h, z - sz * 0.5), v(x + sx * 0.5, y + h + 0.06, z + sz * 0.5), [0.75, 0.70, 0.60], Concrete, "bench top");
            }
        }
    };
    // road (route z 78 -> west gate)
    cover(k, -10.0, 0.0, 75.0, 2.0, 0.8, "bench");
    cover(k, -24.0, 0.0, 75.0, 2.0, 0.8, "bench");
    cover(k, -46.0, 0.0, 61.0, 1.2, 1.2, "urn");
    // west terrace walk (route x -68, then the diagonal to z -17)
    cover(k, -55.0, a, 47.0, 1.2, 1.2, "urn");
    for z in [33.0f32, 21.0] {
        cover(k, -64.0, a, z, 1.2, 1.2, "planter");
    }
    cover(k, -60.5, a, 10.0, 1.2, 1.2, "urn");
    cover(k, -52.0, a, -4.0, 1.2, 1.2, "planter");
    // terrace A front of the balustrade (route z -17.5)
    for x in [-40.0f32, -28.0, -16.0, -4.5] {
        cover(k, x, a, -14.8, 1.6, 1.0, "planter");
    }
    // terrace B: lemon planters by the villa, north walk to the cliff stair
    cover(k, -12.0, b, -27.5, 1.2, 1.2, "planter");
    cover(k, 6.0, b, -27.5, 1.2, 1.2, "planter");
    for x in [15.0f32, 23.0, 30.0] {
        cover(k, x, b, -54.4, 1.4, 0.8, "planter");
    }
    // roof terrace: lemon planter in the open middle (clear of the sniper's walk)
    cover(k, -6.0, roof, -37.5, 1.2, 1.2, "planter");
    // first floor: sideboard + grand piano (interior cover on the way to the bedroom safe)
    let f1 = b + villa.floor_h;
    k.cbx(v(-10.0, f1, -37.5), v(-7.0, f1 + 1.0, -36.6), Wood, [0.42, 0.26, 0.15], "set cover sideboard");
    k.cbx(v(2.0, f1, -44.0), v(4.0, f1 + 1.0, -42.5), Wood, [0.08, 0.08, 0.09], "set cover piano");
    k.prop(PropShape::Box, v(3.0, f1 + 1.25, -43.6), v(1.9, 0.05, 0.9), v(0.0, -0.6, 0.0), [0.08, 0.08, 0.09], Wood, "piano lid");
    // jetty crates (west edge; route + guard walk x 35)
    for z in [-64.0f32, -72.0] {
        k.cbx(v(33.1, 0.6, z - 0.6), v(33.9, 1.6, z + 0.6), Wood, [0.55, 0.40, 0.24], "set cover crates");
    }
    // ------------------------------------------------------------ shore, sea, sailboats, Cap Ferrat headlands
    k.sheet(-70.0, -58.2, 70.0, -55.0, 0.03, [0.90, 0.82, 0.60], Sand, "beach");
    for i in 0..8u32 {
        let x = -64.0 + i as f32 * 18.0 + jitter(i) * 4.0;
        if (30.0..40.0).contains(&x) {
            continue;
        }
        let s = 1.5 + jitter(i + 40) * 2.0;
        k.rock(v(x, 0.1, -59.8 - jitter(i + 80) * 3.0), v(s * 2.0, s * 1.2, s * 1.4), jitter(i + 120) * 3.0, [0.70, 0.66, 0.58]);
    }
    k.sheet(-700.0, -700.0, 700.0, -80.0, 0.4, [0.12, 0.38, 0.55], Water, "sea");
    for (i, (x, z)) in [(-60.0f32, -150.0f32), (40.0, -220.0), (-140.0, -260.0), (120.0, -140.0)].into_iter().enumerate() {
        let hgt = 9.0 + i as f32 * 1.5;
        k.prop(PropShape::Capsule, v(x, 0.8, z), v(2.2, hgt * 0.5, 1.6), v(0.3, FRAC_PI_2, 0.0), [0.97, 0.97, 0.95], Wood, "sailboat hull");
        k.prop(PropShape::Wedge, v(x + 1.2, 1.0 + hgt * 0.5, z), v(2.6, hgt, 0.1), v(0.3, 0.0, 0.0), [0.98, 0.96, 0.90], Fabric, "sail");
    }
    for (i, (x, z, r, h)) in [(-260.0f32, -330.0f32, 120.0f32, 70.0f32), (230.0, -300.0, 110.0, 60.0), (-380.0, -80.0, 120.0, 80.0), (380.0, -60.0, 120.0, 75.0)].into_iter().enumerate() {
        k.massif(x, z, r, h, 20 + i as u32, [0.30, 0.40, 0.30], [0.55, 0.60, 0.48]);
    }
    // hills behind the road (south)
    k.prop(PropShape::Sphere, v(0.0, -12.0, 190.0), v(420.0, 90.0, 140.0), Vec3::ZERO, [0.34, 0.44, 0.28], Dirt, "hill");
    for i in 0..7u32 {
        let x = -150.0 + i as f32 * 48.0;
        let z = 128.0 + jitter(i) * 12.0;
        k.pbx(v(x - 4.0, 0.0, z - 3.5), v(x + 4.0, 8.0 + jitter(i + 7) * 6.0, z + 3.5), [0.95, 0.86, 0.70], Plaster, "hill villa");
        k.gable_roof(x - 4.0, z - 3.5, x + 4.0, z + 3.5, 8.0 + jitter(i + 7) * 6.0, 1.6, 0.4, true, TERRACOTTA, "terracotta roof");
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 12.0;
    kd::belvedere(k, v(-17.2, 9.8, -48.8), Dir::S, 2.4, co_core::MaterialId::Plaster, [0.95, 0.90, 0.80], [0.20, 0.42, 0.70], "villa roof belvedere");
    use crate::def::PropKind;
    kd::stepped_hill(k, 35.0, 66.0, 12.0, 2, 2.4, Dir::S, co_core::MaterialId::Concrete, [0.86, 0.80, 0.66], [0.70, 0.40, 0.28], Some([0.36, 0.50, 0.26]), "garden belvedere");
    kd::biome_layers(k, kd::Biome::Riviera, 947, 14, 30);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Riviera, crate::def::Weather::Clear, 247);
    kd::phys(k, PropKind::ExplosiveBarrel, v(-60.0, 0.0, 68.0), 0.10, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(-32.0, 0.0, 64.0), 3.00, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(-16.0, 0.0, 68.0), 3.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(60.0, 0.0, 66.0), 2.90, "w5 ammocrate");
}
