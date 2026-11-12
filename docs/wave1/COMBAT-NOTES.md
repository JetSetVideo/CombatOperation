# COMBAT — wave 1 notes (Game designer + Philosopher)

## What was built (file:line anchors are function names; grep them)
| Item | Where |
|---|---|
| Era catalogue, 22 weapons 1950–2010s (pistols incl. silenced .22, revolvers, SMGs, battle/assault rifles, shotguns, snipers, crossbow, frag/flash/smoke) | `crates/co_combat/src/weapons.rs::catalogue` |
| Draw/holster/stow/ADS times derived from mass + length | `weapons.rs` `WeaponDef::{draw_s,holster_s,stow_penalty_s,ads_s}` (formula in module doc) |
| `switch_time(from,to)` = holster(from) + stow(from, long guns) + draw(to) | `weapons.rs::switch_time` |
| Recoil derived from caliber momentum / weapon mass; per-shot climb + deterministic wander; kick + 80 % recovery | `weapons.rs::derive_recoil`, `RecoilPattern::kick`, `stability.rs::RecoilState` |
| Era loadouts (5 slots), lookup by id or name | `weapons.rs::{era_loadout, by_id, by_name}` |
| Loadout mass/bulk → `MovementModifiers {speed, accel, jump, stride, sway}` | `crates/co_combat/src/loadout.rs` |
| Reticle stability `stability(&StabilityInput) -> {spread_deg, sway_amp_deg, sway_freq_hz}` | `crates/co_combat/src/stability.rs` (formula in module doc) |
| Breath hold (6 s of air, lock until 35 % refilled) | `stability.rs::Breath` |
| Health regen with decaying cap; region injuries (leg limp, arm/hand sway, 25 % scar) | `crates/co_combat/src/health.rs` |
| Stress dynamics, arousal + 4 states (Calm/Focused/Stressed/Panicked) with time constants + hysteresis | `crates/co_combat/src/mind.rs` |
| Camera FX: intensity × duration dose → trauma, suppression vignette, desaturation, fov kick | `mind.rs::{camera_fx, CameraFxDrive}` |
| Bot API `bot_spread(skill, awareness, distance, target_speed)` | `crates/co_combat/src/lib.rs` (used by AI, see AI-3) |
| Client wiring | `crates/co_game/src/plugins/combat.rs` (systems below) |
| Design essay | `docs/design/STATE_OF_MIND.md` |

Client systems: `CoSet::Combat`: `attach_body → weapons → fire → throws → weapon_prop`; `CoSet::Damage`:
`self_test → apply_damage → regen_and_stress`; `PostStartup`: `equip_player`.
- `equip_player`: mission loadout (`MissionDef::loadout`, 5 ids resolved by `by_name`) else `era_loadout(LevelInfo.era_year)`;
  slot keys 1..5 = `PlayerIntent.weapon_slot` 0..4. Spawns one `WeaponProp` entity (meshes cached per slot).
- `weapons`: switching (emits `WeaponSwitched{seconds}`), reload from reserve, ADS ramps over `ads_s`, breath hold
  (`sprint_held` while ADS > 0.5), recoil recovery, stability → `AimState.{ads, spread_deg, sway_deg}`, `LoadoutView`.
- `fire`: `AimState.target_point` (camera ray; over-shoulder pivot when `CameraOverride` is active), cone + sway sample,
  `ShotFired` + `Noise`, recoil kick into `AimState.pitch/yaw`; throwables are lobbed toward the reticle.
- `throws`: arc + ground stop; frag = `BodyHit` within 7 m (falloff², cover-blocked by `WorldSolids::raycast`) + `NearMiss`
  7–15 m + `Noise{Explosion}` + `Flash{0.6}`; flash = `Flash{1.0}`; smoke = noise + counter (no cloud visual yet).
- `weapon_prop`: dark bar in the right hand (WristR from `PoseC`) along the aim; during a switch it travels hands → hip /
  back sling (long guns) → hands on the same timeline as `switch_time`.
- `apply_damage` (every actor with Actor+Health+Stress): `BodyHit` → injuries by part, stress, `Vitals::damage`, `Killed`;
  `NearMiss` → suppression/adrenaline; player also feeds the camera-FX dose; `Flash` ≥ 0.5 within 30 m → `CameraFx.flash`.
- `regen_and_stress`: `Vitals::step` (regen + cap), injury healing while regenerating, `StressModel::step`, `Mind::step`,
  `CameraFx.{trauma, suppression, fov_kick}` from the dose, flash decay 0.5/s.
- `CO_COMBAT_SELFTEST=1` (`self_test`): near misses every 0.25 s for 4 s, hits leg 15 / arm 15 / chest 20 over 3 s,
  abdomen 30 at +15 s, hand 30 at +25 s (clock starts at the first frame with a player, ~1 s before harness t).

## Formulas (full text in the module docs)
- `draw = 0.18 + sqrt(2·d·m/55) + 0.22·L` (d = 0.50 m holster/pouch, 0.85 m sling for L ≥ 0.6 m); `holster = 0.8·draw`;
  `stow = 0.10 + 0.15·L` (long guns); `ads = 0.12 + 0.035·m + 0.12·L`; `bulk = clamp((L−0.15)/1.3 + m/40)`.
- recoil `v = 0.35·(1.5·m_b·pellets·v_muzzle)/M · (0.8 if shouldered)`, `h = 0.35·v`, climb `+8 %/shot` (cap 8),
  recovery rate `9/(1+0.08·M)`/s, 80 % returned to the view; bloom `+0.35·kick`, −3 deg/s.
