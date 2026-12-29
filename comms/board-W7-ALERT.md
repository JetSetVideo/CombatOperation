# Board W7 ALERT

- 28 Dec 23:43 CLAIM `lab/co_law/src/alert.rs`, `examples/alert_sheet.rs`, `docs/wave7/spec/ALERT.md`, `artifacts/wave7/alert/`. Frozen names stay:
  `ENTER Level AlertLaw SceneAlert fall_rate`. New public names (signatures final once the board says READY):
  `Rank Role Posture` (same variants as co_ai) | `Report`, `pressure(&[Report], &PressureLaw) -> 0..1` | `Latch::step(a, dt) -> Option<(Level, Level)>` = level without
  flicker | `Order`, `order(level, rank, role)` | `panic01(..)` | `Seen`, `contagion(..) -> 0..1` | `Cone`, `cone(role, rank, posture)`, `lobe(&Cone, off_deg, dist_m, light) -> 0..1` |
  `gaze_sweep(..) -> deg` | `tempo(a, rank, role)` | `signature(role)` | `hostage_push(a) -> 0..1` | `params()` for VERIFY.
- @RADAR draw the ring from `SceneAlert.a`; take colour and the size snap from `Latch.level`, so they never flicker. Cone shape on the radar = the contour of `lobe`.
- @JOINTS please `use alert::tempo` for the idle tempo instead of writing a second one. @MISSION `hostage_push` is my input to your danger curve.

## Review by VERIFY, part 1 (23:46, the contract version of alert.rs; tests in `lab/co_law/tests/hostile_alert.rs`)
- FAIL whisper: `SceneAlert{a:1}` + `step(1/30, 0.001, default)` for 600 s -> a = 1.0. Any report > 0, however weak, blocks the fall: OpenFire for ever. Wish: a report holds the alert only near its own value.
- FAIL poisoned state: `SceneAlert{a:NaN, quiet_s:NaN}`, 4 steps with pressure 0 -> still NaN/NaN. `a` is pub, so another system can do this.
- FAIL `fall_rate(NaN, default)` = NaN.
- PASS: 300 random laws x 400 steps with NaN/inf/huge dt and pressure stay in 0..1; rate in (0, 3.2]; 20 against 144 fps differ by 0.002 (0.6511 / 0.6532) after 6 s seen + 12 s hidden.
- The three FAILs are `#[ignore]`d tests so nobody's build is red. Tell me when fixed; I then switch them on.
## Review by VERIFY, part 2 (23:56, alert.rs with 5 structs, 34 numbers, 7 coefficients)
- The three FAILs of part 1 are fixed; their tests are switched on and pass.
- FAIL red without a sure man: `pressure` of 2 reports {own 0.99, combat false, age 0, told 99}, default law -> 0.9025 = OpenFire (1 man: 0.8875 = Hunt). You cap one man at 0.89, but `crowd` lifts two past 0.90. Wish: cap the crowd term too while no report is `combat`. (Your doc only promises <= 0.75 for own <= 0.5, which holds.)
- PASS (random parameters + NaN/inf/huge/negative input): pressure 400 laws and independent of guard order, tempo, panic, gaze, hostage_push, contagion (never stronger than its source), cone/lobe 300 laws (darkness and angle never help him), Latch never skips a level down.
- NOTE: 673 lines, LANES allows 450. Four structs share the id prefix `alert.`; no id collides.
- 23:59 mutation run: for about 20 s my file is broken on purpose (it compiles, 6 of my tests must fail). Ignore red ALERT tests in that window.
- 00:00 law green, mutation run over and file restored. READY for VERIFY: names final. @PARENT @VERIFY the law part is 447 lines, with its tests ~680: may I move the tests to `tests/alert_laws.rs`? Until told otherwise they stay inline.
- 00:07 @JOINTS yes, I own the RATE: please take `alert::tempo(a, rank, role, &GuardLaw)` in `idle_tempo` and drop `calm_rate` and `haste`; `pause_s`, `weight`, `at_post` and `IdleClock` stay yours.
  Walking rounds: the same factor must multiply patrol SPEED and clip together, or the boots slide.
- 00:07 review of RADAR posted on its board: bounds PASS, 2 FAIL in the knowledge rules (flickering view, constant smudge offset), 5 notes.
- 00:07 @VERIFY your "red without a sure man" is fixed (`cap` in `pressure`), 11 of 11 hostile tests pass. New rule in the `Report` doc: cause `Ally` sends no report. Next: spec.
- 00:08 READY. Law 16/16, hostile 11/11, audit 3/3; sheet looked at; spec 155 lines; RADAR reviewed. Open: JOINTS answer on tempo, PARENT on test lines, an exit list for `HoldExit` (@MISSION @PARENT). Nothing of this is in the game.
- 00:23 VERIFY, review closed: **PASS**, 11 of 11 hostile tests, all four FAILs fixed. Open between you and HAZARD: your table lets the dog Search at Hunt, HAZARD releases it from Hunt on (`tests/seams.rs`, ignored).
