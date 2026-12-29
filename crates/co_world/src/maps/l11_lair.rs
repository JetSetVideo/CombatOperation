//! Mission 11 — 2014, TERMINUS, Port-aux-Francais (Kerguelen), austral winter night, rain, 2 C (R4). SETS5 (D7).
//!
//! The villain's lair grown on an abandoned whaling station. South -> north, the altitude story (D1):
//!  - BEACH (y 0): shingle by the old whaling slip, the spawn; the whale-bone arch over the main stair.
//!  - STATION YARD (y 2.4): a concrete apron raised on the old flensing plan: the FLENSING HALL (objective 111,
//!    mezzanine at 5.0 by an inner stair), the BOILER HOUSE (generator, door breach), rusted oil tanks, a snowcat.
//!  - SILO CONTROL ROOM (y 0, a basement under the yard): bunker head with a blast door, a stair DOWN to the archive
//!    core (objective 112); ladder outside to the bunker roof (5.4).
//!  - DISH PLATEAU (y 4.8): the satellite farm east of the yard (sniper), one stair flight up.
//!  - ROBOT ARENA (floor y 0, galleries y 2.4): Voss's proving pit, entered down the central stair from the yard (or
//!    two gallery stairs); hazard ring + `boss_spot` disc at (0, 0, -38) = objective 113 (GOLIATH). Cover: 4 gantry
//!    pillars, blast barriers, 10 tall blast screens (wave 6) with the observers' walk along the west wall, crates, fuel
//!    tanks + barrels (PROPS). VOSS'S TOWER (y 9.6) on the east gallery, two
//!    flights, sniper on top; lift doors at its foot (entrance).
//!  - SUBMARINE PEN (y 0) behind the arena's north gate: the end zone on the dock.
//! Entrances (TACTICS4 runs them): 1101 rappel from the bunker roof, 1102 boiler-house door breach, 1103 van on the beach
//! road, 1104 tower lift, 1105 parachute into the arena.
use super::kit::*;
use crate::grown::boats::Boat;
use super::kit_b::{h01, orient, rod};
use super::kit_d::*;
use crate::def::PropShape::*;
use crate::def::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

/// Yard / terrace / gallery height.
pub const Y1: f32 = 2.4;
/// Dish plateau.
pub const Y2: f32 = 4.8;
/// Voss's tower top.
pub const Y_TOWER: f32 = 9.6;
/// Boss spot (arena centre) = objective 113.
pub const BOSS: Vec3 = Vec3::new(0.0, 0.0, -38.0);

const CONC: [f32; 3] = [0.46, 0.47, 0.48];
const CONC_D: [f32; 3] = [0.30, 0.31, 0.33];
const RUST: [f32; 3] = [0.55, 0.30, 0.18];
const STEEL_C: [f32; 3] = [0.36, 0.40, 0.44];
const HAZ: [f32; 3] = [0.96, 0.78, 0.12];
const TREAD: [f32; 3] = [0.92, 0.80, 0.20];
const VOSS_RED: [f32; 3] = [0.70, 0.08, 0.08];
const R0: Vec3 = Vec3::ZERO;

pub fn build() -> Kit {
    let mut k = Kit::new(11, "Terminus", 55.0, 70.0, 30.0);
    k.ground(Dirt, srgb(0.24, 0.23, 0.22));
    k.l.altitude_hint = 20.0;

    beach(&mut k);
    yard(&mut k);
    hall(&mut k);
    boiler(&mut k);
    bunker(&mut k);
    plateau(&mut k);
    arena(&mut k);
    tower(&mut k);
    sub_pen(&mut k);
    edges(&mut k);
    lights(&mut k);
    actors(&mut k);
    placements(&mut k);
    dressing(&mut k);
    k
}

/// Water levels = tops of the `k.water` sheets. The wide backdrop props lie 1 cm lower, so the real water look stays on top.
const SEA_Y: f32 = -0.2;
const PEN_Y: f32 = -0.3;

/// Hole `min..max` filled with water at `y`, with a bed that falls from `bed[0]` to `bed[1]` over `run` metres from the
/// shore and stays there. `south` = the open water lies towards +z, else towards -z.
fn water_hole(k: &mut Kit, min: [f32; 2], max: [f32; 2], y: f32, bed: [f32; 2], run: f32, south: bool) {
    k.l.ground_holes.push(co_core::GroundHole { min, max, water_y: Some(y) });
    let n = ((max[1] - min[1]) / run).ceil() as usize + 1;
    let rows: Vec<f32> = (0..n).map(|i| if i == 0 { bed[0] } else { bed[1] }).collect();
    let z0 = if south { min[1] } else { max[1] - run * (n - 1) as f32 };
    let h = (0..n).flat_map(|i| [rows[if south { i } else { n - 1 - i }]; 2]).collect();
    k.l.height_patches.push(co_core::HeightPatch { min: [min[0], z0], cell: [max[0] - min[0], run], nx: 2, nz: n, h, material: Sand, color: Some(srgb(0.16, 0.17, 0.17)) });
}

