# COMBAT OPERATION — Wave 3 BRIEF (frozen): close the jury V2 fixes

Repo `/Users/macmax/Desktop/CombatOperation`, HEAD `1ab9620`. Bevy 0.16 pinned.
READ FIRST: this file; `docs/jury/V2/DECISIONS-V2.md` (result, capture fixes already done, fixes G1–G9 with owners);
the V2 jurors' files `docs/jury/V2/scores-J1*.md` + `scores-J20.md` for your area (open the frames they cite in
`docs/jury/V2/inputs/`); `docs/wave2/BRIEF.md` (§1 rules, §2 ownership table — UNCHANGED this wave except the lane
names below); the wave-2 notes of the lane whose code you take over (`docs/wave2/<LANE>-NOTES.md`,
`comms/board-<LANE>.md`); `docs/wave1/BEVY.md`; skill `combat-operation-dev` (load with skill_view: it holds every
pitfall found so far).
V2 tally: art 4 · readability 3 · craft 3 · atmosphere 3.5 · gameplay-feel 3 (median); 9 FAIL / 1 PASS. Jury V3 runs
after this wave with the same axes; target every axis median ≥ 4 and a PASS majority.

## Rules added since wave 2 (on top of wave-2 §1)
- After ANY patch that adds/changes a system's parameters or an enum: `NO_COLOR=1 cargo build -p co_game` AND
  `./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540` must print a SUMMARY line
  (Bevy B0001 query conflicts compile fine and panic at startup — this killed every lane's runs in wave 2).
- A new enum variant ships with every `match` arm in the same patch.
- Runs that write PNGs: write into `~/.hermes/cache/scratch/<lane>/...` when you only need numbers; the Desktop tree is
  iCloud-synced and inflates frame times. Frame times during the wave are still not perf evidence.
- Missions 1, 4, 5, 7, 8 complete their `mission_<id>_run` today (gate 2). Any lane touching geometry, bots or the
  player controller re-runs the affected ones at the end (`CO_CAMPAIGN_END=<dir>` writes `debrief.json`).

## Lanes (10) — ownership = the wave-2 lane of the same area
| Lane (wave-2 code it takes over) | Roles | Fixes |
|---|---|---|
| CHAR3 (CHAR2: rig.rs, gear.rs, co_body) | 3D artist + Historian | G1 (body shows ONLY the active mission loadout: no default slung rifle on sidearm/covert missions, never two long guns; read the mission loadout through `LoadoutView`/co_combat + `LevelInfo`), enemy faces readable in the XIII panel close-up (G3 with FXHUD4), weapon silhouettes match their labels (suppressor visible on the .22, M16 vs AK silhouettes), M2 1959 cocktail dress silhouette, M5 VoPo/Trapo greatcoats + caps, hands that read as fingers at gameplay scale |
| MOTION4 (MOTION3: co_motion, animation.rs, player.rs) | Stunt specialist | G2: both hands on the active weapon in walk / sneak / crouch (muzzle down low ready), shouldered rifle when firing incl. crouched, support hand on the handguard, revolver and compact SMG two-handed, no stock through cheek/vest (capsule test), in-world hit reactions visible on bots in the main view |
| RENDER3 (RENDER2: render.rs, cel.wgsl, grade.wgsl, flash.wgsl) | Graphic specialist + Colourist | G4: enemy rim hue distinct from the player's at night, lifted interiors, M7/M9 exposure (mid-key ~100–120), lamp pools capped ≈ luma 200 with a halftone edge band, M8 indigo instead of violet + warm practicals, M6 a clear hour + signature colour, M3 shadow band colour so the island planes separate, muzzle light on every shot; verify FXAA is really active on the final image (J15 saw stair-steps at 3200 px) |
| INK3 (INK2: ink_post.wgsl) | Ink artist | G5: visibly variable line weight (silhouette heavy, creases thin, taper with distance), screentone/hatching period readable at play scale (~6–10 px at 1080p equivalent) while keeping the world anchoring on static surfaces, foliage clusters with scalloped inked contours, ink kept in thermal mode (white contours on cold geometry, black around hot bodies), coarser tone on dark ground planes (M7/M9 lower half) |
| FXHUD4 (FXHUD3: hud.rs, fx.rs, settings.rs, fonts) | Letterer + Particle artist | G3 (strip on EVERY headshot, held ≥ 1.5 s with slide-in, varied panel sizes: tall head close-up + wide impact + fall, slight tilt; provide `fxhud4_strip.json` whose shots land while the strip is up), G6 (damage vignette + direction tick, hit vs miss distinct, onomatopoeia per weapon class, ≥ 1 word per burst, no brass from revolvers, ALARM banner fully on screen and not duplicated in the récitatif, récitatif ≤ 3 lines), G9 (RB = one tab, PRESS A KEY modal, swap prompt) |
| CAMERA3 (CAMERA2: camera.rs) | Cinematographer | G7: ADS framing never puts the reticle on the player's sleeve (measure: player pixels inside a 6 % box around the reticle = 0), minimum camera distance + fade of the player when the camera is pushed in, aim framing keeps player + nearest threat, crouch near-clip (M9 black void), every level's intro has 3 distinct shots (pixel delta between shots ≥ 40 %), M1 shot 2 = the cable car |
| SETS-A2 (SETS-A: l01–l04, kit.rs, palette.rs, world.rs) | Map + set + Historian M1–M4 | G8: 2–3 legible period signs per level (use `kit_c` neon lettering or new painted-sign helpers), period vehicles, M1 HUD name = dossier ("Schloss Kraehenfels" vs "Werfen": check missions.rs text and align the LEVEL name), cable car visible from the start, M4 Riva runabout + "CALYPSO NERA" transom lettering, M3 colour separation with RENDER3; tag landmarks on M2–M4 for CAMERA3 |
| SETS-B2 (SETS-B: l05–l07, kit_b.rs) | Map + set + Historian M5–M7 | G8: M5 "Deutsche Reichsbahn" lettering on wagons, a signal-box sign, Trabant/Wartburg, period street signs; M6 period signage ("Port Autonome de Marseille"), M7 hut/plantation signs + a period vehicle |
| SETS-C2 (SETS-C: l08–l10, l00, kit_c.rs) | Map + set + Historian M8–M10 | G8: M8 CRT terminals on desks + Christmas on the office floors + waist-high desk cover around the player's route; M9 more bilingual street signs at eye level; M10 a visible stair/ladder to the roof line and one side passage from the start alley (the route already exists — make it readable from the start zone) |
| VERIFY | Data analyst + 3 testers (QA lead) | Owns `tools/qa/**`, `docs/qa/**`, `artifacts/qa/**`, `crates/co_game/scenarios/qa_*.json`. Writes ONE closure check per G-item (a script or scenario + pixel/metric probe) BEFORE the lanes finish, posts results to every lane's board as they post READY, files regressions in `docs/qa/BUGS.md`, and at the end produces `docs/qa/WAVE3-CLOSURE.md` (G-item → measured number → CLOSED/OPEN). Never edits game code. |

Ring review: CHAR3→MOTION4→RENDER3→INK3→FXHUD4→CAMERA3→SETS-A2→SETS-B2→SETS-C2→VERIFY→CHAR3.
PARENT-only (requests file): same list as wave 2 §2 plus `harness.rs`, `main.rs`, `tools/jury/**`, `missions.rs`.
Done = wave-2 Done (before/after pairs vs the V2 frames, closure numbers, tests green, notes, final summary).
