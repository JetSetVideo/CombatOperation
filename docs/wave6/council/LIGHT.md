# LIGHT — Round 1 (cinematographer + real-time rendering engineer)

Rows owned: C1 C2 C3 F1 F2 I1. Labels: OBSERVED = file:line or URL. INFERRED = my judgement. MEASURED = my private
probe (section 5, appended when the numbers arrive). R = `crates/co_game/src/plugins/render.rs`, CEL/GRADE = the shaders.

## 0. Corrections to COUNCIL.md "Facts today"
- "VolumetricFog + VolumetricLight already used at night" is WRONG today: OFF by default (`CO_RENDER_VOLUMETRIC`
  defaults to false, R:218). The night look is analytic fog (GRADE) + screen-space halos (flash.wgsl). OBSERVED.
- "Flash lights cast NO shadows" is right (`shadows_enabled: false`, R:1355). Level lamps: 0 point casters, at most 1 spot
  caster (world.rs:285). OBSERVED.
- Lamps are ALREADY half destructible: a powered lamp has an hp node, and `sync_power` (destruction.rs:588) zeroes the
  Bevy light and `WorldLights.on`. Missing: the fixture keeps glowing (one shared unlit material per kind,
  world.rs:263-271), no broken-glass mesh, no cone, and the decorative `LampFx#` lights are on no circuit (R:1636). OBSERVED.

## 1. What this ask misses
- **LIGHT-1 The cel shader eats light.** Light is re-quantised into 3-4 flat bands (CEL:58-77). A feature "exists" only if it
  moves a surface across a band edge (0.05 / 0.30 / 0.62, night 1.35 / 2.43 / 4.37) or is drawn after the ladder. Every F1
  feature must name its band crossing or its ink mark. That is the survival test for the whole row.
- **LIGHT-2 Stock ambient occlusion is erased by our own maths.** `tb = 0.55*amb + max(t-amb,0)/(1-amb)` (CEL:171). SSAO only
  lowers the ambient part of t, so in shade t < amb, the max() clamps to 0 and tb does not move; in full sun the pixel stays
  above 0.62. SSAO can only wobble the terminator. AO has to be an INK decision: contact black and denser hatching.
- **LIGHT-3 The AI's sun is not the drawn sun.** `co_ai::light::sun_dir()` is a constant (30,50,20) (light.rs:18) while each
  level draws `LevelDef.sun_dir` (world.rs:320). With D1 built on that, guards would react to shadows the player cannot see.
  This is a blocker for D1 and one line to fix: pass the level's direction in.
- **LIGHT-4 The AI's lamps have no cone.** `WorldLights` is (pos, intensity, range, on, id) (world.rs:307), so a spot counts as
  an omni light. A visible cone the AI ignores breaks the stealth promise. Add direction + outer angle.