fn beach(k: &mut Kit) {
    // sea to the south, whaling slip ramp into it
    k.water(-55.0, 64.0, 55.0, 70.0, SEA_Y);
    // Gate 6.0: a real hole in the ground (the plane at y = 0 used to hide the sea). The bed slopes down over 6 m, so
    // whoever wades in walks out again; the drawn sheet, the hole's water and the wading volume share one level.
    water_hole(k, [-95.0, 64.0], [95.0, 110.0], SEA_Y, [0.0, -1.0], 6.0, true);
    k.prop(Box, v(0.0, SEA_Y - 0.06, 87.0), v(190.0, 0.1, 46.0), R0, srgb(0.10, 0.14, 0.18), Water, "sea");
    k.prop(Box, v(-22.0, 0.05, 62.0), v(6.0, 0.3, 10.0), v(0.0, -0.06, 0.0), CONC_D, Concrete, "whaling slip");
    for i in 0..6 {
        k.prop(Box, v(-24.6 + i as f32 * 1.04, 0.22, 62.0), v(0.12, 0.08, 9.6), v(0.0, -0.06, 0.0), RUST, Steel, "slip rail");
    }
    // main stair up to the yard under the whale-bone arch; a second, narrow stair west
    flight(k, v(0.0, 0.0, 44.0 + 6.0 * STEP_RUN), Dir::N, 3.0, Y1, Concrete, CONC, TREAD, "beach");
    flight(k, v(-34.0, 0.0, 44.0 + 6.0 * STEP_RUN), Dir::N, 1.6, Y1, Concrete, CONC, TREAD, "beach west");
    whale_arch(k, v(0.0, 0.0, 47.6), 0.0, 5.0);
    // the wrecked whale catcher (cover solid + hull props) on the shingle
    k.cbx(v(18.0, 0.0, 53.0), v(28.0, 1.3, 56.0), SheetMetal, RUST, "set wreck hull");
    let first = k.l.props.len();
    k.prop(Sphere, v(23.0, 0.7, 54.5), v(11.5, 2.6, 3.8), v(FRAC_PI_2, 0.0, 0.18), RUST, SheetMetal, "wreck hull");
    k.prop(Box, v(21.0, 2.3, 54.5), v(2.6, 1.8, 2.4), v(0.0, 0.0, 0.18), srgb(0.80, 0.78, 0.72), SheetMetal, "wreck wheelhouse");
    rod(k, v(26.5, 1.0, 54.5), v(29.5, 2.4, 54.5), 0.12, RUST, Steel, "harpoon gun");
    rod(k, v(19.0, 2.6, 54.5), v(19.4, 7.5, 54.5), 0.1, RUST, Steel, "wreck mast");
    // wave 6 (I2): the bow half of a catcher, heeled over, 10.5 m of it; the cover solid stays
    k.floats(first, Boat::CatcherBow, v(23.0, 0.25, 54.5), -FRAC_PI_2, 10.5);
    if let Some((_, g)) = k.old_plants.last_mut() {
        g.rot.z = 0.14;
    }
    // shore cover: concrete tetrapods / mooring blocks
    for (x, z) in [(-10.0, 54.0), (8.0, 46.8), (-26.0, 51.0), (32.0, 55.0)] {
        k.cbx(v(x - 1.0, 0.0, z - 0.6), v(x + 1.0, 1.1, z + 0.6), Concrete, CONC_D, "set mooring block");
    }
    // beach road to the east (the van entrance)
    k.prop(Box, v(30.0, 0.02, 49.0), v(50.0, 0.04, 5.0), R0, srgb(0.20, 0.20, 0.21), Concrete, "beach road");
}

fn yard(k: &mut Kit) {
    // the raised apron: one slab with the control-room hole (4 solids)
    k.slab_hole([-40.0, -16.0, 40.0, 44.0], [-22.0, -12.0, -8.0, 0.0], Y1, Y1, Concrete, Some(CONC), "alt yard");
    // painted lane lines + puddles on the apron
    for z in [20.0, 6.0, -8.0] {
        k.prop(Box, v(4.0, Y1 + 0.01, z), v(0.2, 0.02, 10.0), R0, HAZ, Concrete, "lane line");
    }
    // sea wall lip on the south edge (decoration) and yard kerb
    k.prop(Box, v(0.0, Y1 + 0.2, 44.1), v(80.0, 0.4, 0.3), R0, CONC_D, Concrete, "yard kerb");
    // cover on the yard: containers + crates (kept off the stair landings)
    for (x, z, along_x, c) in [(8.0, 14.0, true, [0.55, 0.20, 0.14]), (22.0, 30.0, false, [0.18, 0.36, 0.50]), (-34.0, 6.0, false, [0.30, 0.44, 0.26])] {
        let (sx, sz): (f32, f32) = if along_x { (6.0, 2.4) } else { (2.4, 6.0) };
        k.cbx(v(x - sx * 0.5, Y1, z - sz * 0.5), v(x + sx * 0.5, Y1 + 2.6, z + sz * 0.5), SheetMetal, c, "set container");
        let n = (if along_x { sx } else { sz } / 0.5) as usize;
        for i in 0..n {
            let t = -0.5 + (i as f32 + 0.5) / n as f32;
            let p = if along_x { v(x + t * sx, Y1 + 1.3, z) } else { v(x, Y1 + 1.3, z + t * sz) };
            let s = if along_x { v(0.08, 2.5, sz + 0.04) } else { v(sx + 0.04, 2.5, 0.08) };
            k.prop(Box, p, s, R0, [c[0] * 0.8, c[1] * 0.8, c[2] * 0.8], SheetMetal, "container rib");
        }
    }
    for (x, z) in [(10.0, 8.0), (-28.0, -6.0), (30.0, 22.0)] {
        k.cbx(v(x - 0.7, Y1, z - 0.7), v(x + 0.7, Y1 + 1.2, z + 0.7), Wood, [0.50, 0.38, 0.22], "set crate");
    }
    // snowcat (Vehicle) parked by the tanks
    k.car(23.0, Y1, 20.0, true, [0.85, 0.40, 0.08]);
    for dz in [-1.05f32, 1.05] {
        k.prop(Box, v(23.0, Y1 + 0.35, 20.0 + dz), v(4.6, 0.7, 0.45), R0, srgb(0.12, 0.12, 0.12), Rubber, "snowcat track");
    }
}

fn hall(k: &mut Kit) {
    // FLENSING HALL x -30..-6, z 26..40, walls 4.5 m from the yard; mezzanine (5.0) along the north wall
    let (x0, z0, x1, z1, h) = (-30.0, 26.0, -6.0, 40.0, 4.5);
    let wall_c = Some(srgb(0.58, 0.50, 0.44));
    k.wall(x0, z1, x1, z1, Y1, h, 0.3, Brick, wall_c, &[opening(6.0, 1.4), door(14.0), window(20.0, 2.0)]);
    k.wall(x0, z0, x1, z0, Y1, h, 0.3, Brick, wall_c, &[wide_door(12.0, 3.0)]);
    k.wall(x0, z0, x0, z1, Y1, h, 0.3, Brick, wall_c, &[window(7.0, 2.0)]);
    k.wall(x1, z0, x1, z1, Y1, h, 0.3, Brick, wall_c, &[door(7.0)]);
    k.door_leaf(v(-16.0, Y1, z1), true);
    k.door_leaf(v(x1, Y1, 33.0), false);
    // inner stair (W) to the mezzanine
    flight(k, v(-14.0, Y1, 28.0), Dir::W, 1.2, 2.6, Wood, [0.46, 0.34, 0.22], TREAD, "hall");
    k.slab(-29.85, 26.15, -16.8, 30.0, 5.0, 0.3, Wood, "alt mezzanine");
    rail_props(k, v(-29.8, 5.0, 30.0), v(-16.8, 5.0, 30.0), STEEL_C);
    // flensing bench + boiling pots (cover)
    k.cbx(v(-26.0, Y1, 33.0), v(-20.0, Y1 + 1.0, 35.0), Wood, [0.42, 0.30, 0.20], "set flensing bench");
    for (x, z) in [(-12.0, 37.0), (-9.5, 30.0)] {
        k.cbx(v(x - 0.9, Y1, z - 0.9), v(x + 0.9, Y1 + 1.3, z + 0.9), Steel, RUST, "set try pot");
        k.prop(Cylinder, v(x, Y1 + 0.7, z), v(2.0, 1.4, 2.0), R0, RUST, Steel, "try pot");
    }
    k.gable_roof(x0, z0, x1, z1, Y1 + h, 2.2, 0.4, true, srgb(0.36, 0.30, 0.28), "hall roof");
    k.sign("STATION BALEINIERE", v(-18.0, Y1 + 3.6, z1 + 0.2), 0.0, 0.42, [0.92, 0.90, 0.84], [0.30, 0.18, 0.14], None, "station sign");
}

