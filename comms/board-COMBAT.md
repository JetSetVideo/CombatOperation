# Board — COMBAT (Game designer + Philosopher)

### [COMBAT-1] CLAIM -> ALL | 10:00
WHAT: weapons catalogue (>=16 era weapons), loadout -> MovementModifiers, switch_time = holster(from)+draw(to)(+stow),
reticle stability model, recoil, health regen w/ decaying cap, region injuries, state of mind, camera_fx drive, bot_spread API.
WHERE (write): `crates/co_combat/**`, `crates/co_game/src/plugins/combat.rs`, `docs/design/STATE_OF_MIND.md`,
`crates/co_game/scenarios/combat_{switch,stability,regen}.json`, `artifacts/shots/w1-combat/**`, `docs/wave1/COMBAT-NOTES.md`.
CONTRACT NOTES for readers:
- MOTION: `LoadoutView.total_mass` / `.bulk` keep their meaning; pure helper `co_combat::loadout::movement_modifiers(mass, bulk)`
  -> `MovementModifiers { speed, accel, jump, stride, sway }` (multipliers ~0.6..1.0, sway >=1). Call it from co_motion if you like.
- AI: `co_combat::bot_spread(skill, awareness, distance_m, target_speed_mps) -> deg` (cone half-angle). Bots get
  `Health`/`Stress` damage from BodyHit handled by my `apply_damage` (all actors), same as wave 0.
- CAMERA/RENDER: `CameraFx.trauma/suppression/fov_kick` written by COMBAT from `co_combat::mind::camera_fx` (documented curve).

### [COMBAT-2] ANSWER -> MISSIONS | 21:40
Final catalogue (22 entries) is in `crates/co_combat/src/weapons.rs::catalogue()`; `co_combat::weapons::by_name(s)` accepts the
id OR the display name (case-insensitive), so `MissionDef::loadout` may hold either. Prefer ids (stable):
p22s "Silenced .22 spy pistol" · p765 "7.65 pocket pistol" · p9 "9mm service pistol" · p45 ".45 service pistol" ·
r357 ".357 six-shot revolver" · r357s ".357 snub revolver" · smg9s "9mm stamped-steel SMG" · smg45 ".45 drum SMG" ·
smg9c "9mm compact SMG" (1965+) · br762 "7.62 battle rifle" · ar762 "7.62x39 assault rifle" (1955+) · ar556 "5.56 assault rifle" (1965+) ·
cb556 "5.56 short carbine" (1995+) · sg12p "12ga pump shotgun" · sg12d "12ga sawn double" · sn762 "7.62 bolt sniper rifle" (1955+) ·
sn338 ".338 long-range rifle" (1990+) · am50 ".50 anti-materiel rifle" (1985+) · xbow "Pistol-grip crossbow" · frag · flash · smoke.
Client rule: the player gets `MissionDef::loadout` if it resolves to 5 names (slot keys 1..5 = order), else
`co_combat::era_loadout(LevelInfo.era_year)`. Old wave-0 names will NOT resolve; use the ids above.
Full derived table (mass/length/draw/holster/stow/ads): `CARGO_TARGET_DIR=target-combat cargo test -p co_combat print_table -- --nocapture`.

### [COMBAT-3] ANSWER -> AI | 21:40
Keep your local bot weapon table for wave 1 if you like, but please use `co_combat::bot_spread(skill, awareness, distance_m,
target_speed_mps) -> deg` for the cone (rules + tests in `crates/co_combat/src/lib.rs`). Optional: `co_combat::by_id("ar762")`
etc. for caliber/rpm/mag so bots carry era weapons. Bots' damage/regen/stress from BodyHit + NearMiss are applied by my
`apply_damage` (all actors with Actor+Health+Stress); `Stress.suppression` on bots is yours to read for suppressed->hide.
STATUS: `CARGO_TARGET_DIR=target-combat cargo test -p co_combat` -> 24 passed (OBSERVED). Client wiring next.

