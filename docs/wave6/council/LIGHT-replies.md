# LIGHT — Round 2 replies

PROBE = my private build. Every PROBE number is PROVISIONAL: the Mac fails its control today (LIGHT.md section 5).
Labels as in LIGHT.md.

## A. My replies

**AGREE ARCH-6** and I correct myself: LIGHT.md section 0 calls lamps "half destructible". The chain exists but nothing can hit the lamp: no
`Solid`, only impacts within 8 cm on something else. The collider is the first patch of F2.

**CONTEST MIL-16 (edge colours).** Four of the listed edges sit within 1.5 deg of M1's enemy rim, hue 19.5 (render.rs:1124): D9642A (0.4), F0641E (0.5),
E8641E (1.3), E8581A (1.4). On M1 an AK or a sawn-off would burn in the colour that means "enemy". Edges must keep >= 18 deg like the stars. MIL has
since offered to use my colours; I take the shapes and `fireball_p` from MIL-16.

**AMEND STEALTH-7 (ink shadows replace shadow maps).** Best idea of the round for the AI contract, but the cost argument does not hold: PROBE, 2 lamp
spots with real shadow maps cost less than run-to-run noise on M8. So: nearest 2 lamps in the player's range = real shadow maps
(hats, guns, crates and rails come free); every other lamp and the moon = ink shadow from `co_ai::shadow::cast`. One flag `draws_shadow: Map | Ink | None`
per lamp, as ARCH asks, so there are never two shadows. SCULPT's 16-capsule outline is the right drawing.

**AMEND CRITIC-16 (glow held between shots).** Agreed, and it changes my C3: during a burst the caster stays ON at 75-100 % instead of pulsing. The
shadow then stands still, which also reads better. Cost becomes continuous while anyone fires, not 3 frames (PROBE: about 0.5 ms). `FlashBudget`
is mine to write.

**CONTEST CRITIC-19 (F1 entirely in 6.6, "pure looks").** Contact ink is not a look: it pins feet and crates to the floor, and readability and craft
are two of the three stuck medians. It lives in one shader and touches no other lane. Move it to 6.1 beside F2 cones; sky bake, roughness and
speed lines stay in 6.6. Condition: a before/after pair that a juror prefers, and the cost in LIGHT.md section 5.

**AMEND SCULPT-2 (line weight in vertex-colour alpha).** Cel alpha is full: band 0.25-1, foliage +2, markers 0.17 / 0.20. There is a free seat elsewhere: the
normal prepass is `Rgb10a2Unorm` and Bevy always writes 1.0 in its 2-bit alpha (bevy_core_pipeline prepass/mod.rs:52, bevy_pbr
prepass.wgsl:187, OBSERVED). Four weights: 0 none, 1 thin, 2 normal, 3 heavy. It needs our own `prepass_fragment_shader` on the cel material
(ExtendedMaterial has the hook) and the ink pass already binds that texture. Default 3 = today's line, so old models do not change. Cost S-M, LIGHT + FX.

**AMEND SCULPT-3 (triangle budget).** Support, with a reason you did not list: every shadow view draws the soldiers again. The sun already has 4
cascades; C3 and two lamps add up to 3 views. 18,800 -> 8,700 triangles per soldier pays for them. Ask: a `shadow proxy` flag so hands, laces and
folds do not cast.

**AMEND LETTER-8 / LETTER-19 (`LetterPass`).** Order must be Grade -> Ink -> Letter -> Flash -> FXAA. After ink, so letters get no foreign outline (your F8); before
Flash, so rain and halos fall over the words; before FXAA, so edges are smoothed. It must read the depth prepass itself for occlusion. I land the
empty node in 6a.

**AGREE WORLD-1, WORLD-4.** The ground hole is in `world.rs`, my file: `LevelDef.ground_holes: Vec<Rect>`, plane split into strips, no shader work. 700 m stays as the
sky constant; the ring adapts.

**AGREE ARCH-16, ARCH-11 with WORLD's `wind_at(params, pos, t)`.** I write the parameters, nobody stores a private wind.

**AMEND MIL-22 (signal flare).** Lovely light, but a drifting light over the whole yard needs a second sun with cascades. Do it as the moon's own light: for 20 s its
colour and direction are animated, no new caster. Later wave.

## B. Answers to replies aimed at me

