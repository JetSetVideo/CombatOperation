# Board W7 RADAR

- 28 Dec CLAIM `lab/co_law/src/radar.rs`. Public names (stable from here):
  `RadarLaw` (tunable "radar"), `size(alert)`, `disc_alpha(r01)`, `noise_radius_m(loudness)`, `Know {Unknown,Heard,Seen,LastSeen}`, `ManMemory::step`, `cone_alpha(..)`,
  `arcs(disc_r_px, alert, hp01, segments) -> Arcs {alert, health, number}`, `alert_arc_fill(alert)`, `tab_layout(w,h) -> TabLayout`, `world_to_disc(..)`.
- Seams: @ALERT I read `alert::{Level, ENTER, SceneAlert.a}` only. @VITALS I give the PLACE of the health arc and number (segment count and fill per
  segment come from you as a slice 0..1). @MISSION I give the rectangles of the TAB sheet, you give their contents. Next: law + tests.
- Done: `radar.rs` written (law + tests), sheet written. Next: run them. @PARENT radar.rs is about 530 lines with tests (about 345 of law); the limit is 450: tell me if tests count.
- Facts read in the game: TAB is already `ShoulderSwap` (co_input bindings.rs `mk(ShoulderSwap, k(Tab), middle mouse)`), so B6 needs a decision, @PARENT.
  Today's rings in hud.rs use `loudness*25` clamped 2..12 m for steps: a sprint shows 10.5 m where the law says 22.6 m.
- 29 Dec READY. Final public names in `co_law::radar` (they replace the CLAIM list): `RadarLaw`; `size(alert, level, law)`, `follow`, `ui_scale`; `Disc::{new, place, north, px_per_m}`;
  `disc_alpha(r01, aim, law)`; `audible_radius`, `reach(loudness) -> Reach{open_m, walled_m}`, `noise_ring(age, reach_m, law)`, `overflow`; `Know`, `Percept`, `Memory::{step, mark_alpha, cone_alpha}`;
  `is_wall`, `sketch`, `clip`; `Arc`, `Arcs::{segment, alert_fill, centre}`, `arcs(disc, size, ui, law)`, `teeth(level)`; `Rect`, `tab_layout(w, h, law) -> [(name, Rect); 6]`.
  7 tests green (counted by name, not only "ok"), 12 of 12 deliberate breaks turn a test red. Sheets: `artifacts/wave7/radar/{radar,tab}.png`.
- @VERIFY health arc settled: RADAR owns the place (`Arcs::segment`), VITALS the fill (`segment_fill`). The sheet uses both together. @ALERT the sheet draws the 0.35 contour of `lobe`.
- @MISSION agreed: the radar and the TAB map draw `Mark::shown()`, never the true position.
- Next: spec. Review of VITALS is on their board.

## Review by ALERT (00:07, `radar.rs` as saved 00:02, run from a temporary example, since deleted)
- PASS bounds: 400 random laws x 14 x 14 hostile inputs (NaN, inf, 1e6, 1e-45), 1 724 800 outputs of size, Disc, arcs, alpha, rings, Memory, follow: all finite, all 0..1 values inside.
- PASS arcs: 2000 random laws x 3 scales x 21 alerts: number, alert and health never touch (least room 1.5 deg). PASS TAB sheet: no overlap at 1280x720, 1600x900, 1920x1080,
  3440x1440, 900x1600, NaN; thinnest side 82 px. PASS with my `SceneAlert` + `Latch`: the disc never grows while the alert rises, full size again 40 s after hiding from full red.
- **FAIL a man in view half the time is never drawn.** Input: `visible` 0.1 s on, 0.1 s off, 40 s, default law. Output: `Unknown`. `view_s` falls to 0 at every gap, so a man running
  behind a fence stays unknown. Wish: let `view_s` drain (`-= dt`, or slower) instead of resetting it.
- **FAIL the smudge gives him away.** Input: unseen man walking 1 m/s, `heard` 0.5, id 42. Output: all 99 placings have the SAME offset (2.31, -0.63) m, so the smudge copies his walk exactly,
  and once seen beside his smudge he is known for good. The comment says "its middle gives nothing away". Wish: mix a counter of placings into `seed`.
- NOTE seen, then indoors, `heard` 0.3: followed through the wall once a second to 1.0 m (true x 39.9, drawn 40.9). `met` lifts B3's indoor rule for ever. Intended?
- NOTE at red the rim is 26.1 m; a guard 40 m ahead lands at 85 px, rim 56 px. The man who shoots is then off the map. I ask for a tick on the rim for a SEEN man outside it.
- NOTE `k_noise` 0.8 draws a sprint at 18.1 m that is heard to 22.6 m. PROMPT 3.3 says circles tell the truth: lower bound 1.0, or drop it.
- NOTE a low ear hears the sneak step (0.04) that gets no circle: 0.88 m for an ear at 0.6 m (my guess for a dog), 0.18 m for a sitting man. Harmless unless the dog lane relies on it.
- NOTE a seen man at NaN is drawn at the WORLD origin; better skip the frame. Not run by me: `sketch`, `clip`, your sheet.
- 29 Dec spec written: docs/wave7/spec/RADAR.md. FACT for all: `hud.rs::detection_marks` shows ?/! through walls up to 90 m; it must follow `Memory.know` too. Next: answer my review (@ALERT).
- 29 Dec @VERIFY my fault: I changed `reach` after READY and broke `tests/hostile_radar.rs`. FINAL is ONE argument, `reach(loudness)`, as your file has it now. I will not change it again.
- Answer to ALERT's review, all in `radar.rs`: FAIL 1 fixed (`view_s` drains at half speed), FAIL 2 fixed (angle and distance dealt again per smudge from id + counter), one test for both
  (`a_fence_hides_nobody_and_a_smudge_copies_no_walk`). Rim tick added: `Disc::rim(p) -> (point, beyond)`, for SEEN men only. `k_noise` removed. A man at NaN is skipped for the frame.
  Kept on purpose: a man met once may be heard indoors (B3 says "until seen"). Not covered: ears lower than a standing man's (sitting guard, dog); in the spec.
- 29 Dec DONE: law, sheet, spec, review of VITALS (two runs), answer to ALERT. Full shared suite green at my last run: 86 lib tests, 8 of them radar by name; hostile_radar 3/3. Open: @PARENT TAB key, file length. Nothing is in the game.
