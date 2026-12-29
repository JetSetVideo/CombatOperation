# Wave 8 spec LIGHT: L1 L2 L3 (Lighting director)

Marks: [ran] = run by me, [read] = read in the code, [guess].

## What the player sees
- The moon by the radar and the "seen from" circle (GAUGE draws them) follow `Exposure`: black in the shade, full in a lamp or a searchlight.
- On seven levels a searchlight walks a path, waits at the ends and comes back. Its light touches him: it slows down to 30 %, turns after him,
  and 1.2 s of full light later its operator calls. After 2.5 s of holding it lets go and rests 9 s. A sprinter gets through, a walker does not
  [ran, test on open ground at 30 m].
- It is blind behind, below and behind walls. Out for good when its glass is shot; dark while its wire is cut; it stands still when the man at its handle is
  dead, asleep or down (M0 M3 M7).
- By day (sky >= 0.68, the limit under which lamp cones are drawn) it is not lit: M0 and M3 have one only with `--night`.

## One law
`exposure::suspects_within` runs the shipped `senses::see` + `Mind::step`; `seen_from` finds the edge by bisection to 2 cm. There is no second formula.
Table light x stance x gait x angle x rank: `artifacts/wave8/light/seen_from.md`, made by `tools/co t co_ai the_table`. Average guard, looking at him, m:

| | light 0.05 | 0.25 | 0.50 | 0.80 | 1.00 |
|---|---|---|---|---|---|
| stand, walk | 0.0 | 5.6 | 10.3 | 18.5 | 24.7 |
| stand, sprint | 4.8 | 9.4 | 15.5 | 26.4 | 34.1 |
| crouch, sneak | 0.0 | 0.0 | 4.6 | 10.3 | 14.4 |

0.0 means "not within 2 s", not "never": at light 0.05 he is found later, or not at all.
**The shipped sight has no weather.** Fog and rain change nothing for a guard [read: `bots.rs` gives `see` no weather]. DECODE asks for it; it needs a change in `senses.rs`.

## Parameters
| Law | Field | Default | Bounds |
|---|---|---|---|
| ExposureLaw | weights feet hips chest head | .10 .25 .40 .25 | 0..1, sum > 0 |
| | crouch (share of a part still seen) | 1 .6 1 1 | 0..1 |
| | steps, hysteresis | .08 .25 .50 .80, .02 | 0..1, 0..0.05 |
| | sil_top, k_sil | .6, 1 | 0..1, 0..2 |
| | behind_m, within_s | 25, 2 | 2..60, 0.5..5 |
| BeamLaw | stiffness 1/s, max_speed rad/s, max_accel rad/s2 | 4, .40, 1.0 | 1..8, .1..1.5, .1..4 |
| | dwell_s, forget_s | 1.2, 1.0 | .4..4, .3..5 |
| | slow, hold_from, hold_s | .7, .35, 1.2 | 0...9, 0..1, 0..3 |
| | hold_max_s, rest_s | 2.5, 9 | 1..6, 2..20 |
| | again_s, floor | 4, .05 | 1..10, .01...2 |

## Files and seams
- `co_ai/src/exposure.rs`, `co_ai/src/beam.rs`: laws. `co_world/src/maps/beams8.rs`: places. `plugins/beams.rs`: the game.
- A beam is ONE `WorldLight` with a moving cone (fall-off over 800 m, GAUGE's finding) + a `SpotLight` with the same cone + an `InteractiveC` lamp (ids 88000.., or the level's own lamp on M1 and M7).
  `on` and `broken` stay with `destruction.rs`. Wired beams hang on the level's first `LightSwitch` and on SWITCH's fuse box.
- Frame: `turn` after Rig, before Ai. `measure` after Ai. `shadow_maps` in Camera, after `pick_casters`: map or nothing, never map and ink.
- PAINT draws the wedge from `Beams`, GAUGE the radar wedge and the moon, MIND answers `BeamCaught`.
- `Exposure.step` comes from `lit` alone. `silhouette` stands beside it, because guards do not read silhouettes: a step raised by it would lie.
- Switches: `CO_W8_OFF=L1|L2|L3`. Hooks: `CO_BEAM_AIM=x,y,z`, `CO_BEAM_LUMENS=<factor>`.

