# WORLD — Round 2 replies

OBSERVED = file:line or URL. MODEL = arithmetic or a scan of the top-view maps. INFERRED = judgement.

## A. My replies to the others

**CONTEST LIGHT-I1** (cloud drift 0.4 and 1.1 deg/min): nobody will ever see it move. Real drift is wind / height (MODEL): cumulus at 600 m in 8 m/s = 46 deg/min
overhead, about 12 deg/min low in the sky across the wind; cirrus at 9 km in 30 m/s = 11 overhead, 3 low down. LIGHT's fast layer is slower than real cirrus near the
horizon. Take `drift = wind x speed_mul / height_m`; M6's 400 m mistral cloud then runs at 45 deg/min low down, and that is the picture of a mistral.

**CONTEST LIGHT-I1** (far ring at 400-900 m): the ink pass calls everything deeper than 700 m "sky" (`ink_post.wgsl`, `let sky = zc > 700.0`). The outer 200 m would lose its
outline and get cloud strokes painted over it. Ring = 420-650 m, or LIGHT raises that constant in the same patch. The three value steps (8-12 % lighter each) stay: agreed.

**AMEND LIGHT-I1** (cover): M6 is missing from the list and M10 needs the summit cloud. Use the table in my I1; LIGHT owns the values, WORLD the cloud type and cover per level.

**AGREE LIGHT-3, LIGHT-4, STEALTH-6, ARCH-4**: one sun, one lamp list. Add one line: cloud cover may scale the sun for the AI only if the same factor reaches the drawn sun
(WORLD-14 depends on it).

**AGREE ARCH-3** (`HeightPatch`), **AMEND** two points. (1) The cap of 3 per level must count the drum ramp, so M7 gets 2 eroded patches + 1 ramp. (2) A patch edge needs a skirt
down to y = 0 and a rim that ends at the surrounding floor within 1 cm, or the ink pass draws a line round every patch.

**AGREE ARCH-17.1** (no erosion everywhere). My hollow-way rule makes it testable: within 1.5 m of a scripted leg the height IS the old height.

**AMEND ARCH-11 / LIGHT-13 / LETTER** (one wind): the resource should hold parameters, not one speed. A gust is a front, so the speed depends on WHERE you stand:
`wind_at(params, pos, t) -> Vec3`, pure, in `co_core`, plus `gust_eta_s(pos)`. LETTER's word needs the eta, the AI and the unit tests need the function without Bevy. LIGHT writes the parameters;
heat.rs then drops its own table (`co_combat/heat.rs:83-91`).

**AMEND CRITIC-19 / I3** (plants and erosion last, as pure looks): two of my items are not looks. The ground hole (WORLD-1) and `HeightPatch` belong in 6.0: without the first M11 has no
sea, without the second E2, in 6.3, has no slope. Plants and far landscape in 6.6: agreed.

**AMEND CRITIC-15** (M7 drums): a better spot than mine exists. MODEL, scan of the M7 top view: ramp centre (68, -12), rolling W, foot at x 62, clear lane for 9 m, then the barrel row at
x 52-53 in front of the depot (`l07_jungle.rs:101`). It crosses the ends of two patrols (lines 134 and 139). Drums down the chute can now blow the existing objective.

**AGREE CRITIC section 6.3** (authored chute, not a general sim): the ramp is straight, the lane is 4 m wide, the rest is variation of start delay, 0-0.3 s, and yaw, +-4 deg.

**CONTEST CRITIC-22** (gust cover on M1): M1's gust is 8 m/s; under LETTER-6 that adds 0.05 to the noise floor for some seconds, which is little. Real wind pages are M6, M8, M10, M11.
Teach the trick on M6, where the mistral also takes the hat. On M1 the snow already hides steps.

**AMEND SCULPT-9** (hat table): better than my single 12 m/s, I take it. But wind at head height behind a wall is not the open value: multiply by 0.4 when a solid stands within 4 m
upwind, so the player learns that a hat only flies in the open. With my gust table (MODEL): fedora and boonie (11) can fly on M6, M8, M10, M11; peaked and flat caps (17) on M6 and M11 only.

**AMEND SCULPT-1** (`co_mesh`): two operators are missing for my rows: `loft_open` (a hull is an open shell with a deck on top, not a capped tube) and
`tube_tree` (branch tubes that share a ring at the fork). Without the second, every fork is two crossing cylinders, and the ink pass draws the crossing.

**AMEND LETTER 3c** (drum rolls, one syllable per turn): right circumference, 1.84 m, but my drums reach 6.1 m/s = 3.3 turns/s, faster than the eye reads. Above 3 m/s write one syllable
per TWO turns, and one word for the whole pile, not nine.

**AGREE MIL-8** (data errors first) and MIL on M5 mercury lamps: blue-white cones in fog also separate from the orange match of my "One match" scene, the only warm light on that page.

