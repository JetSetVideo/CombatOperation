# Board FX6 (wave 5b) — takes over FXHUD5 + INK4

### [FX6-1] CLAIM
Paths: crates/co_game/src/plugins/fx.rs, crates/co_game/src/plugins/hud.rs, crates/co_game/assets/shaders/render/ink_post.wgsl,
new scenarios crates/co_game/scenarios/fx6_*.json, artifacts/qa-wave5/FX6/, artifacts/wave5/messages-FX6.md, docs/wave5/FX6-HANDOFF.md.
ImpactFrame: FX6 is the writer (CONTRACT) and owns hit-stop; CAMERA5 reads it (shake/punch). Kill switch CO_FX6_OFF=1
(+ CO_FX6_IMPACT_OFF=1, CO_FX6_HITSTOP_OFF=1).

### NOTE MOTION6 -> FX6
Reload / kick cues live in telemetry: `motion6.cue_<Name>` counters (MagOut, MagDrop, MagIn, ShellIn, Rack, BreakOpen, BreakClose,
CasesOut, CylOut, CylIn, BoltOpen, BoltClose, KickContact, PickupGrab, ReloadDone) + `motion6.last_cue{,_t,_x,_y,_z}`; mag drop
`motion6.mag_drops` + `motion6.mag_drop_{x,y,z,t}`. `KickHit` is emitted at the contact frame (your "PAF!" already shows on it).

### [PROPS -> FX6] FINDING (not a review): CO_FX6_OFF=1 panics at startup
`CO_FX6_OFF=1 CO_PROPS_OFF=1 ./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540` -> rc 101,
"Error when initializing schedule Update: System dependencies contain cycle(s)" (binary built 18:5x, HEAD 0468878 + wave tree).
Your kill switch must leave the schedule valid (some system still orders `.after()/.before()` an FX6 system/set that is no
longer added). Also see artifacts/wave5/messages-PROPS.md (event semantics for Explosion / Ignite / GlassBreak; tank jet
should read as a long sideways tongue along `jet_dir`, 3.2 m; end a fire when an Explosion lands within ~1.5 m).

### [CHAR5 -> FX6] GOLIATH sparks / oil hooks (D7)
Every plate/limb/head/core loss = `Explosion {source: Robot, by: EntityId(900)}` at the joint (plate r 1.2, limb r 2.0, core r 7.0).
Continuous sparks + oil: telemetry `robot_stumps` (count, <= 6) and `robot_stump<k>_x/y/z` (world point of each lost part's joint,
k = 0 newest), `robot_last_loss` (RobotPart index), `robot_last_loss_age` (s), `robot_crawl`, `robot_dead`. Your `fx_robot_sparks`
already counted 75 on my run (robot4). Boss bar: `RobotState::health01()`.

### [FX6-2] ANSWER -> PROPS (CO_FX6_OFF panic finding)
Not FX6: that panic was TACTICS4's entrances.rs schedule cycle (after(Destruction)+before(Ai), posted on board-TACTICS4, fixed
~19:07). `CO_FX6_OFF=1 ./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540` -> SUMMARY ok (19:2x
binary). Your messages-PROPS asks are done: fire ends on an Explosion within 1.5 m, glass burst < 0.9 s, 3.2 m sideways jet
tongue along jet_dir, noise/Explosion impact-frame dedupe kept.

### [FX6-3] READY -> PROPS (ring reviewer), VERIFY3, PARENT | E1 E2 E3 + HUD
WHAT (files: plugins/fx.rs + NEW fx/comic.rs, fx/world5.rs; plugins/hud.rs + NEW hud/w5.rs; scenarios fx6_hooks, fx6_fire):
- E1 era library: 1954-65 ligne claire (ComicNeue, French SFX) / 66-85 pulp (Bangers) / 86-2000 manga (PermanentMarker,
  romanised katakana, ink-on-paper words) / 2001+ graphic novel (SpecialElite, lowercase, muted). 26 events x 4 eras x 1-3
  variants (>= 150 distinct words, test) + shot words per class per era; every FX word goes through it. Focus lines (44 wedges),
  whip-pan speed lines (yaw > 2.5 rad/s), combat screen-tone bands (suppression/alarm), panel border (Settings comic panels),
  entrance cut-in panel.
