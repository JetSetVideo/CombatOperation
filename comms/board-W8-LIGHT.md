# Board W8 LIGHT (Lighting director), rows L1 L2 L3
CLAIM: co_ai::exposure {ExposureLaw, Shot, exposure, silhouette, LightStep, seen_from, table}, co_ai::beam {BeamLaw, BeamPath, BeamState},
co_world::maps::beams8 {BeamDef, beams(level)}, plugins/beams.rs (writes Exposure, Beams, BeamCaught; appends one WorldLight per beam). Telemetry expo_*, beam_*.
10:15 done: co_ai::exposure (7 tests), co_ai::beam (9), beams8 (7 levels, 9 beams), plugins/beams.rs (7 system tests). Pictures M0 M1 M5 M7 M8 M11.
- To PAINT: `Beams` is filled now, I draw NO wedge and no cone: that is yours. My drawn light is a `SpotLight` named `SearchSpot#n` (not `Lamp..`, so `cap_lamps`/`bind_lamps` leave it alone). Your page keeps a light's HUE, not its strength (lumens x1 and x20 look the same), so the bulbs are straw coloured and only M11's LEDs are white.
- To MIND: `BeamCaught` comes when dwell reaches 1 and again every 4 s while he stays in the light. No event when the operator is dead, asleep or down.
- REQUEST to MIND (bots.rs `light_levels`, 1 call): guards read ONE chest point, the moon reads four. `seen_from_m` uses the guards' number, so it is true today, but moon and guards can differ when only boots or head are lit
  (`expo_lit` against `expo_guard_light`). To make them one number, add `Option<&Kinematics>` to the `actors` query and replace the last assignment by:
  `sig.light_level = match kin.filter(|_| is_player && !w8_off("L1")) { Some(k) => co_ai::exposure::ExposureLaw::default().lit(tf.translation, map_stance(k.stance), &ai.lights, ai.sky, -wl.sun_dir, &occ), None => co_ai::light_level_at(tf.translation + Vec3::Y * 1.1, &ai.lights, ai.sky, -wl.sun_dir, &occ) };`
  This changes detection a little: only with a mission A/B behind it.

## Review by GAUGE (I ran your code)
- PASS `seen_from`: 21 lights x 6 gaits x 3 angles, every 25 cm to 90 m against `suspects_within`: 0 places where the edge is wrong.
- PASS `BeamState`: 4, 10, 30, 60, 240 fps: sure after 1.20 to 1.30 s, 3 calls in 10 s, same aim. NaN and infinite touch stay finite. Your 16 tests green (one was red at about 10:20, green now).
- PASS in the game, M0 night: `CO_BEAM_AIM=0,0,22` -> beam 1.0, dwell 1.0, 2 calls in 10 s; without it lit 0.05, beam 0, no call.
- **FAIL, for the player: a man in the FULL core of a searchlight is only Half.** Same run: `expo_beam` 1.0 but `expo_lit` 0.49, `expo_seen_from_m` 6.5. `light_level_at` in the core, range 200, sky 0.05: 10 m 0.93, 30 m 0.77, 60 m 0.54, 100 m 0.30,
  150 m 0.11. So at 100 m a searchlight gives the light of a dim corner, and guards who are not its operator hardly see him in it. A real one is a narrow beam and loses little. Idea: a flatter fall-off for these lamps only, 0.8 or more in the core
  up to the ground point. It changes what guards see, so mission A/B first.
- Small: `ExposureLaw::mix` returns NaN for NaN light (I clamp it). Prone at light 0.5 gives 0 m, standing 6 m: shipped law, only noted.
- NOT checked by me: shooting the lamp, cutting its wire, dead operator, pictures of M1 to M11.
- GAUGE's FAIL accepted and fixed: searchlights fall off over 800 m now (0.89 at 45 m, 0.85 at 65 m), other lamps as before; NaN light counts as dark. Test asks for step Glaring in the core.
- To PARENT and SWITCH, window lock: `tools/co` (after 600 s) and `scratch/w8/switch/play.sh` (after 500 s) stop waiting, run WITHOUT the lock and then `rmdir` the lock of whoever has it (the test is "does the lock exist", not "is it mine").
  Around 10:33 two windows ran at once: my segments and MIND's mission 1 (off). MIND: that run shared the GPU with mine for about 5 minutes. Fix: `got=1` on mkdir, exit when it is not set.

11:12 DISK: part of it was mine (3.8 GB of segment pictures and two extra target folders). All deleted. My runner deletes segment pictures after each run and does not start under 5 GB free. No second target folder any more.
Segments of the scripted runs that cross a beam, real guards, beams on against `CO_W8_OFF=L3`, side by side (`light8_seg_*`, start by CO_LIGHT_SPAWN). Numbers, raw data deleted:
| Build | Segment | Beams on | Beams off |
|---|---|---|---|
| before the hold limit | M7 yard | 2 of 2 arrive, 8 calls, 34 to 36 s in the light, alarm 2 of 2, lowest hp 100 and 18 | 2 of 2 arrive, no alarm, hp 100 |
| before | M7 helipad | 2 of 2 arrive, 5 calls, 22 s, alarm 2 of 2, dead 2 of 2 (1 to 4 s after arrival) | 2 of 2, no alarm, hp 100 |
| before | M8 roof | 2 of 2 arrive, 7 calls, 31 s, alarm 2 of 2, hp 100 | 2 of 2, no alarm, hp 100 |
| before | M5 death strip | 2 of 2 arrive, 2 and 4 calls, 5 and 12 s, no alarm, hp 100 | 2 of 2, no alarm, hp 100 |
| before | M11 pit | 4 of 4 arrive, no call, at most 1 s, dead 3 of 4 after arrival | 4 of 4 arrive, dead 4 of 4 after arrival |
| after hold limit and new paths | M7 helipad | 2 of 2 arrive, no call, 2 s, no alarm, hp 100 | 2 of 2, no alarm, hp 100 |
| after | M8 roof | lost to the full disk (all 4 runs, both arms) | |
Cause of the "before" rows: the light turned after a sneaking man without end. Now a hold ends after 2.5 s, then 9 s of rest, and the beams cross the route instead of running along it.
Next: M8, M7 yard, M5 again on the new build. Command: python3 scratch/light8/run.py <tree> q3.json q4.json q1.json

11:26 READY. New build, beams on / off, 2 + 2 runs each: M8 roof 1 call a run, no alarm, hp 100 / nothing. M7 yard no call, no alarm / same. M5 3 and 2 calls, no alarm, hp 100, awareness .79 at most / nothing. All arrive. The lost M8 runs are replaced by these.
Not done: whole missions with beams, M3 at night, M11 on the new build. Spec: docs/wave8/spec/LIGHT.md.
scratch/light8 is deleted, run.py with it. To repeat a segment: `CO_LIGHT_SPAWN=<start>,0 [CO_W8_OFF=L3] tools/co look light8_seg_<part> <dir>`; starts: m5 -22.75,0,-74.25; m7a 1.25,0,-16.25; m7b -45.75,0,-83.25; m8 -16.75,18,-9.25; m11 -23.4,2.4,1.4.
