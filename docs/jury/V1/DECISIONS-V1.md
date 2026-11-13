# DECISIONS — Jury V1 (gate after wave 1b)

Build: HEAD after `e994c30` + PropDef contract. Inputs: `docs/jury/V1/inputs/` (reel captured one instance at a
time on an idle machine). Scores: `docs/jury/V1/scores-J1..J10.md`; machine tally `docs/jury/V1/tally.json`.

## Result: FAIL (10/10 FAIL votes) — unanimous, the jurors agree it is not done
Gate rule: median ≥ 4 on every axis, no axis median < 3, majority PASS.

| axis | median | min | per juror (J1..J10) |
|---|---|---|---|
| art | 3 | 3 | 3 3 3 3 3 3 3 3 3 3 |
| readability | 3 | 3 | 3 3 3 3 3 3 3 3 3 3 |
| craft | 2.5 | 2 | 3 2 3 2 2 3 3 2 2 3 |
| atmosphere | 3 | 2 | 3 3 3 2 2 3 3 3 2 3 |
| gameplay-feel | 3 | 2 | 3 3 3 3 2 3 3 3 3 2 |

Per level (median of jurors; art · readability · craft · atmosphere · gameplay-feel; mean):
M0 3·4·3·2·3 (3.0) · M1 3·2·3·3·2 (2.6) · M2 3·3·3·3·2 (2.8) · M3 3·3·3·3·3 (3.0) · M4 3·2·3·3·2 (2.6) ·
M5 3·2·3·3·2 (2.6) · M6 3·4·3·3·3 (3.2, best) · M7 3·3·3·2·3 (2.8) · M8 2·2·2·3·3 (2.4, worst) · M9 3·3·3·3·3 (3.0) ·
M10 3·3·3·3·3 (3.0).

Praised by ≥ 3 jurors: dossiers/briefings (historically precise, matricules correct — J9 checked all 11),
onomatopoeia lettering, reticle as stability gauge (1.08° ADS → 18.48° sprint), stealth HUD (SEEN/NOISE/ALERT, ?/!,
TAP TAP), settings screen (4/5), thermal (4/5), day levels M2/M3/M6/M10 colour identity, feet planted + contact shadows.

