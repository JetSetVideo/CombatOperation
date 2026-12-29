# Wave 8 GUNS: weapon models that work (G1, weapon side of F3)

## What the player sees
24 guns with their own outlines: a butt with a comb and a toe, a magazine at its real angle, a trigger guard one can look through, sights,
an ejection port with a bright bolt in it. The bolt runs back on every shot, a pistol stays open on its last round, the pump is
pumped, the revolver's drum turns by one chamber and swings out on a reload, launcher and shotgun break open. Guards of one
patrol carry guns that differ: wood tone, rubbed edges, a slack sling, cloth tape, a sight of their year.

## Files and seams
| File | What |
|---|---|
| `co_body/src/guns8.rs` | `model(&GunSpec, &Look, Lod) -> Gun8 { base, parts, glow }`, `Travel::at(0..1)`, `Work` (what a shot does to each part), `Look::{new, plain}`, `broken` |
| `co_body/src/gear.rs` | Not changed. `gun_spec` stays the contract for hands, fit, muzzle and disarm box |
| `plugins/gear.rs`, `gear/work.rs` | Meshes by look, moving parts, far mesh, rack for QA |
| `gear/ground.rs` | Fallen, disarmed and broken guns use the drawn model in the look of the man who dropped it |

- One material for all guns; colours sit in the vertices. Draws: near = 1 + moving parts (3 to 6), belt, back, ground and far = 1. Wave 6: up to 3.
- Reads `ShotFired` (every actor) and MOTION's `motion6.open01`, `motion6.rack01`, which nobody drew before. Launcher and dart pistol have no
  calibre: their shot is read from the rounds.
- `CO_W8_OFF=G1` = the wave 6 boxes; looked at.
- No gun in the catalogue is fed by a belt, so there is no belt cover. `Cover` is the dust cover of the two 5.56 rifles.

## Parameters
| Name | Value | Bounds | Meaning |
|---|---|---|---|
| `MAX_TRIS` / `MAX_TRIS_FAR` | 2500 / 900 | heaviest: 1816 / 848 (`sn338`) | Triangles near / far |
| `FAR_FROM_M` | 14 m, back at 12.6 | - | Border of the far mesh; never for the agent |
| Stroke | min(0.92 x cycle, 0.11 s) | home before the next shot, 35 to 800 rpm | Slide and bolt. Real: 10 ms, invisible |
| Stroke by hand | 0.62 x cycle, starts at 0.24 | manual guns | Pump, turn-bolt |
| Slide way | 28 to 80 mm | 20 to 90 | By family |
| `LOOKS` | 5 + the agent's clean one | chosen by actor id | Looks per gun and level |
| `Look.wear` | 0.15 to 1 | | Share and brightness of rubbed edges |
| `Look.wood` | walnut to beech | per channel | Neighbours at least two of five steps apart |
| `Look.sight` | steel; dot from 1972; tube 1990; window 2000 | by the level's year | |
| Trigger guard | 1.35 x real depth | opening over 250 mm2 | Ink closes a real one at 3.6 m |
| `STEEL` | 80 86 102 | | Lighter than life: the old value lost every line in a receiver |

## Proof (all ran)
- `tools/co t co_body guns8`: 9 tests. Closed and lawful meshes; muzzle and butt within 4 mm of the contract; steel at the palm; butt within 12 mm of
  the shape MOTION fitted; drawn gun within 2 cm of the disarm box; open guards; travel; seeds and years; outlines (most alike: `p9` / `p45`, 0.85 overlap).
- Broken on purpose: closed guard, bolt that stays back, butt 4 cm too deep, red dot in 1965. Each failed its own test.
- `tools/co t co_game gear`: real systems without a window: only the gun that fires moves; far = one mesh and back; reload opens four actions.
- `co_motion` motion2, 4, 5, 6, 7: 34 of 34 green, unchanged.
- Blind rack at 3.6 m, 3200x1800: 12 of 12 (`CO_GUNS8_SHUFFLE=4711`, right half), 24 of 24 (`90210`). Readings on the board before the key.
- Looked at in the game: rifle, pistol, SMG and launcher in the hands, a guard on patrol, the launcher broken open on a reload, a rifle shot out of
  a hand lying bent on the ground (`guns8_{hand,reload,broken,night}`, `artifacts/wave8/guns/`). `tools/co t all`: 1085 of 1085.
