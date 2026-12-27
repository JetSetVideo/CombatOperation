//! Level 11 — the villain's lair (Kerguelen, 2014, night, rain). CORE STUB (wave 5a): a walkable
//! concrete apron with a few cover blocks, lamps and the end zone, so `--mission 11` loads. SETS5 owns this
//! file and builds the real lair (D7: silo, whaling station, robot arena, altitude).
use super::kit::*;
use co_core::MaterialId::*;

pub fn build() -> Kit {
    let mut k = Kit::new(11, "Terminus Lair (stub)", 50.0, 60.0, 30.0);
    k.ground(Concrete, srgb(0.36, 0.38, 0.40));
    // Cover blocks along the route.
    for (x, z) in [(-6.0, 10.0), (5.0, 0.0), (-4.0, -12.0), (6.0, -24.0)] {
        k.solid(v(x, 0.6, z), v(2.4, 1.2, 1.0), ReinforcedConcrete, "cover");
    }
    // A raised gantry reached by stairs (altitude placeholder).
    k.block(10.0, -40.0, 18.0, -32.0, 0.0, 2.1, Concrete, "platform");
    k.stairs(v(10.0 - 7.0 * STEP_RUN, 0.0, -36.0), Dir::E, 1.2, 2.1, Steel);
    // Night level: lamps along the apron.
    for z in [15.0, 0.0, -15.0, -30.0, -45.0] {
        k.lamp(v(-9.0, 4.0, z), srgb(1.0, 0.85, 0.6), 60000.0, 18.0, None, false, false);
    }
    k.spawn(v(0.0, 0.0, 40.0), 0.0, v(4.0, 1.0, 4.0));
    k.end(v(0.0, 0.0, -50.0), v(4.0, 1.0, 4.0));
    k
}