- **LIGHT-5 A real flash is shorter than a frame.** Visible small-arms flash was measured at 1-2 ms, up to 7 ms for .30-06
  (Burke & Bratlie 2011, summarised in https://arxiv.org/pdf/1410.6025). At 60 fps a frame is 16.7 ms. Every flash we draw is
  a licence, so choose its length for reading and tie it to FRAMES (minimum 2), as `muzzle_pulse_frames` does.
- **LIGHT-6 Flash colour comes in stages, not one orange.** Reddish-white muzzle glow, a reddish disc about 7.5 cm out on small
  calibres (intermediate), then a ragged yellowish-white vortex when unburnt gas meets air (secondary, most of the energy);
  flash hiders break that last stage (http://www.navweaps.com/index_tech/tech-090.php, OBSERVED). Barrel length and muzzle
  device therefore choose the SHAPE; propellant chemistry shifts hue only slightly. Weather hue is art direction (INFERRED).
- **LIGHT-7 Hue collision.** Muzzle light is sRGB (1.0, .72, .35) (R:1355); M1's enemy rim is (1.0, .50, .26) (R:1124) and M5's
  lamps are sodium (1.0, .62, .22) (R:1661). Our flash, enemies and lamps share one orange. Colour per weapon AND per level is
  a readability fix, not decoration.
- **LIGHT-8 One spill colour for all guns.** Day spill uses a single `muzzle_col` for 4 muzzles (R:1566). Per-weapon colour
  needs `muzzle_cols[4]`, appended at the END of `GradeSettings`, Rust first, WGSL second (known startup panic).
- **LIGHT-9 Flash safety.** WCAG 2.3.1 limits general flashes to 3 per second above the area threshold
  (https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold). SMGs here run 550-800 rpm = 9-13 Hz. Rooms
  strobing with moving shadows need a "Reduce flashes" setting.
- **LIGHT-10 Lamps are dated props.** M5 is East Berlin 1972: the east/west split in lamp colour is still visible from space,
  sodium against fluorescent/mercury (https://www.mcgill.ca/oss/article/did-you-know-technology/you-can-see-division-east-and-west-berlin-space).
  The lamp type sets cone hue, warm-up and how it dies.

## 2. DECODE rows rewritten

### C1 — Muzzle flash as a printed sign, per weapon and weather
**Definition:** a 2-4 frame ink-and-colour burst whose shape names the weapon, and whose spill colours nearby surfaces.
Layers: cream CORE (1, .98, .90) + coloured STAR with ink outline + PETALS along the bore + SPILL light of the star's hue.
Data goes in a pure table `co_combat::flash::FlashSpec { star_m, petals, side_petals, hue, frames, light_ms, light_lm, range_m, smoke }`,
keyed on `WeaponDef.id`. Today every loud gun uses one star of `0.2 + loudness*0.22` m (fx.rs:1028). Values are art-tuned (INFERRED).

| ids | star sRGB | star m | shape | frames | light ms / klm / range m |
|---|---|---|---|---|---|
| p22s | none, grey puff | 0.09 | - | 2 | no light |
| p765, p9 | 1, .88, .42 | 0.24 | 4 short points | 2 | 45 / 60 / 5 |
| p45 | 1, .76, .34 | 0.30 | round, 5 fat points | 2 | 50 / 70 / 5 |
| r357 | 1, .94, .66 | 0.40 | star + 2 thin jets at the cylinder gap, 90 deg to the bore | 3 | 60 / 100 / 6 |
| r357s | 1, .94, .66 | 0.52 | ball (snub) + the same gap jets | 3 | 60 / 120 / 6 |
| smg9s, smg9c | 1, .86, .36 | 0.28 | 3 shapes in rotation, never the same twice | 2 | 40 / 70 / 5 |
| smg45 | 1, .78, .32 | 0.34 | same, rounder | 2 | 40 / 80 / 5 |
| ar762 | 1, .78, .26 | 0.48 | wide ragged star | 2 | 50 / 120 / 7 |
| ar556 | .99, .96, .62 | 0.32 | 6 thin petals (birdcage hider) | 2 | 40 / 80 / 6 |
| cb556 | 1, .84, .38 | 0.58 | ball (short barrel burns outside) | 3 | 50 / 140 / 7 |
| br762, sn762 | 1, .90, .52 | 0.50 | 4 petals in a cross | 3 | 60 / 140 / 7 |
| sg12p, sg12d | 1, .80, .30 | 0.70 | forward cone + 6-10 sparks | 3 | 70 / 160 / 8 |
| sn338 | 1, .95, .72 | 0.85 | sideways T (muzzle brake) | 3 | 70 / 180 / 9 |
| am50 | 1, .92, .58 | 1.20 | sideways T + ground dust ring if prone | 4 | 90 / 260 / 11 |
| gl40 | 1, .80, .46 | 0.25 | dull disc + thick smoke | 2 | 40 / 40 / 4 |
| xbow | none | - | - | - | no light |

Weather multiplies it (weather from `CANON`, temperature from `LevelDef.ambient_c`):

| condition | star size | spill range | hue | extra mark | smoke life |
|---|---|---|---|---|---|
| clear, dry | 1.0 | 1.0 | - | - | 1.0 |
| rain (M7 M9 M11) | 0.85 | 1.0 | 10 % toward cream | rain strokes inside the spill turn the flash hue | 0.6 |
| fog (M5) | 0.8 | 1.3 | 35 % toward pale lemon (sodium page) | one flat halo disc, r = 2.5 x star, 2 frames | 1.4 |
| snow, <= 0 C (M1) | 1.0 | 1.35 (snow bounce) | spill 15 % cooler, star unchanged | warm flat patch on the snow | 1.8 |
| hot, >= 28 C (M3 M9 M10) | 0.9 | 0.9 in sun | - | shimmer for 0.3 s | 0.7 |

**Hue rule:** star hue stays >= 18 deg from the level's `enemy_rim`. Computed: today's light is 14.7 deg from M1's rim (fail);
all rows above pass on M1, M4, M5 and day scripts (closest: p45, 18.7 deg on M1).
**Tests:** (a) unit: hue rule for the 18 loud weapons x 12 levels with the existing `hue_deg`; (b) unit: no two weapon families share
(shape, size +-10 %, hue +-5 deg); (c) contact sheet of the 18 guns, a blind juror names the family for >= 12 of 18;
(d) telemetry `flash_id`, `flash_hue`, `flash_frames` >= 2 at any fps.

### C2 — Gun smoke that leaves, drifts and dies
**Definition:** each loud shot leaves one outlined puff that rises, shears with the wind and breaks into 2-3 shrinking islands.
Do not fade opacity: a cel page erodes a shape, it does not ghost it. Wind comes from the global resource of H2 (WORLD).
Parameters: birth 4 frames after the flash; 0.09 -> 0.45 m over 1.4 s x weather; initial velocity 1.2 m/s along the bore (drag
2.0, as fx.rs:876), +0.35 m/s rise, then wind; erosion from 55 % of life by noise threshold; sustained fire (> 6 shots in 1 s)
adds one long ribbon instead of more puffs. Cap: 48 live puffs, existing 640 pool. Hot-barrel wisps (world5.rs) stay.
**Tests:** unit: with 3 m/s wind the puff centre moves 2.5-4 m in 1.4 s; telemetry `smoke_live` <= 48; screenshots at +0.1, +0.6
and +1.2 s show a smaller filled area at +1.2 than at +0.6; reticle area never covered > 15 % by the player's own smoke.

### C3 — Bodies cut the flash light
**Definition:** at night or indoors the nearest shooter's flash is a shadow-casting light, so a body throws one hard black
silhouette on the wall behind it for as long as the flash lasts.
Use ONE forward SPOT (half-angle ~70 deg), not a point light: a point light needs 6 shadow faces, a spot 1 view (OBSERVED:
bevy_pbr light.rs `point_light_shadow_maps_count * 6`), and the shadows people look for are in front of the muzzle. The pooled point
lights stay as fill for the shooter. One caster at a time; priority = enemy firing at the player, then the player, then nearest.
Hold 3 frames minimum. In sunlight it is off: the lit band hides it (LIGHT-1).
**Tests:** night wall scenario, same frame with caster on/off: >= 8 % of the wall box changes by > 25 luma and the changed
region has a head + torso outline; telemetry `flash_casters` <= 1; frame cost inside the budget in section 5.

### F1 — Render features that survive the ink (one line per spoken word)
- **Ambient occlusion -> "contact ink".** Not Bevy's SSAO (LIGHT-2). A depth-based term, evaluated in the ink pass from the
  existing depth + normal prepass, drives two marks: a solid black wedge under feet, crates and vehicles, and one extra hatch
  direction in inner corners. Radius 0.35 m world, threshold 0.55 (hard edge, 1 px AA), off beyond 25 m and on foliage. Test:
  with/without pair, dark pixels in a 0.3 m band round the player's boots rise by >= 15 % while mean frame luma moves < 2 %.
- **Particles.** Same pool; every new particle has an ink outline or is a solid ink shape. No soft additive sprites.
- **Volumetric light -> "printed beam"** (see F2). Bevy's ray-marched fog stays off by default.
- **Motion blur -> speed lines + smear shapes.** Bevy's node runs at `EndMainPass -> MotionBlur -> Bloom` (OBSERVED, motion_blur/mod.rs),
  so it blurs colour AND the cel band carried in alpha, and then the ink pass draws sharp outlines over the smear. It also
  averages the foliage flag (alpha + 2) and the 0.17/0.20 silhouette markers. Use radial/directional ink lines on camera turns
  above 180 deg/s, and a 2-frame stretched ghost for blades, dogs and thrown bodies. Test: aim turn of 60 deg/s adds 0 lines.
- **Procedural noise + roughness -> stamp breakup.** Roughness only feeds the specular stamp (CEL:209-213), so a roughness
  map prints as nothing on matte walls. Perturb roughness with world-anchored 3D value noise (0.8 m + 0.15 m octaves) for wet
  stone, metal, ice and varnish ONLY, so the stamp breaks into pencil-like islands; matte materials get I4's strokes instead. Test:
  the stamp edge length on a wet M9 floor rises >= 40 % with the lit-area luma unchanged (+-3 %).
- **"HDRI" sky -> one procedural sky function, baked once.** The sky drawn in GRADE is a post pass, so reflections and ambient
  never see it. Bake the same function on the CPU at level load to a small cubemap (64 px faces), take 6 directional ambient
  colours from it for the cel shadow band, and use it as reflection for water, glass and wet floors. Test: M6 shadow faces
  turned to the horizon differ from faces turned up by a hue >= 15 deg; load cost <= 60 ms; no download.

### F2 — Lamp cones and lamps that die properly
**Definition:** a street lamp is one object with six linked parts: fixture, light, visible cone, ground pool, shadow and AI light.
Killing it kills all six in the same frame.
- **Beam:** an additive cone MESH with 2 flat tones, a hard edge and a drawn dot-screen falloff; never ray-marched. Alpha 0.10 clear, 0.16
  rain, 0.24 snow, 0.32 fog. Drawn after the ink pass or flagged so its rim gets no outline. Moths, flakes and rain light up inside it.
- **Cone:** outer 35-42 deg half-angle, inner = outer - 6 deg. Most levels have 0-2 spots today: the rest are omni lamps (OBSERVED,
  `.lamp(` calls in maps/l*.rs), so street lamps must be converted.
- **Shadows:** nearest 1-2 spots to the player cast; the others do not. Refresh the choice every 0.3 s with 1.5 m hysteresis.
- **Era:** M1 1954 incandescent (1, .80, .52); M4 1968 mercury blue-green (.80, .95, .90) on the quay with warm practicals; M5 1972
  sodium (1, .62, .22); M8 1988 fluorescent + sodium street; M9 1997 neon + metal halide; M10 2010 sodium; M11 2014 cold LED
  (.86, .93, 1). Hues INFERRED from lamp technology; sodium for East Berlin sourced in LIGHT-10.
- **Death, by lamp type:** bulb = pop, 1 white frame, dark, 5-8 glass shards. Sodium/mercury = 1 white frame, 0.25 s dying stutter
  (2 pulses at most, LIGHT-9), then a dull red dot on the arc tube for 2 s. Bulkhead hit = swings before it dies.
- **Stealth:** `WorldLights` entry becomes {pos, dir, outer, intensity, range, on, id}; guards within 12 m who saw it go investigate.
- **Relight:** cutting the generator uses the same path. A struck HID lamp needs minutes to restart, so power back = lamps stay dark
  20 s (compressed for play). INFERRED.
**Tests:** unit: point outside the cone gets 0 from that lamp in `light_level_at`; scripted shot: within 1 frame light = 0, `lamp_cones`
-1, `spot_casters` -1, fixture material dark, AI `light_level` under it down >= 60 %; screenshot before/after.

### I1 — Sky and far landscape
**Definition:** four painted layers behind the level: gradient, sun/moon/stars, clouds in 3 flat tones, and a far ridge/skyline ring.
- Clouds: two layers of domain-warped value noise cut at 2 hard thresholds (shadow belly, body, lit rim), inked edge on the lit rim.
  Drift 0.4 and 1.1 deg/min with the H2 wind direction; a storm multiplies by 4.
- Far ring: per-level silhouette mesh at 400-900 m in 3 depth steps, each 8-12 % lighter (atmospheric perspective). WORLD models it, LIGHT
  sets values. Cloud cover is per level: M1 broken, M3 trade-wind cumulus, M5 none visible, M7/M9/M11 closed deck, M10 high cirrus.
- Tests: no visible repeat over a 360 deg pan; cloud edges <= 2 px soft at 1080p; an up-look frame has >= 4 distinct tones and
  the reticle keeps contrast >= 3:1; cost inside section 5.

## 3. New ideas
- **LIGHT-11 Flash photograph** (S, serves C1 C3 D1): a shot in a dark room exposes the guards near it for 0.4 s, like a news
  photo: their lit side stays printed after the light has gone. The player buys information with noise. Off under "Reduce flashes".
- **LIGHT-12 Shadow tell** (S, D1): the shadow the AI can see gets a crisper ink edge than decorative shadows. One rule to learn.
- **LIGHT-13 One wind, one light registry** (M, C2 F2 H2 D1): two resources, `Wind` and `LightRegistry`, with one writer each. Render, AI,
  FX and lettering read them. Prevents LIGHT-3 and LIGHT-4 from coming back.
- **LIGHT-14 Cigarette key light** (S, H1): ember = 0.8 m orange pool on the face, brighter on each drag. A guard gives himself away.
- **LIGHT-15 Reduce flashes** (S, C1 C3): caps full-screen and room-scale pulses at 3 per second and turns the caster off; star sprites stay.
- **LIGHT-16 Lights-out page** (S, F2): when the last lamp of a circuit dies, the grade steps to a deeper ink page over 0.4 s.

## 4. Cut or simplify
- Cut Bevy SSAO, Bevy MotionBlur, ray-marched VolumetricFog, Bevy Atmosphere: each fights the cel/ink pages (sections 1-2).
- Cut roughness texture maps: no UV work pays off through a 3-band shader.
- Cut point-light shadow cubes for muzzles and lamps. Cut more than 1 flash caster and more than 2 lamp casters at once.
- Simplify weather x weapon: 5 weather rows of multipliers on 16 weapon rows, never an 80-cell table.

## 5. Probe results (private copy, 16:12-16:52) — PROVISIONAL
**Control fails.** Unmodified build, `tour`: p50 12.4-12.7, p95 14.4-16.1 ms (known clean: 5.4-6.5 / 6.6-8.5). `sl.py` p50 70 ms at 16:23, 37-39 ms from
16:41; uptime load 2.5-6 throughout; no other game window. Low-power mode off, no thermal warning; the Mac woke from deep sleep at 15:59.
Method: 3200x1800, no shots, static camera, strict A/B/A. Baselines of one batch repeat within 0.35 ms (first 24 pairs: 0.15). Trust the deltas and the order, not the absolute times.

### 5.1 Two findings bigger than any feature
**LIGHT-17 The ink pass is the frame budget.** `tour`: ink run twice +5.3 ms, three times +10.7, skipped -5.2. So one ink pass = about 5.3 of 12.4 ms.
Gate 2, where I believe the 5.4 ms was recorded, had 420 lines of ink shader; today 652. Putting gate 2's shader into today's build gives 9.7 ms, wave 3's 10.4. So about 2.7 ms of
the "machine problem" is our own shader; the rest (3-4 ms) is unexplained. The timers improved from 70 to 38 ms with no change in frame time, so timer
stretch is not the cause. M1 and M8 stand at 15.5 ms: today they miss the 11 ms budget before wave 6 adds anything.
-> Job 1 of the LIGHT + FX lanes: ink pass <= 2.5 ms (measured with `CO_RENDER_POST_REPEAT`). First look: per-tap matrix work, sky work, noise calls. Cost M.

**LIGHT-18 At night, dark materials print as lit and light ones as shadow.** On M8 the dark asphalt is in the lit band and the white crosswalk on it is hatched
as shadow (`CO_RENDER_BAND_DEBUG=1`). Cause: CEL:171 divides by `1 - amb_share`, 0.005-0.02 at night, and Bevy's ambient SPECULAR is large relative to a dark
albedo. That residue is blown up past every threshold, so a flash cannot raise the asphalt at all, even at 6 million lm. Test: subtracting the ambient the
material really received (`bevy_pbr::ambient::ambient_light`) removes the inversion, and the agent gets a moon shadow he did not have. Cost +0.24 / +0.30 ms.
It changes every night page, so pools and scripts need a retune. C3, F2 and D1 on night levels stand on it. Cost M, before them.

### 5.2 Features
| Feature | p50 delta ms, each A/B/A run | Survives cel + ink? (seen on captures) |
|---|---|---|
| 2 lamp spots, shadow maps, far / near view | 0.00 +0.10 / +0.19 +0.28 +0.17 | **yes**: a clean inked body shadow in the pool |
| 2-4 cone meshes, far / near view | -0.02 +0.07 / +0.03 -0.03 -0.06 | **yes**, best value of all; must be open cones (the base disc fights the ground) |
| Flash spot + shadow map | +0.66 +0.61 / +0.59 +0.59 (+2.16 outlier) | **yes in shape**, only where LIGHT-18 lets the ground react |
| Same, fired as 10 pulses per second | +0.52 +0.43 | p95 +1.6 / +0.7 |
| Flash point light, 6 faces | +0.79 +0.91 | yes, dearer, no gain |
| Bevy SSAO low | +2.57 +2.57 (medium +3.7, high +6.2, paired rounds) | **no**: HIGH quality moves 0.05 % of day pixels, 0.5 % at night |
| My contact-ink prototype, 8 / 16 taps | +1.43 +1.42 / +2.23 +2.15 | **weak**: a few dashes under boots, a line under crates |
| Roughness noise in cel | +0.62 +0.74 (M0 +0.56 +0.52) | not shown: 0.2 % of pixels on dry M0; no wet floor tested |
| 2 warped drifting cloud decks (M0, static view) | +1.20 +1.10 | yes, clearly better shapes; 3 field reads per pixel must become 1 |
| Bevy motion blur, 1 sample | +0.78 +0.70 (M0 +0.55 +0.52) | **no**: a leg fades to sand colour inside a crisp outline |
| Env map 64 px on all materials | +0.92 (paired rounds), bake 3.5 ms once | barely (0.4 %): use 6 ambient colours in the cel shader instead |
| Ray-marched fog, 1 lamp + moon, 16 steps | +7.56 +7.37 | as a grey veil: no |
| **Whole set: flash caster + 2 lamp shadows + 4 cones** | **+0.78 +0.67 far, +0.75 +0.72 near** | yes |

**Flash colour does not survive at night today.** A yellow flash (hue 47) prints as violet-grey, hue 249, on M8's white crosswalk; the blue night ambient and grade win. The
coloured spill in GRADE is switched off at night (R:1565). C1 needs it ON at night as a hue REPLACE with `muzzle_cols[4]`, or per-weapon colour is only visible in the star itself.

### 5.3 What measuring changed in my own text
- Contact ink: NOT worth 1.4 ms as built. New F1 text: solid ink ellipse under each planted foot and wheel (decal mesh) + heavier base line on crates. Screen-space version only if LIGHT-17 pays.
- Roughness noise: wet stone, metal and ice only, and only after a test on M9 and M1.
- Lamp heads must hang on an arm: a spot on the post is blocked by its own post, and an omni lamp left beside it fills the shadow in.
- The C3 wall test (>= 8 % of the wall box) is still UNTESTED: I proved a ground shadow only.

### 5.4 Recommended set and quality tiers
| | LOW | MEDIUM | HIGH |
|---|---|---|---|
| Render scale (logical 1600x900) | 1.25 | 1.5 | 2.0 |
| Flash caster | off | player + enemy firing at him, one at a time | same |
| Lamp shadow maps, others = ink shadow (STEALTH-7) | 0 | 1 | 2 |
| Cones | 4 | 8 | 12 |
| Clouds | 1 deck, drifting | 2 decks | 2 decks |
| Foot and wheel ink ellipses, night fix, flash colours, speed lines | on | on | on |
| Budget for all of it | <= 0.3 ms | <= 1.0 ms | <= 1.5 ms |

M8 p50 by scale: 2.0 = 15.5, 1.5 = 6.9, 1.25 = 6.6, 1.0 = 6.7 ms; M1 1.5 = 6.9. Below 1.5 the CPU is the limit. Ship MEDIUM as default until LIGHT-17 is done.
I have NOT judged line sharpness at 1.5: that needs one jury pair. 8 and 12 cones were not timed.
**Order:** LIGHT-17, LIGHT-18, lamp collider + cones + AI cone, flash table with night spill, lamp shadows, flash caster, clouds. Never: SSAO, motion blur, ray-marched fog.

ROUND1 DONE
