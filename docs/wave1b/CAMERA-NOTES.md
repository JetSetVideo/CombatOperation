# CAMERA — wave 1b notes (Cinematographer)

File: `crates/co_game/src/plugins/camera.rs` (only file owned). Systems: `follow` + `intro_ui` in `CoSet::Camera`
(chained), `camera_probe` in `CoSet::Hud` (after every AimState writer). `spawn_camera` unchanged (RENDER still adds its
components on `Added<MainCamera>`); `CameraOverride` (harness `cam`) still bypasses everything.

## What it does (per frame, order inside `follow`)
1. Events (`SimEvent`, read only): own `ShotFired` -> recoil kick `k = min(0.025 + E_muzzle/22000, 0.14)` m (pull back
   0.6k, up 0.25k, FOV -10k deg, roll +-0.12k rad, decays e^-16t); `NearMiss` on me -> `fire_heat += 0.12 + 0.2(1-d/2)`;
   `BodyHit` on me -> `hit_heat += 0.25 + dmg/60`, punch along the hit dir; `Killed` me -> remember the killer;
   `Killed` by me with `part.is_headshot()` -> kill-cam beat.
2. Kill-cam: `Time<Virtual>::set_relative_speed(0.35)` for `KILLCAM_REAL_S = 1.2` s of REAL time, then 1.0 (owned flag:
   never restores a speed it did not set). FOV -8 deg x sin(pi u) during the beat.
3. Fire FX gain (intensity AND duration): `exposure` += dt while `max(CameraFx.suppression, fire_heat, hit_heat) > 0.15`,
   else -0.6 dt; `gain = 1 + 0.9 smoothstep(0, 6 s, exposure)` (1.0 -> 1.9).
   Shake: `amp = max(trauma, hit_heat)^2 x gain`; position 0.09 amp m and yaw/pitch 0.02 amp rad, roll 0.045 amp rad from
   `noise1` (value noise with quintic fade, 14 Hz: smooth, no frame jitter — test `noise_is_smooth_and_bounded`).
   Suppression `sg = max(suppression, fire_heat) x gain`: FOV squeeze -5 sg deg, slow roll 0.035 sg rad, breathing sway
   0.03 sg m @ 0.28 Hz vertical + 0.02 sg m @ 0.17 Hz lateral.
4. Intro fly-over (see below), harness override, death orbit (below) short-circuit the rig.
5. Rig: pivot = feet + stance height (stand 1.60 / crouch 1.12 / prone 0.50, smoothed 7/s), follow rate
   `20 - 11 x sprint` /s (sprint lag), lean shifts the pivot 0.38 m x lean along the flat right (only as far as a ray says
   it is clear) + roll -0.07 x lean.
   Rotation = `Quat::from_euler(YXZ, aim.yaw, aim.pitch, 0)` of THIS frame -> zero added look latency.
6. Framing offsets (shoulder, up, back): hip stand (0.55, 0.18, 2.9) / crouch (0.52, 0.20, 2.6) / prone (0.45, 0.30, 2.3),
   lerp to the weapon ADS dolly by `aim.ads`. Weapon profile (cached per `LoadoutView.weapon_name`, class from
   `co_combat::weapons::by_name`, fallback `WeaponGrip.length_m`): pistol 56 deg (0.46,0.10,1.65), SMG 52, rifles 46
   (0.40,0.07,1.20), shotgun 54, crossbow 36, sniper SCOPE 16 deg at (0.26,0.05,0.70) with the zoom applied late
   (`smoothstep(0.45,1,ads)`). Sprint +7 deg FOV +0.25 m back. Cover (any solid within 1 m of the chest front/left/right):
   +0.18 m shoulder, +0.28 m up, +0.30 m back (fades with ADS).
7. Shoulder: manual Tab (`AimState.shoulder` flip) wins for 4 s. Auto swap when the current side is blocked
   (`whisker_allowed < 0.55 x want` and the other side is 0.45 m better, OR the lateral ray from the head toward the
   shoulder hits within `off.x + 0.40` m while the other side is clear) for 0.12 s; swaps back to the preferred side after
   0.6 s of clear. Side value is smoothed (8/s) — no pop.
