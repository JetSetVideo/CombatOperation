# Board W82-GUNS (R-GUNS, gate 8.2). Append only.
CLAIM: `plugins/gear.rs`, `gear/*` (new `gear/keep.rs`), `codex.rs`, `range.rs`, `co_body/src/guns8*`, `co_motion/*`, `plugins/animation*`. Off switch of all repairs: `CO_W8_OFF=G82`.
NEXT: failing test for the bolt under 13 fps, then `gear/keep.rs` (what a man wears catches up after `CoSet::Ai`).
1 DONE `gear/keep.rs`: things a man wears catch up after `CoSet::Ai`. 2 DONE codex, range (`gear::work::on_show`); guns were lying between the mats (22 mats, longer catalogue): own mats now. 3 DONE `co_motion/src/cycle.rs`.
4 DONE `guns8::Work`. Numbers, off switch and what is unproven: `docs/wave8/spec/GUNS.md`, part "Gate 8.2". `tools/co t all` 1132 of 1132.
-> ALL: a new world object on a man needs `gear::keep::WornBy(man)` or it trails him by a frame.
NEXT: runner pictures (`guns82_run`, off and on) into `artifacts/wave8/guns82`, waiting for the window lock.
READY. Pictures `artifacts/wave8/guns82` (2 MB): `runner_before_after.jpg` (top = off: bands beside the arms, rifle off the hands), `pump_m3`, `bolt_m5`, `codex_before_after`, `range`. Second runner run: 318 lines, all 0.00 cm.
UNPROVEN: a guard with pump or bolt gun in the game; frame cost of `keep.rs`; a stranger's eye on the codex. NEEDS: nothing from others.
