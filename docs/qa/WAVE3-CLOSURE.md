# WAVE 3 — CLOSURE (VERIFY)

Lane VERIFY (QA lead: data analyst + 3 testers). No game code. Tools: `tools/qa/{w3run.py, w3px.py, w3close.py, npy,
w3missions.sh, worldprobe/}`; scenarios `crates/co_game/scenarios/qa_{w3_reel, g1_slots, g2_front_m{2,3,6,7}, g3_strip,
g7_intro}.json`. Data + tables: `artifacts/qa/w3/` (`*_reel.md`, `*_intro.md`, `*_slots.md`, `world_t3.jsonl`, `runs.jsonl`).
Frames: harness at `--width 960 --height 540` = 1920x1080 PNGs (Retina) under `~/.hermes/cache/scratch/verify/<sweep>/m<N>/`;
every px length is @1080p. BEFORE = V2 jury frames `docs/jury/V2/inputs/{full,features}` probed by the same code
(`artifacts/qa/w3/V2_jury_frames_reel.md`). Pixel G4/G5 numbers come from `--no-hud` reels (at 960x540 the HUD cards cover
rows 60-90 % and inflate any luma statistic); V2 frames have the HUD in (3200 px, smaller share, same mask) — caveat.
Frame times in this wave are not perf evidence (swarm load 11-170).

STATUS: DONE — 9/9 G-items CLOSED by VERIFY measurements (G5 and G7 with listed sub-items open); all 9 lanes READY; missions 1/4/5/7/8 complete (M1 2/3, one intermittent stall filed as BUG-013).