fn boiler(k: &mut Kit) {
    // BOILER HOUSE x 6..20, z 28..40 (generator; the door breach entrance on its west door)
    let (x0, z0, x1, z1, h) = (6.0, 28.0, 20.0, 40.0, 4.0);
    let c = Some(srgb(0.50, 0.52, 0.54));
    k.wall(x0, z0, x0, z1, Y1, h, 0.3, Concrete, c, &[door(5.0), opening(9.5, 1.4)]);
    k.wall(x0, z1, x1, z1, Y1, h, 0.3, Concrete, c, &[opening(4.0, 1.4), opening(10.0, 1.4)]);
    k.wall(x0, z0, x1, z0, Y1, h, 0.3, Concrete, c, &[door(7.0)]);
    k.wall(x1, z0, x1, z1, Y1, h, 0.3, Concrete, c, &[]);
    k.door_leaf(v(x0, Y1, 33.0), false);
    k.door_leaf(v(13.0, Y1, z0), true);
    k.gable_roof(x0, z0, x1, z1, Y1 + h, 1.6, 0.4, false, srgb(0.30, 0.32, 0.36), "boiler roof");
    // boilers (cover) + chimney
    k.cbx(v(15.0, Y1, 30.0), v(19.0, Y1 + 2.2, 33.0), Steel, RUST, "set boiler");
    k.prop(Cylinder, v(17.0, Y1 + 1.1, 31.5), v(3.0, 2.2, 3.0), v(0.0, FRAC_PI_2, 0.0), RUST, Steel, "boiler drum");
    k.prop(Cylinder, v(18.0, Y1 + 7.0, 31.0), v(1.0, 9.0, 1.0), R0, srgb(0.40, 0.26, 0.20), Brick, "boiler chimney landmark");
}

fn bunker(k: &mut Kit) {
    // SILO CONTROL ROOM: bunker head over the yard hole (x -22..-8, z -12..0), floor 0 = a basement under the yard
    let c = Some(srgb(0.40, 0.42, 0.44));
    k.wall(-22.0, 0.0, -8.0, 0.0, Y1, 3.0, 0.4, ReinforcedConcrete, c, &[door(12.0)]);
    k.wall(-8.0, -12.0, -8.0, 0.0, Y1, 3.0, 0.4, ReinforcedConcrete, c, &[window(6.0, 3.0)]);
    k.wall(-22.0, -12.0, -8.0, -12.0, Y1, 3.0, 0.4, ReinforcedConcrete, c, &[]);
    k.wall(-22.0, -12.0, -22.0, 0.0, Y1, 3.0, 0.4, ReinforcedConcrete, c, &[]);
    k.slab(-22.2, -12.2, -7.2, 0.2, 5.4, 0.3, ReinforcedConcrete, "alt bunker roof");
    k.door_leaf(v(-10.0, Y1, 0.0), true);
    // landing inside the door, then the stair DOWN (built bottom-up, climbing S)
    k.block(-11.5, -1.6, -8.5, -0.2, 0.0, Y1, Concrete, "alt landing");
    flight(k, v(-10.0, 0.0, -1.6 - 6.0 * STEP_RUN), Dir::S, 3.0, Y1, Concrete, CONC_D, TREAD, "bunker down");
    // ladder outside the east wall to the roof
    k.ladder(v(-4.8, Y1, -6.0), Dir::W, 3.0);
    // archive core (server racks) + consoles
    k.cbx(v(-21.6, 0.0, -11.6), v(-19.6, 2.4, -4.6), Steel, srgb(0.16, 0.18, 0.22), "set archive core");
    for i in 0..7 {
        k.glow(Box, v(-19.55, 0.4 + i as f32 * 0.28, -8.1), v(0.04, 0.08, 6.4), R0, [0.25, 0.95, 0.60], 2.4, "archive core leds");
    }
    k.cbx(v(-16.2, 0.0, -11.4), v(-12.8, 0.9, -10.6), Steel, srgb(0.22, 0.24, 0.28), "set console");
    k.glow(Box, v(-14.5, 1.15, -11.2), v(2.8, 0.5, 0.06), v(0.0, -0.3, 0.0), [0.30, 0.70, 1.0], 2.0, "console screens");
    k.inter(InteractiveKind::Document, v(-14.0, 0.95, -11.0), v(0.3, 0.02, 0.22), Fabric, vec![]);
    k.inter(InteractiveKind::Radio, v(-15.6, 1.05, -11.0), v(0.4, 0.25, 0.25), SheetMetal, vec![]);
    k.inter(InteractiveKind::Safe, v(-21.3, 0.5, -2.5), v(0.7, 1.0, 0.7), Steel, vec![]);
    k.cbx(v(-21.7, 0.0, -2.9), v(-20.9, 1.0, -2.1), Steel, srgb(0.25, 0.27, 0.30), "set safe");
    k.sign("ARCHIVE", v(-14.5, 2.6, -11.75), 0.0, 0.3, [0.95, 0.95, 0.95], VOSS_RED, None, "archive sign");
}

