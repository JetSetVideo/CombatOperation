# INKPERF proof sheet (gate 6.0) - M1 Pro, 3200x1800 unless stated, strict A/B/A, no screenshots in timed runs

## Frame time, static view, p50 ms, old -> new (ink + night fix together)
| level | old | new | old spread |
|---|---|---|---|
| M0 | 12.3 | 9.7 | 0.09 |
| M1 night | 15.3 | 13.6 | 0.06 |
| M4 night | 14.9 | 12.8 | 0.06 |
| M5 night | 15.9 | 13.6 | 0.06 |
| M7 | 15.7 | 13.0 | 0.31 |
| M8 night (delivered values) | 16.0 | 14.6 | 0.06 |
| M9 | 14.6 | 12.4 | 0.10 |
| M11 night | 16.2 | 14.4 | 0.05 |
| tour M0 | 12.3 | 9.5 | 0.15 |
| tour M1 night | 15.4 | 13.7 | 0.06 |
M8 was retuned last; only its row and the tours use the delivered values. Machine load 3.5-7: valid as pairs, not as "clean" absolutes.

## Ink pass alone (against a copy-only pass), ms, old -> new. Goal 2.5
M0 5.04 -> 2.11 **met** | M5 5.68 -> 2.67 missed | M1 5.52 -> 3.22 missed | M8 5.23 -> 3.18 missed (new cel, before its last retune)
M9 6.05 -> 3.49 missed | M7 7.17 -> 4.26 missed. M2 M3 M4 M6 M10 M11 M12: not isolated.
Night fix in the material: +0.34 to +0.37 ms (council estimate 0.24-0.30), plus more hatching for the ink pass because shadows exist now.

## Same picture (ink)
- Replay of the pass on inputs dumped from the game, 13 levels x 2 views: `same-picture/bench_13_levels.txt`. Worst view 0.0155 % of pixels
  off by > 8/255; worst 100 px tile 1.27 % (M7 view 0 at 2000,500), short edge slivers, no line missing: `same-picture/worst_3_tiles_old_new_diff.png`.
- In the game, static cameras, 8 day levels x 2 views: 0.003-0.26 % of pixels off by > 8/255, old against old 0-0.40 %.
  Needs the animation clock pinned (private probe): line boil alone moves 1.4 %, rain 4-7 %.
- Night levels change on purpose: `night/m*_old_left_new_right.jpg` (6400x3600), band maps `night/*_band_debug_new.jpg`.

## Sharpness 1.5 against 2.0
`sharpness/`: M0 pair in full, crops of M0 and M8. True 1.5 = 2400x1350, shown at 3200x1800 with bilinear scaling.
Same drawing and line weight, visibly softer edges (steepest step per pixel 86 against 111 on M0, 64 against 76 on M8).
Time at true 1.5, new build before the M8 retune: M0 5.8, M8 8.7 ms. Default unchanged.