## Places and the way through
Test `every_beam_leaves_a_way_through`: 4 body points at every metre of the scripted run, real walls, three rounds.

| Level | Lamp | Route metres it touches | Shortest dark window per round |
|---|---|---|---|
| M1 | wall-walk, no operator | 0 | 10.1 s |
| M3 (`--night`) | gate tower, sentry | 35 of 358 | 9.4 s |
| M5 | two border towers | 8 of 477 | 3.5 s, both together |
| M7 | two watchtowers, sentries | 18 of 476 | 4.1 s, both together |
| M8 | helicopter, over the roof | 22 of 516 | 3.8 s |
| M11 | two on rails, pit walls | 23 of 275 | 8.8 s, both together |

M0 has no scripted route; spawn and exit were tested. That test is the free sweep. `the_scripted_run_gets_by_even_when_it_holds` walks the
run blindly with the hold switched on, from 16 moments of the round: at most 4.0 s in one light; without a call 9 and 10 of 16 on M5, 14 on M3, 15 and 16 on M7, 16 elsewhere.

That walk is a model and too kind: in the real game M8 gave 1 call a run and M5 2 to 3, because the agent hesitates and turns.

## Proof
- [ran] `tools/co t co_ai exposure` + `beam`: 18 pass. `tools/co t co_game beams`: 8 pass. Ten lines of the laws broken on purpose in a copy: six were caught, three gaps were
  closed with new tests, one line is only a shortcut. Hold limit: a man who stands still is lit for 5.0 s; without the limit or without the rest 20.4 s.
- [ran] Pictures, `artifacts/wave8/light/`: `states.jpg` (shade, lamp, beam on M0 M1 M5 M7 M8 M11), `shot_and_cut.jpg`, `fuse_and_paint_off.jpg`. Numbers: shade lit .05 step 0
  seen from 0 m; lamp .63, 3, 9.2 m; beams .90 to 1.0, 4, 15.6 to 18.5 m (standing still).
- [ran] M0 at night: lens shot -> `beam_on` 1 to 0. Wire at the switch shot -> 0. Fuse pulled by hand -> 0.
- [ran] Parts of the scripted runs that cross a beam, real guards, 2 runs with beams and 2 with `CO_W8_OFF=L3`, beams as they are now. All 16 arrive with hp 100 and without alarm:

| Part | Calls, beams on | Seconds in the light, on | Highest awareness on / off |
|---|---|---|---|
| M5 death strip | 3 and 2 | 8 and 6 | .79 / .00 |
| M7 yard | 0 and 0 | 1 and 1 | .17 / .17 |
| M7 helipad | 0 and 0 | 2 and 2 | .18 / .22 |
| M8 roof | 1 and 1 | 8 and 8 | .15 / .00 |

  Before the hold limit the same parts of M7 and M8 raised the alarm in 6 of 6 runs and killed him in 2. Those numbers are on the board.
- [ran] Cost in the pictures: `beam_us` 10 to 55, `expo_us` 7 to 155 (single samples, machine shared).

## Not proven
- No whole mission was run with beams by me; M3 (`--night`) was never started. M11 was run only before the hold limit: 4 of 4 arrive, but he dies after arrival in 3 of 4
  with beams and 4 of 4 without, so that part says nothing about the beams.
- The pictures of M5 M7 M8 are older than the last change of path and width. Two runs each: no statistics.
- Moon and guards are two numbers: four points against one chest point. Equal within .06 in the pictures; they differ when only boots or head are lit. Patch for MIND on my board.
- `CO_W8_OFF=L1|L2|L3` = wave 6 was not compared picture by picture. No human has played it.
- Inside a beam PAINT's page takes the lamp's colour beyond the pool (M1): the edge of the light is hard to see. On PAINT's board.

## What to cut
First the second beam of M7 (it touches 3 m of the route), then M1's (0 m), then `silhouette`: nobody acts on it.