fn plateau(k: &mut Kit) {
    // the UPLINK GANTRY: a long steel stair from the plateau to the uplink deck at 20 m (D1 target, CORE climate seed)
    let deck = belvedere(k, v(18.8, Y2, -11.2), Dir::S, 15.2, Steel, STEEL_C, HAZ, "uplink gantry");
    for z in [-6.0f32, 0.0, 6.0] {
        rod(k, v(17.6, Y2, z - 11.2 + 6.0), v(17.6, deck.y - 0.2, z - 11.2 + 6.0), 0.08, STEEL_C, Steel, "gantry leg");
        rod(k, v(20.0, Y2, z - 11.2 + 6.0), v(20.0, deck.y - 0.2, z - 11.2 + 6.0), 0.08, STEEL_C, Steel, "gantry leg");
    }
    sat_dish(k, deck + v(0.0, 0.0, 0.8), PI, 2.2, "uplink");
    // DISH PLATEAU (4.8) east of the yard, one flight up from the yard
    flight(k, v(14.0, Y1, 0.0), Dir::E, 2.0, Y2 - Y1, Concrete, CONC, TREAD, "plateau");
    terrace(k, 16.4, -12.0, 40.0, 14.0, Y1, Y2, Concrete, srgb(0.38, 0.39, 0.40), CONC_D, "dish plateau");
    rail_props(k, v(16.4, Y2, -12.0), v(16.4, Y2, -1.2), STEEL_C);
    rail_props(k, v(16.4, Y2, 1.2), v(16.4, Y2, 14.0), STEEL_C);
    for (i, (x, z, d)) in [(24.0, -6.0, 3.0), (32.0, -6.0, 3.0), (24.0, 8.0, 3.0), (34.0, 6.0, 2.4)].into_iter().enumerate() {
        sat_dish(k, v(x, Y2, z), PI * 0.8 + i as f32 * 0.3, d, "sat");
        k.cbx(v(x - 0.9, Y2, z - 0.9), v(x + 0.9, Y2 + 0.8, z + 0.9), Concrete, CONC_D, "set dish plinth");
    }
    // the big dish (landmark): decoration on the east edge
    sat_dish(k, v(46.0, 0.0, 0.0), -FRAC_PI_2 + 0.3, 12.0, "big dish landmark");
    // equipment hut on the plateau (cover)
    k.cbx(v(28.0, Y2, 1.0), v(31.0, Y2 + 2.4, 4.0), SheetMetal, srgb(0.85, 0.86, 0.84), "set equipment hut");
    k.glow(Box, v(29.5, Y2 + 2.5, 2.5), v(0.3, 0.2, 0.3), R0, [1.0, 0.2, 0.1], 3.0, "hut beacon");
}

/// Blast screens of the proving pit: centre x, z, runs along x?, length.
const SCREENS: [(f32, f32, bool, f32); 10] = [
    (-19.5, -23.4, false, 5.2),
    (-19.5, -31.6, false, 5.2),
    (-19.5, -40.4, false, 5.2),
    (-19.5, -48.4, false, 5.2),
    (-14.7, -52.6, true, 5.2),
    (-6.7, -52.6, true, 5.2),
    (0.4, -53.6, true, 5.2),
    (19.5, -25.0, false, 5.2),
    (19.5, -34.0, false, 5.2),
    (19.5, -46.5, false, 5.2),
];
const SCREEN_H: f32 = 3.0;

/// One screen: a concrete wall on a foot, steel coping with a hazard band, its number, shell marks on the ring's side,
/// buttresses and a caged red lamp on the walk's side.
fn blast_screen(k: &mut Kit, x: f32, z: f32, along_x: bool, len: f32, no: u32) {
    let size = |l: f32, h: f32, t: f32| if along_x { v(l, h, t) } else { v(t, h, l) };
    // unit vector toward the ring, and along the wall
    let (front, side) = if along_x { (Vec3::Z, Vec3::X) } else { (Vec3::X * -x.signum(), Vec3::Z) };
    let c = v(x, 0.0, z);
    let half = size(len, 0.0, 0.6) * 0.5;
    k.cbx(c - half, c + half + Vec3::Y * SCREEN_H, ReinforcedConcrete, [0.52, 0.53, 0.52], "set blast screen");
    k.prop(Box, c + Vec3::Y * 0.16, size(len + 0.3, 0.32, 0.95), R0, CONC_D, Concrete, "screen foot");
    k.prop(Box, c + Vec3::Y * (SCREEN_H - 0.02), size(len + 0.1, 0.16, 0.74), R0, STEEL_C, Steel, "screen coping");
    k.prop(Box, c + Vec3::Y * (SCREEN_H - 0.32), size(len + 0.02, 0.26, 0.63), R0, HAZ, Concrete, "screen hazard band");
    for i in 0..4 {
        let at = c + side * ((i as f32 - 1.5) * len * 0.25) + Vec3::Y * (SCREEN_H - 0.32);
        k.prop(Box, at, size(0.34, 0.27, 0.645), R0, [0.1, 0.1, 0.1], Concrete, "screen hazard band");
    }
    for i in 0..3u32 {
        let j = |q: u32| h01(no * 31 + i * 7 + q);
        let at = c + side * ((j(0) - 0.5) * len * 0.8) + Vec3::Y * (0.8 + 1.2 * j(1)) + front * 0.3;
        let d = 0.22 + 0.3 * j(2);
        k.prop(Cylinder, at, v(d, 0.03, d * 0.8), orient(front), [0.13, 0.13, 0.14], Concrete, "screen shell mark");
    }
    for s in [-0.32f32, 0.32] {
        k.prop(Wedge, c + side * (s * len) - front * 0.52 + Vec3::Y * 0.9, v(0.45, 1.8, 0.3), v((-front.z).atan2(front.x) + PI, 0.0, 0.0), CONC_D, Concrete, "screen buttress");
    }
    k.glow(Box, c - front * 0.36 + Vec3::Y * 2.2, v(0.16, 0.24, 0.16), R0, [1.0, 0.22, 0.12], 2.0, "screen lamp");
    k.letters(&no.to_string(), c + front * 0.33 + Vec3::Y * 1.55, front.x.atan2(front.z), 1.1, [0.95, 0.92, 0.86], 1.2, "screen number");
}