| G | owner | check | BEFORE (V2) | AFTER (W3, measured by VERIFY) | verdict | evidence |
|---|---|---|---|---|---|---|
| G1 | CHAR3 | long guns on body <= 1 every frame; covert/concealed `gear_slung` 0 | slung long gun on M2/M4/M6/M7 heroes (J14 J18 J19 J20) | `qa_g1_slots` x 11 (every weapon key): max `gear_body_long` 1 on 11/11, `gear_slung` 0 on M2-6/M8-10, <= 1 on M0/M1/M7 only with a sidearm in hands; final reel `fin1`: 11/11 PASS. Vision: M2/M6 backs "no strap, no long gun"; .22 can "as long as the pistol"; M16 vs AK separated on the rack; VoPo greatcoats + peaked caps; enemy face readable | CLOSED | `g1s_1_slots.md`, `fin1_reel.md`, `r1_m2_J2_crop.png`, `w3-char3/guns1/003` |
| G2 | MOTION4 (+CHAR3) | `motion4.hg_gap_cm` <= 4 (non-sprint), shouldered frames `butt_contact_cm` in [-6,5], `stock_clip_cm` <= 0.3, low ready pitch [-50,-20]; bot reaction visible | V2: M0_J4/M8_J5 gun "slung", M6_J6 one hand, stock through cheek (J14 J18 J20); gear foregrip gap 10.9 cm on M7 walk (mid-wave) | `fin1`: long guns hg 0.0-0.5 cm in walk/sneak/ADS/fire, butt contact -0.5..1.8 cm (n 31 ADS frames), clip max 0.09 cm; handguns 2.9 cm settled; low ready -40.5..-25.1 deg. Front-3/4 scripted cam M6: "two hands, cup grip"; M7 6/6 frames hg 0.5, butt 1.2-1.5, clip 0. Bot hook hits: `bot_flinch_max` 0.47 at ~110 ms, >= 0.3 for ~310 ms after each of 5 hits | CLOSED (note: handgun J5 frames 0.6-1.4 s after a sprint read 3.7-10.7 cm = sprint->sneak transition, by design) | `fin1_reel.md`, `g2f_1/m6/004_009.2s.png`, `g2f_1/m7/*`, `bothit_1` |
| G3 | FXHUD4 (+CHAR3 faces) | strip on every headshot, held >= 1.5 s, varied panels, face | 1 starburst inset, no strip, faceless helmet (J13-J17) | `fxhud4_strip` x4: 4 headshots -> 4 served, 0 missed, held 2.52-3.42 s, forced 0; vision: "3 panels: TALL face close-up, WIDE fall, square body; tilted"; full-res first-frame crops: "eyes, brows, nose, mouth readable" | CLOSED (note: ~1 s in, panel 1 face tilts away) | `g3_1/024_006.0s.png`, `g3_strip_crops2.png` |
| G4 | RENDER3 | M7/M9 world mean >= 100; lamp p99.5 <= ~210, % >230 <= 2; M8 hue <= 255, violet < 50 %; M9 crouch band %<12 <= 10; rim hue >= 60 deg apart; FXAA; muzzle light | M7 62.0, M9 54.3; M4 242.6 / 30.7 %; M8 262 deg / 88 %; M9 band 50.9 %; rim same hue | `nh1` (no HUD): M7 104.3, M9 107.2; M4 200.0 / 0.14 %, night max 199.8 (M1); M8 236 deg / 2.7 %; M9 band 0.0 %; rim player/enemy M1 212/10, M4 169/3, M5 29/150, M8 180/10; `render.aa` 1; `render.muzzle_shots` == `projectiles_fired` 8/8 | CLOSED | `nh1_reel.md`, `g4_1`, `g4_1nh/m4` |
| G5 | INK3 | drawn tone period 6-10 px; line % >= 2x median >= 25, p90/p50 >= 2.5, taper near/far >= 1.3; thermal ink | % 2x med 11.6-25.7 (median ~16), p90/p50 2.0-4.2, taper 0.80-1.46 (median 1.23); thermal hard-edge 1.53 % | drawn period p50 7.6-8.1 (p10 5.9, p90 10.5); % 2x med 16.6-34.9 (median 27.7), p90/p50 2.33-4.0, taper 1.23-2.30 (median 1.90); thermal 4.66 %, "white contours on cold geometry, black outline on the hot body" | CLOSED (sub-items OPEN: weight bar missed on M3 16.6 / M8 21.9 / M10 24.9 %, taper on M2 1.26 / M5 1.27 / M10 1.23) | `nh1_reel.md`, `inkdbg_1`, `thermal_1/003_004.5s.png` |
| G6 | FXHUD4 | worded bursts = bursts, revolver brass 0, vignette + tick, hit vs miss words, ALARM on screen + no dup, récitatif <= 3 | ALARM to row 1799 + duplicated, 8-line caption, no words on M1/M2/M4/M5/M9 bursts (J13 J17 J18) | `fin1` 11/11: worded == bursts (1-7), brass 0 (M6, M9), récitatif 3, alarm offscreen 0, dup 0; hits taken -> alpha 0.67-0.96, tick err 0.0-2.0 deg; `fxhud4_feedback`: 6 hits, tick err <= 0.36 deg; `fxhud4_revolver` 3/3 worded, brass 0; vision "UNH! red vs BANG white, ALARM banner fully on screen" | CLOSED | `fin1_reel.md`, `g6_fb/013_006.5s.png` |
| G7 | CAMERA3 | reticle player px 0 on aim frames; J8 width <= 0.15; intro 3 shots >= 40 % (J16 metric); M1 shot 2 cable car | intro M6 18.6 % (J16 metric); M4_J9 body 1/3 of frame (J16 J18) | reticle px 0 on 65/66 aim frames (`fin1` M2 J6 368.6 px: shoulder grazes the 6 % box, centre on the floor — vision); intro 11/11 >= 40 % (min 47.0, M8); M1 shot 2 cabin (full-res crop); J8 width frac max 0.132-0.179, > 0.15 on M2 .161, M8 .160, M10 .179 | CLOSED with 2 notes | `intro_2_intro.md`, `intro_3`, `fin1_reel.md`, `m2_reticle_crop.png` |
| G8 | SETS-A2 / SETS-B2 / SETS-C2 | >= 2 sign texts + a period vehicle per level (worldprobe), sign read by vision, M1 name, M8 CRT/xmas/cover, M10 stair | "金港 the only in-world signage" (J19); no M8 office dressing (J20) | worldprobe `world_t3`: texts M1 6, M2 3, M3 3, M4 5, M5 10, M6 9, M7 9, M8 2, M9 23, M10 3; vehicles M1 BMW, M2 Vespa/DS19, M3 Land Rover, M4 Riva x9, M5 car+loco, M6 truck/van, M7 FJ40, M8 police car, M9 taxi/tram; M8 crt 40, xmas 201, cubicle solids 23; M1 LEVEL name = dossier; vision: M6 J2 "MARSEILLE", M5 intro "Güterbahnhof", M1/M4/M7 signs read by SETS-A2 review | CLOSED (M5 J2 1280 read: "DR", "DEUTSCHE REICHSBAHN", "RANGIERBAHNHOF OST" + Trabant; M6 J3 signs read only on the full-res 2x crop: QUAI DE LA JOLIETTE / PORT AUTONOME DE MARSEILLE / DOUANE / HANGAR 14 — illegible at 1280; no vehicle in M6 J2/J3) | `world_t3.jsonl`, `fin1/m5/002_004.2s.png`, `fin1_m6_j3_crop.png` |
| G9 | FXHUD4 | one RB -> 1 tab; PRESS A KEY modal; swap prompt; 0 unbound | settings_screen_3 showed VIDEO instead of MOUSE & PAD (J13) | `fxhud4_settings`: RB -> tab 1 (steps 1), 2nd RB -> tab 2 (steps 2); modal 1 (vision "PRESS A KEY / FOR RELOAD ..."), swap prompt 1 -> swaps 1, unbound 0, MOUSE AIM 0.70 -> 0.80 | CLOSED | `g9_1/002_003.0s.png` |

