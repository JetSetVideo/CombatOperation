# INKPERF handoff (gate 6.0), 20:36 28 Dec

State: work finished in a private copy, **nothing landed in the shared repo**. (This file was first written at the end, not after every step.)

Next, in order
1. CORE or parent: apply `artifacts/wave6/messages-INKPERF.md` item 1 (all or nothing), then test, build, 3 s tour.
2. CORE: confirm the lowered `shadow_mass` test bound; decide what to do about `CO_RENDER_SCALE` (item 2).
3. MESH: image review of `artifacts/wave6/inkperf/{same-picture,night,sharpness}`.

Done: LIGHT-17 (goal met on M0 only), LIGHT-18, trusted baseline, sharpness pair, review of CORE. Numbers: `artifacts/wave6/inkperf/PROOF.md`.

Trusted baseline
- Frozen gate-1b binary with its own shaders: 5.41-5.43 ms today against 5.37-5.45 recorded. The machine is not slower.
- The missing ms are code added since. Frozen gate-2 build at 3200x1800: 8.14 (M0), 11.25 (M1 night). The "5.4 / 6.5" noted for gate 2 could not be reproduced.

Left to gain in the ink pass (M1 M5 M7 M8 M9): the hatch and dot tones, then the lines on busy pages.

Not proven: cost of the ink pass alone on M2 M3 M4 M6 M10 M11 M12; night fix during a fight (muzzle flash, moving lamps); cause of the scale bug.

Tools (copies in `artifacts/wave6/inkperf/tools/`, paths point at the scratch folder): `inkbench` replays the pass on dumped inputs, `ab.py` A/B/A in game,
`shots.py` static captures. Sources and dumps: `~/.hermes/cache/scratch/w6/inkperf` (scratch is pruned after 24 h idle).