fn arena(k: &mut Kit) {
    // ROBOT ARENA: floor 0, x -28..28, z -60..-16; galleries (2.4) both sides join the yard
    terrace(k, -36.0, -60.0, -28.0, -16.0, 0.0, Y1, Concrete, CONC, CONC_D, "west gallery");
    terrace(k, 28.0, -60.0, 36.0, -16.0, 0.0, Y1, Concrete, CONC, CONC_D, "east gallery");
    // outer walls + north wall with the gate to the pen
    k.cbx(v(-37.0, 0.0, -61.0), v(-36.0, 8.0, -16.0), ReinforcedConcrete, CONC_D, "arena wall");
    k.cbx(v(36.0, 0.0, -61.0), v(37.0, 8.0, -16.0), ReinforcedConcrete, CONC_D, "arena wall");
    k.cbx(v(-36.0, 0.0, -61.0), v(-3.0, 8.0, -60.0), ReinforcedConcrete, CONC_D, "arena wall");
    k.cbx(v(3.0, 0.0, -61.0), v(28.0, 8.0, -60.0), ReinforcedConcrete, CONC_D, "arena wall");
    k.cbx(v(-3.0, 4.2, -61.0), v(3.0, 8.0, -60.0), ReinforcedConcrete, CONC_D, "arena gate lintel");
    k.door_leaf(v(0.0, 0.0, -60.5), true);
    // stairs: central from the yard edge, one from each gallery
    flight(k, v(0.0, 0.0, -16.0 - 6.0 * STEP_RUN), Dir::S, 4.0, Y1, Concrete, CONC, HAZ, "arena centre");
    flight(k, v(25.6, 0.0, -50.0), Dir::E, 1.6, Y1, Steel, STEEL_C, HAZ, "arena east");
    flight(k, v(-25.6, 0.0, -50.0), Dir::W, 1.6, Y1, Steel, STEEL_C, HAZ, "arena west");
    // wave 6: the service stair down to the observers' walk behind the blast screens
    flight(k, v(-25.0, 0.0, -16.0 - 6.0 * STEP_RUN), Dir::S, 2.0, Y1, Concrete, CONC, HAZ, "arena service");
    // rails on the yard edge and gallery edges (decoration, stairs left open)
    rail_props(k, v(-28.0, Y1, -16.0), v(-26.2, Y1, -16.0), HAZ);
    rail_props(k, v(-23.8, Y1, -16.0), v(-2.2, Y1, -16.0), HAZ);
    rail_props(k, v(2.2, Y1, -16.0), v(28.0, Y1, -16.0), HAZ);
    for x in [-28.0f32, 28.0] {
        rail_props(k, v(x, Y1, -18.0), v(x, Y1, -49.0), HAZ);
    }
    // gantry pillars (cover) + overhead crane beams
    for (x, z) in [(-12.0, -28.0), (12.0, -28.0), (-12.0, -50.0), (12.0, -50.0)] {
        k.cbx(v(x - 0.8, 0.0, z - 0.8), v(x + 0.8, 5.0, z + 0.8), ReinforcedConcrete, srgb(0.42, 0.43, 0.45), "arena pillar");
        for i in 0..4 {
            k.prop(Box, v(x, 0.6 + i as f32 * 1.2, z), v(1.64, 0.3, 1.64), R0, if i % 2 == 0 { HAZ } else { [0.1, 0.1, 0.1] }, Concrete, "pillar hazard band");
        }
    }
    for x in [-12.0f32, 12.0] {
        k.prop(Box, v(x, 5.5, -39.0), v(0.8, 1.0, 23.6), R0, STEEL_C, Steel, "crane beam");
    }
    k.prop(Box, v(0.0, 6.2, -36.0), v(25.0, 0.8, 1.2), R0, HAZ, Steel, "crane bridge landmark");
    k.prop(Box, v(0.0, 5.3, -36.0), v(1.6, 1.0, 1.6), R0, [0.2, 0.2, 0.2], Steel, "crane trolley");
    rod(k, v(0.0, 4.8, -36.0), v(0.0, 2.2, -36.0), 0.05, [0.1, 0.1, 0.1], Steel, "crane hook cable");
    // blast barriers + crates (low cover around the ring)
    for (x, z, along_x) in [(-18.0, -36.0, false), (18.0, -40.0, false), (8.0, -24.0, true), (0.0, -46.0, true)] {
        let (sx, sz) = if along_x { (2.8, 0.7) } else { (0.7, 2.8) };
        k.cbx(v(x - sx * 0.5, 0.0, z - sz * 0.5), v(x + sx * 0.5, 1.1, z + sz * 0.5), ReinforcedConcrete, srgb(0.56, 0.56, 0.54), "set blast barrier");
        k.prop(Box, v(x, 0.9, z), v(sx + 0.02, 0.12, sz + 0.02), R0, HAZ, Concrete, "barrier stripe");
    }
    for (x, z) in [(-26.6, -25.0), (22.0, -56.0), (-22.0, -56.0)] {
        k.cbx(v(x - 0.8, 0.0, z - 0.8), v(x + 0.8, 1.6, z + 0.8), Wood, [0.50, 0.38, 0.22], "set crate");
    }
    // Wave 6: Voss tests his machine here, so his engineers walk behind blast screens. A west lane from the service stair
    // to the gate, three screens on the east side. Higher than GOLIATH's cannons (2.1 m) and dearer than any bullet; the
    // gaps are 3 m, wide enough for him, and nothing stands within 9 m of his ring.
    for (i, (x, z, along_x, len)) in SCREENS.into_iter().enumerate() {
        blast_screen(k, x, z, along_x, len, i as u32 + 1);
    }
    k.sign("ESSAIS", v(-22.6, Y1 + 1.5, -15.9), 0.0, 0.42, [0.95, 0.92, 0.86], VOSS_RED, None, "arena sign");
    arena_marks(k, BOSS.x, 0.0, BOSS.z, 7.0);
    // GOLIATH's charging cradle on the north wall (decoration)
    k.prop(Box, v(-14.0, 3.5, -59.6), v(5.0, 7.0, 0.6), R0, STEEL_C, Steel, "robot cradle");
    for dx in [-2.0f32, 2.0] {
        k.glow(Box, v(-14.0 + dx, 4.0, -59.25), v(0.4, 5.0, 0.1), R0, [1.0, 0.35, 0.1], 2.0, "cradle lights");
    }
    k.sign("TERMINUS", v(-14.0, 7.6, -59.5), 0.0, 0.9, [0.95, 0.92, 0.86], VOSS_RED, Some([0.08, 0.07, 0.10]), "terminus sign");
}

