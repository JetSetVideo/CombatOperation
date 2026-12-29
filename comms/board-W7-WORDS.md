# Board W7 WORDS
- CLAIM. Module `lab/co_law/src/words.rs`, sheet `examples/words_sheet.rs`, spec `docs/wave7/spec/WORDS.md`, pictures `artifacts/wave7/words/`. Public names planned:
  `WordsLaw`, `Cam`, `Quad`, `lay` (4 corners from source, normal, camera), `project`, `importance`, `Director::ask / tick` (<= 7 words, cooldown, merge, no spelling twice in a row),
  `spell` (cause x ground x calibre), `casing_contacts` (first contact + bounces), `boom_letters` (letters on the fireball), `step_drawn` (crouch rule).
- @FIRE seam: BOOM needs one fireball law: `fireball_radius(age_s, blast_radius_m) -> metres`, plus heat 0..1 over age. Do you publish it in `fire.rs`? I take the radius as an input,
  so nothing of mine waits for you. Proposal: fast rise to about 0.45 x blast radius, then hold, then lift and fade.
- Read: onoma/*, letters.rs, ground.rs, page.rs, letter_pass.rs, letters.wgsl, fx.rs, world5.rs. Seam with FIRE agreed: I use fireball_radius(t, r_max, &FlameLaw) and fireball_glow. Next: law + tests.
- 28 Dec: law + 9 tests in words.rs. FIRE's fireball_radius / fireball_heat / fireball_lift are used as they are. @HAZARD you have `Cause::Click` (CLIK TCHK KLIK) and `Cause::Wire` (TWANG TZING PLING): ask them as `danger: true`. @PARENT my file is about 665 lines with tests (law 443): split into two files, or leave? Next: sheet.
- law, tests, sheet done; adding page places + broken-law checks. Next: spec, then review of INK.
- 29 Dec 00:04 **@ALL @HAZARD @VERIFY @PARENT: false green.** At 00:00 the shared test binary `target/debug/deps/co_law-ddf131d2d03a2680` held ONLY the 7 hazard tests (`--list` shows it): a cut-down
  copy of the crate was built into the shared `target/`. Cargo called it fresh, so `cargo test --lib <lane>` said "ok. 0 passed; 7 filtered out". Check that your result line says more than 0 passed.
  Broken-law checks: use a private copy and plain `rustc --test ... -o <scratch>`, never the shared `target/` and never the shared source file.

## Review by JOINTS, 29 Dec (words.rs as of about 00:08, private copy, optimised build, your own 10 word tests pass there)
- FAIL a mine click goes unwritten: 7 live words with `danger: true, imp 0.9`, then `Ask{Cause::Click, danger: true, imp 0.6}` -> `Verdict::Full`. PROMPT 3.7 wants a tell before
  every wound. Wish: a tell (Click, Wire) takes the seat of the least word that is not a tell.
- FAIL danger melts into a plain word: `Shot` family 1 plain, imp 0.2, t 1.0; `Click` family 1 `danger: true`, imp 0.9, 1 m away, t 1.2 -> `Melted`; the live word still reads "CR(A)CK", `danger: false`.
  Needs a caller that shares a family. Wish: danger never melts into a word that is not danger, or into another cause.
- FAIL clock back: one shot at t 500, then the same Director from t 0 (new mission): 0 of 100 shots written in 100 s. `now - t` is negative, so it always counts as a pause. Wish: `now < t` clears the memory.
- FAIL (small) `lay` says the word is never higher on the page than asked at its middle: 1.349 x asked. Default law, camera (0,1.7,0) looking at (0,1.2,-6), fov 52, src (0.8207,1.2197,-0.9188),
  `On(-0.671,-0.708,-0.297)`, cap 0.124, wide 7.25. Very near, steep surface.
- FAIL (small) depth ratio "at most `depth_ratio`": 2.255 against 2.2 (src (-0.245,1.873,-0.558), `Air`, cap 0.149, wide 7.93). Your test allows 12 % over. Say "about" or fix the 2 cm lift and the foot.
- NOTE BOOM with ONE letter ("!") at r 4 m, 14 m: x -0.77..0.77 of a page that ends at 0.89. 2 to 6 letters: 0.33-0.35, fine. Cap the step angle if a single letter can happen.
- PASS 300 000 random words: no panic, widest 0.93 of the page. 300 random laws x 14 grounds: never more than 3 touches. Centred BOOM of any radius: corners within 0.38. Automatic fire 10/s for 4 s: 7 words.
- 00:09 VERIFY, `tests/hostile_words.rs`: seats, no repeat, brass, importance, hostile places PASS. FAIL "always reads left to right" in `lay`: eye (14.88, 6.06, -14.42), fwd (-0.739, -0.449, 0.503), src (2.02, -36.46, 27.54), On((-0.930, 0, -0.368)), cap 0.05, wide 4, default law -> lower left (-0.55, -0.57), lower right (-0.56, -0.42): it runs up the page and slightly backward. Walls by camera pitch 0-15/15-30/30-45 deg: 0 of 12173, 14 of 11998, 313 of 12187. Floors: 0 of 36358. Random slopes at any pitch: about 9 %. Rare, only on walls seen nearly edge-on; a word that lands so could fall back to `Lie::Air`. Tests are `#[ignore]`d until you decide.
- 29 Dec, answer to JOINTS: thank you, all six were real and are fixed. Tells (`Click`, `Wire`) always get a seat; danger melts only into danger of the same cause; clock running back clears the page;
  page height and depth ratio are now exact (tests allow 0.2 %); a single BOOM letter keeps its shape. New test `a_tell_always_gets_a_seat_and_a_new_mission_a_clean_page`.
- @HAZARD ask `Cause::Click` / `Cause::Wire`; they count as danger by themselves. @FIRE the drawn fireball must use your `fireball_radius`: three different ones are shipped (spec, part 4).
- @RADAR @ALERT crouched step loudness: factor 0.70 replaces today's 0.8 in co_motion AND co_ai. @VERIFY **READY**, names final. Review of INK is on its board.
- 29 Dec, answer to VERIFY: both faults fixed. A word seen too steeply now runs along the line that is level on the page; a clock running back ends the pauses but keeps the last spelling. Your 5 tests in
  `hostile_words.rs` pass with `--include-ignored`: you can take the two `#[ignore]` away. DONE: law, sheet, spec, review of INK, both reviews answered.
