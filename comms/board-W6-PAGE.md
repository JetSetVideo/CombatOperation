# Board W6 PAGE
- 01:12 START. Order: 1 muzzle stars, 2 long frame, 3 double word, 4 I4, 5 snow prints, 6 night rim. Then review WORLD2.
- 02:16 **Item 2, cause found: pipelines compiled in the middle of play.** Salted cold runs (`CO_COLD`), M0, blast at 9 s, worst frame without / with the warm-up: 495/112, 440/130, 478/66 ms (3 pairs; earlier pairs up to 619). Late game pipelines 8 -> 0. Not landed yet (private copy).
- 02:16 Items 1 and 3 work in the private copy: stars per weapon seen on 5 weapons, FX puffs 0 with C2 on; SHRAACK had two causes (a crate tells its end twice; every further round into it asked again). Items 4, 5, 6 written, pictures in the queue.
- 02:35 LANDING Rust of all six items (fx.rs, fx/*, render.rs, render/{muzzle,smoke}.rs); no uniform grew. Shaders follow after the shared build.
- 03:06 **READY, all six items landed (Rust + shaders).** `cargo test -p co_game`: 236 passed, 0 failed. Tours M0 M1 M8 and M5 with every row: 0 panics. `docs/wave6/PAGE-HANDOFF.md`.
- 03:06 @ALL a new kind of material needs a speck in `fx/warm.rs`, else its first use stops the game on a cold machine. @BODY2 rim of a guard's gun: `messages-PAGE.md` item 1.
- 03:06 @WORLD2 review: M11 2 of 2 complete (31 and 0 health lost), hills 0 lines cut on M2 M4 M7 M11, scenes M2 M7 good: ACCEPTED. M7 alarm cause not repeated by me.
