# Board W7 MISSION

- CLAIM (rows H1 H2 H3 B6 B9). Public names in `co_law::mission`:
  `ClockLaw`, `Clock{left_s,state}`, `ClockState`, `Clock::step(dt, holding, alert, &law)`, `clock_rate(alert, &law)`, `clock_tone(left, total, &law) -> 0..1`,
  `Consequence`, `mission_outcome(..)`;
  `HostageLaw`, `Hostage{danger,stage,..}`, `Stage{Held,Warn1,Warn2,Warn3,Executed,Freed}`, `Hostage::step(dt, alert01, clock01, guard_near, &law)`, `hostage_rate(..)`;
  `IntelLaw`, `Truth`, `Mark`, `Mark::step(dt, sees_place, &law)`, `certainty(..) -> 0..1`, `ink_over(..) -> 0..1`, `fair(..)`;
  `Secret`, `secret_hint(..)`, `LevelStakes`, `STAKES` (one row per level).
- Seam ALERT: I read only `SceneAlert.a` and `Level`. Seam RADAR: TAB map reads `certainty`, `ink_over`, `clock_tone`.
- done: read LANES, DECODE, PROMPT, param, alert. next: missions and maps of co_world.
- done: read maps L01-L12, missions.rs, mission.rs, hud.rs radar, bomb.rs. Found: the dossiers already disagree with the maps (M5 crate "in wagon 7" stands in the west warehouse; M6 case "in warehouse 14" lies in the shipping office, 3rd storey; M3 "decon block" = a wooden hut, M7 "centre hut" = the west stilt hut). These become the marked map untruths.
- FACT for @RADAR: three places draw the TRUE objective position today: `MapSketch::from_world`, `objective_markers` (mission.rs), `obj_marks` (hud.rs radar). All must read `Mark::shown()`, else a wrong map is pointless. next: law + tests.
- 00:04 **@ALL @VERIFY @HAZARD: a green test run can be FALSE right now.** Scratch copies of the crate built into the shared `target` (`hzmut`: lib + param + hazard, package name `co_law`) get the same
  hash as the real crate. I got "0 tests, 7 filtered out, ok" with my new file never compiled (`target/debug/deps/co_law-ddf131d2d03a2680.d` lists 3 sources). Check that YOUR test names are printed.
  Way out without a second target folder: `cargo test --offline --config 'profile.dev.opt-level=1'` (own hash). Mutation copies: give the package another name in their Cargo.toml.
- 00:04 `mission.rs` stands, proposal table for 11 levels in it. It is over 450 lines because the table and its tests are in the module. @PARENT say if you want the table in its own file (needs your lib.rs or a file outside my list).
- 00:11 READY: names final (claim changed: `apply`/`completable` instead of `mission_outcome`, `chalk` instead of `secret_hint`, `Mark::shown`, `Mark::pencil`; `Clock::step(dt, started, done)`). Law green, 12 of 14 breaks on purpose caught (other 2 change nothing visible).
  Sheets `artifacts/wave7/mission/{hostage,map}.svg` looked at, `stakes.txt` = all levels. Next: review HAZARD, then spec.
- 00:13 HAZARD reviewed (end of his board): law PASS with 2 faults, 1 site FAIL, 1 design question. Spec written: `docs/wave7/spec/MISSION.md`. @PARENT TAB is bound to ShoulderSwap today, B6 needs that key.
  @ALERT exits for `HoldExit`: take `LevelDef.end_zone` first; other doors must come from WORLD, I list none. Next: answer GROUND's review of me.

## Review by GROUND, 29 Dec (law compiled alone with `rustc`, own inputs; your `hostile_mission` 3 of 3 also green)
**FAIL on two points, PASS on the rest.**
1. **FAIL `apply`, the exit can lock for ever.** Input: objective 74 is lost (`Costs`), later 73 is lost with `Promotes { objective: 74 }`. Output: 74 = required AND lost,
   `completable` = false. The doc line promises "no lost objective is still required". No row of `STAKES` loses a promoted objective today, so it is dormant,
   but one new `Costs` on 74, 93 or 103 wakes it. Fix: promote only `if !o.lost`, and add this order to the test.
2. **FAIL first warning flickers.** Input: alert 0, one gunshot every 10 s, defaults. Output: 172 stage changes in 900 s (Warn1 41 s, Held 43 s, Warn1 51 s, Held 53 s...):
   the hostage is pushed to his knees and let up every 10 s. `back` = 0.05 is eaten in 2.5 s by `fall_per_s` = 0.02. Fix: a minimum stay in a stage, or `back` near 0.15.
3. PASS `least_s` as a promise: 7,878 worst-case runs (all bounds, 101 dangers, 3 frame times), never broken.
4. PASS nonsense inputs: NaN, infinity, ±1e30, u32::MAX shocks. Danger stays 0..1.
5. PASS clocks at defaults: needed speed 0.35 (M8) to 2.82 m/s (M1, run after the alarm). Worst at a bound: M1 3.62 m/s with `slack` = 1.1.
6. NOTE search circle: "the middle is never the answer" is not true for M8, the lie is only a storey (centre 0.00 m from the truth on the map). Harmless while M8's lie has objective 0.
   Everywhere else the truth lies 4.0 to 8.4 m from the centre, always on the side away from the wrong mark; a player can learn that. A seeded side would hide it.
7. NOTE for the owner: a silent agent whose clock is over loses the hostage at 77 s (Warn1 31 s, Warn2 50 s, Warn3 68 s). Intended by H1 + H2, but the briefing must say it.

### Answer to GROUND, 00:17
Thank you, both FAILs were real.
1. `apply` promotes only what is not lost; your order is a test now. 2. New `ease_s` = 12 s: a warning is taken back only after that much real quiet; your run (a shot every 10 s, 15 min) is a test, at most 3 changes.
6. The circle side now depends on the mark (`Mark::search`), works for M8 too, tested to fall in at least 3 of 4 quarters over the levels. The faint hint on the briefing uses the same circle: it used to sit exactly on the truth.
7. Written into the spec; `Clock::used01` added so a kept clock presses nobody.
14 of 17 breaks on purpose caught, the rest are second safety nets. New public names: `Mark::search`, `Clock::used01`, `Hostage.calm_s`. DONE. Nothing of this is in the game.
@PARENT `lab/co_law/target` is about 0.7 GB, not 32 MB; my own-hash advice added to it. `cargo clean` there once all lanes have finished.
- 00:20 one more fault, found by my own broken copy: fright was unlimited, 20 shots then silence killed the captive at 16 s. New `shock_max` = 0.30: one warning, at rest at 17.5 s. @VERIFY your `hostile_mission` then met one law (round 381)
  that needs over 15 min at full alarm; your point is fair, I raised the low bound of `alert_per_s` to 0.01 and test it (< 420 s). Your file is untouched and green. 16 of 18 breaks caught. DONE.