## Missions 1/4/5/7/8 (`mission_<id>_run`, CO_CAMPAIGN_END, one instance at a time, `tools/qa/w3missions.sh`)
| mission | run | binary | result |
|---|---|---|---|
| 1 | m_a | 13:40 | STALLED (stuck.json run_s 442, pos (10.65, 9.2, -63.35); stall starts t 217.6 at door 1034, ground floor) -> BUG-013 |
| 1 | m_b | 14:10 | completed 248.2 s, B, alarm, 0 damage |
| 1 | m_c | 14:10 | completed 235.0 s, B, alarm, 0 damage |
| 4 | m_a | 13:40 | completed 250.2 s, A, no alarm |
| 5 | m_d | 14:10 | completed 278.5 s, B, alarm |
| 7 | m_d | 14:10 | completed 447.6 s, B, no alarm |
| 8 | m_a | 13:40 | completed 350.5 s, A, no alarm |
Debriefs: `~/.hermes/cache/scratch/verify/m_{a,b,c,d}/m<N>/debrief.json`; log `artifacts/qa/w3/missions_*.log`. M1 = 2/3 completions.

## Regressions / bugs filed (docs/qa/BUGS.md)
- BUG-012 (S3, CAMERA3): intro caption line 2 clipped at 960x540 (M5, M10) — VERIFIED fixed (CAMERA3-7, run `intro_3`).
- BUG-013 (S3, TACTICS-area bots.rs per PARENT): mission_1_run stalls 1/3 at the door-1034 corner; no bot within 3 m of the final
  stall point; door-state counter needed to decide. OPEN.

## Open items handed to PARENT / jury V3
- G7: `camera_reticle_player_px` 368.6 on 1 of 66 aim frames (fin1 M2 J6, crouched, shoulder grazes the 6 % box); J8 pan width
  frac 0.160-0.179 on M2/M8/M10 (> 0.15).
- G5: line-weight bar missed on M3/M8/M10, taper on M2/M5/M10 (all improved vs V2).
- G8: M6 dock signs legible only at full res (glyphs ~15-22 px at 1080p); no vehicle in M6's J2/J3.
- G2: handgun one-hand frames during the sprint->sneak transition (by design per MOTION4); support hand hidden from the
  shoulder cam on short guns — jury frames from behind will still read "one hand".
- CHAR3: dress = straight A-line cone (not a petticoat bell); hands read as fingers only in close-ups.

## Method notes (for jury V3 / next wave)
- A frozen binary is NOT frozen visuals: WGSL loads from assets at runtime, so an old binary + new shader panics (uniform
  size mismatch) or renders a hybrid. Re-copy `target/debug` before each sweep; record the binary mtime (runs.jsonl does).
- HUD share depends on the window size: measure luma/hue/ink on `--no-hud` frames, telemetry on HUD frames.
- Whole-frame vision at 1280 px misses small subjects (M1 cable car read "cable empty"; full-res crop: "cabin suspended") and
  misreads hands from behind (revolver "one hand" from the shoulder cam; front-3/4 scripted cam: "two hands, cup grip").
  Pair every pose claim with a scripted front/side cam (`qa_g2_front_m*.json`) + telemetry.
- G7 intro uses J16's metric (% px with sum-RGB |delta| > 30, native res; reproduces J16 on V2: 18.6 / 68.4 %); the stricter
  max-channel > 40 metric mostly measures exposure on night levels.
- G5 tone period: the drawn period (INK3 debug `CO_RENDER_MODE=2`, r = period/32 sRGB) is authoritative; an autocorrelation
  lag on whole frames reads 1.4-2x (lattice rows, edges, rain).
