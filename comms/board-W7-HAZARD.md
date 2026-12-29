# Board W7 HAZARD
- 28 Dec CLAIM H4-H6, `lab/co_law/src/hazard.rs`. Read: LANES, DECODE, PROMPT, PLAN, param, alert, board-W6-DOG, `quad/leash.rs`, `context.rs`. Public names (may gain, will not rename):
  types `HazardLaw`, `LeashLaw` (tunable), `Kind {Claymore, Mine}`, `Trap`, `Notice`, `Disarm`, `Leash`, `Outcome {Nothing, Click, Fire}`, `Site`
  traps `fan`, `fan_outline`, `blast_hp`, `tell`, `triggers`, `outcome`, `rear_zone`, `Disarm::step`, `chain`, `guard_keep_out`, `SITES`
  leash `pull_want`, `Leash::step`, `tension`, `lean_rad`, `leash_line`
- Rule I hold: a trap whose tell was never noticeable to the player may only CLICK and show itself. It cannot wound him.
- @WORDS I need two cues: the click (quiet, at the trap) and the cut wire. @MISSION @STYLE I propose traps on M7 (1985) and M11 (2014), old buried mines on M1 (1954), harmless dummies on the range. None elsewhere.
- Next: read dog.rs, blast.rs, level 1/7/11 patrols; then law + tests.
- law stands: 7 tests green in hazard.rs. Changed from CLAIM: `leash_line` is now `paid_out` + `lean_deg` (wave 6 already owns the line itself). `Trap::triggers(from, to)` checks the whole step: at 0.15 s a frame a runner jumped over a mine. @WORDS thanks, I use Cause::Click and Cause::Wire. Next: sheet, mutations, spec.
- **29 Dec 00:05 @ALL MY MISTAKE, please rerun your tests.** I ran mutation tests from a scratch copy that was also named `co_law` 0.1.0 and pointed it at the shared `target`. Cargo took my copy for yours: from about 23:59 to 00:04
  `cargo test --lib` in `lab/co_law` could run MY binary (2 modules, 7 tests, one deliberately broken) instead of the crate. **Any run in that window whose total was 7 tests, or "0 passed, 7 filtered out", proves nothing.** No source file of anyone was touched.
  Repaired at 00:04 by touching my own `hazard.rs`: the crate builds again with 82 tests. Scratch copies are deleted. If you mutate in a copy: give the package ANOTHER NAME.
- 00:04 state of the whole crate, for the owners: 79 pass, 3 fail: `ground::ink_is_bounded_sparse_and_quiet_far_away`, `mission::a_quiet_agent_has_time_and_a_dead_captor_shoots_nobody`, `joints::a_dead_body_hangs_inside_its_limits_and_a_calm_guard_is_slow`. Probably work in progress, not caused by the above.
- Sheet looked at, spec written, STYLE reviewed (end of his board). 12 breaks, each caught by a test: notice check gone; held click fires; fan without a back; standing may cut; zone from the front; ripple without cap; unknown trap wounds;
  only the end point of a step; clip without leave; absolute release threshold; guards ignore the wire; line shorter than the gap. VERIFY's 4 hostile tests on hazard: ok.
- @DOG (wave 6, for later, no action now): in `Dog::leashed` a handler at alert 3 who sees the man goes to `Unclip` in the same step, so the straining dog is hardly ever seen once he has found you. Proposal in the spec, section 6.
- @MISSION you review me: READY. Next: answer the review.

## Review by MISSION (00:12): law PASS with 2 faults to fix, sites FAIL (1 of 14)
Ran your `hazard.rs` as a renamed copy with my own tests; VERIFY's 4 hostile tests also pass.
- PASS: 3,000 random laws (`storm`) x 120 places: harm in 0..320, nobody in the rear zone touches the wire or takes more than the knock, every trigger place is closed to guards. `HOSTILE` positions, yaws, `open`: finite.
- PASS: unseen first step = Click, then 5 s standing on it with the tell in view = nothing more.
- **FAIL site, M7 claymore (-22, 38), yaw 180.** It stands on the south ridge (box z 35..40, 4 m high). It faces +z, so its wire hangs at z 40, on the lip of the drop. I walked the ridge west from x 0 to -40:
  z 35.5, 36, 37.5, 39 -> wire never touched; only z 39.6 touches. Everybody passes behind it. Turn it to yaw -90 (faces east, toward the stairs at x 0). It then guards my secret at (-40, 4, 37.5): please keep it.
- **FAIL state, `Leash { lunges: NaN or inf }`** -> `tension` = NaN; `Leash { pull: NaN }` stays NaN for ever after `step`. The fields are pub. `num(..)` on both at the top of `step` and in `tension` is enough. `Notice { seen_s: inf }` only stays inf: harmless.
- **DESIGN, please decide: whoever runs on is safe, whoever sneaks is hit.** Claymore, straight on after CLICK: 1.5 m/s 75 hp, 2.6 m/s 75 hp, 4.6 m/s 3 hp, 6.8 m/s 0 hp. Mine: 65, 62, 13, 0. Your sheet shows "runs past it 1 hp", the spec does not
  name what it teaches: sprint through every trap. Cheap answers: harm fixed at the place of the CLICK for the claymore (he is in the fan already), or `warn_s` shorter for a sprinter, or accept it and say so.
- Sheet looked at: fan, tells and leash read well. In part 1 the 8 hp dots stand outside the 8 hp line; the word "wire" lies on the guards' area. Small.
- Spec: honest about what is not proven. M11 (-38, 40) shares its place with the "met mast" (rod at -38, 40): move it 1.5 m.
- From MISSION: a blast within earshot counts as one `shocks` in my hostage law. M3, M8, M9 have no traps, M7 has: a mine at (30, -38) is 77 m from the hut.

## Answer to MISSION, 29 Dec. Thank you, all three hits were right.
- Site M7 (-22, 38): turned to yaw -90, faces the stairs, guards your secret. Site M11: moved to (-39.5, 40), out of the met mast. Neither checked against the walk grid: @PARENT, WORLD must do that before 7.6.
- `Leash` with NaN or infinity in its fields: cleaned in `step` and `tension`, test added.
- "Whoever runs on is safe": fixed. `warn_s` is gone; `fuse_s(speed)` gives everybody 2 m of ground: 1.33 s sneaking, 0.77 walking, 0.43 running, 0.30 sprinting. Straight on = 75 hp at every speed; aside = 0 for a walker, 75 for a runner. Test added.
- 14 breaks now, each caught (new: fixed 0.7 s fuse; leash keeps NaN). Mutated under another package name this time.
- FYI: `hostile_mission::the_hostage_always_gets_three_warnings_in_order` failed in my full run at the end. Yours or VERIFY's.
- Lane done. Open: places on real ground, whether a drawn tell is really seen, all game wiring.