8. Collision: broadphase = live solids within 7.5 m of the chest + door leaves (interactives drawn as boxes but not in
   `WorldSolids`), minus any box the head is inside. Whisker fan = 5 rays pivot -> camera +- right 0.24, +- up 0.24 (+ the
   implicit floor y=0); camera kept `CLEAR_R = 0.16` m off the first hit; pull-in instant, ease-out 4/s. Close to the head
   (< 0.9 m) the camera rises up to 0.35 m (ray-checked) so the body does not fill the frame. Final guarantees: ray
   pivot -> final pos (after shake/kick/dip) re-clipped, then `push_out` walks toward the pivot until the near-plane sphere
   is outside every box (fuzz test, 3000 random rooms: 0 inside).
9. Look-at assist: if the head's aim line is clear for 1.5 m but the camera's view ray hits something before
   `depth(pivot) + 1.2 m` (tall cover edge in front of the shoulder), try offsets [up .25, in .25, up .5, in .5, up+in .35,
   up .8] and keep the first that sees past (smoothed 6/s). Telemetry `camera_assist_m`.
10. Landing dip: on grounded edge `dip_v -= min(0.11 x landing_speed, 1.8)`, spring k=140, c=13 (clamped -0.45..0.2 m).

## Death camera
`Health.alive == false` -> orbit around the body (start angle = where the camera was, +0.22 rad/s), radius 4.2 -> 2.8 m,
height 1.6 -> 2.6 m, pushed toward the killer's flat direction 0.3 m/s (max 2.2 m), looking at body.lerp(killer, 0.3);
whiskers + push_out keep it out of walls. FOV eases to 55.

## Mission intro fly-over (`build_intro`)
Starts when the briefing closes, once per run, when `--scenario` is absent, or always with `CO_CAMERA_INTRO=1`.
3 shots x 2 s (REAL time) + 0.6 s blend into the rig; skippable after 0.4 s (fire, jump, interact, pause, move, Space,
Esc, Enter; skip blend 0.25 s). Shots follow MISSIONS-NOTES §4 grammar: SPLASH (high wide from behind the start,
looking down the mission axis toward the end zone; lens per mission: M1 35, M2 50, M3 28, M7 42, M10 38, else 40),
TIER (side-on 8 m, tracking 6 m along the axis, 38 deg), WORM (0.3 m off the ground in front of the agent, looking up,
pushing in, 55 deg). Each shot is rotated around the player (0, +-40, +-80, +-120, 180 deg) until both ends see the
agent and stand outside solids; else lifted 10 m. Captions (Bangers) "YEAR | LEVEL  SPLASH - ..." + letterbox bars
(camera-owned UI, GlobalZIndex 40/41).

## Telemetry (every frame)
`camera_us` (follow + probe), `camera_inside_solid` (frames with the lens inside a live solid or below the floor; must
stay 0), `camera_look_latency_frames` / `_max` (0 = camera forward == this frame's AimState dir after all writers; 1 =
last frame's), `camera_aim_dev_deg` (shake deviation of the final lens), `camera_mode` (0 rig, 1 override, 2 intro,
3 death, 4 kill-cam), `camera_fov_deg`, `camera_shoulder`, `camera_auto_swaps`, `camera_pull_in_m`, `camera_dist_m`,
`camera_cover`, `camera_assist_m`, `camera_fire_gain`, `camera_exposure_s`, `camera_killcam`, `camera_killcams`,
`camera_time_speed`, `camera_intro`, `camera_intro_skipped`.

## How to see it
- `./target/debug/combat_operation --scenario camera_cover --shots artifacts/shots/w1b-camera/<run>` (m0: wall walk,
  crouch cover, gap edge assist + ADS, house doorway, prone + lean).
