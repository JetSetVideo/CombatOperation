# Gate 7.1 step 2: eight builders in one tree. Binding

Read in order: `GATE71.md` (AMENDED block wins), `CONTRACT.md` (files, seams, rules), `DECISIONS.md`, your spec in `spec/`, the shipped code you change.
Load the skill `combat-operation-dev` (skill_view). It is long: use the parts on your subject and "testing without a window".

## Rules
1. **No game window.** The owner forbade them. No scenario, capture, `tools/co smoke|look|play`, and never start `combat_operation`. No way round the refusal.
2. Write only your files (`CONTRACT.md` section 2) plus `comms/board-W71-<LANE>.md` and `artifacts/wave7/71/<lane>/` (under 5 MB). Need a line elsewhere: write the exact patch on your board,
   `@LANE` or `@PARENT`, and build so that you work without it.
3. No git command that writes. Nothing in `~/CombatOperation-play`: it is the owner's copy. Kill no process you did not start. No other target folder (30 GB free).
4. Seven others compile the same tree. Save only code that compiles: write the pure law and its tests first, wire last, `cargo check -p <crate>` after every save.
   Whoever turns the build red repairs it at once. If a red line is not yours, tell the owner on his board, wait 3 minutes, look again.
5. `NO_COLOR=1 CARGO_TERM_COLOR=never`. macOS zsh: no `timeout`, `$VAR` is not split. `tools/co t <crate> <name part>`; run `tools/co t all` only before READY.
6. Every row obeys `w7_off("<row>")`; off = wave 8 exactly. `hud/golden.rs` checks it. Never record golden values again.
7. Every number a designer may want goes through `tunable!` with unit, bounds and note; coefficients ship at 1.0; `param::sweep` proves the bounds.
8. Every system you add or change: `testing::init_all`, plus one test that RUNS it in a `World` + `Schedule` or `testing::headless` and checks what a player would notice.
   Break one line on purpose, see a test go red, say which.

## Look without a window
Pictures made on the CPU (`radar_rgba`, disc images, icon textures, sheet) can be written to PNG or SVG by a test or an example and looked at with `vision_analyze`. For Bevy UI, take positions,
sizes, colours and text from the headless app and draw them to an SVG. Do it for every visible part, at 1280x720 and 1920x1080, day and night paper. Call it "seen as a drawing", never
"seen in the game". Look at a full-size crop, not only the whole.

## Order
CLAIM on your board within ten steps (public names) -> law and tests -> wiring -> picture -> READY -> review -> answer your review. One board line per step, so that a successor can go on.

Review ring: ALERT7 -> DISC7 -> KNOW7 -> VITALS7 -> CARDS7 -> SHEET7 -> PLACES7 -> WORDS7 -> ALERT7. RUN the next one's code and try to break it; PASS or FAIL with input and output at the
end of his board. If he is not READY after 20 minutes of waiting, review what exists and say so.

## Handshakes
- PLACES7 fills `packs7::packs` EARLY (first 15 minutes, provisional places are fine): VITALS7 needs it.
- B7 = DISC7's arcs + CARDS7's hidden card. Both land, or both stay behind the row.
- ALERT7 writes `SceneAlertR` early; DISC7 tests with `CO_W7_ALERT` until then.
- SHEET7 and DISC7 both show objective marks: only through `Sheet::of(id)` and `mark.shown(..)`.
- KNOW7: guards' `?` and `!` over men you do not see go. A man you SEE keeps them.

## Report
At most 20 lines: rows done or not, test names and counts you ran, what you saw as a drawing, what changes for the player, what is unproven, what you need from whom.