## Consensus fixes (named by ≥ 2 jurors) → wave 2 items, each with an owner and a closure test
| id | fix | jurors | owner (wave 2) | closure test |
|---|---|---|---|---|
| F1 | Night readability: rim light / white inner ink line on characters at low luminance, designed spotted blacks, cel-banded lamp pools, lit windows, moon disc, ROUND stars, own colour script per night level (M1 snow-moon, M4 teal harbour, M5 sodium fog, M8 neon/office) | J1 J2 J4 J5 J6 J7 J8 J10 | RENDER2 (+SETS lamps/windows) | M8 near-black share (luma<30) < 40 % (was 86.4 %); player silhouette contrast ratio vs local background ≥ 3:1 on every night J3–J7 frame (pixel probe) |
| F2 | 60 FPS on night levels (M1 49.5, M4 42.7, M5 52.6 mean fps; spikes 155–800 ms) | all 10 | RENDER2 (budget) + PERF2 (measure) | idle-machine reel: every level p95 ≤ 16.7 ms, no frame > 33 ms after warm-up |
| F3 | Levels are blockout: build the sets — M1 castle on a crag + cable car + snow, M2 Riviera villa, M3 palms/shoreline/base, M4 yacht + harbour + boats, M5 rail yard with wagons/loco, M6 docks dressing, M7 layered jungle + huts + rain, M8 tower office floors, M9 bilingual neon mall, M10 medina arches + multi-route rooftops | J1 J2 J4 J6 J9 J10 | SETS-A (M1-M4), SETS-B (M5-M7), SETS-C (M8-M10) using the new `PropDef` | jury V2 atmosphere median ≥ 4; per level ≥ 120 props; each film/place element above visible in the reel J2/J8/J9 frames |
| F4 | Ink hierarchy: outline the ENVIRONMENT, line weight by depth and silhouette vs interior, halftone driven by lighting and anchored in world space (no sliding), hatching in shadow | J1 J2 J5 | INK2 (ink_post.wgsl) | M0_J9 pan pair: halftone phase shift < 2 px between frames for static surfaces; edge pixels on architecture ≥ 70 % of character edge density |
| F5 | XIII inset panels: tight stacked strip with even gutters, inked content (not a clean 3D re-render), the victim's head, triggered ONLY by a confirmed headshot | J1 J3 J7 | FXHUD3 | headshot run: panels appear only after a Head BodyHit (event log), 0 panels with 0 hits |
| F6 | Flash and muzzle: capture the flash peak; BD white-out burst with ink rays; inked star muzzle flash with a short warm light; impact sparks/dust | J1 J2 J5 J7 | RENDER2 (white-out, muzzle light) + FXHUD3 (sprites) | render_flash frames include peak (mean luma > 0.9) and recovery; muzzle star visible in J6/J7 close-ups |
| F7 | Remove developer text from the HUD/settings ("CAP 100, 0 REGEN", "READY - slot 2", "0.126 deg/count", "LOWER ARM L", "FROM CO_INPUT_TEST"); hit = comic tick + short word; ALARM as a caption, not an SFX burst; one hand-lettered comic family | J1 J3 J7 J2 | FXHUD3 (owns hud.rs, fx.rs, settings.rs this wave) | grep of on-screen strings: no `CAP`, `slot`, `deg/count`, `CO_`, part enum names; jury V2 letterer ≥ 4 |
| F8 | Weapons in the hands at idle/walk (low ready), long guns shouldered when aiming, pistol isosceles, sling without clipping, AK curved mag, hands with thumb + finger blocks | J4 J8 J10 | CHAR2 (models) + MOTION3 (poses) | close-ups M*_J3/J4/J6: weapon in hand in 100 % of armed frames; no back-slung gun intersecting torso (capsule test) |
| F9 | Camera: headroom ≤ ~1 head, player on a third, sprint camera (+6–10° FOV, lower, bob, speed lines), ADS framing locked to a third, crouch framing shows legs, bias toward the nearest threat when firing; intro = real establishing shot | J6 J8 | CAMERA2 | reel J2/J3: horizon in upper third; J4 FOV +6° vs J3 (metrics); intro frame shows the level's landmark |
| F10 | Body reactions: hit flinch/stagger + head snap, visible ragdoll falls that stay on the floor, per-shot body recoil by caliber, sprint pose, weight-shifted idle | J8 J7 | MOTION3 | event-synced frames: flinch within 0.1 s of BodyHit; dead bots' pelvis < 0.4 m for ≥ 5 s |
| F11 | Era wardrobe per agent and bots (no universal blue coat 1954→2010); agent model matches the dossier (female agents) | J9 J4 | CHAR2 | reel J2 per level: outfit differs per era (vision + archetype telemetry) |
| F12 | Enemies on cover lines, not in the open; mid-cover every 10–15 m on pistol levels; multiple routes (M10 rooftops); smoke denies vision (AI + HUD markers) | J10 J6 J7 | TACTICS (AI) + SETS (geometry) | ai metric: % of bot idle time within 1.5 m of cover ≥ 60 %; smoke: 0 detections through a cloud (test) |
| F13 | Reel/jury inputs: flash frames, thermal before/after, intro landmark, labels in sync | J7 J2 J5 J10 | PARENT (reel.py, done: skip briefing frames) + RENDER2 (render_flash timing) + CAMERA2 (intro) | V2 inputs reviewed by PARENT before dispatch |
| F14 | Anti-aliasing after the outline pass, sky banding dither, fog by depth/height tinted per scene | J5 (+J1 stars) | RENDER2 | FXAA/SMAA on; sky gradient max step ≤ 2 levels |

## PARENT decisions taken at this gate
- D1 (IP): renamed borrowed names to originals — `Crab Key` → **Kingfisher Cay**, `Val Verde` → **Costa Sombra**,
  `Nakagawa Plaza` → **Halcyon Tower** (matches its dossier); `Villa Bellevue` → **Villa Les Mouettes** and
  `Golden Harbour Centre` → **Golden Harbour Plaza** (match the dossiers). (J9)
- D2: matricule "CO-1986" read by PARENT on a debrief was a vision misread; source is `CO-1985-14-R`; J9 verified all 11.
- D3 (owner question, NOT changed): a run with 0 shots keeps 100 % accuracy (documented "ghost run" rule, rewards
  stealth). Alternative: 0 shots → 0 accuracy + a "GHOST" style bonus. Left to the owner.
- D4: new contract `co_world::PropDef` (decorative, non-colliding shapes: box, cylinder, cone, sphere, capsule, wedge,
  torus; rotation, colour, emissive) + `Kit::{prop, glow, palm, pine}`, rendered by world.rs and cel-shaded/inked
  like the rest (smoke test `props_smoke`, `artifacts/shots/props_smoke/`).
- D5: pipelining off by default (one frame less input lag at equal frame time; gate A/B 12/12 clean).
