//! Mission 8 — 1988, Los Angeles: Halcyon Tower, Christmas Eve, winter night, clear.
//! South plaza (start) with the fountain, LA palms in string lights, the street and the cars.
//! The tower: 5 floors (3.6 m) behind a dressed glass curtain wall (lit / dark office bays,
//! bronze mullions, cyan crown, HALCYON roof sign), an elevator core, drywall offices with
//! CRT desks, the service stairwell on the west side, a double-height lobby atrium (east)
//! with the Christmas tree, the executive floor (4) dressed for the office Christmas party,
//! the roof with the mechanical room (ladder), the helipad (end zone) and a police helicopter
//! on approach. Downtown skyline backdrop to the north / east / west (props only).
use super::kit::*;
use super::kit_c::*;
use crate::def::PropShape::*;
use crate::def::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const FACADE: [f32; 3] = [0.35, 0.33, 0.38];
const NEON_PINK: [f32; 3] = [1.0, 0.20, 0.65];
const NEON_CYAN: [f32; 3] = [0.20, 0.95, 1.0];
const OFFICE: [f32; 3] = [0.95, 0.95, 1.0];
const LIT_WARM: [f32; 3] = [1.0, 0.86, 0.55];
const LIT_COOL: [f32; 3] = [0.78, 0.92, 1.0];
const DARK_GLASS: [f32; 3] = [0.10, 0.16, 0.27];
const BRONZE: [f32; 3] = [0.52, 0.42, 0.30];
const XMAS: [[f32; 3]; 4] = [[1.0, 0.2, 0.2], [0.3, 1.0, 0.4], [0.35, 0.6, 1.0], [1.0, 0.85, 0.3]];

