# GAIT (A1, A2): hands that work, arms that carry. Animator, actor director

## What the player sees
- **Switch, door, wheel, handle, thing to take.** He looks first, draws the hand back a little, reaches with shoulder and elbow behind it, touches,
  follows through, comes home. The gun hand keeps the gun, muzzle down beside him; with a long gun the support hand leaves the fore-end.
  A push goes into the leading foot. Too far away he steps up; the arm never gets longer. A wheel takes both hands when they are free.
- **At a run** (agent and guards): rifle and shotgun across the chest in both hands, rocking with it; SMG low in both hands; handgun in one hand beside
  the thigh, muzzle down and out, the other arm pumps; knife or nothing, both arms pump; 6 kg and more at the hip, trunk back, slower.

## Parameters (every bound is in the doc line of the field; sweep test at all low, default, all high)
| Law | Field | Default | Bounds |
|---|---|---|---|
| `InteractLaw` | `windup`, `release` (share of the act) | 0.12, 0.68 | 0.04..0.25, 0.58..0.85 |
| | `flip_m`, `push_m`, `pull_m` | 0.045, 0.20, 0.22 | 0..0.08, 0..0.35, 0..0.35 |
| | `wheel_r`, `wheel_deg` | 0.17, 100 | 0.08..0.28, 20..150 |
| | `lean`, `shift_m`, `step_m` | 0.55, 0.20, 0.38 | 0.1..0.7, 0.05..0.25, 0.1..0.5 |
| | `press_m`, `press_step_m` | 0.235, 0.30 | 0..0.28, 0..0.36 |
| `CarryLaw` | `from_pace`, `over_pace` (share of HIS top run speed) | 0.58, 0.17 | 0.56..0.7, 0.1..0.3 |
| | `ease_s`, `change_s` | 0.46, 0.28 | 0.25..0.6, 0.15..0.5 |

## Files and seams
- Pure: `co_motion/src/interact.rs` (acts, beat, body help, `want_root`), `interact/carry.rs` (carry kinds, swing, blends), `locomotion.rs` (poses both).
- Game: `plugins/animation/hands8.rs` (reads `HandWork`, turns the palm, telemetry `gait8.*`, hook), `animation.rs`, `player.rs` (step up, face it, heavy = slower).
- In: `HandWork { act, at, t01 }` (SWITCH). Contact is t01 = 0.5. A new act while the hand is out waits until the hand is home (0.25 s).
- Off: `CO_W8_OFF=A1,A2`. Hooks: `CO_GAIT8_TEST=flip@3,push@6[@x:y:z]`, `CO_GAIT8_HANDS=free`.

## Proof (ran)
| Claim | Number | Command or picture |
|---|---|---|
| hand on the point at 0.5 | worst 1.7 cm over 36 points x 5 acts x 5 weapons (points he calls out of reach not counted: 0 to 5 of 36) | `tools/co t co_motion motion8` |
| real switch M8, real door M0, rifle/SMG and pistol | 0.0 cm | `gait8_switch_*`, `gait8_door_*`; `switch.jpg`, `door.jpg` |
| working arm off the gun | over 12 cm (measured 17.7) | same test file |
| weapon changed at a run, worst jolt | 12.2 cm a frame (wave 6: 67.3) | `nothing_pops` |
| act broken off by another, fastest wrist | 4.8 m/s (GUNS found 45) | `review_gait8` |
| rows off = wave 6 | 261,000 joints, 0 differ in any bit | one-off comparison with HEAD, pure `step` only |
| tests bite | 5 lines broken on purpose, 5 caught | contact time, arm phase, elbow limit, push weight, hanging gun |

Looked at, `artifacts/wave8/gait/`: `run_pistol_rifle`, `run_rifle_smg`, `run_free_hands`, `run_heavy`, `switch`, `door`, `acts`.

## NOT proven
- Guards: tested in the law, one running guard seen in M8 (with GEAR's one-frame lag, below). No picture of a guard with a pistol or a heavy gun at a run.
- Pull, Crank, Take: only played by the hook. Nothing in the game asks for them yet.
- The knife itself at a run: only with the hook that empties his hands while the pistol is still drawn (`run_free_hands`).
- Real play by hand, and how it feels at 60 fps. Capture runs give about 10 fps.
- Very low or very near points move the arm fast (up to 19 cm change a frame); at switch and door height it is under 9.5 cm.

## Open, not mine
- `gear.rs::place_gear` puts guns in the world in `CoSet::Rig`, then `CoSet::Ai` moves the guards: their guns trail one frame (7 cm at 60 fps, 40 cm at 10).
- The support hand does not follow the pump or the turn-bolt after a shot (asked by GUNS). Not in A1 or A2, not built.

## What I would cut
`Take`, until a pick-up uses it.
