//! Level 12 — the shooting range (wave 5, D6). SETS5. Shooters stand behind the firing line (z = 48) and face -Z.
//!  - LONG TABLE (z 46.6): one slot mat per catalogue weapon (`kit_d::range_table_slot`); range.rs lays the REAL gear
//!    models on it and handles the pickups.
//!  - TARGETS (`kit_d::range_targets`, solid tag `range target <i>`): static, pop-up and moving boards at 10 / 25 / 50 /
//!    100 m, each row with a distance board and a sand backstop; range.rs animates them, scores the hits.
//!  - TIMER COURSE: the START mat at the east end of the firing line (`kit_d::COURSE_START`): every pop-up resets,
//!    GO after 1 s, the clock stops when all pop-ups are down.
//!  - RANGE TOWER (4 m) behind the west end: an elevated shooting position (D1), one flight up.
//!  - Score board + range office (exit) behind the line.
use super::kit::*;
use super::kit_b::rod;
use super::kit_d::*;
use crate::def::PropShape::*;
use co_core::MaterialId::*;
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI};

const R0: Vec3 = Vec3::ZERO;

pub fn build() -> Kit {
    let mut k = Kit::new(crate::def::RANGE_LEVEL_ID, "Shooting Range", 30.0, 70.0, 25.0);
    k.ground(Dirt, srgb(0.62, 0.57, 0.42));
    k.l.altitude_hint = 4.0;
    let wood = [0.55, 0.40, 0.24];
    let sand = [0.80, 0.70, 0.48];

    // ---- firing line: concrete pad (decoration), the long table (one solid), booth dividers, slot mats
    k.prop(Box, v(0.0, 0.02, 51.0), v(48.0, 0.04, 6.0), R0, [0.70, 0.70, 0.68], Concrete, "firing pad");
    k.prop(Box, v(0.0, 0.03, FIRING_Z), v(48.0, 0.05, 0.12), R0, [0.90, 0.15, 0.10], Concrete, "firing line");
    k.cbx(v(-16.0, 0.0, TABLE_Z - 0.5), v(16.0, TABLE_TOP, TABLE_Z + 0.5), Wood, wood, "range table");
    k.prop(Box, v(0.0, TABLE_TOP - 0.03, TABLE_Z), v(32.1, 0.06, 1.06), R0, [0.36, 0.24, 0.14], Wood, "table top band");
    for i in 0..RANGE_SLOTS {
        let p = range_table_slot(i, RANGE_SLOTS);
        let col = if i % 2 == 0 { [0.20, 0.32, 0.22] } else { [0.24, 0.36, 0.26] };
        k.prop(Box, p + Vec3::Y * 0.006, v(1.3, 0.012, 0.8), R0, col, Fabric, "weapon slot mat");
    }
    for x in [-20.0f32, -12.0, -4.0, 4.0, 12.0, 20.0] {
        k.prop(Box, v(x, 1.2, 49.2), v(0.06, 2.4, 2.6), R0, [0.80, 0.78, 0.70], Plywood, "booth divider");
    }
    // roof over the firing line (decoration on posts)
    for x in [-18.0f32, -6.0, 6.0, 18.0] {
        for z in [47.4f32, 53.6] {
            k.prop(Cylinder, v(x, 1.6, z), v(0.16, 3.2, 0.16), R0, [0.30, 0.30, 0.32], Steel, "roof post");
        }
    }
    k.prop(Box, v(0.0, 3.3, 50.5), v(40.0, 0.2, 7.4), v(0.0, -0.05, 0.0), [0.42, 0.44, 0.40], SheetMetal, "firing line roof");

    // ---- targets: solids tagged `range target <i>` (range.rs moves them), stands, distance boards, backstops
    for (i, t) in range_targets().iter().enumerate() {
        let c = t.base + Vec3::Y * (t.size.y * 0.5);
        k.cbx(c - t.size * 0.5, c + t.size * 0.5, Plywood, [0.94, 0.92, 0.86], &format!("range target {i}"));
        if t.kind != TargetKind::Mover {
            target_stand(&mut k, t.base.with_y(0.0) - Vec3::Z * 0.12, t.size.x, 0.62, "target stand");
        } else {
            k.prop(Box, v(t.base.x, 0.3, t.base.z - 0.15), v(t.amp * 2.0 + 1.2, 0.1, 0.12), R0, [0.30, 0.30, 0.32], Steel, "mover rail");
        }
    }
    for (d, w) in [(10.0f32, 34.0f32), (25.0, 36.0), (50.0, 38.0), (100.0, 44.0)] {
        let z = FIRING_Z - d;
        distance_board(&mut k, v(-17.0, 0.0, z + 1.2), &format!("{}M", d as u32), if d >= 50.0 { 0.9 } else { 0.5 });
        // low sand berm behind each row (decoration: bullets stop on the far berm / ground)
        k.prop(Sphere, v(0.0, 0.0, z - 2.5), v(w, 1.6, 2.4), R0, sand, Sand, "row berm");
    }
    // the far backstop berm (solid) + side berms (solids, keep strays in the range)
    k.cbx(v(-30.0, 0.0, -64.0), v(30.0, 6.0, -60.0), Sand, sand, "berm");
    k.cbx(v(-30.0, 0.0, -60.0), v(-27.0, 3.0, 40.0), Sand, sand, "berm");
    k.cbx(v(27.0, 0.0, -60.0), v(30.0, 3.0, 40.0), Sand, sand, "berm");
    for (x, z0, z1) in [(-28.5f32, -60.0f32, 40.0f32), (28.5, -60.0, 40.0)] {
        for i in 0..10 {
            let z = z0 + (z1 - z0) * (i as f32 + 0.5) / 10.0;
            k.prop(Sphere, v(x, 2.6, z), v(4.2, 2.2, 10.6), R0, [sand[0] * 0.95, sand[1] * 0.95, sand[2] * 0.95], Sand, "berm crest");
        }
    }

    // ---- timer course start mat + sign
    let [cx0, cz0, cx1, cz1] = COURSE_START;
    k.glow(Box, v((cx0 + cx1) * 0.5, 0.03, (cz0 + cz1) * 0.5), v(cx1 - cx0, 0.02, cz1 - cz0), R0, [0.95, 0.75, 0.10], 1.1, "course start mat");
    k.sign("TIMER\nCOURSE", v(19.5, 2.4, 55.0), PI, 0.32, [0.08, 0.07, 0.10], [0.98, 0.80, 0.20], Some([0.08, 0.07, 0.10]), "course sign");

    // ---- range tower (4 m) behind the west end: one flight up from the line (D1)
    terrace(&mut k, -27.0, 52.0, -21.0, 58.0, 0.0, 4.0, Concrete, [0.62, 0.62, 0.60], [0.36, 0.36, 0.36], "range tower");
    flight(&mut k, v(-21.0 + 10.0 * STEP_RUN, 0.0, 55.0), Dir::W, 1.4, 4.0, Steel, [0.40, 0.42, 0.45], [0.95, 0.80, 0.20], "range tower");
    rail_props(&mut k, v(-27.0, 4.0, 52.0), v(-21.0, 4.0, 52.0), [0.95, 0.80, 0.20]);
    k.prop(Box, v(-24.0, 5.4, 57.0), v(6.2, 2.8, 2.0), R0, [0.80, 0.78, 0.72], Plywood, "tower hut");
    k.glow(Box, v(-24.0, 7.0, 57.0), v(1.2, 0.4, 1.2), R0, [1.0, 0.15, 0.10], 2.5, "range flag light");
    rod(&mut k, v(-21.5, 4.0, 57.5), v(-21.5, 9.4, 57.5), 0.05, [0.9, 0.9, 0.9], Steel, "flag pole landmark");
    k.prop(Box, v(-20.8, 8.8, 57.5), v(1.4, 0.9, 0.03), R0, [0.90, 0.10, 0.08], Fabric, "red range flag landmark");

    // ---- prone platform (1.6 m) east of the line: a second elevated shooting position
    terrace(&mut k, 22.0, 56.0, 26.0, 60.0, 0.0, 1.6, Wood, [0.55, 0.42, 0.28], [0.30, 0.22, 0.14], "prone platform");
    flight(&mut k, v(24.0, 0.0, 60.0 + 4.0 * STEP_RUN), Dir::N, 1.4, 1.6, Wood, [0.50, 0.38, 0.24], [0.95, 0.80, 0.20], "d1 prone platform");
    // ---- score board (decoration: range.rs shows the live numbers on screen) + range office (exit)
    k.prop(Box, v(-20.0, 1.0, 45.0), v(0.2, 2.0, 0.2), R0, [0.3, 0.3, 0.3], Steel, "board post");
    k.sign("RANGE\nSCORE", v(-20.0, 2.6, 45.1), 0.0, 0.35, [0.95, 0.92, 0.84], [0.12, 0.20, 0.30], Some([0.95, 0.80, 0.20]), "score board");
    k.cbx(v(-23.0, 0.0, 61.0), v(-17.0, 2.8, 66.0), Brick, [0.62, 0.36, 0.28], "range office");
    k.gable_roof(-23.0, 61.0, -17.0, 66.0, 2.8, 1.2, 0.3, true, srgb(0.30, 0.30, 0.34), "office roof");
    k.sign("RANGE OFFICE", v(-20.0, 2.2, 60.9), PI, 0.25, [0.95, 0.95, 0.90], [0.20, 0.24, 0.30], None, "office sign");
    // ammo crates behind the line (cover / props) + physical props for PROPS (a barrel to test, crates)
    for (x, z) in [(-12.0f32, 55.5f32), (8.0, 56.0)] {
        k.cbx(v(x - 0.6, 0.0, z - 0.4), v(x + 0.6, 0.7, z + 0.4), Wood, [0.40, 0.46, 0.26], "ammo box stack");
    }
    phys(&mut k, crate::def::PropKind::ExplosiveBarrel, v(-6.0, 0.0, 30.0), 0.0, "range barrel");
    phys(&mut k, crate::def::PropKind::ExplosiveBarrel, v(6.5, 0.0, 30.0), 0.0, "range barrel");
    phys(&mut k, crate::def::PropKind::AmmoCrate, v(0.0, 0.0, 10.0), 0.0, "range ammo crate");
    phys(&mut k, crate::def::PropKind::FuelTank, v(-20.0, 0.0, -20.0), FRAC_PI_2, "range fuel tank");

    // ---- dressing: temperate hills + poplars around, gravel strips
    biome_layers(&mut k, Biome::Riviera, 12, 10, 14);
    near_strip(&mut k, v(-24.0, 0.0, 44.0), v(-24.0, 0.0, -50.0), 0.5, 10, Biome::Riviera, crate::def::Weather::Clear, 1201);
    near_strip(&mut k, v(24.0, 0.0, -50.0), v(24.0, 0.0, 44.0), 0.5, 10, Biome::Riviera, crate::def::Weather::Clear, 1202);
    // daylight: the range keeps its own sky (not CANON)
    k.l.sun_lux = 12000.0;

    k.spawn(v(0.0, 0.0, 51.5), 0.0, v(4.0, 1.0, 2.5));
    k.end(v(-20.0, 0.0, 59.0), v(2.0, 1.0, 1.5));
    k
}
