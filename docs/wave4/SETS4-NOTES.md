# SETS4 notes (wave 4) — Map specialist + Historian, M8 / M9 / M10 (+ M0, + l07 radar note) — H9

Files: `crates/co_world/src/maps/{l08_tower,l09_mall,l10_medina,kit_c}.rs` (l00, l07 untouched). Frozen binaries
`artifacts/sets4/bin/{base,a1..a4}` (base = HEAD before my patches; WGSL loads live, so they only stay valid while the
render.rs layouts match). Shots (numbers-only, outside the iCloud tree): `~/.hermes/cache/scratch/sets4/{base,a1..a4}_m*`.
BEFORE = jury V3 frames `docs/jury/V3/inputs/full/M7_*, M8_*, M9_*, M10_*` + `base_m*` reels (same scenario, today's tree).

## Finding that shaped the fix
The jury reel (`jury_reel.json`) walks STRAIGHT ahead from the spawn (~18 m: walk 2 s, sprint 1.8 s, sneak 0.8 s) and does
J6-J9 where it stops. So "M10 rooftops reachable on the scripted route" = put the climb ON the spawn line; "M8/M9 vertical
routes visible" = put them in the spawn view cone, 10-25 deg off the walk line, out of the HUD boxes and the agent column.

## M10 Tangier (solids 395 -> 398, props 686 -> 740)
- Spawn (0,0,74) -> (-1.2,0,72) = the centre line of the west street stair; stair 1.2 -> 1.6 m wide (x -2.0..-0.4, z 61 -> 57,
  0 -> 4 m). Its top runs on as a cedar "terrace walk" (x -2..-0.4, z 50.5..57, y 4 = roof of block (5,10)), railed on the
  street side and the north end (2 railing solids). Street keeps 2 m under it (headroom 3.7 m), bot patrol x 0 clears by 0.4 m.
- Readability: terracotta treads on the zellige risers (stripes end-on), a zellige skirting climbing the wall beside the flight,
  a TERRASSE board (white on blue, 0.26 m, at 3.2-3.7 m so the lower/middle steps stay visible through the gate arch), blue
  wrought-iron rail, potted palms, lantern on the walk.
- Reel a4: J2-J4 street, J5-J9 at (-1.0, 4.0, 54.4-55.4). Tests: `m10_spawn_line_climbs_to_the_roofs` (1.2 m corridor on the
  spawn x reaches y 4.0 at z 52.25 in 42 cells), `m10_three_routes_reach_the_end` 141/127/140 m.

## M9 Golden Harbour (solids 186 -> 204, props 699 -> 731)
- Hong Kong podium entrance: street escalator rising EAST along the facade from under the canopy's east end (x 4.4 -> 9.4,
  z 31.3..32.7, 0 -> 5 m, `escalator_dress` glass/handrails), podium deck x 9.4..14.6, z 30..33.2 at L1 (glass railings, two
  columns, lit cyan fascia), 1/F door x 9.5..11.7 in the shell wall (Gap sill = L1) onto the L1 gallery, PODIUM board. Curtain
  glass 22 -> 18.8 m wide so the door is a dark opening.
- Test `m9_podium_escalator_reaches_l1` (street side or y > 4.5 only: 86 cells to the L1 gallery). Control: podium door sill
  +4 m -> the test FAILS.

## M8 Halcyon Tower (solids 352 unchanged, props 694 -> 718)
- `stairwell_bay`: the south face's west bay (x -19.9..-16.1) = one continuous emergency-lit stair shaft from the ground to
  the roof (pale fluorescent green, in front of the spandrels) with the flights as a dark zig-zag (stringers, handrails, half
  landings). It sits where the real service stair (house lanes x -19.8..-17, objective 1) is — the side the objective marker
  points to. Props only: `mission_8_run_route_not_blocked` green; mission_8_run re-run below.

## M7 (l07 radar note) — no level change
V3 M7_J5's hidden tower = watchtower t1 (-30,-5) ~76 m away; base on the horizon row (~0.38 h), top under the radar disc
when the engage turns the camera ~50 deg left. With the 9 deg lens tilt the horizon sits at ~0.33 h, so every distant tower
in the right 22 % of a frame is inside the radar box whatever its height (taller = worse). On the yaw-0 frames J2/J3 a tower
already reads (base M7 J2 vision: watchtower at x 0.66, not under the radar). Fix requested from FXHUD5 (radar fade/shrink
while aiming = J30 #6), `comms/requests-FXHUD5.md`.

## Budget rule change
`sets_c_budgets` prop cap 700 -> 760 (M9 731, M10 740). world.rs dedups prop materials and shares one mesh per shape; M5
runs 930+ props.

## Pitfalls learned
- Vision at 1280 missed an end-on flight entirely ("no staircase") while the full-res crop read "stacked blue/green steps":
  end-on stairs need tread/riser colour contrast + a sloped cue on the side wall, and nothing in front of the middle steps.
- A sign hung in front of a stair foot hides exactly the steps the spawn camera sees through an arch: hang it above the
  sight-line band (here 3.2-3.7 m), check with the gate-band sight line (cam y 1.7 -> band bottom 2.9 at 6 m).
- The radar disc (FXHUD5) is bigger than the wave-3 box: at 1920x1080 centre ~(1644, 324) r ~225 px -> left edge ~0.74 w
  between rows 0.1-0.5. Keep set pieces left of x 0.72 on the J2 frame.
