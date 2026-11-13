# DECISIONS — Jury V2 (gate after wave 2)

Inputs `docs/jury/V2/inputs/` (reel of build `dbc4e82`+door fix), scores `scores-J11..J20.md`, tally `tally.json`.

## Result: FAIL (9 FAIL / 1 PASS) — improving
| axis | V1 median | V2 median | V2 min |
|---|---|---|---|
| art | 3 | **4** | 3 |
| readability | 3 | 3 | 3 |
| craft | 2.5 | 3 | 2 |
| atmosphere | 3 | 3.5 | 3 |
| gameplay-feel | 3 | 3 | 3 |
Levels (mean of per-axis medians), V1 → V2: M0 3.0→3.2 · M1 2.6→3.4 · M2 2.8→3.3 · M3 3.0→3.0 · M4 2.6→3.4 ·
M5 2.6→3.2 · M6 3.2→3.4 · M7 2.8→3.2 · M8 2.4→3.1 · M9 3.0→3.2 · M10 3.0→3.4. No level below 3.
PASS: J12 (colourist: "reads as a series of comic albums, one colour identity per mission").
Praised: comic surface (ink, hatching, halftone, starbursts), dossiers + matricules (all 11 verified again), M1 and M6
intro panels (scored 5), flash white-out (5), radar, inked smoke that hides enemies, costumes fit eras, feet planted.

## Capture defects (PARENT, fixed before wave 3)
- J-frame labels lagged ~2 s behind the shots (briefing pauses the key clock) → `jury_reel.json` shots shifted.
- `body_lineup_2` had no bot (guards moved to cover posts) → feature now runs with `CO_AI_NO_POSTS=1`.
- `hands_weapons_3` caught "DRAWING…" → features skip frames with `switching > 0`.
- M8 office / M10 rooftops / M4 yacht never appeared in J-frames → one landmark intro frame per level added.
- 0 hits on M3/M4/M6/M9 → `engage` now aims at the chest and the reel engages within 45 m (was head, 70 m).
- Reel runs now write to `~/.hermes/cache/scratch/co_jury_runs` (iCloud/Spotlight contamination of frame times).

## Consensus fixes (≥ 2 jurors) → wave 3
| id | fix | jurors | owner |
|---|---|---|---|
| G1 | Show ONLY the active loadout's weapons on the body: no default slung rifle on sidearm/covert missions (M2 dress, M4 catsuit, M6 revolver cop); never two long guns | J14 J18 J19 J20 | CHAR3 |
| G2 | Weapon in BOTH hands while walking/sneaking/crouching (low ready muzzle down), rifle shouldered when firing (also crouched), support hand on handguard, revolver + SMG two-handed; no stock through cheek/vest | J14 J18 J20 | MOTION4 (+CHAR3 sockets) |
| G3 | XIII strip reliably visible on every headshot, held ≥ 1.5 s with slide-in, panel sizes varied (tall close-up + wide impact), tilt, enemy FACE in panel 1 | J13 J14 J15 J16 J17 | FXHUD4 (+CHAR3 faces) |
| G4 | Night/dark enemies separate from background and from the player (warm/cyan rim hue on enemies, lifted interior), M7/M9 exposure up, M9 crouch black void, lamp pools capped below paper white with a halftone edge, thermal keeps ink | J11 J12 J15 J17 | RENDER3 (+CAMERA3 near-clip, INK3 thermal ink) |
| G5 | Ink: variable line weight visibly thick→thin, screentone period readable at play scale (~6–10 px), foliage drawn as inked clusters, AA verified | J11 J12 J15 | INK3 |
| G6 | Feedback: damage vignette + direction tick, hit vs miss distinct words/FX, onomatopoeia per weapon class (no FUMP on rifles), at least one word per burst, revolver ejects no brass, ALARM banner fully on screen + no duplicate, récitatif capped at 3 lines | J13 J17 J18 | FXHUD4 |
| G7 | Camera: ADS reticle never on the player's own sleeve, minimum camera distance / fade when too close, aim framing keeps the threat with the player, unique intro shots per level (no duplicates; M1 cable car shot) | J16 J20 J12 | CAMERA3 |
| G8 | Era identity in-world: legible period signs (2–3 per level), period vehicles, M5 DR lettering + VoPo/Trapo look, M8 CRTs + Christmas on office floors + desk cover, M10 rooftop route + side passage, M4 Riva + "CALYPSO NERA" transom, M6 hour/colour, M3 colour separation, M1 name = dossier | J19 J16 J20 J12 | SETS-A2 (M1-M4), SETS-B2 (M5-M7), SETS-C2 (M8-M10) |
| G9 | Settings: RB → exactly one tab, a "PRESS A KEY" capture modal, swap prompt instead of silently unbinding | J13 J17 | FXHUD4 |

## PARENT decisions at this gate
- D6: harness `engage` aims at the chest (centre of mass).
- D7: perf evidence only from runs that write no PNGs into the Desktop tree; clean gate-2 numbers M0 p50 5.4 / p95 8.5,
  M1 6.5 / 7.7 ms; the other 9 levels to be measured at gate 3 on an idle machine.
- D8: M9 loadout: the 1997 RHKP officer carries a .38 revolver (J19) — PARENT edits missions.rs at gate 3 if COMBAT's
  catalogue has one; otherwise the dossier explains the .45.
- D3 (owner, still open): 0-shot runs keep 100 % accuracy.
