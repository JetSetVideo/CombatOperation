# Idle scenes, H1 (data by WORLD, played by BRAIN)

`LevelDef.scenes` (types in `co_world/src/def.rs`, data in `co_world/src/maps/scenes.rs`), one per level 0 to 11. Seconds count from the moment all
actors stand on their spots. `loop_s` = one round, then `gap_s` of normal patrol. Print walks and sight lines:
`cargo test -p co_world scenes -- --nocapture`.

## For the player of the scene (BRAIN)
- An actor's `at` is NOT always his patrol stop: he walks there (0 to 16 m, M2 40 m along his own beat). Cover posts must not pull him off it.
- `SceneAct::fallback()` gives an existing act for `HatOff` (M6) and `Boot` (M3) until those poses exist.
- `opening` = the seconds in which the player has his chance. Costs of each act are STEALTH's table, not in this data.
- `word` = one small drawn word (M9 the water, M10 the tea, M11 the mooring line), for `SoundCue`.
- Set pieces are props whose tag starts with `scene ` (brazier, coals, mirror, tray, vent, awning, lean-to). No colliders, no lights.

## Changes against the council's table, all because of the map
| M | Council | Now | Why |
|---|---|---|---|
| 2 | leans on the balustrade at (0, 28) | leans on his cover block at (-40, 28), looks north-east | no balustrade within 8 m of (0, 28); here his back is to the garden path |
| 3 | crate at (0, 45) | end of the boardwalk (0, 39.6), looks east | his back is to the mangroves, where the route runs |
| 6 | dealer mid deck (63, 0) | at the west rail (55.7, 0.5) | nobody on the quay could see him mid deck |
| 7 | shelter at (0, 8) | lean-to against the ridge (-8, 13.9) | no roof stands near (0, 8); the player comes down the steps 8 m behind him |
| 8 | vent at (0, 30) | (3, 34.9), guard faces south | on his own beat |
| 9 | (0, 40), open street | awning on the mall front (-12, 31.4), the civilian steps out to him | no awning existed |

Not played in the game yet: that needs row H1 in `bots.rs` and the poses in `co_motion/idle.rs`.
