# HERO handoff (wave 6, round three)

SEEN = a picture I looked at. TEST = a test. UNPROVEN = not run. No git writes. Pictures: `artifacts/wave6/hero/`.

## Built
| # | What | Where | State |
|---|---|---|---|
| 1 | The agent, man and woman, wears the one-piece skin: two ring tables `HERO` on his old skeleton | `co_mesh/body.rs`, `co_body/bodies.rs` (`hero`, `BODIES`, `HERO_MAN`), `rig/soldier.rs::cast_agent`, `rig.rs` | SEEN front, side, back, aim, crouch, roll, knife, hostage, bomb on M0; outfits M0 to M11 (back view of M10: camera in a wall, not seen) |
| 1b | His hit boxes: `Fit::BEST[3]` (man), `[4]` (woman) | `co_body/soldier_boxes.rs`, `tests/drawn_boxes.rs`, `motion_poses.txt`, `motion_poses_unseen.txt` | TEST, below |
| 2 | A guard's gun and what he holds: root `GearItemFoe`, guards' night rim | `gear.rs`, `gear/hold.rs`, `render.rs` (`foe_root`) | SEEN on M5 |
| 3 | The dog at night: shining eyes, pale collar band, rim unchanged | `render/beast.rs` | SEEN on M5 front (13 to 10 m) and play view (12 m), M1 |

Off switches: `CO_RIG=rigid` (old pieces, SEEN), `CO_W6_OFF=A2` (wave 5 body, ran), `CO_BEAST=0` (dog as before).

## Numbers
- Tests: `co_mesh` + `co_body` + `co_motion` 223 passed; `co_game` 244 passed with `CO_W6_ON=ALL` and 244 with rows closed.
- Hit boxes against the drawn body: tuned poses worst 3.00 % (limit 3), 36 unseen poses mean 2.59 %, worst 3.08 % (man, crouch-walk), 3 over 3 % (limit 3.5). No limit lowered.
- Target area against the old agent: man hanging +5.7 %, with rifle +7.0 %, crouched +3.5 %; woman -1.6 %, +0.4 %, -2.4 %. The man is a little easier to hit.
- Height, speed, health: untouched. NOT untouched: poses. MOTION recognises a soldier's body by `index_of`: arms up to 12 cm (they hold the gun round the new flesh), head and firing shoulder 2.5 cm at the sights. Legs and steps the same.
- MOTION's 500 rifle cases on the agent, run from a scratch copy: player's placement 0 misses, man and woman. Guards' cheap placement: 1 miss (man, sn762 fire, butt 5.1 cm, limit 5.0); the agent never uses it.
- MOTION's thrown, sleep, dog-line tests on the new agent (same copy): all pass.
- Dog, share of his screen box at 13 to 10 m, same binary: green rim 12 to 16 % before, 12 to 13 % after; pale marks 0.02 to 0.10 % before, 1.0 to 1.6 % after. `beast_us` 5 to 13 us. By day no eye shines (`beast_eyes` 0).

## Learned
- Never fill a night figure with colour: the ink pass draws the light contour round DARK figures only. The fill cost the dog his outline (green 14 % -> 5 %). Dropped, `cel.wgsl` is as in HEAD.
- A flat list of files given to `ls` is sorted: "new" lands above "old". Give `sheet.py` the files directly.
- The agent's dead body is on screen for under 0.4 s before the results page.

## Unproven
- The dead agent in the game (seen only in the offline viewer, `thrown_dead_offline.png`). Net players with the new body. Woman aiming and crouching in the game (offline viewer only).
- Frame times: not measured, by the rules of this wave.
- The dog from the side at 12 m with a free camera: a wagon stood in the way.

## Remains
- MOTION's tests still take the OLD agent: patch in `artifacts/wave6/messages-HERO.md`.

## Review of BALANCE (run by me)
| What | Run | Result |
|---|---|---|
| Shot and strike | `he_turns_to_the_shooter_not_to_the_hole` | turns to the shot in all 3 orders, to the hole if the shot is too quiet: accepted |
| Leaves both ways | `leaves_hide_the_agent_too` | hidden at 12 m: Unaware; at 2.5 m or in Combat: seen: accepted as a rule |
| Leaves on M7 | `mission_7_run`, 105 s, `S3` on and off | 100 clumps loaded, 0 views denied, no alarm in either: live effect NOT PROVEN |
| Released prisoner | `a_released_prisoner_flees_and_rings_nothing` | 46 m away, no alarm, no shout: accepted |
| M4 and M7 alarms | their work was still running | NOT REVIEWED |

Reproduce: `python3 artifacts/wave6/hero/look.py views dog12 dog12play roll` (takes the GPU lock; `DRY=1` lists), then `sheet.py`, `dogpx.py`.
