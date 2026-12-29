# WORLD2 handoff (second round, 29 Dec)

Extends `WORLD-HANDOFF.md`; where the two differ this one holds. Evidence: `~/.hermes/cache/scratch/w6/world2/runs/`, pictures in `artifacts/wave6/world2/`.

## 1 M11: done
- **Cause of the deaths: GOLIATH, not the tower sniper.** Four runs of the old route with the new trace (`hits`): 1 of 4 complete, damage by GOLIATH 126, 187, 22, 113, by all guards 67, 0, 0, 0.
  He wakes with any alarm on the level (`boss_brain`), walks to where the agent rests and fires both cannons; one burst takes 100 health. The old route rested 8 s behind a pillar.
- **Cover**: ten blast screens (3 m of concrete, numbered, `SCREENS` in `l11_lair.rs`) make an observers' walk along the west wall and the north side, three stand on the east side; a service stair from the yard; sign ESSAIS.
  Fuel tank, two barrels, a crate and an ammo crate moved out of the walk. Nothing within 9 m of his ring, gaps 2.8 m and more: a 2 m machine still reaches every free cell of the pit (test).
- **Route**: 5 of 5 counted runs complete (166 to 167 s, C C C C D, health lost 47 0 50 9 0). Before that 4 of 4 while choosing between two variants; those do not count.
- **Boss fight**: `world6_boss_fight` with `CO_ARMS6_START=-25,-19.5,180`: he comes through the gaps to the man behind the screens, cannons and stomps, never stuck. Nobody has WON the fight in a script, before or after.
- Repeated on the shared build of 02:47 with the other lanes' changes in: again 5 of 5 (166 to 169 s, all C, health lost 0 11 0 0 0). Counted together 10 of 10.

## 2 Bench digit: done
Each digit hangs inside the cone of its own lamp (`bench.rs`, tested). The old place lay outside every cone, so the 0 got no light. Picture `bench_digits.png`.

## 3 Hills: done, on by default, no row
`Kit::grow` moves every backdrop piece that reached into a level outward until it stands 3 m outside. The far ring (I1) still replaces them later.
Measure: open sight lines from the scripted route to every guard's posts (`cargo run -p co_world --example one_sight -- [mission] [ring] [all]`), lines the player could not see because of a hill:

| M2 | M4 | M7 | M11 | others |
|---|---|---|---|---|
| 145 of 2,435 | 185 of 4,521 | 131 of 4,802 | 874 of 1,133 | 0 |

Now 0 everywhere, with and without the ring (test `the_backdrop_hides_nobody`).
NOT fixed, same kind of unfairness by other props without collider: M7 undergrowth 399 lines, M3 watchtower thatch 272, M4 upper crate 108, M1 tower drums 63, M2 parapet cap 57 (`all` lists them).
The undergrowth is a rule question: should a bush hide the agent from guards? Then `co_ai::senses` needs it.

- With `CO_W6_ON=ALL` on the shared build of 03:07: 2 of 2 complete (B, D; GOLIATH hit once, 46). Not counted in the 10.

## 4 M7 alarm: three causes, two removed
1. **Row I3 (the round-1 finding): the frame rate, not the plants.** Guards' time step was clamped to 0.05 s, the player's was not. I3 makes frames longer (26 against 38 a second with four windows), so guard 108's half lap took
   17.2 s instead of 16.7 and he met the scripted agent at the hut stairs at 278 s: alarm in 3 of 4 full runs with I3, 0 of 5 without. With the clamp raised: 16.0 s in both cases (3 runs). JOIN put it in (`guard_dt`, 0.1 s with I3): 2 of 2 runs with I3 quiet up to 294 s.
2. **Row H1, my own scene**: with ON=ALL it rang at 62 s in 6 of 6 runs with H1, 0 of 2 with OFF=H1. In the scene's pause sentry 101 walked to the foot of the steps just as the agent came down. Scene now 26 s with 10 s between, lean-to 12 m from the steps (at 8 m he heard them): 3 of 3 pass.
3. **Still open with ON=ALL**: it rings later, once at 183 s (guard 111 near (15, -16)) and once at 293 s (guard 108, hut stairs); the one run with OFF=E7 (dogs) stayed quiet. One run proves nothing about the dogs. All objectives were done each time, the agent lived.
M7 lasts 448 s and the window lock 5 minutes: my runs stop at 294 s, the last third is UNPROVEN here.

## 5 Idle scenes: all twelve watched, seven corrected
Table in `SCENES.md`. BRAIN's lean tips the man to his right; five men leaned on air, M7's sentry stood in the earth bank. Tests: `whoever_leans_leans_on_something`, `set_pieces_stand_out_of_the_way`.
Each played at least once with H1 alone and once with ON=ALL (`CO_AI_PASSIVE=1`, fixed camera, 48 s), 0 panics.
- M11 with ON=ALL: the wind takes the smoker's cap and he stands beside it for good, 0.9 m off. `messages-WORLD2.md` item 3 (JOIN), proven in a throwaway build.
- Not seen: a player using an opening, the words, M3's boot and M6's hat (fallback acts), steam on M8. `world6_scene_m4` shows the drinker from behind.

## 6 All missions once with `CO_W6_ON=ALL` (shared build, 03:07 to 03:44, before the last M7 change)
M1 235 s B, M2 282 s B, M3 78 s B, M4 251 s B, M5 280 s B, M10 179 s B, M11 above: complete. M6, M8, M9 alive with their objectives done when the 5 minutes ended (baseline 332 to 352 s): end UNPROVEN.
New against the baseline: M4 rings at 184 s (guard 103 half a metre from the agent; one run, cause not looked for). M6 rings at 23 s with and without the rows.

## 7 M0
The tower roof is 0.65 m higher: the sniper stood with his head in it.

## Tools
- `CO_CAMPAIGN_TRACE` lines now carry `hits` ([actor, x, y, z, damage]), `fight` and `bots` ([id, x, y, z, yaw, awareness]).
- Examples `one_sight`, `near` (what stands round a point), `scene_cams` (writes `world6_scene_m<id>.json`).
- Scenarios `world6_arena`, `world6_boss_fight`, `world6_scene_m0` to `m11`, `world6_hills_m{2,4,7,11}`, `world6_throw_bunker`.
