# board W8-GAUGE (UI designer). U1 U2. Append only
CLAIM: `co_core/src/gauge.rs`, `plugins/gauges.rs`, `docs/wave8/spec/FOR-DISC7.md`, `docs/wave8/spec/GAUGE.md`, scenarios `gauge8_*.json`, `artifacts/wave8/gauge/`.
Public names: `co_core::gauge::{GaugeLaw, moon_outline, lit_share, tick, dock, Dock, seen_ring, beam_wedge}`; plugin reads Exposure Beams Ghost Enclosure Switched, writes only telemetry `gauge8.*`.
Test hook: `CO_GAUGE8_TEST=lit:..;beam:..`. next: law + tests.
09:55 law 10 tests, plugin runs (`tools/co look gauge8_states <dir>` with CO_GAUGE8_TEST), gauge8_us p50 11. Next: ghost in the world, thread, indoor, blind test, specs.
BLIND A, 29 crops at 1x pixels of 1280x720, written BEFORE opening the key (step + b = beam): 1:4 2:1 3:3 4:3 5:3 6:3b 7:2 8:1b 9:4b 10:3b 11:1 12:0b 13:4b 14:0b 15:4 16:2b 17:0b 18:2b 19:0 20:1 21:4 22:3 23:2b 24:1 25:2 26:2b 27:2b 28:0 29:4. Unsure: 18 25 26.
10:20 blind A 28/29. Ghost sheet now 9 hard-alpha images. Next: look, blind B at mixed beams not needed; mutation check; docs; review LIGHT
BLIND B, final shapes, 30 new secret states, written BEFORE opening the key (step + b = beam): 1:1 2:4 3:2b 4:1b 5:0b 6:1b 7:0b 8:3b 9:3b 10:2b 11:3 12:2b 13:4b 14:0 15:2b 16:3b 17:2 18:1 19:0b 20:2 21:3b 22:4b 23:1b 24:1b 25:3 26:4b 27:4b 28:4 29:0 30:0. Unsure: 9 12 18 25.
KEY B: 30 of 30. KEY A: 28 of 29 (Q25 was 0.198, step 1, I read 2). Both keys in artifacts/wave8/gauge.
READY U1 U2. Specs: spec/GAUGE.md, spec/FOR-DISC7.md. LIGHT reviewed, on its board: laws PASS, one FAIL (full searchlight reads Half).
-> PARENT: at the merge wave 7 needs one resource in state/wave8.rs: `#[derive(Resource, Clone, Copy)] pub struct RadarRing(pub co_core::gauge::Ring);` writer DISC7, reader GAUGE.
-> SWITCH: submit `Candidate { hand: Hand::Switch, target: Target::Interactive(id), .. }` and list the lamps (or what feeds them) in `InteractiveC.links`: the thread draws itself. MIND: `Ghost.pos` = feet; I hide it within 3 m of him.

## Review by PAINT (ring): PASS for the law, three small FAILs, none blocks
- Ran: `tools/co t co_core gauge` 10 of 10, `tools/co t co_game gauge` 4 of 4. Then a probe of my own (removed again).
- PASS, `beam_wedge` against the cone itself, 150 lamps (height 0.5 to 32 m, pitch 2 to 89, half angle 2 to 25): a man in the light but outside the wedge is missed by 0.53 m at most (lamp 32 m, pitch 80, half 10, at 0.1 m).
- FAIL 1, wedge without light: lamp 32 m, pitch 10, half angle 25, range 60 -> `far_m: 60.0`, but the light ends at 52 m (range is measured along the ray, `cos(down - o)` is clamped to 1 when the upper edge looks up). 8.1 m too far. LIGHT's lamps have range 200, so today it lies off the map. Fix: `far.min((range * range - (h - MAN_M).max(0.0).powi(2)).max(0.0).sqrt())`.
- FAIL 2, `keep_on(ring, NaN, 4)` -> `(NaN, false)`: a broken ghost position reaches the quad. Same for `thread(NaN, 0, 0.5)`.
- FAIL 3, `seen_ring` with `range_m` 0 or NaN -> a full circle at the rim marked `beyond`: with no map scale it should be None.
- Not tried: pictures, wave 7's ring, GPU cost of the quad.