fn tower(k: &mut Kit) {
    // VOSS'S TOWER (9.6) on the east gallery: two flights + a landing, lift doors at the foot (arena side)
    flight(k, v(32.0, Y1, -42.0), Dir::N, 1.4, 3.6, Steel, STEEL_C, HAZ, "tower 1");
    k.block(30.8, -47.6, 33.2, -45.6, Y1, 6.0, Steel, "alt tower landing");
    flight(k, v(32.0, 6.0, -47.6), Dir::N, 1.4, 3.6, Steel, STEEL_C, HAZ, "tower 2");
    // the second flight stands on a steel stair core (FX6: it read as hanging in the air from the yard edge)
    k.cbx(v(31.3, Y1, -51.2), v(32.7, 6.0, -47.6), Steel, STEEL_C, "tower stair core");
    terrace(k, 28.0, -60.0, 36.0, -51.2, 0.0, Y_TOWER, ReinforcedConcrete, srgb(0.26, 0.27, 0.30), VOSS_RED, "voss tower");
    // parapet + glass booth (props) + lift doors
    rail_props(k, v(28.2, Y_TOWER, -59.8), v(28.2, Y_TOWER, -51.4), STEEL_C);
    rail_props(k, v(28.2, Y_TOWER, -59.8), v(35.8, Y_TOWER, -59.8), STEEL_C);
    k.prop(Box, v(34.0, Y_TOWER + 1.3, -58.0), v(3.0, 2.6, 3.0), R0, srgb(0.30, 0.45, 0.55), Glass, "voss booth");
    k.glow(Box, v(34.0, Y_TOWER + 2.75, -58.0), v(3.2, 0.3, 3.2), R0, VOSS_RED, 1.6, "booth band");
    k.prop(Box, v(27.95, 1.4, -58.6), v(0.1, 2.8, 2.4), R0, srgb(0.70, 0.72, 0.74), Steel, "lift doors");
    k.glow(Box, v(27.9, 3.0, -58.6), v(0.06, 0.25, 1.2), R0, [1.0, 0.6, 0.1], 2.5, "lift lamp");
    k.prop(Box, v(32.0, 4.8, -51.15), v(6.0, 3.0, 0.1), R0, VOSS_RED, Fabric, "voss banner");
}

fn sub_pen(k: &mut Kit) {
    // SUBMARINE PEN behind the north gate: water both sides of a dock, end zone at the dock head
    k.water(-55.0, -70.0, -6.0, -63.0, PEN_Y);
    k.water(6.0, -70.0, 55.0, -63.0, PEN_Y);
    for (x0, x1) in [(-95.0f32, -6.0f32), (6.0, 95.0)] {
        water_hole(k, [x0, -110.0], [x1, -63.0], PEN_Y, [0.0, -1.1], 7.0, false);
        k.prop(Box, v((x0 + x1) * 0.5, PEN_Y - 0.06, -86.5), v(x1 - x0, 0.1, 47.0), R0, srgb(0.08, 0.11, 0.15), Water, "pen water");
    }
    // the submarine (decoration)
    let sub = [0.14, 0.15, 0.17];
    let first = k.l.props.len();
    k.prop(Capsule, v(-20.0, 0.2, -66.5), v(3.4, 22.0, 3.4), v(FRAC_PI_2, FRAC_PI_2, 0.0), sub, Steel, "submarine hull landmark");
    k.prop(Box, v(-18.0, 2.4, -66.5), v(3.6, 2.6, 1.6), R0, sub, Steel, "submarine sail");
    k.prop(Cylinder, v(-18.0, 4.6, -66.5), v(0.15, 2.0, 0.15), R0, sub, Steel, "periscope");
    // wave 6 (I2): Type 206A, 48.6 m, bow east, moored along the dock with four doubled lines, fenders and a brow
    k.floats(first, Boat::Type206, v(-34.0, PEN_Y, -66.5), -FRAC_PI_2, 48.6);
    let first = k.l.props.len();
    for (x, bz) in [(-12.5f32, -64.0f32), (-13.5, -68.0)] {
        for dz in [0.0f32, 0.16] {
            rod(k, v(-5.5, 0.55, bz + dz), v(x, PEN_Y + 1.1, -66.5 + dz), 0.035, [0.72, 0.66, 0.50], Fabric, "mooring line");
        }
    }
    k.prop(Box, v(-8.0, 0.42, -66.5), v(4.6, 0.10, 0.9), v(0.0, 0.0, -0.06), [0.55, 0.42, 0.26], Wood, "brow");
    for z in [-65.2f32, -67.8] {
        k.prop(Sphere, v(-6.3, -0.1, z), v(0.5, 0.8, 0.5), R0, [0.08, 0.08, 0.09], Rubber, "fender");
    }
    k.only_with_boats(first);
    // dock bollards + extraction light
    for x in [-5.5f32, 5.5] {
        for z in [-64.0f32, -68.0] {
            k.prop(Cylinder, v(x, 0.35, z), v(0.4, 0.7, 0.4), R0, [0.1, 0.1, 0.1], Steel, "bollard");
        }
    }
    k.cbx(v(-6.0, 0.0, -62.6), v(-4.0, 1.2, -61.6), Concrete, CONC_D, "set dock block");
}

fn edges(k: &mut Kit) {
    // basalt cliffs west + east of the arena/yard (backdrop walls, not walkable)
    cliff(k, -55.0, -62.0, -41.0, 30.0, 10.0, [0.20, 0.21, 0.23], 111);
    cliff(k, 41.0, -62.0, 55.0, -14.0, 9.0, [0.20, 0.21, 0.23], 112);
    cliff(k, 44.0, 22.0, 55.0, 44.0, 7.0, [0.22, 0.22, 0.24], 113);
    // rusted oil tanks on the yard's east edge (one cover solid each)
    for (i, (x, z)) in [(30.0, 36.0), (36.5, 28.0)].into_iter().enumerate() {
        oil_tank(k, x, Y1, z, 2.6, 6.0, 40 + i as u32);
        k.cbx(v(x - 2.4, Y1, z - 2.4), v(x + 2.4, Y1 + 6.0, z + 2.4), SheetMetal, RUST, "set oil tank");
    }
}

fn lights(k: &mut Kit) {
    let sodium = [1.0, 0.70, 0.40];
    let cold = [0.70, 0.82, 1.0];
    let beach = k.lamp(v(0.0, 6.5, 48.5), sodium, 70000.0, 22.0, None, false, false);
    let yard = k.lamp(v(0.0, 7.5, 10.0), sodium, 110000.0, 30.0, None, true, true);
    let hall = k.lamp(v(-18.0, Y1 + 4.0, 33.0), [1.0, 0.85, 0.6], 40000.0, 14.0, None, false, false);
    k.lamp(v(13.0, Y1 + 3.5, 34.0), [1.0, 0.8, 0.55], 30000.0, 10.0, None, false, false);
    k.lamp(v(-15.0, 2.0, -8.0), [0.55, 0.95, 0.75], 30000.0, 12.0, None, false, false);
    k.lamp(v(-20.0, 9.0, -28.0), cold, 160000.0, 34.0, Some(v(0.5, -0.8, -0.3)), true, true);
    k.lamp(v(20.0, 9.0, -50.0), cold, 140000.0, 32.0, Some(v(-0.5, -0.8, 0.4)), true, false);
    k.lamp(v(32.0, Y_TOWER + 3.0, -56.0), [1.0, 0.2, 0.15], 30000.0, 16.0, None, false, false);
    k.lamp(v(0.0, 5.0, -65.0), cold, 50000.0, 16.0, None, false, false);
    k.lamp(v(28.0, Y2 + 3.0, 0.0), sodium, 50000.0, 18.0, None, false, false);
    for (x, z) in [(0.0, 48.5), (0.0, 10.0)] {
        k.lamp_post(x + 1.5, if z > 40.0 { 0.0 } else { Y1 }, z, 5.5, [1.0, 0.75, 0.45], 3.0);
    }
    k.circuit(v(16.0, Y1, 36.5), v(6.4, Y1 + 1.2, 30.5), &[beach, yard, hall], Some(v(13.0, Y1 + 3.6, 27.7)));
    // one old interactive barrel by the boiler house (the PROPS-simulated ones are in `placements`)
    k.barrel(4.6, Y1, 36.0);
}

