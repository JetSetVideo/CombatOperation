# COMBAT OPERATION — Wave 4 BRIEF (frozen): close the jury V3 fixes

Repo `/Users/macmax/Desktop/CombatOperation`, HEAD `6e73216`. Bevy 0.16 pinned.
READ FIRST: this file; `docs/jury/V3/DECISIONS-V3.md` (result, the parallax fix already landed, fixes H1–H9 with
owners); the V3 jurors' files `docs/jury/V3/scores-J2*.md` + `scores-J30.md` for your area (frames under
`docs/jury/V3/inputs/`); `docs/wave3/BRIEF.md` (rules — all still apply; ownership = the wave-3 lane of the same area);
the wave-3 notes + board of the lane you take over (`docs/wave3/<LANE>-NOTES.md`, `comms/board-<LANE>.md`);
skill `combat-operation-dev` (skill_view) — every pitfall so far, incl. runtime shaders (render.rs layout first,
shader second, 3 s tour smoke after every save) and frozen binaries breaking on live shaders.
V3: art 4 · atmosphere 4 · readability 3 · craft 3 · gameplay-feel 3 (1 PASS / 9 FAIL). Jury V4 follows; target
readability, craft and gameplay-feel ≥ 4.

| Lane (takes over) | Fixes |
|---|---|
| MOTION5 (MOTION4: co_motion, animation.rs, player.rs) | H1 |
| CHAR4 (CHAR3: rig.rs, gear.rs, co_body) | H7 + faces for H3 + support CAMERA4's frame-size goal (no change to player scale without agreeing on boards) |
| FXHUD5 (FXHUD4: hud.rs, fx.rs, settings.rs, fonts) | H2, H3 |
| CAMERA4 (CAMERA3: camera.rs) | H4 |
| INK4 (INK3: ink_post.wgsl) | H5 |
| RENDER4 (RENDER3: render.rs, cel/grade/flash.wgsl) | H6 (+ apply INK4's render.rs requests; enemy contrast for H8) |
| TACTICS3 (TACTICS: co_ai, bots.rs) | H8 (bots fight from cover, are on screen/visible before they deal damage — no shots from outside the player's view cone unless suppressing a known position, distant-enemy contrast with RENDER4) |
| SETS4 (SETS-C2: l08, l09, l10, l00, kit_c.rs; + l07 for the tower radar note only via a prop/height tweak) | H9 |
| VERIFY2 (VERIFY: tools/qa, docs/qa, qa_* scenarios) | one closure check per H-item, mission re-runs 1/4/5/7/8 at the end, `docs/qa/WAVE4-CLOSURE.md` |

Ring review: MOTION5→CHAR4→FXHUD5→CAMERA4→INK4→RENDER4→TACTICS3→SETS4→VERIFY2→MOTION5.
PARENT-only: as wave 3 (+ combat.rs, harness.rs, main.rs, tools/jury/**, missions.rs, maps l01–l06).
Done = wave-3 Done (before/after vs the V3 frames, closure numbers, tests green, notes, final summary).