- spread = `(acc + (1−ads)·hip_extra)·F_stance·F_motion·F_body·F_physio·F_mass·F_breath·F_mind + bloom·(1−0.3·ads)`.
- regen: delay 5 s, 10 hp/s, cap −6 % of max per full recovery that healed ≥ 8 hp, floor 45 %. limp = `1 − 0.45·leg`.
- camera FX: `D(I,t) = I·5·(1−e^{−t/5})`, `s = 1−e^{−D/1.5}`; vignette `s`, desat `0.8·s^1.5`, trauma `0.6·s + shake`,
  fov `3·s + 4/hit punch` (decay e^{−6t}).
- mind: drive `0.55·supp + 0.45·pain + 0.25·adr + 0.15·fatigue`, τ_rise 0.5 s, τ_fall 4 s, thresholds 0.15/0.45/0.75 ± 0.05.
- bot: `clamp((0.6+3.4(1−skill))·(1+1.5(1−aw))·(1+0.004·d·(1−skill)) + deg(v/max(d,1)·(0.25+0.3(1−skill))), 0.3, 20)`.

Derived catalogue table (from code): `CARGO_TARGET_DIR=target-combat cargo test -p co_combat print_table -- --nocapture`
(e.g. p9 draw 0.36 s, ar556 draw 0.72 s + stow 0.25 s, sn338 draw 0.91 s, am50 draw 1.13 s / ads 0.75 s).
Switches: sn338→ar556 1.740 s > p9→smg9c 0.803 s; ar556→p9 1.182 s; am50→p9 1.579 s.

## Tests — `CARGO_TARGET_DIR=target-combat cargo test -p co_combat` → 24 passed
Switch ordering + both directions + stow; draw monotone in mass/length; recoil vs caliber/mass; era loadouts resolve;
spread & sway monotone in 14 stressors × 2 ADS × 3 stances (strict at the top); ADS reduces spread & sway; stance order;
breath hold steadies then runs out at 5.5–6.5 s and gasping is worse; adrenaline masks pain/speeds tremor; recoil climb +
80 % recovery; regen cap strictly decreasing per cycle and floored at 45; scratches free; injuries by region + scar;
camera_fx monotone in intensity AND duration (4 outputs); stepped drive = closed form; mind rises fast/falls slow with
hysteresis; stress ordering; heavier loadout slower on every axis; bot_spread rules; end-to-end loop.

## Scenarios + evidence (all OBSERVED from metrics.jsonl)
- `combat_switch` (all 20 ordered slot pairs, Eulerian path): `artifacts/shots/w1-combat/switch2/` — 20 formula keys
  `switch_sA_sB` + 20 measured `switchm_sA_sB`; |measured − formula| ≤ 0.054 s (one frame). 1965 loadout
  p765/smg9c/ar762/sg12p/flash: e.g. s3→s4 rifle→shotgun 1.542 s, s1→s5 pistol→flash 0.550 s.
  Close-up 015 (3→4, 0.549 s left): long gun slung diagonally on the back (vision) during the draw phase.
- `combat_stability`: `artifacts/shots/w1-combat/stab3/` (slot 2, 9mm compact SMG in hand), spread° / sway°:
  stand ADS 1.36/0.311 · breath hold 1.26/0.093 · lungs empty 1.70/0.524 · stand hip 4.45 · crouch ADS 0.98/0.209 ·
  walk ADS 1.64 · run ADS 3.29 · run hip 13.31/0.803 · airborne ADS 9.81/0.843 · landing ADS 3.39 (tension 0.39) → 2.63 ·
  settle 1.36. HUD text "spread 13.31°" read by vision on the run-hip frame = telemetry.
- `combat_regen` (`CO_COMBAT_SELFTEST=1`): `artifacts/shots/w1-combat/regen1/` — cap 100 → 94 → 88 → 82, cycles 1/2/3;
  mind Panicked (arousal 0.96) → Stressed → Focused → Calm at ~24 s; peak FX trauma 0.68, suppression 0.98, desat 0.77;
  pixel stats peak vs calm: mean saturation 0.109 vs 0.231, top-edge luminance 0.54 vs 0.74. HUD reads
  "HEALTH 100 (CAP 94, 1 REGEN)" at 13.5 s = metrics.

## Perf
Plugin CPU time per frame (telemetry `combat_us`, `Span` guard sums all COMBAT systems): median 17 µs, one 271 µs
frame in `tour` (budget 500 µs). `tour` p50 18.93 ms after (BRIEF baseline 18.6 ms; other lanes landed in the same tree,
so only the `combat_us` number is attributable).

## Known gaps / requests
- By design: recoil returns 80 % of each kick to the view; the other 20 % stays (the shooter pulls down). A 9-round rifle
  burst at level aim climbs over a fence at 28 m (DESTRUCTION-3) — scenario authors firing bursts should pull `look`
  down or fire single shots. Measured switch times are >= formula by < 1 frame (completion is detected on the first
  frame with `switch_left <= 0`; frame spikes of 60–110 ms explain the worst +0.108 s in DESTRUCTION-3's run).
- R1 `CameraFx.desaturation` and R2 `LoadoutView` movement multipliers + `limp` requested (comms/requests-COMBAT.md);
  meanwhile Telemetry `fx_desaturation`, `limp_speed`, `move_speed_mult`. MOTION applies its own loadout law
  (MOTION-3); leg limp is not yet applied to movement until R2 lands.
- Smoke grenade has no cloud visual (FXHUD could key on `smoke_deployed` / a Noise{Impact 0.3} at the landing point).
- Weapon prop is a single dark bar per weapon (no per-model mesh); no left-hand IK on long guns.
- Self-test clock starts ~1 s before harness t (labels are approximate).
