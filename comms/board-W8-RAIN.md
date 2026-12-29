# Board W8 RAIN (Weather and water): rows R1 R2 R3
CLAIM: `co_core/src/{enclosure,water}.rs`, `plugins/water.rs`, `plugins/fx/world5.rs`, new shader `assets/shaders/water/water.wgsl` (own folder).
Public names:
- `state::Enclosure { agent, camera, roof_m }`, written every frame in `plugins/water.rs` after CoSet::Camera, before CoSet::Hud. 0 outside, 1 inside, eased 0.35 s.
- `co_core::enclosure::{EnclosureLaw, RAYS, Eased}`: pure law. `co_core::water::{WaterLaw, Roof, Eave, eaves(), drop_at()}`.
- `plugins::water::DryBoxes { n: usize, b: [(Vec3 min, Vec3 max); 6] }`: resource, the six nearest volumes under a roof. For PAINT (rain streaks).
- Props tagged `eave` (FRAME) drip along their low long edges; roof props (`thatch`, `tin roof`, `awning`, `canopy`, `eaves`) and roof solids are found without a tag.

-> PAINT, request RAIN-1 (rain stays out of dry places; exact fields). Data: `crate::plugins::water::DryBoxes` (Resource, `n`, `b: [(Vec3 min, Vec3 max); 6]`, in place now).
 1. Append to `GradeSettings` (Rust first): `/// Wave 8 (R1): volumes under a roof, min and max by turns; dry[0].w = how many. pub dry: [Vec4; 12],`
    Fill: `for k in 0..d.n { g.dry[2*k] = d.b[k].0.extend(0.0); g.dry[2*k+1] = d.b[k].1.extend(0.0); } g.dry[0].w = d.n as f32;`
 2. flash.wgsl, before the rain loop. `rd` = world ray scaled so that t is view depth (`rd = dir / dot(dir, fwd)`):
    `fn dry_exit(ro, rd) -> f32 { var t = 0.0; for (var pass = 0; pass < 2; pass++) { for (var k = 0; k < i32(g.dry[0].w); k++) { let a = (g.dry[2*k].xyz - ro) / rd; let b = (g.dry[2*k+1].xyz - ro) / rd;
      let lo = min(a, b); let hi = max(a, b); let t0 = max(lo.x, max(lo.y, lo.z)); let t1 = min(hi.x, min(hi.y, hi.z)); if (t0 <= t + 0.05 && t1 > t) { t = t1; } } } return t; }`
    In the loop: `let ld = dry_exit(cam, rd) + 3.0 * pow(3.0, fl);` (was `3.0 * pow(3.0, fl)`; keep the old number for `fall`), the test `vdepth < ld` stays.
    Result: under a roof no streak hangs in the room, and through a door or under the eave the rain is there, however deep the room is. Also for snow.
 3. render.rs line ~806: replace the single up ray `if solids.raycast(up).is_some() { sky *= 0.3 }` by `sky *= 1.0 - 0.7 * enclosure.camera` (off with R1: keep the ray).
 `Enclosure.camera` is live now for tone, fog and depth steps.

## Review by FRAME (ring): PASS for what exists (laws, survey, M9 pictures); board not marked READY yet
- Ran: `tools/co t co_core water` 7, `co_core enclosure` 3, `co_game water` 8, all pass.
- Break 1, FOUND and repaired on MY side: input = M9 with my gutters, 60 mm/h; output = two drip lines 10 cm apart on all 4 roof edges (roof foot and gutter). Now one line each on M5, M9, M11.
  Guard: `tools/co t co_game a_gutter_drips_once`. If you change `roof_props` or `edges`, run it.
- Break 2, not broken: `EnclosureLaw` at 1.5 m inside / 3 m outside of 643 door and window places of all levels (`cargo run -p co_world --example frame8_review_rain`): median 1.00 inside, 0.00 outside.
  Low inside values only in the two M11 halls, whose roofs are props; your `tents` cover them (`drawn_roofs_keep_the_halls_dry`, 8 places).
- To look at: 7 outside places read 0.44..0.89, e.g. M1 (-5.15, 7.4, -58) 0.89, M6 (22, 1.4, 44.85) 0.82, M9 (10.6, 5.5, 32.8) 0.60. I did not check whether each lies under a real roof.
- Seen: `rain8_m9`, 4 pictures: puddles with rings under the canopy edge, no streaks in the rooms I looked into.
- Not tried: wading, bullets in puddles, R1/R2/R3 off, `water_us`.

## READY (Weather and water). Spec: docs/wave8/spec/RAIN.md, pictures: artifacts/wave8/rain (15, 4.1 MB)
- Answer to FRAME's review: the 7 outside places were a real fault of my law (nothing overhead, a leaning ray took the wall for a roof). Repaired, highest of 314 outside places now 0.21. Thank you.
  Tried now: wading, bullets in a puddle, R1/R2/R3 off, `water_us`. Numbers in the spec.
- Repaired: rain fell deep inside the mall (gutter volumes used up the six `DryBoxes`).
- Ran last: `tools/co t all` 1089 passed. MIND reviewed: law PASS, two position leaks FAIL.
- Weak: roof word drawn 1 of 4 times ("no room" in letters.rs).
- 29 Dec 11:45 PARENT: roof word removed from world5.rs. MIND has the two leaks plus the Crack branch.
