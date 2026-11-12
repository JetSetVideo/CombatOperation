//! Mission 8 — 1988, Los Angeles: skyscraper, winter night, clear.
//! South plaza (start) with the fountain, street cars and planters. The tower:
//! 5 floors (3.6 m) with glass windows, an elevator core, offices partitioned in
//! drywall, the service stairwell on the west side, a mechanical room on the
//! roof (ladder) and the roof itself as the end zone (helicopter pickup).
use super::kit::*;
use crate::def::*;
use co_core::MaterialId::*;
use std::f32::consts::PI;

const FACADE: [f32; 3] = [0.35, 0.33, 0.38];
const NEON_PINK: [f32; 3] = [1.0, 0.20, 0.65];
const NEON_CYAN: [f32; 3] = [0.20, 0.95, 1.0];
const OFFICE: [f32; 3] = [0.95, 0.95, 1.0];

pub fn build() -> Kit {
    let mut k = Kit::new(8, "Nakagawa Plaza", 50.0, 60.0, 40.0);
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
    let dry = Some(srgb(0.88, 0.88, 0.85));
    for f in 0..5usize {
        let y = fy[f];
        // partitions: an east office block and a north meeting room, each with a door
        k.wall(4.0, -25.0, 19.7, -25.0, y, 3.3, 0.12, Drywall, dry, &[door(4.0)]);
        k.wall(8.0, -44.7, 8.0, -25.1, y, 3.3, 0.12, Drywall, dry, &[door(12.0)]);
        let dx = if f % 2 == 0 { -10.0 } else { -6.0 };
        k.cbx(v(dx, y, -16.0), v(dx + 3.0, y + 0.8, -15.0), Wood, [0.45, 0.30, 0.20], "desk");
        k.cbx(v(12.0, y, -18.0), v(15.0, y + 0.8, -17.0), Wood, [0.45, 0.30, 0.20], "desk");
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

    // --- roof: mechanical room (ladder), helipad markings, antenna
    k.cbx(v(8.0, roof, -16.0), v(16.0, roof + 3.0, -10.0), Concrete, FACADE, "mech room");
    k.ladder(v(12.0, roof, -10.0 + 6.0 * 0.4), Dir::N, 3.0);
    k.cbx(v(-6.0, roof, -42.0), v(6.0, roof + 0.1, -30.0), Concrete, [0.85, 0.75, 0.15], "helipad");
    k.solid(v(16.0, roof + 6.0, -40.0), v(0.3, 12.0, 0.3), Steel, "antenna");

    // --- plaza: fountain, planters, street, cars
    k.cbx(v(-6.0, 0.0, 14.0), v(6.0, 0.6, 14.4), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(-6.0, 0.0, 23.6), v(6.0, 0.6, 24.0), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(-6.0, 0.0, 14.4), v(-5.6, 0.6, 23.6), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.cbx(v(5.6, 0.0, 14.4), v(6.0, 0.6, 23.6), Concrete, [0.75, 0.75, 0.78], "fountain rim");
    k.water(-5.6, 14.4, 5.6, 23.6, 0.5);
    for (x, z) in [(-30.0, 10.0), (24.0, 10.0), (-30.0, 30.0), (24.0, 30.0), (-14.0, 2.0), (8.0, 2.0)] {
        k.cbx(v(x, 0.0, z), v(x + 6.0, 0.9, z + 2.0), Concrete, [0.55, 0.55, 0.55], "planter");
        k.tree(x + 3.0, z + 1.0, 8.0, 2.0, [0.20, 0.45, 0.30]);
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
    k
}