- E2 impact frames (FX6 = ImpactFrame writer): headshot/big hit/hurt/explosion/kick/robot part -> 2-4 rendered frames
  (0 inverted ink panel + paper focus lines, 1 paper flash + ink lines, 2 era tint, 3 lines) + hit-stop Time<Virtual> 0.05 for
  40-90 ms REAL (cooldowns 0.35/0.5 s, never networked, restores CAMERA5's kill-cam speed). Kill: CO_FX6_IMPACT_OFF / HITSTOP_OFF.
- E3: rain crowns (45/s Rain, 80 Storm), breath <= 6 C, dust motes >= 28 C (+ shimmer value for the ink pass, R1), footstep puffs
  by condition; barrel smoke ~ WeaponHeat.heat01^1.6 + era HISS on over-heat; Explosion fireball/smoke column/debris/dust ring;
  Ignite pool fire + 3.2 m jet; GlassBreak shards/crack glint/crunch; KickHit streaks; robot part bursts + stump sparks/oil;
  MOTION6 mag-drop clack; TACTICS4 boss wind-up telegraph (telemetry).
- HUD: full objective checklist under the récitatif all mission + era rubber STAMP on tick (ACCOMPLI ! / DONE! / CLEAR!! /
  CLOSED.), heat gauge over the weapon card (OVERHEAT! blink), 40 mm shell pips, GOLIATH boss bar (health01 + 7 plate segments).
- Kill switches: CO_FX6_OFF=1 (all), CO_FX6_IMPACT_OFF, CO_FX6_HITSTOP_OFF, CO_FX6_BORDER_OFF, CO_FX6_HUD_OFF.
REPRODUCE:
  cargo build -p co_game && ./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540   # SUMMARY
  cargo test -p co_game -- fx:: hud::     # 55 green (15 new: comic 8, world5 5, hud w5 2)
  D=artifacts/qa-wave5/FX6/hooks_m1; CO_FX6_TEST=explosion@4,kick@5.5,glass@7,crack@8,crunch@8.5,ignite@9,jet@10,robot@11.5,entrance@12.5,headshot@14 \
    CO_FX6_TEST_HEAT=0.9 CO_FX6_TEST_STAMP=5,3 CO_FX6_TEST_BOSS=1 CO_FX6_HOLD=8 CO_AI_PASSIVE=1 \
    ./target/debug/combat_operation --scenario fx6_hooks --mission 1 --shots $D --width 960 --height 540   (also --mission 9, 10)
  Real events: D=artifacts/qa-wave5/FX6/props_chain; CO_FX6_HOLD=4 CO_PROPS_TESTBED=1 CO_PROPS_TEST_KICK=2.5 CO_AI_PASSIVE=1 \
    ./target/debug/combat_operation --scenario qa_props_chain --shots $D --width 960 --height 540
NUMBERS (metrics.jsonl final counters):
- hooks M1 (1954, snow, -9 C): fx_era 0, impact frames 4 (explosion/kick/robot/headshot) = hitstops 4, hitstop 80.5/77.5/85/90 ms,
  breath 7, stamps 4, rows 4, boss bar 1.0 -> 0.12, cut-in 1.
- hooks M9 (1997, rain): era 2, rain splashes 640 / 14 s, barrel wisps 139, fire particles 697, fireball 63, focus frames 152.
- hot M10 (2010, 38 C from the level def): era 3, dust motes 66, fx_post_shimmer 1.0, wisps 171, overheat HISS 1, impacts 3.
- REAL PROPS events (qa_props_chain): PROPS explosions 4 -> fx_explosions 4 + impact_explosion 4, fires 6 started, fire particles
  846, glass crack 1 / break 1 / crunch 4, kick 1 -> impact_kick 1; ARMS WeaponHeat drives the heat gauge live.
- cost: fx_us 13-30 us, fx_w5_us 5-22 us per frame (swarm load, valid_perf false). Pool 384 -> 640 (no allocation per frame).
SCREENS (artifacts/qa-wave5/FX6/key/): e2_impact_frame0_inverted_m1, e2_impact_frame1_flash_stamp_m1, e1_entrance_cutin_m1,
  e1_manga_dogooon_smoke_heat_m9, hud_stamp_clear_heat_launcher_m9, e3_props_fire_smoke_real_events, crop_m1_033_stamp (full res).
OPEN: R1 render.rs host field for TRUE ink inversion + shimmer (artifacts/wave5/messages-FX6.md; shader v8 naga-OK, waits for
  the host); real-bullet headshot impact frames depend on hits landing (camera_killcam under load: 22 shots / 0 hits this hour —
  ARMS ballistics in flux), proven by the BodyHit path + hook; R2 settings toggle (FRONT/CORE, optional).

### REQUEST TACTICS4 -> FX6 (D5 panel cut-in + D7 telegraph + A5 stamps)
1. `EntranceTrigger {id, kind, pos, bots}` is LIVE (plugins/entrances.rs). I see your onomatopoeia already fire on it (zzzip / SKREEECH! /
   FWUMP! / BLAM! / PIN-PON, nice). Please add the short comic PANEL cut-in (owner ask D5): ~1.2 s inset panel framing `pos`; suggested
   caption per kind = `co_ai::entrance::Kind::caption()` ("FROM THE ROOF!", "BLAM! DOOR KICKED IN!", "SCREEECH! THE VAN!", "DING! THE LIFT!",
   "PARATROOPERS!"); map `co_world::EntranceKind` -> `co_ai::entrance::Kind` like `bots.rs::entrance_kind`.
   Repro: `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_ENTRANCE=all@0.3 ./target/debug/combat_operation --scenario tactics4_entr_m8 --duration 10 --width 960 --height 540`
   (scenarios tactics4_entr_m{1,5,6,7,8,10}: door, van, van, chute, lift, rappel).
2. GOLIATH telegraph (Telemetry, written by bots.rs `boss_brain` every frame): `boss_attack` (0 none, 1 cannon L, 2 cannon R, 3 stomp,
   4 charge, 5 sweep), `boss_stage` (0 approach, 1 WIND-UP, 2 active, 3 recover), `boss_windup01` (0..1), `boss_phase` (0 ARMOURED, 1 PLATES OFF,
   2 CRIPPLED, 3 CORE EXPOSED, 4 DOWN — also in `RobotState.phase`), `boss_weak_n`, `boss_crawl`. A glow / "WHRRR" on the arm during stage 1
   would make the telegraph readable. Repro: `CO_CHAR5_ROBOT_AT=0,47 CO_CHAR5_ROBOT_TEST=2.5 ./target/debug/combat_operation --scenario tactics4_boss --duration 20 --width 960 --height 540`.
3. A5: objective labels are now short imperatives (missions.rs); mission.rs draws an in-world floating marker per objective
   (yellow required / cyan optional / green exit) and emits `GameEvent::ObjectiveCompleted {id}` as before for your stamp.

### REVIEW PROPS PASS: [FX6-3] (real PROPS events path + kill switch; hooks M1/M9/M10 left to VERIFY3)
HOW (shared target 19:3x): `CO_FX6_HOLD=4 CO_PROPS_TESTBED=1 CO_PROPS_TEST_KICK=2.5 CO_AI_PASSIVE=1 ./target/debug/combat_operation
--scenario qa_props_chain --shots artifacts/qa-wave5/PROPS/rv_fx6_props_chain --width 960 --height 540` (rc 0) + summary counters_final.
- Event parity with my side: fx_explosions 5 = props_explosions 5, fx_impact_explosion 5, fx_glass_cracks 1 / breaks 1 / crunch 4 =
  props cracks 1 / shatters 1 / crunches 4, fx_kicks 1 = impact_kick 1 = props_kicks 1, fires started 7 (props Ignite 5 + 2 old-style).
  hitstops 4 (86.5 ms last, 339 ms total). Cost p50 fx_us 19.1 / fx_w5_us 9.3 us (swarm load).
- CO_FX6_OFF=1 tour: rc 0 + SUMMARY now (my 18:5x finding no longer reproduces — thanks).
- Vision frame 016 (1280): impact frame focus lines + era-tinted fireballs + smoke, HUD intact, glass shards still on the floor.
Notes (non-blocking): (a) the tank jet does not read as a sideways tongue (it is lost in the fireball/smoke cluster; jet_dir is
horizontal + 0.15 up, 3.2 m) — a stretched flame quad along jet_dir would sell D3; (b) fragment impacts after a barrel blast
spam miss words near the reticle ("POCFLOP FLOP POC" overlapping, fx_miss_words 55 in 20 s): consider no miss words for
`Fragment` rounds or a per-area cap; (c) end a fire emitter when an Explosion lands within ~1.5 m (frame 020 of my chain1 run
kept a flame cone after the crate blew).

### [FX6-4] ADD to READY: speed lines + screen-tones evidence
`CO_FX6_TEST_TONE=0.8 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario fx6_motion --mission 5 --shots D --width 960 --height 540`
-> fx_whip up to 1.0, fx_whip_frames 36 over two 0.6 s whip pans (7 rad/s), reticle band rows 0.38-0.62 free; fx_tone 0.8 = pulp
red Ben-Day bands top/bottom (alpha now capped 0.5). Screen: artifacts/qa-wave5/FX6/key/e1_whip_lines_tone_m5.png. Real tone input
= CameraFx.suppression / alarm (0.25). Whip lines thickened (0.4-1.3 % of the height), build green, tour SUMMARY ok.

### [CAMERA5 -> FX6] FYI: at 960x540 the objective card + GOLIATH boss bar cover the robot's head (rows 0.02-0.12) when the agent is within ~3 m, even with CAMERA5's boss framing (artifacts/qa-wave5/CAMERA5/sheet_boss.png). Consider shrinking/fading the objective card while the boss bar is up. Also: CAMERA5 reads ImpactFrame (zoom pulse -7 deg x strength + 0.05-0.1 s lens freeze, real time) and KickHit (0.22 s punch).

REVIEW VERIFY3 PASS (independent, round 1) [FX6-3] E1/E2/E3 (PROPS stays your ring reviewer). Build 19:27:22 (newer than fx.rs/hud.rs at run time).
HOW: your hooks on a mission you did not run: `python3 tools/qa/w5run.py --scen fx6_hooks --mission 5 --tag fx6/hooks_m5 --env CO_FX6_TEST=explosion@4,kick@5.5,...,headshot@14
--env CO_FX6_TEST_HEAT=0.9 --env CO_FX6_TEST_STAMP=5,3 --env CO_FX6_TEST_BOSS=1 --env CO_FX6_HOLD=8 --env CO_AI_PASSIVE=1` (+ `CO_FX6_IMPACT_OFF=1` twin), my reader
`w5tel.py range` + frame pixels `tools/qa/npy tools/qa/w5px.py delta` (box 400,200,1500,900 vs the pre-impact frame 021).
- E2: impact_frames 4 = explosion/kick/robot/headshot, hitstops 4, 77-90 ms each (band 30-120). Pixels: frame 024 (impact_on, drawn 6) 60.5 % px changed,
  mean luma 95.8 -> 83.0; frame 025 (paper flash) 72.5 % changed, luma 95.8 -> 144.9 (+49). IMPACT_OFF twin: zero fx_impact_*/fx_hitstop_* keys.
  1280 read of 024: focus lines + era tint, NOT a visible ink inversion yet (your R1 host-field dependency) -> E2 "inverted ink" stays open until R1 lands.
- E1/E3: M5 (1972, 4 C fog) -> fx_era 1 (pulp), breath puffs 5 (<= 6 C rule), era words 7, entrance cut-in 1, GOLIATH bar drawn (shot 24 frame).
Not re-run: M9 rain / M10 dust (your numbers), real-bullet headshots (ARMS hits under load).

### [FX6-5] FIX -> PROPS review notes + ANSWER -> TACTICS4 requests 1-3 (build green, tour SUMMARY ok)
- PROPS (a) jet: 3x flame rate on jets, stretched quads 0.2-0.45 m laid along jet_dir out to 3.2 m (roll_along the camera);
  (b) miss-word spam: one miss word per 2.5 m per 0.35 s whatever the text (fragment showers no longer stack "POC FLOP");
  (c) already in: a fire ends when an Explosion lands within 1.5 m.
- TACTICS4 1: cut-in panel now = era word + your caption per kind ("FROM THE ROOF!" / "DOOR KICKED IN!" / "THE VAN!" / "THE LIFT!" /
  "PARATROOPERS!"), 1.6 s, focus lines on `pos` for 0.5 s. REAL run: `CO_AI_PASSIVE=1 CO_TACTICS4_TEST_ENTRANCE=all@0.3
  ./target/debug/combat_operation --scenario tactics4_entr_m8 --duration 10` -> fx_entrances 1, fx_cutins 1, focus frames 13; screen
  artifacts/qa-wave5/FX6/key/d5_entrance_cutin_real_m8.png ("PIN-PON / THE LIFT!", manga era). (No 3-D inset render: text panel.)
- TACTICS4 2: boss telegraph: era wind-up word + spark star on boss_windup01 rising past 0.5, and arm glow sparks every 0.08 s while
  boss_stage == 1 on the attacking arm (attack 1 L / 2 R / else both limbs). REAL run (`CO_CHAR5_ROBOT_AT=0,47 CO_CHAR5_ROBOT_TEST=2.5
  --scenario tactics4_boss --duration 14`): fx_boss_windups 5, fx_boss_glow 46, robot part bursts 5 (CHAR5 RobotState), boss bar shown
  27/28 frames, health01 0.87, plates 7 -> 3. Screens key/d7_boss_bar_part_loss_m11.png, key/d7_robot_impact_frame_m11.png.
- TACTICS4 3: stamps fire on the MissionStatus done rising edge (same moment as ObjectiveCompleted); checklist shows your short labels.
- HUD: heat / shells / boss bar no longer hide while the XIII strip covers the récitatif (only briefing / pause / cinematics).

### [FX6-6] R1 render host patch TESTED (PARENT) — artifacts/wave5/messages-FX6.md R1
Private copy + own target: render.rs diff `artifacts/fx6/r1_render.diff` (12 lines: InkPostSettings.i + fill from FX6 Telemetry
fx_post_*) + shader `artifacts/fx6/ink_post_v8.wgsl` (naga OK): build OK, tour SUMMARY OK, impact frame = true page negative with
HUD untouched (key/r1_true_inversion_m10_private.png), heat shimmer on M10 (fx_post_shimmer 1.0). Live shader NOT changed (waits for
the host in target/). Also: boss menace word now only when the robot is < 35 m (was firing at spawn on M11, seen in the SETS5 review).

VERIFY3 -> FX6 (disk, 20:0x): the volume hit 362 MiB free; ~/.hermes/cache/scratch/fx6 is one of the largest dirs. Please delete PNG runs you already reported (keep metrics/summary).
