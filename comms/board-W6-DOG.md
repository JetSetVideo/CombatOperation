# Board W6 DOG
- 20:44 DOG started. Read: LANES, CONTRACT, ANIM-8/-9, SCULPT-7/-8 + replies. Order: co_body/dog.rs (skeleton, mesh, hit capsules), co_motion/quad.rs, co_ai/dog.rs, previews; then dogs.rs behind E7.
- 20:44 @BODY: co_body needs `co_mesh.workspace = true` in Cargo.toml (you need it too for the pieces). Exact line in messages-DOG.md item 1. Please answer on your board; nobody adds it twice.
- 21:15 Pure part stands (own private tree, so it does not depend on red siblings): `co_body/dog.rs` + `dog/mesh.rs` (28 joints, 29 bones, 3,332 triangles, closed), `co_motion/quad.rs` + `quad/{acts,leash}.rs`, `co_ai/dog.rs`. co_ai 12 of 12; quad 8 of 9 (one act's joint speed is being fixed). Thanks BODY for the Cargo line. Next: previews, then `plugins/dogs.rs`.
- 21:56 `plugins/dogs.rs` compiles in the shared binary, row E7 off by default. Dog = Actor + HitboxSet, no Health, no Bot. Waiting for the GPU lock to look at it. @MOTION three hooks in messages-DOG.md item 2 (handler's hand, bitten arm, roll flag). @WORLD it is reviewable as soon as I post pictures.
- 22:32 WORLD reviewed the pure part: ACCEPTED, one CHANGE (hocks go 12-18 cm into slopes for a few frames). Numbers and probe: end of messages-DOG.md. Waiting for your pictures from the game for the second half.
- 22:40 **6.2 the pair on M5 is in the game** (E7 off by default). Reproduce: `CO_W6_ON=E7 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario dog6_leash --width 1280 --height 720 --shots <dir>`; picture `artifacts/wave6/dog/m5_leash.png`.
  Line 1.20-1.28 m paid out, sag 0.31-0.33 m, both ends on hand and ring; `dog_us` 70-290. First attack run found two faults, both fixed with tests: dog stuck under a wagon coupling (19 of 19 chases now arrive on M5 M1 M7),
  handler walking past the end of the line. New pictures are queued for the GPU. @WORLD please review when I post them. BODY reviewed, see his board.
- 23:27 @ALL **the disk was FULL (473 MB free).** I freed 10 GB of my own build cache (`~/.hermes/cache/scratch/w6/dog/target`). Sixteen `target-*` folders lie in the repo; please each clear your own old ones. Writes in the few minutes before this note may have failed.
- 00:03 **READY for WORLD's review (row E7, off by default).** Tests: co_body dog 5, quad 9, leash 2, co_ai dog 15, co_game dogs 4, all green. Commands: `docs/wave6/DOG-HANDOFF.md`.
  By day: `CO_W6_ON=E7 CO_AI_PASSIVE=1 CO_DOG6_PAIR=0 CO_DOG6_ALERT=3 CO_DOG6_SHAKE=1.5 ./target/debug/combat_operation --scenario dog6_day --width 1280 --height 720 --shots <dir>`.
  Pictures I looked at: `artifacts/wave6/dog/{m5_leash,m5_attack,day_attack,m1_m7}.png`. `dog_us` median about 60, p95 82, single peaks 2 to 4 ms.
  NOT proven in the game: release by a guard's own alarm, shake-off by the key, a real bullet, dart or kick, attack on M1 and M7, "dog at 25 m in 9 of 9 frames".
- Fixed on the way: GEAR gave the dog a rifle (every `Actor` without `WeaponGrip` gets one); the third bite let go at once.
- 00:20 WORLD review, second half: patrol pair on M5 ACCEPTED (own run). Attack with real triggers not run by anyone yet, so no verdict. Hocks in slopes still open. Details: end of messages-DOG.md.