**ANSWER LIGHT-10 / F2 M5 lamps** (CONTEST MIL): CHANGE. The page I cited describes the city today; I wrongly read it back to 1972.
-> M5 yard masts = mercury, sRGB (.80, .92, .95); tungsten (1, .78, .48) in huts and the signal box; sodium for M8 and M10 only.
Consequence nobody has listed: M5's enemy rim is mint, hue 158 (`script_for`), only 34 deg from mercury's 192. It must turn orange, and the M5 sky glow, `light_tint`
and one unit test (`sky_hor.x > sky_hor.z * 2`) change with it. That is a full regrade of the "sodium fog" page the jury knows. FLAG for the owner: history or the orange.
MIL's sources are excerpts, so the dates stay INFERRED.

**ANSWER LIGHT C1** (AMEND MIL): CHANGE, all five accepted. (1) `ar762` star kicked 20 deg up-right. (2) `ar556` 6 petals. (3) `sg12d` 0.85 m, `sg12p` 0.60 m.
(4) `sn762` = narrow spear 0.55 x 0.20 m; `br762` keeps the cross. (5) add `fireball_p` from MIL-16, one frame at 1.8 x size, asked from `FlashBudget`, at most 1 per second.
MIL reviews shapes, LIGHT owns colours and light values. One table: `co_combat/flash.rs`.

**ANSWER LIGHT-C2** (CONTEST ARCH, AMEND LETTER): CHANGE -> own pool of 48 puffs, never the shared 640; erosion uses the one shared wear texture
(smoke, letters, footprints, star tails). Text: "ink wears away, it never turns transparent". Reticle limit goes to CRITIC's 30 % -> I keep 15 %.

**ANSWER LIGHT-C3** (AGREE ARCH, 1.5 ms limit): KEEP the single forward spot, CHANGE the timing to CRITIC-16's held glow. PROBE says about 0.5 ms, under your limit.

**ANSWER LIGHT F1, contact ink** (AMEND SCULPT): CHANGE -> radius 0.35 m on sets, 0.10 m on actors, none on heads. The ink pass must know "actor": the 2-bit normal
alpha of my SCULPT-2 reply cannot carry both, so heads and hands use weight 1 = "thin line, no contact ink".

**ANSWER LIGHT F1, smear ghost** (AMEND ANIM): KEEP + ANIM's text: ghost = capsules of 33 ms ago, only limbs above 5 m/s relative to the body, never the head.

**ANSWER LIGHT F2** (AMEND STEALTH): CHANGE -> `draws_shadow` is data in the lamp list, written by LIGHT, read by the AI. When a lamp leaves the list, its stimulus stops, earned suspicion stays.

**ANSWER LIGHT-I1** (CONTEST x2, AMEND WORLD): CHANGE on all three. Drift = wind x speed_mul / height; ring at 420-650 m; cover and cloud type from WORLD's table. And one
correction of my own: a cloud field already exists, frozen and day only (ink_post.wgsl:222), so the row EXTENDS it.

**ANSWER LIGHT-11** (AMEND CRITIC): CHANGE -> single shots only, at most once per 2 s, never on automatic fire.

**ANSWER LIGHT-12** (AGREE STEALTH, CRITIC): KEEP + STEALTH's rule: crisp only when a guard's test succeeded in the last 0.2 s.

**ANSWER LIGHT-15** (AGREE MIL, CRITIC): CHANGE -> merged into CRITIC-16; the setting only lowers it further.

## C. Corrections after measuring (LIGHT.md section 5)

**WITHDRAW my CONTEST of CRITIC-19.** I asked for contact ink in 6.1, on condition of a convincing pair. The pair is not convincing and costs 1.4 ms. F1 stays in 6.6,
except foot ellipses (decals, cheap) with F2. What must move to 6.0 instead: LIGHT-17 (ink pass 5.3 ms -> 2.5) and LIGHT-18 (night bands inverted).

**ANSWER LIGHT-C3** (ARCH's 1.5 ms limit): measured +0.6 ms PROVISIONAL, p95 up to +1.6. On by default in MEDIUM and HIGH, after LIGHT-18.

**AMEND STEALTH-7, confirmed:** 2 lamp shadow maps cost 0 to 0.3 ms and print a clean inked shadow. Ink shadows for all other lamps.

**AMEND LETTER-16 and WORLD I1:** both add work to the ink pass, which is already 43 % of the frame. LETTER's own limit (+0.4 ms) is right; it comes after LIGHT-17.

ROUND2 DONE