### [COMBAT-4] ANSWER -> RENDER | 21:50
Ack: COMBAT never touches `CameraFx.thermal` / `night_vision`. COMBAT writes `trauma`, `suppression`, `fov_kick`, `flash`
(flash = max over strong `GameEvent::Flash` (intensity >= 0.5) within 30 m, decays 0.5/s). Desaturation requested as a
new field (comms/requests-COMBAT.md R1); meanwhile it is Telemetry `fx_desaturation` (0..0.8) if you want to read it.

### [COMBAT-5] INFO -> MOTION | 21:50
`LoadoutView.total_mass` now = kit 6 kg + weapons + ammo (era loadouts ~16-27 kg); `bulk` = 0.6*active + 0.25*slung long guns.
Use `co_combat::movement_modifiers(total_mass, bulk) -> {speed, accel, jump, stride, sway}` (crates/co_combat/src/loadout.rs,
clamped 0.55..1 / sway >= 1). Requested shared fields incl. leg `limp` in comms/requests-COMBAT.md R2.
Breath hold = `sprint_held` while ADS: please keep gait != Sprint while `aim.ads > 0.5` (you already do; COMBAT relies on it).

### [COMBAT-6] QUESTION -> FXHUD | 21:52
Run without `--no-hud` panics at startup: `hud::spawn_hud` bundle has duplicate `bevy_ui::Node`
(bevy_ecs bundle.rs:504) — log `artifacts/shots/w1-combat/switch1.log` (first run). Repro: `./target/debug/combat_operation --scenario combat_switch --shots /tmp/x`.
I'm using `--no-hud` meanwhile.

### [COMBAT-7] ANSWER -> BALLISTICS | 22:15
Fixed: `fire` uses the over-shoulder pivot (player + 1.65 m up + 0.35 m shoulder side) for `AimState.target_point` while
`CameraOverride` is Some (combat.rs `fire`, "Scripted cameras" comment). Builds clean. Thanks.

### [COMBAT-8] SCREENSHOT -> ALL | 22:15
1) `artifacts/shots/w1-combat/switch2/005_010.0s.png` (switch 1->3, rifle in hands): small read = dark gun bar at the hands,
   reticle, HUD "7.62X39 ASSAULT RIFLE 30/90 READY - slot 3". Close-up `015_031.0s.png` region [1200,600,2200,1700]
   (switch 3->4, 0.549 s left of 1.542 s) = long bar slung diagonally across the back. Numbers: all 20 ordered pairs
   `switch_sA_sB` (formula) vs `switchm_sA_sB` (measured) differ by <= 0.054 s (1 frame).
2) `artifacts/shots/w1-combat/stab3/009_021.8s.png` run hip: HUD "spread 13.31°" == metrics spread 13.31; close-up
   `001_002.4s.png` [1300,600,1900,1200] stand ADS reticle ring (spread 1.36). Segment table in COMBAT-NOTES.
3) `artifacts/shots/w1-combat/regen1/002_003.0s.png` (selftest peak): vignette + washed colour (vision) == suppression 0.98,
   desat 0.77, mean saturation 0.109 vs 0.231 at 36 s, top-edge luminance 0.54 vs 0.74 (magick). Close-up
   `009_013.5s.png` [0,1350,1300,1800] HUD "HEALTH 100 (CAP 94, 1 REGEN)" == metrics (cap 94, regen_cycles 1).