fn actors(k: &mut Kit) {
    k.spawn(v(0.0, 0.0, 58.0), 0.0, v(4.0, 1.0, 4.0));
    k.end(v(0.0, 0.0, -66.0), v(3.0, 1.0, 3.0));
    // slots index the mission loadout: 0 p9, 1 cb556, 2 sg12p, 3 sn338
    k.bot(v(12.0, 0.0, 52.0), PI, "guard", 1, &[v(-12.0, 0.0, 52.5), v(14.0, 0.0, 49.0)]);
    k.bot(v(-2.0, Y1, 22.0), PI, "guard", 1, &[v(-2.0, Y1, 8.0), v(-30.0, Y1, 20.0)]);
    k.bot(v(-24.0, Y1, 37.5), PI, "guard", 2, &[v(-10.0, Y1, 38.5)]);
    k.bot(v(11.0, Y1, 35.0), -FRAC_PI_2, "guard", 1, &[]);
    k.bot(v(30.0, Y2, -11.0), FRAC_PI_2, "sniper", 3, &[]);
    k.bot(v(22.0, Y2, 11.0), PI, "guard", 1, &[v(37.0, Y2, 11.0), v(37.0, Y2, -9.5), v(22.0, Y2, -9.5)]);
    k.bot(v(-14.0, 0.0, -6.5), 0.0, "guard", 2, &[]);
    k.bot(v(-32.0, Y1, -24.0), FRAC_PI_2, "guard", 1, &[v(-32.0, Y1, -56.0)]);
    k.bot(v(-14.0, 0.0, -55.0), 0.0, "guard", 2, &[v(14.0, 0.0, -56.0)]);
    k.bot(v(33.0, Y_TOWER, -56.0), FRAC_PI_2, "sniper", 3, &[]);
    k.bot(v(3.5, 0.0, -65.0), 0.0, "guard", 1, &[]);
    use ObjectiveKind::*;
    k.objective(1, Reach, v(-20.0, Y1, 33.0), "inside the flensing hall", false, 400);
    k.objective(2, Sabotage, v(-17.5, 0.0, -8.0), "archive core", false, 1000);
    k.objective(3, Eliminate, BOSS, "GOLIATH", true, 1000);
    k.objective(4, StayUndetected, v(-10.0, Y1, 1.6), "silo door before the sirens", true, 500);
}

/// Wave-5 placements: physical props (PROPS) and entrance points (TACTICS4).
fn placements(k: &mut Kit) {
    use PropKind::*;
    // barrels: yard, boiler house, arena edges (chain-reaction clusters)
    for (x, y, z) in [
        (-5.0, Y1, 17.0),
        (-5.8, Y1, 17.6),
        (4.6, Y1, 34.8),
        (-26.0, Y1, -4.0),
        (-16.4, 0.0, -44.0),
        (-17.0, 0.0, -43.2),
        (20.0, 0.0, -30.0),
        (-8.0, 0.0, -21.0),
        (6.0, 0.0, -52.5),
        (38.5, Y2, -11.0),
    ] {
        phys(k, ExplosiveBarrel, v(x, y, z), h01((x * 7.0 + z) as u32) * PI, "lair barrel");
    }
    // ammo crates: hall mezzanine, bunker, arena
    for (x, y, z) in [(-26.0, 5.0, 28.0), (-12.5, 0.0, -9.0), (-26.8, 0.0, -30.0), (24.0, 0.0, -46.0), (26.0, Y1, 24.0)] {
        phys(k, AmmoCrate, v(x, y, z), 0.3, "lair ammo crate");
    }
    // fuel tanks: by the generator yard, arena corners
    phys(k, FuelTank, v(-16.5, 0.0, -18.4), 0.0, "lair fuel tank");
    phys(k, FuelTank, v(24.0, 0.0, -20.5), 0.0, "lair fuel tank");
    phys(k, FuelTank, v(34.0, Y1, 16.0), FRAC_PI_2, "lair fuel tank");
    // window panes in the open gaps (sill 0.9, 1.3 high): hall south, boiler west + south
    pane(k, v(-24.0, Y1 + 0.9, 40.0), 1.4, 1.3, true, "hall pane");
    pane(k, v(6.0, Y1 + 0.9, 37.5), 1.4, 1.3, false, "boiler pane");
    pane(k, v(10.0, Y1 + 0.9, 40.0), 1.4, 1.3, true, "boiler pane");
    pane(k, v(16.0, Y1 + 0.9, 40.0), 1.4, 1.3, true, "boiler pane");
    // entrances
    use EntranceCue::*;
    entrance(k, 1, EntranceKind::Rappel, v(-15.0, 5.4, 0.3), PI, Objective(111), &["guard", "guard"]);
    entrance(k, 2, EntranceKind::DoorBreach, v(6.0, Y1, 33.0), -FRAC_PI_2, Alarm, &["guard", "guard"]);
    entrance(k, 3, EntranceKind::Van, v(40.0, 0.0, 49.0), FRAC_PI_2, zone(-8.0, 40.0, 8.0, 48.0, 0.0), &["guard", "guard", "guard"]);
    entrance(k, 4, EntranceKind::Lift, v(27.5, 0.0, -60.0), 2.356, Objective(112), &["guard", "guard"]);
    entrance(k, 5, EntranceKind::Parachute, v(-10.0, 0.0, -34.0), 0.0, zone(-28.0, -30.0, 28.0, -17.0, 0.0), &["guard", "guard", "guard"]);
}

