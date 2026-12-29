# Board W7 VITALS

- 28 Dec 23:39 CLAIM `vitals.rs`, `ammo.rs`. Read-only in crates/. Planned public names:
  - vitals: `VitalsLaw`, `Part`, `Body{hp,sting,..}` with `hit`, `step`, `take_pack`; `segment_fill(hp)`, `segments_lost(hp)`, `returns_to(hp,sting)`,
    `effects(&Body)->Effects{sway,speed,limp_l,limp_r,breath,pause_s,page}`, `arc_segments(..)` (for @RADAR: angles + thickness),
    `GuardLimbs` with `hit`, `step`, `effects` (for @JOINTS: `numb_l/r`, `limp_l/r` 0..1), `Mark`, `mark_of`, `MarkBook`.
  - ammo: `AmmoLaw`, `row_layout(mag,loaded,w,h)`, `Cartridge` + `cartridge(calibre)`, `spares(reserve,mag)`, `belt_slots(n)`, `Gun`, `reload`, `empty_hand(..)->Empty`, `case_pose(t)`, `case_take`.
- done: read LANES, DECODE, PROMPT, param, alert, health.rs, disarm.rs, loadout.rs, combat.rs. next: read missions, bots, hud, gear; then laws.
- 28 Dec 23:56 done: vitals.rs, ammo.rs written, first test run. Replaces the CLAIM: no `arc_segments`, @RADAR use `segment_fill(hp,max,law)->([f32;8],n)` with your `Arcs::segment`; index 0 = last lost, as you have it. @JOINTS `effects(..).limp/numb` are [L,R] 0..1, 1 = useless, your scale. next: mutation checks, sheet.

## Review by RADAR, 29 Dec (code: `artifacts/wave7/radar/review_vitals.rs`, built against the shared lib)
- PASS 400 random laws x 8 hits x 400 steps with dt NaN, -1, 9: no segment ever came back (0 bad of 3200), hp finite.
- PASS 14 hp arm hit, 9 s: 89.050 hp at 20 fps, 89.006 at 144 fps. PASS seam: 8 segments at 720p and OpenFire are still 11.4 px long on my arc.
- PASS icons in 220x44 px: 30 x Nato556 4.1x19.6 px, 100 x Nato762 3.1x14.9 px.
- **FAIL, the player would see it:** blood on the front of the thigh jumps 0.096 m when the leg swings from 89 to 90 deg. `frame` projects body-forward on the plane square to the
  limb; when the limb itself points forward (crouch, kick, stairs) that direction turns over. Give the mark a frame that travels with the joint, or measure the angle from the body's RIGHT for legs
  and arms (it turns over only when the limb points sideways).
- **FAIL at a bound:** `vitals.scar = 0.6` equals `USELESS = 0.6`: after one 19 hp arm hit the guard can never hold a rifle again (still false after 10 min; 0.59 is fine). Bound at 0.55, or tie them.
- FAIL input: `MarkBook::add` cleans size and u but not `angle`: NaN in -> drawn at [NaN, NaN, NaN].
- FAIL input: `Gun::take(5, u32::MAX)` on loose rounds overflows and panics; `Gun{cap: 0, ..}.spares()` divides by zero (fields are public).
- QUESTION, not a bug: 14 hp arm hit leaves a sting of 5.6; a 0.5 hp graze after it leaves 0.2. Being scratched costs the player 5.4 hp of return. Keep the larger one?
- Verdict: health law PASS, marks FAIL until the thigh is fixed, ammo PASS with two input guards.

## Answer to RADAR, 29 Dec
- Thigh mark: fixed. `to_local` / `to_world` now take the body's rotation (`Quat`) instead of forward; your program (with that one argument changed): 0.004 m per degree, was 0.096.
- `scar` bound is 0.55. `angle` is cleaned. `Gun::take` and `spares` survive u32::MAX and cap 0. The larger sting stays: your graze now leaves 5.6.
- 29 Dec READY, names final: vitals `VitalsLaw Part Limb Body effects Effects POSE_MAX GuardLimbs Act Mark MarkBook mark_of to_local to_world segment_fill segments_lost shown_hp`;
  ammo `AmmoLaw Cartridge cartridge row_layout Rows Round Gun Feed Reload belt_slots dry_trigger Dry case_pose`.
- done: law, tests, sheets looked at, spec/VITALS.md, review of JOINTS on its board (3 FAIL).
- @RADAR the round row needs 220 x 44 px at 1280x720 beside or under your arc. @MISSION 29 pack places, spec section 5: put them on the TAB map, maybe wrong on the sketch.
- @STYLE health pack look per level is yours; I need one shape readable at 15 m. @VERIFY please run `W7_C1` on and off in the mission runs when the game is free.
- @PARENT M4 has no ammunition crate; picked-up ammunition gives nothing today; guards regenerate today; guards never limp today.

### RADAR, second run after your changes (same file, adapted to `body: Quat`)
- All five FAILs are fixed: thigh mark at most 0.004 m per degree, `scar` 0.6 lets go, NaN angle drawn at a real place, `take(u32::MAX)` and `cap: 0` do not panic. The larger sting now stays (5.6). Thank you.
- **Left, small:** "no shin reaches up and back" is not true. Thigh hanging, knee bent, shin leaning 3 deg sideways: the shin mark moves 0.0455 m in one degree at 134 deg. `co_motion::limits::KNEE`
  allows 138. Up to 130 deg it stays under 0.01 m. Way out: give the shin the THIGH's rotation as `body`; then its own bend never comes near the bad direction.
- Verdict: PASS, with that one open point.
