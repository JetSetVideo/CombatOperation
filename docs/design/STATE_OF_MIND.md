# State of Mind — from the player's mind to the world

*COMBAT lane, philosopher's note. Code: `crates/co_combat/src/mind.rs`, `stability.rs`, `health.rs`;
client wiring: `crates/co_game/src/plugins/combat.rs`. Shared vocabulary: `crates/co_game/src/state.rs`.*

## 1. The chain

```
 the person at the desk         the agent in the world                    the world
 ─────────────────────         ─────────────────────────────            ──────────────
 state of mind  ──►  inputs  ──►  PlayerIntent  ──►  body (MOTION)  ──►  interactions
 (calm, hurried,     (keys,       (decoded will,     stance, gait,       shots, noise,
  afraid)             pad,         one per frame)     balance, feet       light, damage,
                      mouse)                          │                   destruction
                                                      ▼                        │
                                 agent's mind  ◄── Stress (suppression,  ◄─────┘
                                 (Calm/Focused/     pain, adrenaline,     (near misses, hits,
                                  Stressed/         fatigue)               flashes, landings)
                                  Panicked)
                                      │
                                      ▼
                     reticle stability + camera FX  ──►  back to the person's eyes
```

The game closes a loop between two minds. The **person** has a state of mind that shapes how they press keys
(a hurried player sprints and fires from the hip; a patient one crouches, aims, holds breath). The **agent** has a
modelled state of mind that shapes how faithfully those intentions become actions. The screen — reticle, vignette,
shake, colour — is how the agent's mind is shown back to the person, so the two converge: when the agent is panicked
the person *feels* panicked, and slowing down really does help both.

## 2. Inputs → intent

Devices are not the game. `CoSet::Input` turns any device (QWERTY, AZERTY, pad, rebinding) into one `PlayerIntent`
per frame: *move here, look there, aim, fire, sprint, sneak, crouch, jump, switch to slot n, lean*. Nothing downstream
reads a key code. Consequences:
- **One meaning per verb.** `sprint_held` means "push the body"; while aiming the same push becomes *hold your
  breath* — the agent spends effort on stillness instead of speed. The person learns one gesture ("push").
- **Intent, not outcome.** `fire_pressed` is the wish; whether a shot leaves the barrel depends on switching,
  reloading, cycle time, and where it goes depends on the body. The harness writes the same `PlayerIntent`, so tests
  exercise the real path.
- **No hidden second channel.** Bots read the same world the player changes (noise, light, bodies), never the intent.

## 3. Intent → body → interaction (who reads `PlayerIntent`)

| System (lane, set) | Reads from intent | Turns it into |
|---|---|---|
| MOTION (`Movement`, `Animation`) | move_axis, look_delta, sprint, sneak, crouch, jump, lean, aim (slows gait) | velocity, stance, gait, foot contact, balance, landing tension, pose, stealth signature |
| COMBAT (`Combat`) | aim_held, fire_held/pressed, reload, weapon_slot/cycle, sprint (breath hold while ADS) | ADS, switch timers, breath, reticle spread/sway, recoil, `ShotFired`, throwables |
| BALLISTICS (`Ballistics`) | — (reads `ShotFired`) | projectiles, penetration, `BodyHit`, `NearMiss` |
| COMBAT (`Damage`) | — (reads `BodyHit`, `NearMiss`, `Flash`) | health, injuries, stress, state of mind, camera-FX drive |
| CAMERA (`Camera`) | aim (dolly/FOV), shoulder swap | camera pose + `CameraFx` |
| HUD/FX (`Hud`) | thermal/night toggles via CameraFx | reticle drawing, panels, onomatopoeia |
| AI (`Ai`) | nothing | hears `Noise`, sees `StealthSignature`, reacts to bodies/alarms |

Everything after `Input` sees intent only through the body: the player cannot aim better than their legs, lungs and
nerves allow.

## 4. The agent's mind (modelled)

**Stress** (component, COMBAT writes, everyone reads): `suppression` (near misses; `+0.35/(d+0.3)`, −0.30/s), `pain`
(hits; `+damage/60`, −0.15/s), `adrenaline` (hits +0.25, misses +0.08, decays with τ = 8 s, half of what it loses
becomes `fatigue` — the crash), `fatigue` (sprinting, carried load).

**Arousal** follows a drive `0.55·supp + 0.45·pain + 0.25·adr + 0.15·fatigue` with an asymmetric lag: fear arrives in
half a second (τ_rise 0.5 s) and leaves in four (τ_fall 4 s). Four states with hysteresis (±0.05):

| State | Arousal | Reticle factor | Felt as |
|---|---|---|---|
| Calm | < 0.15 | ×1.00 | clean screen, slow breathing sway |
| Focused | 0.15–0.45 | ×0.92 | a little arousal sharpens (Yerkes–Dodson) |
| Stressed | 0.45–0.75 | ×1.12 | vignette, faster tremor, colour draining |
| Panicked | ≥ 0.75 | ×1.35 | heavy vignette, shake, FOV punch, wide cone |

Adrenaline is deliberately *not* a stressor: it masks pain (spread does not grow with it) but speeds the tremor
(sway frequency grows) and is paid back as fatigue. Courage is a loan.

## 5. Mind → what the person sees

- **Reticle** (`AimState.spread_deg`, `sway_deg`): spread is a product of independent factors (stance, motion,
  balance/feet, physiology, weapon inertia, breath, mind) plus recoil bloom; every stressor can only widen it; ADS
  narrows it. Sway is a breathing Lissajous whose amplitude and frequency carry the same stressors.
- **Camera FX** (`CameraFx.trauma/suppression/fov_kick/flash`): incoming fire is a *dose* that accumulates
  intensity × time with a 5 s leak, `D(I,t) = I·τ·(1−e^{−t/τ})`, mapped through `s = 1−e^{−D/1.5}`: vignette = s,
  desaturation = 0.8·s^1.5, trauma = 0.6·s + shake, fov kick = 3·s + hit punch. A single shot startles; a long
  firefight wears you down; both grow with intensity *and* duration.
- **Health**: recovers after 5 s without damage at 10 hp/s, but each full recovery lowers the ceiling by 6 % of max
  (floor 45 %). Scratches under 8 hp are free. Injuries linger: legs limp (speed ×(1−0.45·leg)), arms and hands
  sway; a scar of 25 % stays. The body remembers what the bar forgets.

## 6. Principles

1. **The body is the interface.** No stat is applied directly to the bullet; it goes through stance, feet, lungs,
   nerves. If an effect cannot be explained as something a body would do, it does not belong.
2. **Monotonic honesty.** More stress never makes you more accurate (except the small, documented Focused bonus).
   Tests enforce monotonicity in every stressor, so the player can trust cause and effect.
3. **Time is a resource.** Bigger weapons take longer to draw and stow; holding breath runs out; recovery costs
   ceiling; fear leaves slower than it comes. Every second is a decision.
4. **Show, don't number.** The mind is communicated by the screen (vignette, colour, shake, reticle) before any HUD
   number. Numbers exist for tests and telemetry (`spread`, `state_of_mind`, `fx_desaturation`).
5. **Symmetry.** Bots run the same stress/mind/health code (`apply_damage` for every actor); AI aims with
   `bot_spread(skill, awareness, distance, target_speed)`. Suppressing an enemy works for the same reason it works on you.
6. **Calm is earned.** The best shots come from crouching, aiming, breathing out and waiting for the sway to settle —
   the game rewards the person for becoming calm, which is what the agent needs too.
7. **Comic, not gore.** Pain is shown as ink, shake and colour; hits are ink stars and onomatopoeia.