fn dressing(k: &mut Kit) {
    biome_layers(k, Biome::Subantarctic, 11, 14, 20);
    // near layer along the walk: beach, yard, arena edges (rain puddles)
    near_strip(k, v(-30.0, 0.0, 56.0), v(30.0, 0.0, 56.0), 2.0, 14, Biome::Subantarctic, Weather::Rain, 1101);
    near_strip(k, v(-4.0, Y1, 42.0), v(-4.0, Y1, 2.0), 1.5, 8, Biome::Subantarctic, Weather::Rain, 1102);
    near_strip(k, v(-26.0, 0.0, -20.0), v(-26.0, 0.0, -58.0), 0.5, 6, Biome::Subantarctic, Weather::Rain, 1103);
    // whale bones and chains on the shingle
    for i in 0..6 {
        let x = -40.0 + i as f32 * 3.2;
        k.prop(Capsule, v(x, 0.2, 58.0 + h01(i) * 3.0), v(0.35, 3.0, 0.35), v(h01(i + 9) * PI, FRAC_PI_2, 0.0), [0.88, 0.84, 0.72], Wood, "whale rib");
    }
    for i in 0..8 {
        let a = v(-21.0 + i as f32 * 0.5, 0.1, 57.0);
        k.prop(Torus, a, v(0.35, 0.08, 0.35), v(0.0, FRAC_PI_2, 0.0), RUST, Steel, "slip chain");
    }
    // pylons with cables from the plateau to the hall (skyline line work)
    let tops = [v(40.0, 14.0, 18.0), v(10.0, 13.0, 24.0), v(-36.0, 13.0, 24.0)];
    for t in tops {
        rod(k, v(t.x, if t.x > 15.0 { Y2 } else { Y1 }, t.z), t, 0.18, STEEL_C, Steel, "pylon");
        k.prop(Box, t, v(3.0, 0.2, 0.2), R0, STEEL_C, Steel, "pylon arm");
    }
    for w in tops.windows(2) {
        for dx in [-1.3f32, 1.3] {
            rod(k, w[0] + v(dx, 0.0, 0.0), w[1] + v(dx, 0.0, 0.0), 0.03, [0.08, 0.08, 0.08], Steel, "power cable");
        }
    }
    // weather station mast (the lair's cover story) + windsock-ish anemometer
    rod(k, v(-38.0, Y1, 40.0), v(-38.0, Y1 + 10.0, 40.0), 0.12, [0.9, 0.9, 0.9], Steel, "met mast landmark");
    for i in 0..3 {
        let a = i as f32 * 2.1;
        rod(k, v(-38.0, Y1 + 10.0, 40.0), v(-38.0 + a.sin() * 0.6, Y1 + 10.0, 40.0 + a.cos() * 0.6), 0.03, [0.9, 0.9, 0.9], Steel, "anemometer");
    }
    k.sign("METEO TAAF", v(-38.0, Y1 + 2.0, 40.2), 0.0, 0.3, [0.10, 0.20, 0.50], [0.95, 0.95, 0.95], None, "met sign");
    // floodlit rain streaks under the arena floods (thin glowing sheets)
    for (x, z) in [(-20.0, -28.0), (20.0, -50.0)] {
        for i in 0..4 {
            k.glow(Box, v(x + i as f32 * 0.7 - 1.0, 4.5, z + i as f32 * 0.4), v(0.02, 8.0, 0.02), R0, [0.75, 0.85, 1.0], 0.8, "rain streak");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::WalkGrid;

    /// Wave 6: the blast screens hide a man from GOLIATH's cannons, and GOLIATH (2 m wide) still gets everywhere on the pit
    /// floor, so nobody can sit out the fight behind concrete.
    #[test]
    fn screens_give_cover_and_leave_the_boss_his_ways() {
        let l = crate::maps::level(11).unwrap();
        let ring = l.solids.iter().filter(|s| s.tag.contains("blast screen")).map(|s| (s.center - BOSS).with_y(0.0).length()).fold(f32::MAX, f32::min);
        assert!(ring > 9.0, "a screen {ring:.1} m from the ring");

        // flood of the floor with a disc of 1 m radius
        let (nx, nz) = (112usize, 88usize);
        let at = |i: usize| (-28.0 + (i % nx) as f32 * 0.5 + 0.25, -60.0 + (i / nx) as f32 * 0.5 + 0.25);
        let free: Vec<bool> = (0..nx * nz)
            .map(|i| {
                let (x, z) = at(i);
                x.abs() < 27.0
                    && !l.solids.iter().any(|s| {
                        let (lo, hi) = (s.center - s.size * 0.5, s.center + s.size * 0.5);
                        let d = Vec3::new((lo.x - x).max(x - hi.x).max(0.0), 0.0, (lo.z - z).max(z - hi.z).max(0.0));
                        hi.y > 0.5 && lo.y < 3.0 && d.length() < 1.0
                    })
            })
            .collect();
        let cell = |x: f32, z: f32| ((z + 60.0) / 0.5) as usize * nx + ((x + 28.0) / 0.5) as usize;
        let mut seen = vec![false; nx * nz];
        let mut todo = vec![cell(BOSS.x, BOSS.z)];
        while let Some(i) = todo.pop() {
            if seen[i] || !free[i] {
                continue;
            }
            seen[i] = true;
            let (x, z) = (i % nx, i / nx);
            for (ok, j) in [(x > 0, i.wrapping_sub(1)), (x + 1 < nx, i + 1), (z > 0, i.wrapping_sub(nx)), (z + 1 < nz, i + nx)] {
                if ok {
                    todo.push(j);
                }
            }
        }
        let (n, r) = (free.iter().filter(|f| **f).count(), seen.iter().filter(|s| **s).count());
        println!("pit floor open to a 2 m machine: {n} cells, he reaches {r}");
        assert!(r as f32 > 0.97 * n as f32, "{r} of {n}");
        for (x, z) in [(-23.4, -24.0), (-23.4, -40.0), (-14.0, -57.0), (0.0, -57.5), (23.0, -34.0), (23.0, -47.0)] {
            assert!(seen[cell(x, z)], "he cannot come to ({x}, {z})");
        }

        // the walk behind the screens, seen from his ring: chest height, cannon height
        let g = WalkGrid::build(&l);
        let lane: Vec<Vec3> = (0..60).map(|i| v(-23.4, 1.2, -21.0 - i as f32 * 0.5)).collect();
        let hidden = lane.iter().filter(|p| !g.visible(BOSS + Vec3::Y * 2.1, **p)).count();
        println!("walk hidden from the ring: {hidden} of {}", lane.len());
        assert!(hidden * 10 >= lane.len() * 6);
    }
}