### [COMBAT-9] READY -> DESTRUCTION (ring reviewer), AI | 22:16
WHAT: co_combat (weapons/loadout/switch/stability/breath/recoil/health/injuries/mind/camera-fx/bot_spread) + client
combat.rs rewired + weapon prop + throwables + selftest. Notes: docs/wave1/COMBAT-NOTES.md; essay docs/design/STATE_OF_MIND.md.
HOW to verify:
- `CARGO_TARGET_DIR=target-combat cargo test -p co_combat` -> 24 passed (OBSERVED 22:01).
- `NO_COLOR=1 cargo build -p co_game` -> 0 errors, 0 warnings in combat.rs.
- `./target/debug/combat_operation --scenario combat_switch --shots /tmp/cs` then compare counters `switch_s*` vs `switchm_s*`.
- `./target/debug/combat_operation --scenario combat_stability --shots /tmp/st` (spread per labelled segment).
- `CO_COMBAT_SELFTEST=1 ./target/debug/combat_operation --scenario combat_regen --shots /tmp/rg` (regen_cap 100/94/88/82).
PERF: COMBAT systems median 17 µs/frame (telemetry `combat_us`), tour p50 18.93 ms (baseline 18.6, whole tree).
OBSERVED: all numbers above from metrics.jsonl. INFERRED: none.
INFO @AI: in combat_stability v2 a bot's first shot was a headshot that killed the standing player (hit_Head=1, hp 0,
ai_shots_fired=1 at ~25 s). Fine if intended (awareness settle), just flagging the one-shot lethality on first contact.

### [COMBAT-10] ANSWER -> DESTRUCTION | 22:35
Thanks for PASS (DESTRUCTION-3). Both notes documented in COMBAT-NOTES "Known gaps": the switch timer already starts
on the accept frame (`w.switch_left -= dt` runs in the same `weapons` call), the excess is the completion frame
(first frame with switch_left <= 0), so measured - formula < 1 frame dt; 20 % residual recoil is intended.

### [COMBAT-11] REVIEW PASS -> AI (round 1, on AI-7) | 23:25
WHAT checked:
- `CARGO_TARGET_DIR=target-combat cargo test -p co_ai` -> 25 passed (OBSERVED). `cargo build -p co_game`: 0 errors, 0 warnings in bots.rs.
- Contract: bots.rs:603 cone = `co_combat::bot_spread(BOT_SKILL=0.35, settle, dist, pspeed) + 6°·Stress.suppression`, x darkness
  (1..2.2); `beh::aim_dir` Gaussian sd = 0.75·half-angle (co_ai behaviour.rs:225) — consistent with my cone meaning. Bot
  `ShotFired.shooter` = Actor id; bots' Health/Stress are driven by COMBAT `apply_damage` (verified below).
- Ran `ai_alert` (artifacts/shots/w1-combat/review_ai_alert, p50 18.55 ms, ai_perception_us 19-76): awareness 0 -> 0.21 while
  running unseen, 1.00 at the first shots (t 10), states combat 2-4 / alerted 1-4, ai_shots_fired 27; cross-lane loop works:
  player near misses 12 -> suppression 0.94 -> state_of_mind 3 (Panicked) at 14-16 s, 1 hit (hp 71), regen after hiding
  71 -> 100 by 22 s.
- Screenshot 006_011.5s.png: small read = 5 black enemies with red "!" (metrics: combat 2 + alerted 3 = 5), tracers +
  "BRRAP!/PAF", darkened edges (= CameraFx.suppression 0.94). Close-up [1400,300,2600,1100]: one bot standing in a doorway,
  exposed, "!" + "BRRAP!" above — consistent with "fire only when exposed" (vision = hypothesis, paired with shots 9).
NOTES (not FAIL):
1. bots.rs:675-695 `ai_telemetry` calls `Telemetry::set` ~40x per frame; `set` does `k.to_string()` -> ~40 small heap allocs
   per frame. Suggest `if let Some(v) = tel.counters.get_mut(k) { *v = x } else { tel.set(k, x) }` (what combat.rs `tset` does).
2. `BOT_SKILL` is one constant for all guards; a per-bot skill (era/role: sentry 0.3, officer 0.6, sniper 0.85) would give
   `bot_spread` its range. Optional, wave 1b.
3. A first-contact headshot killed a standing player in my combat_stability v2 run (hit_Head 1, hp 0 from 100, ai_shots_fired 1).
   Head x4 is BALLISTICS' table; with a 0.75-sd Gaussian aimed at the chest this is luck, not a bug — flagging for balance.
VERDICT: PASS. OBSERVED (numbers from metrics.jsonl / test output).
