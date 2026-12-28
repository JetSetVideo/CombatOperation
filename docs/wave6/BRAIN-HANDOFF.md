# BRAIN hand-off (updated after every step, last 23:24)
## Done
Gate 6.1 (on): D2 challenge (`co_ai::challenge`), D3 ranks (`rank`), D1 shadow (`shadow`, `cast_shadows` in bots.rs), eyes / gun split, one alarm runner, threat budget (`threat`).
Later rows, built, unit-tested, CLOSED until the parent opens them: E1/E5 a held or stunned comrade, E6 bodies and sleepers (`body`), E4 disarmed tree (`disarm`), H1 scenes (`co_motion::idle`), H2 hat fetch. Glue: `plugins/bots/six.rs`.
## Numbers
- HALT to first aimed round, M0, 12 m, day: 2.47 / 2.14 / 1.20 s (Recruit / Regular / Veteran). Table for all cases: `artifacts/ai/timing_table.md`.
- D1: Recruit and Veteran first react with sight peak 0.00; `brain6_shadow_hidden` and `CO_W6_OFF=D1`: no reaction. The Regular run had one glimpse (0.07), so it is no proof.
- Missions, last build: M1 235 s B 4521 pts, M5 279 s B and 288 s B, all with 0 damage (baseline: 235 s B, 278 s B). M4 248 s A, one build earlier. Before the Recruit fix: M1 C, M5 DEAD at 70 s.
- Tests: co_game 189, co_ai 94 (+1), co_motion lib 15. All rows on (`CO_W6_ON=ALL`): 3 s tour without panic, one build before the hat fetch.
## DEVIATION from STEALTH-replies section C
`RANK_COVER` Recruit "only once hit" -> "once hit, or after his first aimed burst" (`RECRUIT_BURSTS`). Without it M5's passive route dies 5.2 s after HALT.
## Commands
- `CARGO_TARGET_DIR=target-brain cargo test -p co_ai`
- `CARGO_TARGET_DIR=target-brain cargo test -p co_game plugins::bots -- --nocapture` (lines REAL ALARM EIGHT OPEN BODY SLEEPER TROUBLE DISARMED SCENE HAT)
- `CARGO_TARGET_DIR=target-brain cargo test -p co_motion --lib idle::`
- Shadow: `CO_BRAIN6_GUARD=2.4,-4,180,14 CO_BRAIN6_RANK=0 combat_operation --scenario brain6_shadow --duration 27`; control `brain6_shadow_hidden`, or `CO_W6_OFF=D1`.
- Challenge: `CO_BRAIN6_GUARD=0,10,180 CO_BRAIN6_RANK=0|1|2 --scenario brain6_challenge`.
- Later rows: `CO_W6_ON=H1 --scenario brain6_scene`; `CO_W6_ON=E6 CO_W6_CONDITION=asleep@4,60 CO_AI_PASSIVE=1 --scenario brain6_watch`; `CO_W6_ON=E3,E4 CO_GEAR6_DISARM=5 CO_BRAIN6_GUARD=0,10,180 CO_BRAIN6_RANK=1 --scenario brain6_challenge --duration 16`.
## Open
- An unarmed man who runs at the agent (`Plan::Melee`) has no blow yet: nothing in the game lets a guard hurt the player by hand.
- H2, E1 and E5 reactions seen only in tests, not in a window. Missing-man rule, footprints, dead lamps (section C) not built.
- M8 (344 s) is longer than the 5 minutes of the GPU rule: not run. M10 / M11 not run.
- Waking a sleeper has no drawn word (`CueId` has only `Shout` = HALT).
