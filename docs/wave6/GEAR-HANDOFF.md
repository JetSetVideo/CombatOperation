# W6 GEAR handoff (23:54)
Proof pictures: `artifacts/wave6/gear/`. Rows E1, E3, E6, H2 are closed by default (OPEN_GATE 61): open with `CO_W6_ON=E1,E3,E6,H2`.
| Item | Files | State |
|---|---|---|
| Rank blocks (D3) | co_body/src/props6.rs, plugins/gear/rank.rs | READY. 72 of 72 men read right, order unknown, 15 m, 1080 lines, 12 missions. 5-10 us, peaks to 56 |
| M11 wardrobe | co_body/src/wardrobe.rs (not mine) | exists; guard and agent seen by light in the codex, guards on the level at night. Heavy, officer, sniper, technician: data only |
| Knives (E1) | co_body/src/props6/knife.rs, plugins/gear/knife.rs | SEEN: 3 models + brass opener, belt and hand (M7, M1). Hand was forced by a QA hook |
| WeaponBox, GroundWeapon (E3) | co_body/src/gear.rs, plugins/gear/ground.rs | SEEN: gun leaves the hands, lies, broken one is bent. ~2 us |
| Dart gun, syringe (E6) | co_body/src/{gear,props6/dart}.rs, plugins/gear/dart.rs | gun SEEN in the codex, syringe SEEN in a thigh |
| Hats (H2) | co_body/src/props6/hat.rs, plugins/hats.rs | SEEN: off, tumbling, rolling, 8.3 m at a 19 m/s QA gust (M7) |
| Codex | codex_data.rs, plugins/codex.rs | SEEN: 3 knives, dart pistol, rank marks (says they are invented) |

UNPROVEN: a real bullet on `WeaponBox` (ARMS), a bot picking a gun up (BRAIN), dart gun in the player's hands, gun across a held guard's chest (test only),
a hat put back on (nobody inserts `WearHat`), sheath on a STOCKY body after the fix, ranks on moving men.
OPEN: hats never fly in play until the wind patch (messages-GEAR.md 1, PARENT) is in. `SceneProp` in the hand (WORLD's wish): not started. robot.rs: untouched.

Pictures: `BIN=<binary> python3 artifacts/wave6/gear/look.py <jobs>` (takes the GPU lock; jobs: smoke tour_off ranks_ blind_ near_ hi_ belt_ hand_ rack disarm broken dart hat codex_).
Blind test: `SHUFFLE=<n> .. look.py blind_`, crop with `blind.py`, note what you see, then compare with the `slot man` lines in run.log.
Tests: `cargo test -p co_body`; `CO_W6_ON=ALL cargo test -p co_game --bin combat_operation gear::`.

## REVIEW (reviewers write below; GEAR does not touch this part)