- `--scenario camera_cover_m8` (tower lobby, along the elevator core, office doorway, corner).
- `--scenario camera_fire` (m0 day, stand in the open after one burst: gain/exposure climb).
- `CO_CAMERA_INTRO=1 ./target/debug/combat_operation --scenario camera_intro --mission 8 --shots ...`
- `--scenario camera_killcam` (mission_combat keys: headshot -> 0.35x beat).
- `--scenario camera_death --stress 8` (walk into the open, get killed: death orbit).
- Interactive: `--mission N` (intro after the briefing; Tab = manual shoulder, Q/E lean, RMB ADS).

## Tests
`NO_COLOR=1 cargo test -p co_game camera` -> 11 camera tests (noise smooth/bounded, whisker pull-in, side whisker catches
a post the centre ray misses, floor, 3000-room fuzz = 0 inside, shoulder-swap rule, sniper scope late zoom + grip
fallback, stance heights, fire gain vs duration, aim_dir == camera forward, intro shots avoid solids).

## Measured (all runs: `camera_inside_solid` = 0, `camera_look_latency_max` = 0)
| run (artifacts/shots/w1b-camera/) | what | numbers |
|---|---|---|
| cover8 (m0, load 35) | wall walk, wall on the right | shot 5: shoulder -1, auto_swaps 1, cover 0.95 |
| cover7 / cover8 | crouch facing the 2.2 m wall | cover 1.0, dist 3.21 m, lens over the wall top (vision + close-up: clean top edge, ground beyond) |
| cover8 | gap edge, aim past the wall end | assist 0.48-0.50 m hip, 0.25 m ADS (FOV 52); close-up: reticle over open ground, wall edge 12 % left |
| cover6 | through the brick-house doorway | pull_in 2.16 m (dist 0.90), camera inside the room (vision) |
| cover8 | prone + lean right in the room | dist 2.36-2.50, roll -6.35 deg (lean + incoming fire) |
| m8_2 (m8 tower) | lobby door / office door | pull_in 1.25 m (dist 1.73) / 1.76 m (dist 1.48) |
| fire3 (m0 day, open ground) | sustained enemy fire | gain 1.00 -> 1.16 -> 1.49 -> 1.82 -> 1.90 as exposure 1.6 -> 6.5 s; FOV 68 -> 66.2; 1 hit, 4 near misses |
| killcam1 | headshot kill | `camera_time_speed` 0.35 at t 10.1 / 11.0, 1.0 at 12.2; FOV 46 -> 38.3; harness `t` kept real pace |
| death2 (`--stress 8`) | killed in the open | mode 3 from t 16; dist 3.76 -> 1.91 -> 5.23 m (orbit + push); MISSIONS debrief overlays it |
| intro_m1 / intro_m8 | CO_CAMERA_INTRO=1 | shots 1/2/3 at FOV 35/38/55 (m1), captions read back by vision, back to the rig at 8.4 s, skipped 0 |
Cost: `camera_us` (follow + probe) tour p50 17.1 µs / p95 29.0 / max 91.5 (load 4.8, 2 siblings, GPU 100 %);
cover8 p50 20.5 / p95 50.6 (load 35); fire3 p50 15.0 / p95 33.5. Tour p50 27.3 ms (same run, NOT valid perf: GPU 100 %).

## Known gaps
- Auto shoulder swap is camera-only: the weapon stays in `AimState.shoulder`'s hand (request R2).
- HUD stays visible during the intro/death cam until `CameraFx.cinematic` (request R1) or FXHUD2 reads `camera_mode`.
- Door leaves are occluders even when a door would be "open" (no open state exists in wave 1b).
- Travel-based scenarios use `wait` gotos (sim-time key clock) + periodic shots; at 3-6 fps (sibling load) a run takes
  ~100 s real. Neutral key before each wait key that follows an edge key (harness key-clock jitter, CAMERA-6 F1).
- Death orbit is mostly covered by the MISSIONS debrief overlay a few seconds after death.
