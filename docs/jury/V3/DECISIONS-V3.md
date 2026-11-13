# DECISIONS — Jury V3 (gate after wave 3)

Scores `scores-J21..J30.md`, tally `tally.json`. Result: FAIL (1 PASS: J23 letterer / 9 FAIL).
| axis | V1 | V2 | V3 | V3 min |
|---|---|---|---|---|
| art | 3 | 4 | **4** | 3 |
| readability | 3 | 3 | 3 | 3 |
| craft | 2.5 | 3 | 3 | 3 |
| atmosphere | 3 | 3.5 | **4** | 3 |
| gameplay-feel | 3 | 3 | 3 | 3 |
Levels V3: M0 3.4 · M1 3.4 · M2 3.0 · M3 3.4 · M4 3.4 · M5 3.0 · M6 3.5 · M7 3.5 · M8 3.4 · M9 3.4 · M10 3.4.
No juror scored any axis below 3. Praised: colour identity per level (85–99 % single-hue band on 6 levels), XIII strip
(3 inked panels, PAF!/THUD), intros as BD panels (M1 scored 5), feet planted everywhere, settings screen (4/5),
period research + matricules (11/11 verified again), flash white-out, thermal keeps ink, smoke inked.

## Fixed by PARENT at this gate (commit 6e73216)
- REAL GAMEPLAY BUG (third-person parallax): the reticle ray ignored bodies, so aiming at an enemy put the target point
  on the wall/ground behind him and rounds from the shoulder passed beside him (V2+V3: 0 hits on 67 pistol shots on
  M3/M6/M9, most in dirt). The reticle ray now stops on enemy hit boxes: passive re-test 7 hits / 21 shots.
- Reel runs in god mode (M2's agent died at 12.8 s → 4 of 9 frames were the Mission Failed screen, cited by 6 jurors).

## Consensus fixes (≥ 2 jurors) → wave 4
| id | fix | jurors | owner |
|---|---|---|---|
| H1 | Two hands on SMGs / short guns in every pose incl. sprint + crouched sneak; sprint pose (lean, knee drive, weapon at port arms, never missing from the hands); pistols at full extension when aiming; rifle stock in the shoulder pocket at ADS (grip_front_2 butt at mid-chest) | J24 J26 J28 J30 | MOTION5 (+CHAR4) |
| H2 | Hip reticle must scale with spread (today a fixed 5×50 px dash at 10° and 15°) and stay visible while sprinting; HUD must not disappear while the XIII strip is up; damage feedback on every hit (vignette + direction), not only on M8 | J27 J26 | FXHUD5 |
| H3 | Strip variety: sound words per weapon, 2–4 panels, varied widths/tilt; panel 1 shows the FACE (not back of helmet) | J23 J21 | FXHUD5 (+CHAR4 faces) |
| H4 | Camera: player 45–55 % of frame height (today 60–83 %), threat kept in shot when returning fire, look-up actually tilts, player stays on one shoulder unless blocked, sprint FOV kick everywhere, intro ends on a visible in-engine move to the shoulder | J26 J30 | CAMERA4 |
| H5 | Ink/tone follow form and light: hatching/dots denser in shadow, follow surfaces, fade with distance; paper grain + brush texture in skies; M8 halo → lit-side rim like M1; tapered silhouettes | J21 J22 | INK4 |
| H6 | Night + light: M5 needs lamp pools + shadows, nights reach true black in shadow masses, light pools in flat cel bands (no radial gradient rings), flash recovery ≤ 0.5 s, AA on thin lines/grids (moiré M1/M8), M9 "Golden" accent | J22 J25 | RENDER4 |
| H7 | Hands read as fingers at play scale; shotgun pump + tube visible; AK support hand; no sling clipping into the chest; fallen bodies don't clip props; M8 agent costume period-correct (no neon trim) | J24 J28 J29 | CHAR4 |
| H8 | Enemies use cover (M8 desks/pillars), are visible before they shoot the player (M5/M10 took fire with no enemy in shot), distant enemies readable | J30 J25 J24 | TACTICS3 (+RENDER4 contrast) |
| H9 | Playable heights: M10 rooftops reachable on the scripted route, M7 tower not hidden by the radar, M8/M9 vertical routes visible | J30 J26 | SETS4 (M8–M10) |

## Owner questions (still open)
- D3: 0-shot runs keep 100 % accuracy (ghost-run rule).
- Perf certification needs ~5 minutes with no screen recorder / Chrome GPU load (V3 frame times unverifiable).
