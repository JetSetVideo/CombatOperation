//! Level 12 — the shooting range (wave 5, D6). CORE STUB (wave 5a): a long open lane with a firing line,
//! a weapon table block and target backstops at 10/25/50/100 m, so `--range` loads. SETS5 owns this file
//! (range.rs plugin = the range logic: targets, timer course, score board).
use super::kit::*;
use co_core::MaterialId::*;

pub fn build() -> Kit {
    let mut k = Kit::new(crate::def::RANGE_LEVEL_ID, "Shooting Range (stub)", 30.0, 70.0, 25.0);
    k.ground(Dirt, srgb(0.60, 0.56, 0.42));
    // Weapon table on the firing line (z = 50), shooters face -Z.
    k.solid(v(0.0, 0.45, 47.0), v(10.0, 0.9, 1.0), Wood, "table");
    // Backstops (berm walls) at 10 / 25 / 50 / 100 m from the firing line.
    for (d, x) in [(10.0, -6.0), (25.0, -2.0), (50.0, 2.0), (100.0, 6.0)] {
        k.solid(v(x, 1.0, 46.0 - d), v(2.0, 2.0, 0.3), Wood, "target");
    }
    k.solid(v(0.0, 3.0, -62.0), v(60.0, 6.0, 2.0), Sand, "berm");
    k.spawn(v(0.0, 0.0, 52.0), 0.0, v(4.0, 1.0, 3.0));
    // Exit back at the hut behind the firing line.
    k.end(v(-20.0, 0.0, 60.0), v(3.0, 1.0, 3.0));
    k
}