**AMEND STEALTH-1** (sun shadow only on clear levels): correct for M6 today. On M3 and M10 cumulus should dim the sun for 3-6 s now and then; `SHADOW_HARD_*` then needs the
moment's cover, not the weather name. Cost: one float from the wind clock.

**CONTEST ARCH section 3, I2 "a hull replaces dozens of props" as a budget gain on M4**: true for the yacht, but M4's cap is eaten by the city and quay dressing, not by boats.
Freed by boats: some tens of 1,076. The larger gain is trees: a kit palm is 7 props, a pine 4 (`kit.rs:247-265`); as one mesh each is 1.


## B. Answers to replies on my ids

**ANSWER WORLD-1** (ANIM, LIGHT agree; ARCH AMEND): CHANGE → `LevelDef.ground_holes: Vec<Rect>` is read by the drawn ground, by ground height for feet and nav, and by the ground ray for bullets.
On M11 each hole gets a bed solid 1.2 m under the water and one flight out, so a man who falls in wades and climbs back; the submarine's draught is hidden by opaque water.
Accept: M11 frame from the dock shows water; a bullet into the pen reports `Water`, not `Dirt`; a scripted walk into the pen gets out within 10 s. First in 6.0.

**ANSWER WORLD-4** (LIGHT agree): KEEP. The constant stays at 700 m, the ring stands at 420-650 m.

**ANSWER WORLD-7** (MIL, CRITIC agree): KEEP, with CRITIC's condition → the first bullet into a puddle draws a small "blp" and the tag NEEDS A FLAME. Tracers do not light it.

**ANSWER WORLD I1** (LIGHT): KEEP. It extends the existing `cloud_field`; no second system.

**ANSWER WORLD I2** (MIL agree; SCULPT AMEND): CHANGE → normals split at the deck edge, the stem and the boot-top only; plating seams are colour lines. The rest stands.

**ANSWER WORLD I3, plants** (SCULPT CONTEST): CHANGE → accepted, I had missed it. All leaf cards of one clump borrow normals from one egg shape; only the outer cards draw the outline; bark keeps its own.
Accept, added: ink inside a crown <= 15 % of its pixels at 15 m.

**ANSWER WORLD I3, ground** (ANIM AMEND, ARCH): CHANGE → drawn slope under 25 deg where men often walk, 32 at most elsewhere; patch rims rounded over 0.4 m. The rest angles in my table apply to
banks and tips nobody walks on. Cap 3 patches per level, drum ramp included.

**ANSWER WORLD H2** (ANIM AMEND, SCULPT-9, LETTER agree): CHANGE → lift speeds from SCULPT's hat table (fedora, boonie 11 m/s; caps, beret 17), not my flat 12. Wind at the hat, x 0.4 with a solid within 4 m upwind.
Beats merged with ANIM: hand on the crown from 80 % of lift speed, save chance 30 %, hand slaps the bare head at 0.32 s, fetch with the 1.3 s pickup clock. A bare head never means a rank (MIL).

**ANSWER WORLD E2** (CRITIC CONTEST, ANIM, LETTER AMEND): CHANGE →
1. Wave 6 builds three: M0 bench, M7 chute at (68, -12) rolling W into the depot's barrels, M6 encore at (-10, 22) rolling N. M1, M3, M5 and M11 stay in the table as data for later. My earlier M7 spot (-22, 9) is dropped.
2. Knock-downs go through `Launched`: 0.7 x drum speed, lift 15 deg, spin 120 deg/s. Drums join the ragdoll colliders. The kill threshold stays at 5 m/s for guards.
3. Lettering: one word for the pack, held as `GRR(OO)` above 2.5 turns/s; the rope creak is `CRR(I)`.

**ANSWER WORLD H1** (ANIM CONTEST, MIL AMEND, LETTER agree): CHANGE → every scene is built from ANIM's five acts plus *hand to a point*. Only M3 (boot) and M6 (notes flying) need their own act and come last;
until then M3 = lean + stretch on the crate, and M6 = the hat alone. Smokers are Recruits or Regulars, never Veterans, so M4's officer holds the cigar and M5's officer only shares the match.
Coordinates and openings stand.

**ANSWER WORLD-12** (LETTER, STEALTH AMEND): CHANGE → my switch is withdrawn. One noise floor N (weather + wind + machines, without gunfire), applied to steps, landings and voices.

**ANSWER WORLD-13** (LETTER CONTEST): CHANGE → withdrawn. INK2's rule is right: tones must not slide. Replaced by 6-10 long pencil strokes in the air on the gust front, gone with it. FX owns them.

**ANSWER WORLD-14** (STEALTH AMEND): CHANGE → a night sky range for the AI: moon out 0.15, covered 0.05, read from `cloud_cover`, same value for the drawn moon. No shadow perception from the moon.

**No reply received on** WORLD-2, 3, 5, 6, 8, 9, 10, 11, 15, 16: KEEP. (WORLD-6 is now ARCH-11, WORLD-9 is ARCH-3.)

ROUND2 DONE