pub fn build() -> Kit {
    let mut k = Kit::new(8, "Halcyon Tower", 50.0, 60.0, 40.0);
    k.ground(Concrete, srgb(0.40, 0.40, 0.44));

    // --- tower: 5 floors + roof
    let (x0, z0, x1, z1) = (-20.0, -45.0, 20.0, -5.0);
    let t = k.house(&House {
        x0,
        z0,
        x1,
        z1,
        floors: 5,
        floor_h: 3.6,
        wall: Concrete,
        color: Some(FACADE),
        doors: vec![(Side::S, 0.3), (Side::S, 0.7)],
        windows: 2,
        roof_access: true,
        tag: "tower",
        ..Default::default()
    });
    let fy = t.floor_y;
    let roof = fy[5];
    // elevator core (full height, blocks sight through the middle)
    k.cbx(v(-3.0, 0.0, -28.0), v(3.0, roof + 2.0, -22.0), ReinforcedConcrete, [0.55, 0.55, 0.58], "core");
    k.inter(InteractiveKind::ElectricCable, v(0.0, roof * 0.5, -28.1), v(0.1, roof, 0.1), Rubber, vec![]);
    // lobby atrium: the floor-1 slab is open over the east lobby (double height, Christmas tree)
    let atrium = [6.0, -21.0, 17.0, -8.0];
    cut_slab(&mut k, fy[1], atrium);
    for (a, b) in [((6.0, -21.0), (17.0, -21.0)), ((6.0, -21.0), (6.0, -8.0)), ((17.0, -21.0), (17.0, -8.0)), ((6.0, -8.0), (17.0, -8.0))] {
        k.railing(a.0, a.1, b.0, b.1, fy[1], Glass);
    }
    let dry = Some(srgb(0.88, 0.88, 0.85));
    for f in 0..5usize {
        let y = fy[f];
        // partitions: an east office block and a north meeting room, each with a door
        k.wall(4.0, -25.0, 19.7, -25.0, y, 3.3, 0.12, Drywall, dry, &[door(4.0)]);
        // 2.0 m office door (was 1.3 m): with the 0.35 m player radius a 1.3 m door left 0.6 m of
        // clearance and the scripted agent clipped the frame turning out of it (gate 2, m8 stuck 130 s).
        k.wall(8.0, -44.7, 8.0, -25.1, y, 3.3, 0.12, Drywall, dry, &[wide_door(12.0, 2.0)]);
        let dx = if f % 2 == 0 { -10.0 } else { -6.0 };
        k.cbx(v(dx, y, -16.0), v(dx + 3.0, y + 0.8, -15.0), Wood, [0.45, 0.30, 0.20], "desk");
        if f != 1 {
            k.cbx(v(12.0, y, -18.0), v(15.0, y + 0.8, -17.0), Wood, [0.45, 0.30, 0.20], "desk");
        }
        let lamp = k.lamp(v(0.0, y + 3.0, -15.0), OFFICE, 60_000.0, 14.0, None, f == 2, false);
        let _ = lamp;
    }
    // executive floor (4): blinds, vault on floor 3
    k.curtain(v(-10.0, fy[4] + 1.5, -5.6), true, 2.4);
    k.curtain(v(10.0, fy[4] + 1.5, -5.6), true, 2.4);
    k.inter(InteractiveKind::Safe, v(14.0, fy[3] + 1.0, -44.0), v(2.0, 2.0, 1.0), Steel, vec![]);
    k.inter(InteractiveKind::Document, v(13.5, fy[3] + 0.85, -17.5), v(0.4, 0.05, 0.3), Fabric, vec![]);
    k.inter(InteractiveKind::Radio, v(-11.0, fy[1] + 0.9, -15.5), v(0.4, 0.2, 0.3), SheetMetal, vec![]);
    k.door_leaf(v(-8.0, 0.0, -5.15), true);
    k.door_leaf(v(8.0, 0.0, -5.15), true);

    // --- roof: mechanical room (ladder), helipad, antenna
    k.cbx(v(8.0, roof, -16.0), v(16.0, roof + 3.0, -10.0), Concrete, FACADE, "mech room");
    k.ladder(v(12.0, roof, -10.0 + 6.0 * 0.4), Dir::N, 3.0);
    k.cbx(v(-6.0, roof, -42.0), v(6.0, roof + 0.1, -30.0), Concrete, [0.30, 0.31, 0.34], "helipad");
    k.solid(v(16.0, roof + 6.0, -40.0), v(0.3, 12.0, 0.3), Steel, "antenna");

    // --- plaza: fountain, planters (LA palms), street, cars
    k.cbx(v(-6.0, 0.0, 14.0), v(6.0, 0.6, 14.4), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(-6.0, 0.0, 23.6), v(6.0, 0.6, 24.0), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(-6.0, 0.0, 14.4), v(-5.6, 0.6, 23.6), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(5.6, 0.0, 14.4), v(6.0, 0.6, 23.6), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.water(-5.6, 14.4, 5.6, 23.6, 0.5);
    for (i, (x, z)) in [(-30.0, 10.0), (24.0, 10.0), (-30.0, 30.0), (24.0, 30.0), (-14.0, 2.0), (8.0, 2.0)].into_iter().enumerate() {
        k.cbx(v(x, 0.0, z), v(x + 6.0, 0.9, z + 2.0), Concrete, [0.55, 0.55, 0.55], "planter");
        let h = 8.5 + (i % 3) as f32 * 1.2;
        k.palm(x + 3.0, z + 1.0, h, 0.4 + i as f32 * 1.1);
        // Christmas in LA: string lights spiralling up the trunk
        for j in 0..3 {
            let a = j as f32 * 2.2 + i as f32;
            let yy = 1.6 + j as f32 * (h - 2.5) / 3.0;
            k.glow(Sphere, v(x + 3.0 + a.sin() * 0.3, yy, z + 1.0 + a.cos() * 0.3), v(0.22, 0.22, 0.22), Vec3::ZERO, XMAS[(i + j) % 4], 3.0, "string light");
        }
    }
    k.car(-20.0, 0.0, 48.0, true, [0.05, 0.05, 0.08]); // limo
    k.car(20.0, 0.0, 52.0, true, [0.92, 0.92, 0.95]); // police
    k.car(36.0, 0.0, 20.0, false, [0.70, 0.10, 0.10]);
    // loading dock east of the tower
    k.cbx(v(22.0, 0.0, -40.0), v(30.0, 1.2, -25.0), Concrete, [0.50, 0.50, 0.52], "dock");
    k.steps(v(26.0, 0.0, -25.0 + 3.0 * STEP_RUN), Dir::N, 2.0, 1.2, STEP_RISE, STEP_RUN, Concrete, "stairs");
    for (x, z) in [(24.0, -38.0), (25.0, -38.0), (28.0, -30.0)] {
        k.barrel(x, 1.2, z);
    }
    k.inter(InteractiveKind::GasCanister, v(29.0, 1.5, -38.0), v(0.3, 0.6, 0.3), SheetMetal, vec![]);
    // cover posts (TACTICS F12): dock crates, a filing cabinet on floor 3, a copier on floor 4
    for z in [-37.0f32, -28.0] {
        k.cbx(v(27.0, 1.2, z - 0.5), v(28.0, 2.2, z + 0.5), Wood, [0.62, 0.48, 0.30], "crate");
    }
    k.cbx(v(-13.9, fy[3], -17.1), v(-13.3, fy[3] + 1.3, -15.9), SheetMetal, [0.62, 0.62, 0.60], "filing cabinet");
    k.cbx(v(-3.0, fy[4], -13.3), v(-1.8, fy[4] + 1.1, -12.7), SheetMetal, [0.80, 0.78, 0.72], "copier");
    // wave 3 (G8, J20 #3): waist-high cubicles along the mission route on floors 2-4 = desk (0.76 m solid)
    // + 1.2 m fabric divider on the side AWAY from the route (CRT screens face the route, the agent crouches
    // behind desk + divider). Kept >= 1.2 m off every mission_8_run leg and off the bot patrol lines.
    // (centre at floor level, long axis along X?, divider side sign along the short axis, screen colour, xmas deco)
    let cubes: [(usize, f32, f32, bool, f32, u32); 7] = [
        (2, -10.5, -10.6, true, -1.0, 1),
        (3, -10.5, -10.6, true, -1.0, 2),
        (3, -6.0, -10.6, true, -1.0, 0),
        (3, 2.4, -14.5, false, 1.0, 1),
        (3, -0.5, -34.6, true, -1.0, 3),
        (3, 16.9, -38.5, false, 1.0, 0),
        (4, -15.0, -23.0, false, 1.0, 2),
    ];
    for (i, &(f, x, z, along_x, s, deco)) in cubes.iter().enumerate() {
        cubicle(&mut k, v(x, fy[f], z), along_x, s, i, deco);
    }
    // a 1.7 m office Christmas tree standing at the first cubicle of floors 3 and 4 (props, >= 2 m off the route)
    mini_tree(&mut k, v(-13.2, fy[3], -10.6), 1.7);
    mini_tree(&mut k, v(-15.0, fy[4], -20.6), 1.7);

    // --- lights: neon on the plaza, lobby circuit on the roof generator, searchlight
    let n1 = k.lamp(v(-12.0, 4.5, -4.0), NEON_PINK, 120_000.0, 16.0, None, false, false);
    let n2 = k.lamp(v(12.0, 4.5, -4.0), NEON_CYAN, 120_000.0, 16.0, None, false, false);
    let lobby = k.lamp(v(0.0, 3.2, -10.0), OFFICE, 80_000.0, 14.0, None, false, false);
    k.circuit(v(-12.0, roof, -38.0), v(-2.0, 1.4, -21.9), &[n1, n2, lobby], Some(v(0.0, 3.0, -5.6)));
    for (x, z) in [(-15.0, 40.0), (15.0, 40.0), (-25.0, 16.0), (25.0, 16.0)] {
        k.cbx(v(x - 0.1, 0.0, z - 0.1), v(x + 0.1, 4.5, z + 0.1), Steel, [0.12, 0.12, 0.14], "lamp post");
        k.lamp(v(x, 4.7, z), [1.0, 0.75, 0.45], 110_000.0, 18.0, None, false, false);
    }
    k.lamp(v(0.0, roof + 1.0, -36.0), [1.0, 0.3, 0.2], 40_000.0, 12.0, None, false, false);
    k.lamp(v(0.0, 6.0, 30.0), [0.9, 0.95, 1.0], 900_000.0, 60.0, Some(v(0.0, 0.8, -1.0).normalize()), true, true);

    // --- spawn, end, objectives
    k.spawn(v(0.0, 0.0, 50.0), 0.0, v(5.0, 1.0, 5.0));
    k.end(v(0.0, roof + 0.1, -36.0), v(4.0, 1.0, 4.0));
    k.objective(1, ObjectiveKind::Reach, v(-14.0, fy[2], -8.0), "service stairwell", false, 100);
    k.objective(2, ObjectiveKind::Sabotage, v(14.0, fy[3], -42.0), "vault relay", false, 250);
    k.objective(3, ObjectiveKind::Rescue, v(-8.0, fy[4], -36.0), "hostages", true, 200);
    k.objective(4, ObjectiveKind::Eliminate, v(-8.0, roof, -20.0), "Kessel", true, 150);

    // --- bots (2-3 per level)
    k.bot(v(0.0, 0.0, 30.0), PI, "guard", 1, &[v(-20.0, 0.0, 34.0), v(20.0, 0.0, 34.0)]);
    k.bot(v(0.0, 0.0, -12.0), PI, "guard", 2, &[v(-10.0, 0.0, -12.0), v(14.0, 0.0, -12.0)]);
    k.bot(v(26.0, 1.2, -33.0), PI, "guard", 1, &[v(26.0, 1.2, -38.0), v(26.0, 1.2, -27.0)]);
    k.bot(v(-10.0, fy[1], -35.0), PI, "guard", 1, &[v(-10.0, fy[1], -40.0), v(-10.0, fy[1], -12.0)]);
    k.bot(v(14.0, fy[1], -35.0), PI, "guard", 1, &[]);
    k.bot(v(6.0, fy[2], -12.0), PI, "guard", 2, &[v(-12.0, fy[2], -14.0), v(15.0, fy[2], -12.0)]);
    k.bot(v(14.0, fy[3], -35.0), PI, "guard", 1, &[v(12.0, fy[3], -40.0), v(16.0, fy[3], -28.0)]);
    k.bot(v(-12.0, fy[3], -40.0), PI, "guard", 2, &[v(-12.0, fy[3], -40.0), v(-12.0, fy[3], -16.0)]);
    k.bot(v(-4.0, fy[4], -38.0), PI, "guard", 2, &[v(-14.0, fy[4], -38.0), v(-4.0, fy[4], -14.0)]);
    k.bot(v(-8.0, fy[4], -34.0), 0.0, "civilian", 0, &[]);
    k.bot(v(-8.0, roof, -20.0), PI, "officer", 1, &[]);
    k.bot(v(8.0, roof, -36.0), PI, "sniper", 2, &[v(8.0, roof, -40.0), v(-14.0, roof, -40.0)]);

    // ================================================================ set dressing (props)
    curtain_wall(&mut k, &fy);
    offices(&mut k, &fy);
    atrium_xmas(&mut k, &fy, atrium);
    party_floor(&mut k, fy[4]);
    rooftop(&mut k, roof);
    plaza_street(&mut k);
    skyline(&mut k);
    stairwell_bay(&mut k, &fy);
    wave5(&mut k);
    k
}

/// Wave 4 (H9, J30 "the atrium/stairwell height promised by the objective is not shown"): the service stairwell
/// (the house's west stair lanes x -19.8..-17, z -9.9..-6.3, objective 1) shows on the plaza face as ONE continuous
/// lit shaft in the south face's west bay (x -19.9..-16.1, ground to roof, in front of the spandrels) in pale
/// fluorescent green, with the flights drawn as a dark zig-zag (stringer + handrail per flight, landing bars) — the
/// 1980s emergency-lit glazed stair, readable from the spawn as "the way up" on the side the objective marker points.
fn stairwell_bay(k: &mut Kit, fy: &[f32; 8]) {
    let (xa, xb, z) = (-19.9f32, -16.1f32, -4.86f32);
    let roof = fy[5];
    let lit = [0.74, 1.0, 0.80];
    let ink = [0.10, 0.11, 0.14];
    k.glow(Box, v((xa + xb) * 0.5, roof * 0.5, z), v(xb - xa, roof, 0.04), Vec3::ZERO, lit, 1.8, "stairwell glass");
    let (x0, x1) = (xa + 0.35, xb - 0.35);
    for f in 0..5usize {
        let y = fy[f];
        let hm = (fy[f + 1] - y) * 0.5;
        // two flights per storey: west->east up to the half landing, east->west up to the next floor
        for (a, b) in [(v(x0, y + 0.15, z + 0.03), v(x1, y + hm, z + 0.03)), (v(x1, y + hm, z + 0.03), v(x0, y + 2.0 * hm, z + 0.03))] {
            bar(k, a, b, 0.0, 0.22, 0.04, ink, 0.0, "stairwell flight");
            bar(k, a + Vec3::Y * 0.95, b + Vec3::Y * 0.95, 0.0, 0.05, 0.04, ink, 0.0, "stairwell handrail");
        }
        bar(k, v(x1 - 0.1, y + hm, z + 0.03), v(xb - 0.05, y + hm, z + 0.03), 0.0, 0.16, 0.04, ink, 0.0, "stairwell landing");
    }
}

const DESK: [f32; 3] = [0.62, 0.52, 0.40];
const DIVIDER: [f32; 3] = [0.42, 0.45, 0.50];
const GOLD: [f32; 3] = [1.0, 0.80, 0.25];

/// Waist-high office cubicle (wave 3, G8). SOLIDS: a 3.0 x 0.8 m desk 0.76 m high + a 1.2 m fabric divider
/// on side `s` (along the short axis). Props: a beige CRT terminal + keyboard facing the open side, a swivel
/// chair, gold tinsel + coloured bulbs on the divider top, and a Christmas extra by `deco` (1 Santa hat on
/// the CRT, 2 desk tree, 3 wreath on the divider).
fn cubicle(k: &mut Kit, c: Vec3, along_x: bool, s: f32, i: usize, deco: u32) {
    let (hl, hd) = (1.5f32, 0.4f32);
    let e = if along_x { v(hl, 0.0, hd) } else { v(hd, 0.0, hl) };
    k.cbx(c - e, c + e + Vec3::Y * 0.76, Wood, DESK, "desk");
    let side = if along_x { v(0.0, 0.0, s) } else { v(s, 0.0, 0.0) };
    let r = if along_x { v(1.0, 0.0, 0.0) } else { v(0.0, 0.0, 1.0) };
    let dc = c + side * (hd + 0.05);
    let de = if along_x { v(hl, 0.0, 0.05) } else { v(0.05, 0.0, hl) };
    k.cbx(dc - de, dc + de + Vec3::Y * 1.2, Fabric, DIVIDER, "cubicle divider");
    let n = -side; // screens face the open (route) side
    let screens = [[0.35, 1.0, 0.45], [1.0, 0.75, 0.3], [0.5, 0.75, 1.0]];
    let top = c + Vec3::Y * 0.76;
    crt_kb(k, top + side * 0.12 - r * 0.6, yaw_of(n), screens[i % 3], false);
    chair(k, c + n * 0.85 - r * 0.6, yaw_of(side), [0.25, 0.25, 0.35]);
    let rope = if along_x { v(3.0, 0.09, 0.15) } else { v(0.15, 0.09, 3.0) };
    // glowing (the night grade crushes unlit gold to the floor's indigo: V3 check at full res)
    k.glow(Box, dc + Vec3::Y * 1.23, rope, Vec3::ZERO, GOLD, 1.6, "tinsel");
    string_lights(k, dc + Vec3::Y * 1.33 - r * 1.3, dc + Vec3::Y * 1.33 + r * 1.3, 3, 0.0, &XMAS, 0.17);
    match deco {
        1 => santa_hat(k, top + side * 0.12 - r * 0.6 + Vec3::Y * 0.39),
        2 => mini_tree(k, top + r * 0.9 + side * 0.1, 0.75),
        3 => {
            let rot = if along_x { v(0.0, FRAC_PI_2, 0.0) } else { v(0.0, 0.0, FRAC_PI_2) };
            k.prop(Torus, dc + n * 0.07 + Vec3::Y * 0.85 + r * 0.6, v(0.6, 0.6, 0.6), rot, [0.10, 0.40, 0.20], Wood, "wreath");
            k.glow(Sphere, dc + n * 0.1 + Vec3::Y * 0.62 + r * 0.6, v(0.12, 0.12, 0.12), Vec3::ZERO, [1.0, 0.15, 0.15], 2.5, "wreath bow");
        }
        _ => {}
    }
}

/// Santa hat sitting on a CRT (`at` = monitor top): white brim, red cone tipped over, white pompom.
fn santa_hat(k: &mut Kit, at: Vec3) {
    k.prop(Cylinder, at + Vec3::Y * 0.03, v(0.3, 0.06, 0.3), Vec3::ZERO, [0.97, 0.97, 0.95], Fabric, "santa hat");
    k.prop(Cone, at + v(0.03, 0.2, 0.0), v(0.26, 0.34, 0.26), v(0.0, 0.0, -0.35), [0.85, 0.08, 0.10], Fabric, "santa hat");
    k.prop(Sphere, at + v(0.13, 0.36, 0.0), v(0.09, 0.09, 0.09), Vec3::ZERO, [0.97, 0.97, 0.95], Fabric, "santa hat");
}

/// Desk-top Christmas tree (two cones, gold star, two baubles).
fn mini_tree(k: &mut Kit, base: Vec3, h: f32) {
    k.prop(Cone, base + Vec3::Y * (h * 0.3), v(h * 0.55, h * 0.6, h * 0.55), Vec3::ZERO, [0.10, 0.42, 0.22], Wood, "xmas tree");
    k.prop(Cone, base + Vec3::Y * (h * 0.65), v(h * 0.38, h * 0.5, h * 0.38), Vec3::ZERO, [0.10, 0.42, 0.22], Wood, "xmas tree");
    k.glow(Sphere, base + Vec3::Y * (h * 0.95), Vec3::splat(h * 0.12), Vec3::ZERO, GOLD, 4.0, "xmas star");
    for (j, a) in [0.6f32, 3.4].into_iter().enumerate() {
        k.glow(Sphere, base + v(a.sin() * h * 0.2, h * 0.3, a.cos() * h * 0.2), Vec3::splat(h * 0.09), Vec3::ZERO, XMAS[j * 2], 2.8, "bauble");
    }
}

/// Outside of the concrete box: lit / dark office bays (merged runs per floor), bronze
/// mullions, floor lines, the cyan crown and the HALCYON roof sign.
fn curtain_wall(k: &mut Kit, fy: &[f32; 8]) {
    // (start corner, run direction, outward normal, side id); every side is 40 m
    let sides = [
        (v(-20.0, 0.0, -5.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, 1.0), 0u32),
        (v(-20.0, 0.0, -45.0), v(1.0, 0.0, 0.0), v(0.0, 0.0, -1.0), 1),
        (v(-20.0, 0.0, -45.0), v(0.0, 0.0, 1.0), v(-1.0, 0.0, 0.0), 2),
        (v(20.0, 0.0, -45.0), v(0.0, 0.0, 1.0), v(1.0, 0.0, 0.0), 3),
    ];
    let roof = fy[5];
    for (a, r, n, sid) in sides {
        let yaw = yaw_of(n);
        let face = a + n * 0.05;
        // the north face (sid 1) is only seen from outside the bounds: crown neon only (prop budget, wave 3)
        let bays = if sid == 1 { 0..0u32 } else { 0..5u32 };
        for f in bays {
            let y0 = fy[f as usize];
            // bay states: 0 = real window / door (leave open), 1 = dark glass, 2 = lit warm, 3 = lit cool
            let mut st = [1u8; 10];
            for (i, s) in st.iter_mut().enumerate() {
                let h = hash(f * 97 + sid * 31 + i as u32 * 7 + 3);
                *s = if h < 0.5 { if sid % 2 == 0 { 2 } else { 3 } } else { 1 };
            }
            if sid == 0 && f == 0 {
                // lobby frontage: lit glass between and beside the doors
                for (i, s) in st.iter_mut().enumerate() {
                    *s = if matches!(i, 2 | 3 | 6 | 7) { 0 } else { 2 };
                }
            } else {
                st[2] = 0;
                st[7] = 0;
            }
            if sid == 0 {
                st[0] = 0; // wave 4: the west bay of the south face is the lit service stairwell (stairwell_bay)
            }
            let mut i = 0;
            while i < 10 {
                let s = st[i];
                let mut j = i;
                while j + 1 < 10 && st[j + 1] == s {
                    j += 1;
                }
                if s != 0 {
                    let (s0, s1) = (i as f32 * 4.0 + 0.1, (j + 1) as f32 * 4.0 - 0.1);
                    let c = face + r * ((s0 + s1) * 0.5) + Vec3::Y * (y0 + 1.85);
                    let size = v(s1 - s0, 2.2, 0.06);
                    match s {
                        1 => {
                            k.prop(Box, c, size, v(yaw, 0.0, 0.0), DARK_GLASS, Glass, "curtain glass");
                        }
                        2 => {
                            k.glow(Box, c, size, v(yaw, 0.0, 0.0), LIT_WARM, 1.5, "lit window");
                        }
                        _ => {
                            k.glow(Box, c, size, v(yaw, 0.0, 0.0), LIT_COOL, 1.4, "lit window");
                        }
                    }
                }
                i = j + 1;
            }
            if sid != 1 {
                k.prop(Box, face + r * 20.0 + Vec3::Y * (y0 + 0.7), v(40.2, 0.14, 0.12), v(yaw, 0.0, 0.0), BRONZE, Steel, "spandrel line");
            }
        }
        for m in 0..=(if sid == 1 { -1 } else { 5 }) {
            let c = face + n * 0.04 + r * (m as f32 * 8.0) + Vec3::Y * ((roof + 0.9) * 0.5);
            k.prop(Box, c, v(0.2, roof + 0.9, 0.14), v(yaw, 0.0, 0.0), BRONZE, Steel, "mullion");
        }
        k.glow(Box, face + n * 0.06 + r * 20.0 + Vec3::Y * (roof + 0.75), v(40.0, 0.18, 0.06), v(yaw, 0.0, 0.0), NEON_CYAN, 3.0, "crown neon landmark");
    }
    // HALCYON roof sign (steel frame + neon letters), faces the plaza
    let c = v(-6.0, roof + 2.6, -6.0);
    k.prop(Box, c - Vec3::Y * 1.45, v(13.0, 0.25, 0.25), Vec3::ZERO, [0.2, 0.2, 0.22], Steel, "sign frame");
    for x in [-5.5f32, 0.0, 5.5] {
        k.prop(Box, c + v(x, -2.0, -0.2), v(0.15, 1.6, 0.15), Vec3::ZERO, [0.2, 0.2, 0.22], Steel, "sign frame");
    }
    neon(k, "HALCYON", c, 0.0, 2.2, [0.95, 0.98, 1.0], 3.5, false, None);
}

/// Office floors 1-4: desk pods (desk top, divider, CRTs, chair), fluorescent ceiling
/// panels, filing cabinets, water cooler, plants. Lobby (0): reception desk + elevator doors.
fn offices(k: &mut Kit, fy: &[f32; 8]) {
    let screens = [[0.35, 1.0, 0.45], [1.0, 0.75, 0.3], [0.5, 0.75, 1.0]];
    for f in 1..5usize {
        let y = fy[f];
        for (x, z) in [(-10.0, -12.0), (-6.0, -38.0)] {
            k.glow(Box, v(x, y + 3.27, z), v(2.4, 0.04, 0.6), Vec3::ZERO, [0.92, 0.96, 1.0], 2.0, "ceiling panel");
        }
        let pods: &[(f32, f32)] = match f {
            4 => &[(-12.0, -18.0)],
            3 => &[(-12.0, -20.0), (-10.0, -38.0)],
            _ => &[(-10.0, -38.0)],
        };
        for (pi, &(x, z)) in pods.iter().enumerate() {
            k.prop(Box, v(x, y + 0.75, z), v(3.0, 0.06, 1.6), Vec3::ZERO, [0.62, 0.52, 0.40], Wood, "desk");
            k.prop(Box, v(x, y + 1.0, z), v(3.0, 0.5, 0.06), Vec3::ZERO, [0.42, 0.45, 0.50], Fabric, "divider");
            crt(k, v(x - 0.7, y + 0.78, z - 0.45), 0.0, screens[(f + pi) % 3]);
        }
        k.prop(Box, v(-16.0, y + 0.65, -44.4), v(3.0, 1.3, 0.6), Vec3::ZERO, [0.62, 0.62, 0.60], SheetMetal, "filing cabinet");
        k.prop(Cylinder, v(3.6, y + 0.5, -21.0), v(0.35, 1.0, 0.35), Vec3::ZERO, [0.85, 0.85, 0.85], Rubber, "water cooler");
        k.prop(Cylinder, v(3.6, y + 1.15, -21.0), v(0.3, 0.4, 0.3), Vec3::ZERO, [0.45, 0.65, 0.95], Glass, "water cooler");
        pot_plant(k, v(18.8, y, -26.0), 1.5, [0.75, 0.70, 0.62], [0.15, 0.42, 0.20]);
    }
    // wave 3 (G8, J19 #4): beige CRT terminals on the solid desks of the lobby + route floors, Christmas
    // wreaths on the elevator core facing the floor-2/3 corridors
    for f in [0usize, 2, 3, 4] {
        let y = fy[f];
        let dx = if f % 2 == 0 { -10.0 } else { -6.0 };
        crt_kb(k, v(dx + 0.9, y + 0.8, -15.6), 0.0, screens[f % 3], false);
        if f != 0 {
            crt_kb(k, v(13.0, y + 0.8, -17.6), 0.0, screens[(f + 1) % 3], false);
        }
    }
    for f in [2usize, 3] {
        k.prop(Torus, v(0.0, fy[f] + 2.0, -21.9), v(0.9, 0.9, 0.9), v(0.0, FRAC_PI_2, 0.0), [0.10, 0.40, 0.20], Wood, "wreath");
        k.glow(Sphere, v(0.0, fy[f] + 1.65, -21.84), v(0.18, 0.18, 0.18), Vec3::ZERO, [1.0, 0.15, 0.15], 2.5, "wreath bow");
    }
    let y = fy[0];
    k.prop(Box, v(0.0, y + 0.55, -20.4), v(5.0, 1.1, 0.8), Vec3::ZERO, [0.22, 0.20, 0.22], Concrete, "reception");
    k.glow(Box, v(0.0, y + 1.12, -20.0), v(5.0, 0.04, 0.05), Vec3::ZERO, [1.0, 0.85, 0.5], 2.0, "reception light");
    for x in [-1.5f32, 1.5] {
        k.prop(Box, v(x, y + 1.2, -21.97), v(1.2, 2.4, 0.04), Vec3::ZERO, [0.75, 0.62, 0.38], Steel, "elevator door");
    }
    crt(k, v(1.4, y + 1.1, -20.5), PI, [0.35, 1.0, 0.45]);
    for f in 0..5usize {
        k.glow(Box, v(0.0, fy[f] + 2.6, -21.96), v(0.8, 0.12, 0.03), Vec3::ZERO, [1.0, 0.6, 0.2], 2.0, "floor indicator");
    }
}

/// Lobby atrium (double height): the Christmas tree, garlands of lights along the floor-1
/// railings, wreaths on the core.
fn atrium_xmas(k: &mut Kit, fy: &[f32; 8], a: [f32; 4]) {
    let [x0, z0, x1, z1] = a;
    xmas_tree(k, v((x0 + x1) * 0.5, fy[0], (z0 + z1) * 0.5 - 1.0), 6.4);
    let y = fy[1] + 1.05;
    string_lights(k, v(x0, y, z1), v(x1, y, z1), 6, 0.35, &XMAS, 0.18);
    string_lights(k, v(x0, y, z0), v(x1, y, z0), 6, 0.35, &XMAS, 0.18);
    for zz in [-26.5f32, -23.5] {
        k.prop(Torus, v(3.05, 2.2, zz), v(0.9, 0.9, 0.9), v(0.0, 0.0, FRAC_PI_2), [0.10, 0.40, 0.20], Wood, "wreath");
        k.glow(Sphere, v(3.12, 1.85, zz), v(0.18, 0.18, 0.18), Vec3::ZERO, [1.0, 0.15, 0.15], 2.5, "wreath bow");
    }
}

/// Executive floor: the Christmas party (round tables, balloons, banner) around the hostages.
fn party_floor(k: &mut Kit, y: f32) {
    for (i, (x, z)) in [(-12.0, -40.0), (-4.0, -42.0), (-12.0, -30.0), (-2.0, -34.0)].into_iter().enumerate() {
        k.prop(Cylinder, v(x, y + 0.74, z), v(1.8, 0.06, 1.8), Vec3::ZERO, [0.95, 0.94, 0.90], Fabric, "party table");
        k.prop(Cylinder, v(x, y + 0.37, z), v(0.12, 0.74, 0.12), Vec3::ZERO, [0.3, 0.3, 0.3], Steel, "party table");
        k.prop(Cylinder, v(x + 0.3, y + 0.9, z), v(0.12, 0.26, 0.12), Vec3::ZERO, [0.25, 0.45, 0.25], Glass, "champagne");
        for b in 0..(1 + i % 2) {
            let a = b as f32 * 2.1 + i as f32;
            let p = v(x + a.sin() * 0.6, y + 2.5 + 0.2 * b as f32, z + a.cos() * 0.6);
            k.prop(Sphere, p, v(0.35, 0.42, 0.35), Vec3::ZERO, XMAS[(i + b) % 4], Rubber, "balloon");
        }
    }
    neon(k, "NOEL", v(-8.0, y + 2.3, -44.6), 0.0, 0.7, [1.0, 0.82, 0.3], 2.4, false, Some([0.45, 0.05, 0.08]));
    string_lights(k, v(-18.0, y + 3.1, -44.5), v(2.0, y + 3.1, -44.5), 8, 0.5, &XMAS, 0.16);
    xmas_tree(k, v(-17.5, y, -43.0), 2.8);
}

/// Roof: helipad markings and edge lights, windsock, HVAC, antenna beacon, the helicopter.
fn rooftop(k: &mut Kit, roof: f32) {
    let c = v(0.0, roof + 0.11, -36.0);
    let yel = [1.0, 0.82, 0.15];
    for (p, s) in [(v(-1.6, 0.0, 0.0), v(0.6, 0.02, 4.4)), (v(1.6, 0.0, 0.0), v(0.6, 0.02, 4.4)), (v(0.0, 0.0, 0.0), v(2.6, 0.02, 0.6))] {
        k.prop(Box, c + p, s, Vec3::ZERO, [0.97, 0.97, 0.95], Concrete, "helipad H");
    }
    for i in 0..12 {
        let a0 = i as f32 * TAU / 12.0;
        let a1 = (i + 1) as f32 * TAU / 12.0;
        let (p0, p1) = (c + v(a0.cos(), 0.0, a0.sin()) * 4.6, c + v(a1.cos(), 0.0, a1.sin()) * 4.6);
        let d = p1 - p0;
        k.prop(Box, (p0 + p1) * 0.5, v(d.length() + 0.05, 0.02, 0.35), v((-d.z).atan2(d.x), 0.0, 0.0), yel, Concrete, "helipad ring");
    }
    for (x, z) in [(-5.8, -41.8), (5.8, -41.8), (-5.8, -30.2), (5.8, -30.2)] {
        k.glow(Box, v(x, roof + 0.2, z), v(0.25, 0.18, 0.25), Vec3::ZERO, [0.4, 1.0, 0.5], 3.5, "pad light");
    }
    k.prop(Cylinder, v(-9.0, roof + 2.0, -43.0), v(0.08, 4.0, 0.08), Vec3::ZERO, [0.8, 0.8, 0.8], Steel, "windsock pole");
    k.prop(Cone, v(-8.2, roof + 3.7, -43.0), v(0.5, 1.6, 0.5), v(0.0, 0.0, FRAC_PI_2 + 0.3), [1.0, 0.45, 0.1], Fabric, "windsock");
    k.glow(Sphere, v(16.0, roof + 12.2, -40.0), v(0.5, 0.5, 0.5), Vec3::ZERO, [1.0, 0.1, 0.1], 4.0, "beacon");
    for x in [10.0f32, 14.0] {
        k.prop(Cylinder, v(x, roof + 3.35, -13.0), v(2.2, 0.7, 2.2), Vec3::ZERO, [0.58, 0.60, 0.62], SheetMetal, "hvac");
        k.prop(Cylinder, v(x, roof + 3.72, -13.0), v(1.8, 0.05, 1.8), Vec3::ZERO, [0.15, 0.15, 0.17], Steel, "hvac grille");
    }
    let h = v(-30.0, roof + 15.0, -62.0);
    k.prop(Sphere, h, v(2.2, 2.0, 4.2), v(0.6, 0.0, 0.0), [0.15, 0.16, 0.22], SheetMetal, "helicopter");
    k.prop(Box, h + v(1.6, 0.3, 3.0), v(0.35, 0.35, 4.5), v(0.6, 0.0, 0.0), [0.15, 0.16, 0.22], SheetMetal, "helicopter tail");
    for a in [0.3f32, 0.3 + FRAC_PI_2] {
        k.prop(Box, h + Vec3::Y * 1.25, v(10.0, 0.08, 0.35), v(a, 0.0, 0.0), [0.22, 0.22, 0.25], Steel, "rotor");
    }
    k.prop(Cylinder, h + Vec3::Y * 1.1, v(0.3, 0.4, 0.3), Vec3::ZERO, [0.22, 0.22, 0.25], Steel, "rotor hub");
    k.prop(Box, h + v(0.0, -1.2, 0.0), v(2.6, 0.08, 3.6), v(0.6, 0.0, 0.0), [0.3, 0.3, 0.32], Steel, "skids");
    k.glow(Sphere, h + v(-0.9, -0.8, -1.6), v(0.6, 0.6, 0.6), Vec3::ZERO, [1.0, 1.0, 0.9], 5.0, "searchlight");
    k.glow(Sphere, h + v(0.0, 1.0, 0.0), v(0.3, 0.3, 0.3), Vec3::ZERO, [1.0, 0.1, 0.1], 4.0, "beacon");
}

/// Plaza and street: lamp globes, fountain glow, curbs, lane markings, crosswalk, the
/// LAPD black-and-white light bar, newspaper boxes, phone booth, hydrant, canopy, flags.
fn plaza_street(k: &mut Kit) {
    for (x, z) in [(-15.0, 40.0), (15.0, 40.0), (-25.0, 16.0), (25.0, 16.0)] {
        k.glow(Sphere, v(x, 4.75, z), v(0.6, 0.45, 0.6), Vec3::ZERO, [1.0, 0.78, 0.45], 4.0, "lamp head");
        k.prop(Cone, v(x, 5.05, z), v(0.8, 0.3, 0.8), Vec3::ZERO, [0.12, 0.12, 0.14], Steel, "lamp cap");
    }
    k.glow(Box, v(0.0, 0.46, 19.0), v(11.0, 0.03, 9.0), Vec3::ZERO, [0.25, 0.75, 0.95], 1.2, "fountain glow");
    for (x, h) in [(-3.6f32, 1.4f32), (3.6, 1.4)] {
        k.glow(Cylinder, v(x, 0.5 + h * 0.5, 19.0), v(0.25, h, 0.25), Vec3::ZERO, [0.7, 0.92, 1.0], 1.8, "fountain jet");
    }
    // wave 3 (G8): Christmas Eve 1988 read from the plaza (the jury frames start here): a 6 m tree on a
    // plinth in the fountain, bulb garlands along every lit office floor of the south face, a garland on
    // the entrance canopy, wreaths on the lobby doors
    k.prop(Cylinder, v(0.0, 0.6, 19.0), v(2.4, 0.3, 2.4), Vec3::ZERO, [0.75, 0.75, 0.78], Concrete, "tree plinth");
    xmas_tree(k, v(0.0, 0.75, 19.0), 8.0);
    for f in 1..4 {
        let y = 3.6 * f as f32 + 3.25;
        string_lights(k, v(-19.6, y, -4.88), v(19.6, y, -4.88), 8, 0.6, &XMAS, 0.5);
    }
    k.prop(Box, v(0.0, 2.84, -1.76), v(21.6, 0.12, 0.12), Vec3::ZERO, [0.10, 0.40, 0.20], Wood, "canopy garland");
    string_lights(k, v(-10.5, 2.74, -1.7), v(10.5, 2.74, -1.7), 9, 0.3, &XMAS, 0.34);
    for x in [-8.0f32, 8.0] {
        k.prop(Torus, v(x, 2.0, -4.98), v(0.9, 0.9, 0.9), v(0.0, FRAC_PI_2, 0.0), [0.10, 0.40, 0.20], Wood, "wreath");
        k.glow(Sphere, v(x, 1.65, -4.92), v(0.18, 0.18, 0.18), Vec3::ZERO, [1.0, 0.15, 0.15], 2.5, "wreath bow");
    }
    k.prop(Box, v(0.0, 0.08, 44.0), v(100.0, 0.16, 0.3), Vec3::ZERO, [0.62, 0.62, 0.60], Concrete, "curb");
    k.prop(Box, v(0.0, 0.01, 52.0), v(100.0, 0.02, 15.5), Vec3::ZERO, [0.18, 0.18, 0.20], Concrete, "asphalt");
    for i in 0..5 {
        k.prop(Box, v(-40.0 + i as f32 * 20.0, 0.025, 51.0), v(3.0, 0.02, 0.2), Vec3::ZERO, [0.95, 0.85, 0.3], Concrete, "lane dash");
    }
    for i in 0..7 {
        k.prop(Box, v(-3.0 + i as f32 * 1.0, 0.03, 52.0), v(0.5, 0.02, 14.0), Vec3::ZERO, [0.92, 0.92, 0.90], Concrete, "crosswalk");
    }
    k.prop(Box, v(20.0, 0.55, 52.0), v(1.6, 0.6, 1.84), Vec3::ZERO, [0.05, 0.05, 0.07], SheetMetal, "police car vehicle doors");
    k.glow(Box, v(19.75, 1.52, 52.0), v(0.25, 0.14, 1.3), Vec3::ZERO, [1.0, 0.1, 0.1], 4.0, "light bar");
    k.glow(Box, v(20.25, 1.52, 52.0), v(0.25, 0.14, 1.3), Vec3::ZERO, [0.2, 0.4, 1.0], 4.0, "light bar");
    for car in [v(-20.0, 0.0, 48.0), v(20.0, 0.0, 52.0)] {
        for (dx, dz) in [(-1.4f32, -0.92f32), (1.4, -0.92), (-1.4, 0.92), (1.4, 0.92)] {
            k.prop(Cylinder, car + v(dx, 0.33, dz), v(0.66, 0.22, 0.66), v(0.0, FRAC_PI_2, 0.0), [0.05, 0.05, 0.05], Rubber, "wheel");
        }
        k.glow(Box, car + v(-2.12, 0.6, 0.0), v(0.04, 0.16, 1.4), Vec3::ZERO, [1.0, 0.95, 0.8], 3.0, "headlight");
    }
    k.prop(Box, v(-36.0, 1.1, 41.5), v(0.9, 2.2, 0.9), Vec3::ZERO, [0.70, 0.72, 0.75], SheetMetal, "phone booth");
    k.glow(Box, v(-36.0, 2.05, 42.0), v(0.8, 0.22, 0.02), Vec3::ZERO, [0.3, 0.6, 1.0], 2.5, "phone sign");
    for (i, x) in [-33.0f32, -32.3, -31.6].into_iter().enumerate() {
        let col = [[0.15, 0.35, 0.75], [0.85, 0.75, 0.15], [0.80, 0.15, 0.12]][i];
        k.prop(Box, v(x, 0.55, 42.6), v(0.55, 1.1, 0.5), Vec3::ZERO, col, SheetMetal, "newspaper box");
    }
    k.prop(Cylinder, v(30.0, 0.4, 42.8), v(0.3, 0.8, 0.3), Vec3::ZERO, [0.85, 0.75, 0.15], Steel, "hydrant");
    k.prop(Box, v(0.0, 3.0, -3.4), v(22.0, 0.25, 3.2), Vec3::ZERO, [0.22, 0.22, 0.25], Steel, "entrance canopy");
    k.glow(Box, v(0.0, 2.86, -3.4), v(21.0, 0.03, 0.3), Vec3::ZERO, [1.0, 0.9, 0.7], 2.5, "canopy light");
    for x in [-36.0f32, -32.0] {
        k.prop(Cylinder, v(x, 6.0, 4.0), v(0.12, 12.0, 0.12), Vec3::ZERO, [0.8, 0.8, 0.82], Steel, "flagpole");
    }
    k.prop(Box, v(-36.0, 11.0, 4.9), v(0.03, 1.0, 1.8), Vec3::ZERO, [0.10, 0.20, 0.55], Fabric, "flag");
    k.prop(Box, v(-36.0, 11.25, 4.9), v(0.035, 0.25, 1.8), Vec3::ZERO, [0.85, 0.10, 0.12], Fabric, "flag");
}

/// Downtown LA backdrop (outside the playable bounds): office towers with lit floors and
/// red aviation beacons; the tallest ones behind the Halcyon (north) frame the end zone.
fn skyline(k: &mut Kit) {
    let body = [0.10, 0.11, 0.15];
    let mut seed = 1;
    for (x, z, w, h) in [(-70.0, -95.0, 16.0, 70.0), (-40.0, -110.0, 18.0, 105.0), (-12.0, -100.0, 14.0, 60.0), (18.0, -118.0, 20.0, 120.0), (48.0, -96.0, 15.0, 82.0), (80.0, -110.0, 18.0, 64.0)] {
        skyscraper(k, x, z, w, h, v(0.0, 0.0, 1.0), body, if seed % 2 == 0 { LIT_WARM } else { LIT_COOL }, seed);
        seed += 1;
    }
    for (x, z, w, h) in [(-85.0, -20.0, 18.0, 58.0), (-90.0, 25.0, 16.0, 40.0), (85.0, -30.0, 18.0, 66.0), (90.0, 20.0, 16.0, 46.0)] {
        let n = if x < 0.0 { v(1.0, 0.0, 0.0) } else { v(-1.0, 0.0, 0.0) };
        skyscraper(k, x, z, w, h, n, body, if seed % 2 == 0 { LIT_WARM } else { LIT_COOL }, seed);
        seed += 1;
    }
    // LA anchors (period-safe): City Hall's stepped tower + pyramid (1928), the black ARCO Plaza twins (1972)
    let ch = v(-58.0, 0.0, -82.0);
    k.prop(Box, ch + Vec3::Y * 12.0, v(26.0, 24.0, 18.0), Vec3::ZERO, [0.62, 0.60, 0.55], Concrete, "city hall");
    k.prop(Box, ch + Vec3::Y * 40.0, v(11.0, 32.0, 11.0), Vec3::ZERO, [0.66, 0.64, 0.58], Concrete, "city hall");
    k.prop(Box, ch + Vec3::Y * 59.0, v(8.0, 6.0, 8.0), Vec3::ZERO, [0.66, 0.64, 0.58], Concrete, "city hall");
    k.prop(Cone, ch + Vec3::Y * 66.0, v(8.5, 8.0, 8.5), v(PI * 0.25, 0.0, 0.0), [0.66, 0.64, 0.58], Concrete, "city hall");
    k.glow(Box, ch + v(0.0, 50.0, 5.56), v(9.0, 1.0, 0.1), Vec3::ZERO, LIT_WARM, 1.4, "lit window");
    for x in [58.0f32, 72.0] {
        k.prop(Box, v(x, 52.0, -88.0), v(12.0, 104.0, 12.0), Vec3::ZERO, [0.05, 0.05, 0.07], Concrete, "arco tower");
        k.glow(Sphere, v(x, 105.0, -88.0), v(2.0, 2.0, 2.0), Vec3::ZERO, [1.0, 0.15, 0.1], 3.5, "beacon");
    }
    for (i, x) in [-40.0f32, -14.0, 14.0, 40.0].into_iter().enumerate() {
        k.prop(Box, v(x, 7.0, 72.0), v(22.0, 14.0, 10.0), Vec3::ZERO, [0.16, 0.15, 0.18], Brick, "street block");
        k.glow(Box, v(x, 1.6, 66.9), v(16.0, 2.4, 0.1), Vec3::ZERO, if i % 2 == 0 { LIT_WARM } else { NEON_PINK }, 1.2, "shopfront");
    }
}

/// Wave 5 (SETS5): D1 altitude piece, D2 biome layers (sky / mid / near, weather tie-in), PhysPropDef placements.
fn wave5(k: &mut Kit) {
    use super::kit_d as kd;
    // D1 target relief = the highest walkable surface built (test sets5_d1_altitude)
    k.l.altitude_hint = 30.0;
    kd::belvedere(k, v(-17.2, 18.0, -43.8), Dir::S, 12.0, co_core::MaterialId::Steel, [0.40, 0.44, 0.50], [0.95, 0.75, 0.20], "roof helipad stair");
    use crate::def::PropKind;
    kd::stepped_hill(k, -40.0, -50.0, 14.0, 2, 2.4, Dir::S, co_core::MaterialId::Concrete, [0.42, 0.44, 0.48], [0.85, 0.70, 0.30], Some([0.20, 0.36, 0.22]), "plaza terraces");
    kd::biome_layers(k, kd::Biome::Metro, 265, 12, 12);
    // near layer on the reel line: right of the spawn's first 20 m
    let (s, yaw) = (k.l.player_spawn, k.l.player_yaw);
    let fwd = v(-yaw.sin(), 0.0, -yaw.cos());
    kd::near_strip(k, s + fwd * 4.0, s + fwd * 22.0, 3.0, 8, kd::Biome::Metro, crate::def::Weather::Clear, 465);
    kd::phys(k, PropKind::ExplosiveBarrel, v(32.0, 0.0, -24.0), 2.80, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(22.0, 0.0, -42.0), 2.80, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(34.0, 0.0, 24.0), 0.00, "w5 explosivebarrel");
    kd::phys(k, PropKind::AmmoCrate, v(22.0, 0.0, -8.0), 0.60, "w5 ammocrate");
    kd::phys(k, PropKind::ExplosiveBarrel, v(24.0, 0.0, 50.0), 0.80, "w5 explosivebarrel");
}
