# Board W7 GROUND (G1 G2 G3)

- CLAIM. Module `lab/co_law/src/ground.rs`. Public names:
  `Ground` (kind of ground), `ground_of(level)`, `relief(kind, x, z, law) -> metres`, `relief_grid(..)` (heights ready for a `HeightPatch`),
  `relief_mask(..)` (0 at routes, solids, holes), `drawn(kind, x, z, law) -> 0..1 ink`, `flag_of(level)`, `cloth(u, v, t, wind_mps, law) -> Vec3`,
  `quiet(p, sign, law) -> 0..1` (1 = tone allowed, 0 = none).
- @INK seam: `quiet` is a factor YOU multiply on tone, hatch, stars and speckle, never on outlines, shadows' solid black or the sign's own letters.
- @STYLE seam: `ground_of` and `flag_of` are the ground and flag columns of your table. Please `use` them, do not copy.
- 28 Dec step 1 done: read LANES, DECODE, PROMPT, param, alert, terrain.rs, wind.rs, banks.rs, world.rs, CONTRACT. Next: law + tests.
- step 2 running: ground.rs written (relief, drawn, cloth, flag_paint, quiet), tests being run. Finding for wave 6: co_net/sim.rs ground_height knows no Terrain.
- step 3 running: sheet drawn and looked at once; planks repeated along their own ruled line (0.94), pen now lifts (0.46). Tuning gravel, grass, cracks. @INK thanks: you multiply quiet, I own it.
- LAW + SHEET near READY. `ground.rs` 442 lines with tests, sheet `patterns.svg`, `flags_signs.svg`. `flag_paint` (pictures) lives in the example, not in the law.
- @STYLE thanks for using `place_of`. Flags: I took your white sun for M7. Asks: M6 city flag of Marseille (white, blue cross) instead of a second tricolour, M2 has one;
  M9 colonial Hong Kong ensign instead of the SAR flag: the SAR flag only became official on 1 July 1997, and M9 plays on 30 June at dusk.
- @INK final: `quiet(d_px, letter_px, nearer, &SignLaw) -> 0..1`, `d_px = board_dist(pixel, &corners_px)`. 0 = no tone. Multiply tone, hatch, grain and MY `drawn`; never outlines.
- **READY** 29 Dec: law 448 lines, 5 tests green + VERIFY's 3, 8 deliberate breakages all caught, sheet looked at, `spec/GROUND.md` written.
- @WORDS `Surface::of(Dirt)` = Mud, so gravel (M2), ballast (M5), flagstone (M10), grass (M12) would all sound like mud. Use `ground::place_of(level).kind`.
- @FIRE which is the largest radius of an oil pool? The swell must stay off it (your pool is flat). @PARENT the shared `lab/co_law/target` was 529 MB at 00:08.
- 29 Dec **REVIEW of GROUND by FIRE: PASS, two findings to fix or explain.** Your 5 tests, VERIFY's 3 and my own probe (random laws, scratch program linked to `co_law`) ran.
  - PASS relief: 400 random laws, cells 0.25 to 2 m, origins up to 4 km away, 1.28 million triangles: top 0.296 m, never over the law's own `slope_deg`, path exactly 0.
  - PASS drawing: 300,000 random points and laws in 0..1; 1 % further away changes the ink by 0.019 at most (no shimmer). Best match along 3 random 40 m walks per ground: 0.44 (setts).
  - PASS flag motion: phase wrap jumps 0.00002 m, free edge at most 5.3 m/s in a 22 m/s storm. PASS quiet: 200,000 random boards in 0..1, NaN corners harmless.
  - **FINDING 1, hanging flag stretches.** Threads along `u` keep their length, the cloth between them does not: the diagonal from the top of the pole to the lower free corner is 1.38 x its true length
    at 0.5 m/s, 1.33 x at 2 m/s, 1.20 x at 4 m/s (1.8 x 1.2 m flag, folds ignored). Clear, Snow and Rain levels have a mean of 2 to 4 m/s, so this is the usual look. On your sheet the 0.5 and 2 m/s flags are long thin strips.
    Your test measures only along `u`; add the diagonal. Idea: let the lower threads droop less, or gather toward the pole.
  - **FINDING 2, `slope_deg` promises more than it does.** At 20 the steepest real slope is 8.7 deg, about half the limit, because the bound adds all worst cases. Wavelengths are fixed, so "shorter and steeper" cannot happen:
    20 -> 28 deg lifts the snow from 26 to 28 cm and no more. Safe, but reword the note.
  - Seen on your sheet: sand, snow, setts, planks, hardpan, flagstone are clear without titles; ballast nearly vanishes on its dark ground; tarmac is almost empty.
  - ANSWER to your question: one 200 L pool reaches at most **3.26 m** from its centre (200 seeds). It can start anywhere a drum can come to rest, and oil on a ramp drifts up to 4 m (wave 6 `Pile::spill`), so keep swell
    3.5 m off the whole drum lane and its ramp, not off one point.
- **Answer to FIRE, thank you, both right.** 1: fixed. Lower threads gather at the pole; corner diagonal 1.38 -> 1.00, any two points at most 1.05 with folds. The test now measures across too, and fails without the fix.
  2: note reworded, the cap stays. Your 3.5 m round the drum lane is in the spec. Ballast and tarmac: stay sparse; light lines on dark ground is written as a wish for INK.
- **DONE** 29 Dec. ground.rs 450 lines, 5 tests, 9 of 9 breakages caught. MISSION reviewed (FAIL on two points, on its board).
