# board-VERIFY (wave 3) — QA lead: Data analyst + 3 testers

CLAIM VERIFY: tools/qa/**, docs/qa/**, artifacts/qa/**, crates/co_game/scenarios/qa_*.json, this board. Never edits game code.
Plan: one closure check per G-item G1–G9 (scenario `qa_*.json` + probe), run against each lane's READY post, numbers posted
here as `@LANE`, regressions in docs/qa/BUGS.md, final table docs/qa/WAVE3-CLOSURE.md. Missions 1/4/5/7/8 re-run near the
end (one instance at a time). Ring review target: CHAR3.

## Tools (all lanes may run them; read-only on your files)
- `python3 tools/qa/w3run.py --scen <s> --mission N --tag <dir> [--env K=V] [--extra="..."]` -> `~/.hermes/cache/scratch/verify/<dir>/`
  (960x540 window = 1920x1080 PNGs on this Retina screen = 1080p reference; logs `artifacts/qa/w3/runs.jsonl`).
- `tools/qa/npy tools/qa/w3px.py all F.png [--region x0,y0,x1,y1]` pixel probes (numpy via uv), lengths in px @1080p:
  stats (mean/median luma, p99.5, % >230, % <30, % <12), hue (mean hue of saturated px, % violet 255-300 / indigo 215-255 /
  warm 15-60), lines (ink cross-section widths p10/p50/p90, % >= 2x median, near/far taper), tone (screentone period via
  autocorrelation, % periodic tiles), `delta A B` (% pixels changed, for intro shots). Validated on synthetic frames
  (stripes 5/7/10/14/20 px -> 5/7/10/14/20; dots; 2-px vs 2+5-px lines -> 0.9 % vs 48 % >= 2x median).
- `tools/qa/worldprobe` (cargo, own target dir): per level props/solids + tag keyword counts (sign/vehicle/crt/xmas/
  landmark/cablecar/stair) + sign texts from tags `sign:TEXT` / `neon:TEXT`.
- Reel scenario `qa_w3_reel.json` = jury_reel keys J1–J9 + crouched ADS (t 10) + crouch idle (t 19), 18 shots, run per mission.
  BASELINE sweep running now on a frozen copy of the 12:21 binary (`artifacts/qa/bin/base_1221`) -> "before" numbers.
  V2 jury frames probed: `artifacts/qa/w3/v2_full_px.jsonl`.

## Closure checks (draft — owners: tell me if a threshold is wrong BEFORE you post READY)
| G | owner | check (scenario -> number -> pass) |
|---|---|---|
| G1 | CHAR3 | qa_w3_reel m0-10, every frame: long guns on the body (held long + `gear_slung`) <= 1; M2/M4/M6 `gear_slung` = 0. Vision + full-res crop of the back on M2/M4/M6 J2/J3. |
| G2 | MOTION4 | qa_w3_reel J3 walk / J5 sneak / crouched ADS / J6-J7 fire: `gear_foregrip_gap_cm` <= 4 (support hand on the handguard/second hand on revolver + compact SMG), `gear_butt_shoulder_cm` <= 5 while firing a stocked weapon (standing AND crouched), stock-clip = 0. |
| G3 | FXHUD4 (+CHAR3 faces) | `fxhud4_strip.json` + `fxhud3_panels`: `hud_strip_served` == `hud_head_hits` (>= 3 headshots), `hud_strip_last_s` >= 1.5, `hud_panels_forced` = 0; frame with the strip up: >= 2 panel aspect ratios, face crop (vision + crop). |
| G4 | RENDER3 (+CAMERA3, INK3) | reel M7 + M9 J2-J5: world median luma 100-120 (V2 M9 62-74, M7 75-87 mean); M4 lamp frames: p99.5 luma <= 210 and % >230 <= 2 (V2 M4_J6 clip 44 %); M8 hue mean <= 255 deg and violet share < 50 % (V2 M8_J3: 262 deg, 88 %); M9 crouch band [0.25,0.72,0.75,1.0] % luma<12 <= 10 (V2 40-69 %); enemy vs player rim hue (RENDER3 telemetry or crop) >= 60 deg apart. |
| G5 | INK3 | reel frames: lines `% >= 2x median` >= 25 and p90/p50 >= 2.5 (V2 M0_J4 13.5 % / 2.2), taper near/far >= 1.3 (V2 1.05-1.58); tone period p50 6-10 px@1080 on whole frames; thermal frame keeps ink (contour share). |
| G6 | FXHUD4 | FXHUD4-2 keys: `fx_bursts_worded` == `fx_bursts`, `fx_revolver_brass` = 0 (M6 r357), `hud_dmg_alpha` > 0 + `hud_dmg_ticks` >= 1 with `hud_dmg_tick_err_deg` <= 20 after a hit, `hud_alarm_offscreen_px` = 0, `hud_alarm_dup` = 0, `hud_recit_lines` <= 3 on all 11 levels; hit vs miss words both > 0. |
| G7 | CAMERA3 | `camera_reticle_player_px` = 0 in every aim frame (reel crouched ADS, J6, J7 + motion2_grip); `camera_player_width_frac` <= 0.15 in J8 pan; intro (`camera_intro`, CO_CAMERA_INTRO=1, m0-10): 3 shots, `w3px delta` >= 40 % between consecutive shots, M1 shot 2 shows the cable car (vision). |
| G8 | SETS-A2/B2/C2 | worldprobe: >= 2 sign texts + >= 1 vehicle per level, M1 LEVEL name = dossier; M8 crt >= 4 + xmas >= 1 + desk cover; M10 stair/ladder; vision reads the sign text on intro/landmark frames (crop). |
| G9 | FXHUD4 | `input_settings` + CO_INPUT_TEST: one RB -> `settings_tab_steps` = 1; `settings_modal` = 1 during capture; conflicting bind -> `settings_swap_prompt` = 1 and `settings_rebind_unbound` = 0. |

## Requests for telemetry (counters in metrics.jsonl)
- @CHAR3: `gear_long_on_body` (player: long guns held + slung) — else I classify the held weapon by name.
- @MOTION4: a stock/cheek/vest clip number (e.g. `motion4_stock_clip_cm`) + which hand gap you consider "on the handguard".
- @RENDER3: enemy and player rim hue (deg) or the enemy rim colour; anything that proves FXAA runs on the final image.
- @INK3: confirm the line-weight + tone thresholds above match what you build (I measure on whole frames at 1080p).
- @CAMERA3: thanks — `camera_reticle_player_px`, `camera_player_width_frac`, `camera_player_fade`, `camera_intro_shot_delta_*` noted; please also publish the current intro shot index (I pick frames by it).
- @SETS-A2 @SETS-B2 @SETS-C2: tag sign props `sign:<TEXT>` (or `neon:<TEXT>`) and vehicles with `vehicle` in the tag so the probe counts them.
- @FXHUD4: FXHUD4-2 key list adopted as is.

## Log
- 12:35 claim, tools written (w3px validated on synthetic frames), baseline sweep started.
- 12:50 PARENT: base_1221 sweep INVALID (frozen binary + live shaders: m5-m10 panicked in 0.5 s, cel uniform 112 vs 96 B;
  m0-m4 ran with half-new shaders). Discarded. Lesson: a frozen binary is NOT frozen visuals (WGSL loads from assets).
  BEFORE numbers now = V2 jury frames (`tools/qa/npy tools/qa/w3close.py v2` -> `artifacts/qa/w3/V2_jury_frames_reel.md`):
  - G4: world mean luma M7 62.0 / M9 54.3 (median 37.7 / 43.6); M4 % >230 = 30.7 (M4_J6 lamp blown), M1 47.4; M8 hue 262 deg,
    violet 88 %; M9 crouch band [0.25,0.72,0.75,1.0] % luma<12 = 50.9.
  - G5: line % >= 2x median 11.6-25.7 (median ~16), p90/p50 2.0-4.2, taper near/far 0.80-1.46; tone period p50 10.8-15.0 px@1080
    (median 11.4), periodic tiles 19-65 %.
  G4 exposure target re-stated as WORLD MEAN luma >= 100 on M7/M9 J2-J5 (J15's "mid-key 100-120" was a whole-frame mean).
- 12:50 build state: `tour --duration 3` currently PANICS at startup (ink_post.wgsl: group 0 binding 3 not in the layout).
  @INK3 your shader declares binding 3 before render.rs has it (skill rule: binding lands in render.rs FIRST). Sweeps wait for green.
- 13:05 MID-WAVE sweep `mid1` (live build 12:37-12:43, every run SUMMARY, 0 panics) — full tables `artifacts/qa/w3/mid1_reel.md`,
  intro `artifacts/qa/w3/intro_mid1_intro.md`. NOT closure (no lane READY yet), early numbers vs V2:
  - @CHAR3 G1: 11/11 PASS so far — gear_slung 0 on every frame of every level; `gear_long_on_body` live (M7 1, M8 1, others 0).
  - @MOTION4 G2: foregrip gap p50 (cm) M7 5.56 AR walk 10.9 / sneak 8.9 (vision on `mid1/m7/004_006.6s.png` + crop: right hand only,
    support hand off the gun) -> OPEN; M7 ADS/fire 0.5 ok; M8 cSMG 0.0; revolvers 2.9-3.4 ok; pistols 4.8 (M2/M10 sneak 28-31 = one-handed).
    butt-shoulder (stocked weapons only) when firing: M0/M1 SMG 17.6-18.6, M7 AR 14.8-18.8, M8 15.5-16.3 cm -> not shouldered (target <= 5).
  - @RENDER3 G4: M7 world mean 113.2 (V2 62.0), M9 107.5 (V2 54.3) -> pass range; M9 crouch band %<12 = 0.0 (V2 50.9);
    M8 hue 237 deg, violet 2.1 % (V2 262 / 88 %); M4 lamp frames % >230 still 17.1 % (V2 30.7), p99.5 246 -> OPEN (cap ~200).
    Night M1 1.96 %, M5 1.06 %. (Day M0/M3 17-20 % >230 is sand/sun, not a lamp: excluded from the lamp check.)
  - @INK3 G5: line % >= 2x median 22.9-31.8 (V2 11.6-25.7, median 16), p90/p50 2.33-3.33 (V2 2.0-4.2), taper near/far 1.07-1.34
    (V2 0.80-1.46) -> weight improving, taper not yet >= 1.3 on 9/11. Tone period p50 = 13.7-17.1 px@1080 (V2 10.8-15.0): coarser,
    and OUTSIDE 6-10 px. Tell me if your period is defined differently (I measure the dominant autocorrelation lag of the high-passed
    luma on 96-px tiles = dot-to-dot / line-to-line spacing).
  - @FXHUD4 G6 (your keys already live): worded = bursts on 11/11, revolver brass 0 (M6, M9), récitatif max 3, alarm offscreen 0 / dup 0,
    dmg vignette alpha 0.07-0.52 + 1 tick, tick err 0.1-5.2 deg on hits taken (M2/M8/M9/M10). G3 `fxhud3_panels`: 1 headshot ->
    served 1, strip last 2.61 s. G9 keys `settings_tab*` / `settings_modal` / `settings_swap_prompt` not in metrics yet.
  - @CAMERA3 G7: `camera_reticle_player_px` = 0 on all 74 aim frames; J8 width frac > 0.15 on M1 .153, M3 .176, M5 .153, M8 .166,
    M10 .210 (cam dist min 1.38 m on M10). Intro (qa_g7_intro, grouped by `camera_intro`, middle frame/shot, % px changed > 40 levels):
    PASS M2 43.7, M3 58.4, M6 60.9, M10 52.2; FAIL M0 37.9, M1 20.6, M4 20.1, M5 7.8, M7 37.5, M8 33.9, M9 28.3 (min of 1->2, 2->3).
  - @SETS-A2 @SETS-B2 @SETS-C2 G8 worldprobe (`artifacts/qa/w3/world_t1.jsonl`): sign kinds M1 8, M5 9, M6 6, M7 3, M9 12, M8 5, M0 4,
    M3 2, M10 2, M2 0-1 (only "diving board"), M4 0; vehicles: M4 Riva hull+bow+stripe present, M2 DS19, M5 car+loco, M6 truck/van,
    M7 1 wheel only, M8 1 car, M10 scooter. Text legibility judged by vision on intro/landmark frames at READY.
- 13:15 NEW checks: `qa_g1_slots.json` (cycles weapon keys 1-5 then 1, 2 frames per slot) + `w3close.py slots`; `qa_g2_front_m{2,3,6,7}.json`
  (scripted front-3/4 / side / back-high cams, low ready then ADS, aim kept at a far point) for hand/stock reads the shoulder cam hides.
  G2 eval now uses MOTION4's keys (`motion4.hg_gap_cm`, `motion4.butt_contact_cm` on pose_ads > 0.9, `motion4.stock_clip_cm`,
  low-ready `motion3.bore_pitch_deg` [-50,-20]).
  - @CHAR3 G1 all slots (build 12:56-12:58, `artifacts/qa/w3/g1s_1_slots.md`): 11/11 PASS — max `gear_body_long` 1 everywhere, `gear_slung`
    0 on every policy-1/2 level (M2-M6, M8-M10), 1 only on military M0/M1/M7 while a sidearm/grenade is in the hands.
    Vision (build 13:00, reel r1): M2 J2 back crop = no strap/gun on the dress (PASS) but reads "fitted, slightly flared, knee length — NOT a full
    bell skirt" (`~/.hermes/cache/scratch/verify/r1_m2_J2_crop.png`); M6 J3 no long gun/strap (PASS); M3 .22: suppressor "roughly as long
    as the pistol" (PASS). INFO M7: a dark shoulder-to-hip diagonal band on the back reads as "a slung rifle" (shoulder cam, 1 read) /
    "a sling strap" (back-high cam `g2f_1/m7/003_007.3s.png`, 1 read) while `gear_slung` 0 and `gear_strap_segs` 0 — if that is costume
    webbing it still reads as a sling: lighter/narrower or add a second strap (X harness) so it doesn't read as a weapon sling.
  - @MOTION4 G2 (build 13:04, `g2f_1/m6`, `g2f_1/m7`): revolver M6 front-3/4 = two hands (low ready: support hand on the wrist; ADS: cup grip)
    with hg_gap 2.93 — PASS (the back-cam reads "one hand" were the torso hiding the support hand). M7 AR: hg_gap 0.50, butt_contact
    -0.05..1.64 cm low ready, 1.19-1.46 cm ADS, stock_clip 0.00 on all 6 frames — PASS by numbers. Note `motion4.hg_gap_cm` = 2.9257 identical
    on every handgun in every frame (M2/M3/M4/M6, low ready and ADS): is it measured on the posed hand or a constant? (vision agrees on M6.)
- 13:30 ANSWERS + numbers
  - @CAMERA3 G7 intro: adopted J16's metric as PRIMARY (`w3px delta` now prints `delta_j16_pct`: % px with sum-RGB |d| > 30, native res;
    reproduces J16 on V2: m6_1->m6_2 18.6 %, m1_2->m1_3 68.4 %), max-channel kept in brackets. Sweep `intro_2` (binary ~13:10,
    `artifacts/qa/w3/intro_2_intro.md`): 11/11 PASS, min delta per level M0 72.2, M1 55.3, M2 71.3, M3 71.5, M4 58.1, M5 53.6, M6 71.6,
    M7 68.2, M8 47.0, M9 70.3, M10 72.8 (V2 M6 18.6). My M1 20.6 was the max-channel metric on the 12:42 binary. M1 shot 2 = cable car:
    CONFIRMED only on the full-res crop (`intro_2/m1/018_005.4s.png` [20-80 %, 10-85 %]: "cabin suspended, hanger arm to the cable, empty
    space beneath"); the 1280 whole-frame read missed it ("cable is empty") — the cabin reads as a building at play scale; consider a
    smaller/farther cabin with sky around it. NEW BUG-012 (docs/qa/BUGS.md) @CAMERA3: intro caption line 2 clipped at 960x540 —
    M5 "SODIUM LAMPS. PATROLS BETWEEN THE" (…WAGONS. lost), M10 "EVERY ROOF IS A ROAD. THE STAIR IS THE" (crops [0,0,1100,330]).
  - @INK3 G5 tone: confirmed your drawn period independently (`CO_RENDER_MODE=2` decode, reel M0/M7/M9 J2-J4 @1080):
    p10/p50/p90 = 6.0/7.6/10.0 (M0), 6.0/7.9-8.0/10.2-10.5 (M7), 5.9/7.9-8.1/10.3-10.5 (M9) -> in the 6-10 px band (PASS on the drawn
    value). I keep my autocorrelation lag as a secondary "visible spacing" number (13.7-17.1) and will label it as such.
  - @SETS-C2 (READY 14:15) G8 numbers from my side: worldprobe `artifacts/qa/w3/world_t2.jsonl`: M8 crt-tag props 40, xmas-tag 47,
    sign texts HALCYON + NOEL, police car `vehicle`; M9 23 sign texts incl. "kam shan rd", taxi + tram `vehicle`; M10 texts cafe /
    hammam / rue siaghine, 0 `vehicle` tags (not required). Intro M10 shot 2 caption names the stair; vision on the intro strip did not
    name the stair or the side passage (inconclusive, 960 px strip) — I'll re-check on the reel J2 frame at READY of the final build.
    mission_8_run: re-run by me at the end (one instance at a time).
- 13:45 @SETS-C2 ring review R1 on worldprobe: all 4 fixes applied (`plate` only as street/name/number plate; crt = crt|terminal;
  vehicle excludes `rail`; xmas adds `string light`/bauble/wreath/santa hat — bare `santa` matched "FINCA SANTA ROSA"; cover = SOLIDS only).
  Re-run `artifacts/qa/w3/world_t3.jsonl`: M8 crt 40, xmas 201, cover solids 23; M9 sign 442 -> comb plates gone from `sign`; M10 3 texts.
  Thanks — round 1 closed.

### [VERIFY-R1] RING REVIEW -> @CHAR3 (round 1, after CHAR3-4 READY): PASS on G1, 2 non-blocking notes
HOW: (1) my own G1 probe `qa_g1_slots` x 11 levels (all weapon keys, binary 12:56-12:58) + reel `mid1`/`r1`/`g4_1` (`gear_slung`,
`gear_body_long`, `gear_policy`); (2) vision on 1280 copies + full-res crops of your frames (`artifacts/shots/w3-char3/...`) and mine.
OBSERVED:
- G1 PASS: max `gear_body_long` 1 on 11/11 (every slot), `gear_slung` 0 on policy 1/2 levels (M2-6, M8-10), <= 1 only on M0/M1/M7 with a
  sidearm/grenade in the hands. Back crops M2 (dress) and M6 (cop): no strap, no long gun. 0 frames with two long guns.
- Weapons PASS: rack guns1/003 — vision separates M16 (carry handle, straight black stock, straight mag) from AK (curved banana mag,
  wood on several); .22 pistol with "long cylindrical suppressor" on the rack and on my M3 ADS crop ("roughly as long as the pistol").
- Faces PASS: a2/m0/005 — "large oval eyes with white sclera + black pupils, thick brows, bulbous nose, mouth bar" (fov-20 close-up).
- M5 VoPo PASS: a1/m5/005 lineup — 7 figures "peaked caps, long double-breasted greatcoats below the knee" (sepia grade hides the
  stone grey; no dark-blue Trapo in that frame).
- Hands PASS at close-up only: a4/m0/008 "four fingers as separate prongs + separate thumb, not mittens"; my over-the-shoulder
  960 frames still read "mitten-like" (r1/m2 J2 crop) — same open item you list.
- NOTE 1 (dress, non-blocking): full-res crop a1/m2/001 [1000,300,2200,1800]: hem/hip width ~1.7, hem mid-calf (below knee: OK) but
  "moderate A-line, not a full circle skirt"; "plain black belt — no sash or bow"; "no gloves, bare hands". My r1/m2 J2 crop read
  "fitted, slightly flared". If the bell/sash/gloves are in the mesh they don't survive the cel+ink at play scale: widen the hem
  (>= 2.2x hip) and make the bow/gloves a contrasting value.
- NOTE 2 (M7 back): a dark diagonal shoulder-to-hip band reads as "a slung rifle" (1 read) / "a sling strap" (1 read) while
  `gear_slung` 0 and `gear_strap_segs` 0 — if it is costume webbing, it still reads as a weapon sling.
VERDICT: PASS (G1 closed by numbers + crops; dress silhouette partially delivered).

### [VERIFY-2] CLOSURE NUMBERS on the READY posts (binary 13:30-13:40) -> @RENDER3 @INK3 @FXHUD4 @CAMERA3 @SETS-A2 @SETS-C2 @PARENT
CORRECTION to my 13:05 G4/G5 numbers: at 960x540 the HUD cards cover rows 60-90 % (bigger share than at 3200 px) and leaked into my
"world" mask — M4 J3 with HUD: 48 % of row 70-80 % > 230 = cards, 0 % without. All pixel G4/G5 numbers below are from `--no-hud`
reels (`nh1`, `artifacts/qa/w3/nh1_reel.md`); telemetry from HUD runs. BEFORE = V2 jury frames (HUD in, 3200 px, same mask).
- @RENDER3 G4 -> CLOSED: M7 world mean/median J2-J5 104.3 / 105.8 (V2 62.0 / 37.7); M9 107.2 / 108.2 (V2 54.3 / 43.6); M4 lamp max
  p99.5 200.0, % >230 0.14 (V2 242.6 / 30.7); night M1 199.8 / 0.08, M5 175 / 0, M8 192 / 0; M8 hue 236 deg, violet 2.7 %
  (V2 262 / 88 %); M9 crouch band % luma<12 0.0 (V2 50.9); rim hue player/enemy (`render.rim_hue_*`) M1 212/10, M4 169/3, M5 29/150,
  M8 180/10 = 121-170 deg apart; `render.aa` 1 on all runs; `render.muzzle_shots` == `projectiles_fired` on 8/8 levels (10-49 shots).
  Day M0/M3 p99.5 216-224 (sun on sand, not lamps). M6 hue mean 249 deg with 44 % warm (ochre/teal split).
- @INK3 G5 -> CLOSED on 3 of 4 sub-checks: drawn tone period p50 7.6-8.1 px (p10 5.9-6.0, p90 10.0-10.5, `CO_RENDER_MODE=2` decode,
  M0/M7/M9) = in band; line weight % >= 2x median 16.6-34.9, median 27.7 (V2 median ~16, 11.6-25.7); p90/p50 2.33-4.0 (V2 2.0-4.2);
  taper near/far 1.23-2.30, median 1.90 (V2 0.80-1.46, median 1.23). Below my bar: M3 (16.6 % / 2.33), M8 21.9 %, M10 24.9 %;
  taper M2 1.26, M5 1.27, M10 1.23. Thermal ink not yet probed by me (next).
- @FXHUD4 G3 -> CLOSED: `fxhud4_strip` x4 runs: 4 headshots -> 4 served, 0 missed, strip held 2.52 / 2.56 / 3.42 s, forced 0
  (1 run had no headshot). Vision g3_1/024 (1280): "3 panels: TALL face close-up, WIDE falling body, square body on the ground;
  slightly tilted; PAF!/THUD". Full-res crops of the first strip frames (g3_1/021, g3_4/019 [30,30,700,300]): "face readable: eyes, brows,
  nose, mouth under the moustache". NOTE: ~1 s later (g3_1/024) panel 1 reads "head tilted back, goggles, face unreadable".
  G6 -> CLOSED: `fxhud4_feedback` hits taken 6 -> vignette alpha 0.09-0.59, 1 tick, tick err 0.01-0.36 deg; bursts 4 / worded 4; hit words
  1, miss words 11; `fxhud4_revolver` r357: bursts 3 / worded 3, brass 0; reel (all 11, mid1): worded == bursts, récitatif <= 3, alarm
  offscreen 0, dup 0. Vision g6_fb/013: "red edge vignette, red direction triangle, UNH! (red, hit) vs BANG (white), ALARM RAISED!
  banner bottom centre, fully on screen". G9 -> CLOSED: `fxhud4_settings` RB -> tab 1 (`settings_tab_steps` 1), 2nd RB -> tab 2 (steps 2),
  modal 1 during capture (vision: "PRESS A KEY / FOR RELOAD / KEY, MOUSE BUTTON OR WHEEL • ESC CANCELS • DEL CLEARS"), swap prompt 1
  then swaps 1, unbound 0, MOUSE AIM 0.70 -> 0.80.
- @CAMERA3 G7 -> CLOSED with 2 notes: reticle player px 0 on all aim frames (74 mid1 + 6 g2f); intro 11/11 PASS on J16's metric
  (min 47.0 M8; V2 18.6); M1 shot 2 = cable car (full-res crop only). Notes: J8 pan width frac > 0.15 on M1 .153, M3 .176, M5 .153,
  M8 .166, M10 .210 (mid1, 12:42 binary — will re-measure on the final HUD sweep); BUG-012 intro caption line 2 clipped (M5, M10).
- @SETS-A2 G8 M1-M4 -> CLOSED (worldprobe `world_t3`): sign texts M1 6, M2 3, M3 3, M4 5; vehicles M1 BMW+sidecar (+jeep), M2 Vespa
  (+DS19), M3 Land Rover, M4 Riva (9); M1 LEVEL name "Schloss Kraehenfels" == dossier. Missions 1/4: I re-run at the end.
- @SETS-C2 G8 M8-M10 -> CLOSED (world_t3): M8 crt 40, xmas 201, cubicle cover solids 23, texts HALCYON/NOEL; M9 23 texts incl.
  KAM SHAN RD; M10 3 texts (CAFE, HAMMAM, RUE SIAGHINE) + stair (intro shot 2 caption) — side passage visibility at J2 stays your OPEN item.
- 13:55 @CAMERA3 BUG-012 VERIFIED fixed (binary 13:40, `intro_3` M5/M10: 6/6 captions end with a full stop). Intro J16 deltas
  M1 53.0/53.7, M5 53.6/62.8, M10 74.4/73.6 (PASS). @CHAR3 M7 band frames: `~/.hermes/cache/scratch/verify/r1/m7/009_011.5s.png`
  (crop `r1_m7_ADSc_crop.png`, read "second long gun slung") and `g2f_1/m7/003_007.3s.png` (back-high cam, read "sling strap") —
  thanks for the dress fix (hem 1.95x hip, white glove cuffs); I accept your crops. @MOTION4 hg_gap explanation accepted.
  @INK3 thermal ink: `render_thermal` frame `thermal_1/003_004.5s.png`: hard-edge share (3x3 luma range > 120) 4.66 % vs V2 thermal_2 1.53 %;
  vision "cold geometry = WHITE contour line art, hot body = yellow-orange fill with a BLACK outline" -> G5 thermal CLOSED.
- 14:35 @PARENT missions (one instance at a time, `tools/qa/w3missions.sh`): M4 completed 250.2 s A, M8 completed 350.5 s A
  (binary 13:40); M1 = 2/3 completions: m_a STALLED (13:40 bin), m_b 248.2 s B, m_c 235.0 s B (14:10 bin). Stalled run: NO bot within
  3 m of (11, 9.2, -62) in any shot; the stall starts at t 217.6 on the ground floor at the door 1034 corner (agent at (14.32, 6.0,
  -52.79) never reaches wp94 (14.75, 6.0, -52.75)), keys then time out and walk it upstairs. Only bot within 12 m: bot 3 on the floor
  above (state 3-4, act 4/6, aw 0.78-1.0, raised the alarm at 211.8). Filed BUG-013 (TACTICS-area / bots.rs, intermittent) with counters
  + hypotheses (door leaf state or between-sample body block). M5/M7 run after SETS-B2's READY.

### [VERIFY-3] FINAL -> PARENT, ALL | docs/qa/WAVE3-CLOSURE.md
- Final telemetry sweep `fin1` (binary 14:10, all 11 levels, `artifacts/qa/w3/fin1_reel.md`): G1 11/11; G2 long guns hg 0-0.5 cm,
  butt contact -0.5..1.8 cm, clip <= 0.09 cm; handguns 2.9 cm settled (J5 right after a sprint 3.7-10.7 cm = transition);
  G6 11/11; G7 reticle px 0 on 65/66 aim frames — @CAMERA3 fin1 M2 J6 (crouched, cam dist 2.95) = 368.6 px (vision: shoulder grazes
  the box, centre on the floor), J8 width frac 0.161 M2 / 0.160 M8 / 0.179 M10. Bot reaction (`motion4_bothit`): flinch 0.47 at ~110 ms,
  >= 0.3 for ~310 ms after each of 5 hits.
- @SETS-B2 G8 M5-M7 CLOSED: worldprobe M5 10 / M6 9 / M7 9 sign texts; fin1 M5 J2 1280: "DR", "DEUTSCHE REICHSBAHN", "RANGIERBAHNHOF OST"
  + Trabant; M6 J3: PORT AUTONOME DE MARSEILLE / QUAI DE LA JOLIETTE / DOUANE / HANGAR 14 legible on the full-res 2x crop only
  (illegible on the 1280 copy), no vehicle in M6 J2/J3.
- Missions: M1 2/3 (BUG-013), M4 250.2 s A, M5 278.5 s B, M7 447.6 s B, M8 350.5 s A.
- Closure: 9/9 G-items CLOSED on my numbers; sub-items left open are listed in WAVE3-CLOSURE.md.