- In the game, SMG at 800 rpm: 9 shots, bolt seen between 0 and 1.00. `gear8_us` 5 to 20 us. Building all guns at start: 61 to 236 ms on a loaded machine.

## Not proven
- **The blind reader drew the guns.** It proves that they stay apart under ink, not that a stranger can name them. Needs somebody else's eyes.
- Frame time: other lanes' windows were open. Clean measure of draws and triangles belongs to the gate.
- Thermal view: the grey behind the vertex colours keeps the old heat within a guess; not looked at. Night looked at once (M5, behind the agent):
  same as wave 6, the white disc on the scope's eyepiece is older than this row.

## Gate 8.2 (R-GUNS). Off for an A/B: `CO_W8_OFF=G82`
**What the player sees.** A running guard's gun, rank bands, dart and cigarette stay on him. Codex and range table show the drawn guns; every gun lies on a
mat of its own, the grenades share one. After a shot the support hand pulls the pump, or goes over the scope, lifts and pulls the bolt, and is back on the
fore-end for the next shot. In automatic fire the bolt moves at any frame rate.

| File | What |
|---|---|
| `gear/keep.rs` | `WornBy(man)` on every world object a man carries. `note` (Rig) remembers where he stood, `catch_up` (after Destruction, before Camera) moves things and `muzzle_world` by his way and turn since. New worn things: add `WornBy`, nothing else |
| `guns8.rs` | `clock`, `hand_stroke`, `hand_part`: the ONE law of the stroke by hand, for GEAR and MOTION. `Work.own`: a shot in every frame shows the bolt back and home in turn |
| `co_motion/src/cycle.rs` | `Worked::hand` (where the palm goes), `CycleState` (an interruption fades out in 0.24 s). In: `MotionExtra.cycle`. The firing hand never moves: the gun hangs on it |
| `gear/work.rs` | `on_show(&WeaponDef)` one clean mesh, `hull` ink line of even width (scaling pushes it off the barrel) |

| Name | Value | Bounds | Meaning |
|---|---|---|---|
| `HAND_FROM`, `HAND_LEN` | 0.24, 0.62 of the cycle | sum under 1 | Beat before the stroke, stroke |
| `LEAVE`, `BACK` | 0.02, 1.12 | - | Hand leaves the fore-end, is on it again (bolt only) |
| `OVER_KNOB`, `KNOB_DIR` | 6 cm above; across, down, a little back | palm to knob under 7.5 cm | Clear of scope and face |
| `CHEEK_UP` | 0.2 | 0 = hand in the face of two soldier bodies | Share of the aim given up on the knob |

Proof (ran). Before = same binary with `CO_W8_OFF=G82`:
| Claim | Before | After | Command |
|---|---|---|---|
| grip to palm, guards running over 2.5 m/s (M10 entrance, 4.2 m/s) | median 3.45, p95 8.90, worst 41.3 cm, 294 lines | 0.00 in all 291 | `CO_GUNS82_LOG=<file> CO_TACTICS4_TEST_ENTRANCE=all@0.3 --scenario guns82_run` |
| all moving guards of that run | worst 62.9 cm | 0.00 in 7929 | same |
| palm to knob while the bolt moves (M5, `sn762`) | 38.6 to 46.5 cm | 6.21, constant | `guns82_bolt`, `H` lines of the log |
| palm to pump (M3, `sg12p`) | not measured | 1.50, constant | `guns82_pump` |
| bolt of automatic guns, 400 to 1100 rpm, 4 to 144 fps | 0.00 to 0.00 at low rates | over 0.6 and under 0.35 within two shots | `co_body the_bolt_moves` |
| hand to face, 7 bodies | - | over 0.5 cm | `co_motion cycle82` |
Five lines broken on purpose, five caught (one as the built-in control of `keep.rs`'s test). motion2, 4 to 8 and `review_gait8` green, unchanged.

NOT proven: a guard with pump or bolt gun in the game (law only, all soldier bodies). Frame cost of `keep.rs` (tens of transforms, not timed). A stranger's eye on the
codex. Older and not touched: the hand jumps 20 cm a frame between two shells of a reload (wave 5 `shell_keys`), and pulls 9 cm on the reload's rack where the pump goes 5.

## What I would cut
The safety lever (4 px at play distance) and the tape on magazines.
