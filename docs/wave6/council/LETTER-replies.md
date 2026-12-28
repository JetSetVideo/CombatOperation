# LETTER — Round 2 replies

MODEL = formula run in Python. OBSERVED = file:line or URL. Numbers without a label are INFERRED.

## A. Replies to other roles

CONTEST MIL-13: as written the owner's bomb never TICKS. MIL gives a beep to M7-M11, and the only two bombs are M8 and M11. DRAFT.md:27 asks for "a bomb
ticking". Fix: the M8 charge is run by a clockwork timer bolted on by the crew (tick), M11 keeps the beep. The size law also needs changing: nearness is 0
beyond 12 m, so the word cannot lead the player from two rooms away, and 1.0 / 0.5 / 0.25 s are jumps, the last one 4 per second. Proposal: LETTER-14
(25 m, geometric size, smooth period, 2.9 per s at most). I take MIL's faces, dates and "at most two bombs".

AMEND CRITIC-18: yes to three voices, the 2 reserved Danger slots, the total of 7, 8 % / 15 % of the frame, and the icon when words are off. Three changes.
(1) Casings are ACTION while the gun fires, not Mood: "none in Combat" would delete the owner's own example, brass on a wooden floor while shooting.
(2) No 50 % opacity: a grey ghost word reads as a rendering fault on an ink page. Mood words are quiet by SIZE and thin contour. (3) Add a glyph cap of 96,
because stretched words make "7 words" meaningless as a cost.

AMEND CRITIC-22: good, and it beats my "word starts at gust onset". The word starts 1.5 s ahead as a thin contour upwind, travels toward the player, and fills with
ink when the gust arrives. The fill is the signal "now". Needs `gust_eta_s` in ARCH-11's `Environment`.

AMEND ARCH-13: right that a drawn word must never alert a guard. But add the reverse guarantee, or the page lies: when a cue has a matching `Noise`, both carry the SAME
loudness, taken from one call. `SoundCue` also needs `normal`, `vel`, `surface` and `id`: without them no word can lie on a wall, follow a drum or
grow while a sound lasts. Test: each frame, cue loudness = noise loudness for pairs with the same source and kind.

CONTEST ARCH map row G1 (id ARCH-10 for the pools): "one word is 7 text nodes, grow in steps of >= 80 ms" is true only if we keep UI text. UI text cannot
do perspective, occlusion, erosion or per-letter timing (fx.rs:715-787). Four of the owner's requests depend on those. One mesh + one atlas in a `LetterPass` replaces
168 nodes by 1 draw, and the 80 ms limit goes away. I agree with ARCH-10's own pool rule: 96 glyphs, telemetry `fx_glyph_pool_peak`. The node must be registered in
`render.rs`, which is LIGHT's file: 6a should land an empty node so FX never edits it.

AGREE ARCH-11: one `Environment`. Lettering reads wind, gust and wetness from it. Please add `noise_floor` as a derived value so all readers share LETTER-4's N.

AMEND LIGHT-C2: erosion instead of opacity is the right rule. Make it one rule for smoke, letters, footprints, star tails: "ink wears away, it never turns
transparent". One shared noise texture for all four, so they wear in the same hand.

AGREE LIGHT-3, STEALTH-6: the words obey the same principle as the light: what is drawn is what the guard perceives.

AMEND ANIM-6 (stars): I take the anchor `HeadTop` + 0.12 m, radius 0.22 m scaled by head size, and the ring that keeps turning on a fallen body. Two changes: equal
120 deg spacing looks machined (use +-8 deg jitter), and constant 1 turn/s hides the state (1.3 falling to 0.5). Countdown: last `max(0.5 s, 25 %)`, one star per
third. With the player's 1.2 s stun (CRITIC-8) my 25 % alone gave 0.1 s per star: too fast to read.

AGREE ANIM-9 (the dog's shake): cue `FL(A)P` one syllable per half wave, drops flying off tangentially, class Mood. Added to table 3d.

AGREE MIL-17: challenge words per country are the best lettering idea outside my file. AMEND on form: a shout is a VOICE, so it goes in a jagged balloon with a tail to the
mouth, not as a bare effect; the player must know who spoke. Every font we ship has the signs needed for proper spelling: MONSIEUR ? HÉ, VOUS !, ¡ALTO! ¿QUIÉN
VIVE? (MEASURED: I read the character tables of all 7 font files). So no "HE, TOI!" without its accent.

AGREE MIL-12 (silenced .22 at 0.20 instead of 0.05): in my size law the old value would print 15 px letters; the new one gives 30 px, still under half of a
normal shot (MODEL, 3.5 m, calm).

CONTEST STEALTH-9 as drawn: a broken outline of the agent looks like a second enemy on an ink page, and I4 adds broken lines everywhere. Keep the idea, change the
sign: a pale blue PENCIL figure, no ink. Pencil = what they think, ink = what is. Then no juror mistakes it for a person.

AMEND SCULPT-2: agreed that lines come from split normals. I need one more channel: overshoot strokes and "missed corners" must know which corners are drawn corners.
Please have `co_mesh::bake` return the list of split edges meeting at convex corners; the overshoot quads come from that list, not from guesses.

AGREE CRITIC-19 on order for G1 (core in 6.1) and AMEND for I4: its actor and reticle damping must be tested with the new bodies (6.5), so I4 merges after them, never
before.

AGREE WORLD H2: one front, seen in the trees before it arrives. The wind word rides on that same front, so the eye gets two warnings that agree. By WORLD's table my
6 m/s threshold gives wind words on M1 M3 M6 M7 M8 M9 M10 M11, none on M4 (gust 4) or foggy M5 (gust 2), and M2 sits exactly on it (gust 6): no word there.

AMEND WORLD-12: same goal as LETTER-4, but "steps count half while gust01 > 0.6" is a switch, and it covers steps only. Use the noise floor N for guards too: a gust, rain,
a generator and gunfire then all cover, by degrees, with one formula. If STEALTH refuses N in `hear()`, take WORLD's switch and I will read it.

CONTEST WORLD-13: hatching that leans with the wind moves every tone on the page at once. INK2's rule is that tones never slide (ink_post.wgsl:9-10), and
a still camera in M11 wind would crawl for the whole mission. Give the wind its own marks instead: 6-10 long pencil strokes in the air, on the gust front, gone with it.

AMEND WORLD E2: drums reach the foot at 6.1 m/s = 3.3 turns per second (MODEL, 1.84 m per turn). One GOLONG per turn is then unreadable. Above 2.5 turns/s the word
drops its middle and runs together as one held `GRR(OO)` band under the whole pack: one word for nine drums, never nine. The 0.5 s rope creak gets `CRR(I)`.

AGREE WORLD H1 scenes, for lettering too: each needs at most one small word (M9 `FL(A)TCH` for the water, M11 `CRR(I)` for the mooring line, M10 `gl(oo)` for the tea).

## B. Answers on my own ids

ANSWER LETTER-3 (no contest): KEEP. One consequence of STEALTH's reply to LETTER-6: size on the page uses N_page, hearing uses N_guard (below).
ANSWER LETTER-6 (AMEND STEALTH, WORLD): CHANGE -> two sums from one source. `N_guard = weather + wind + machines` (this is `Environment.noise_floor`); `N_page = N_guard +
gunfire term`, used only for drawing. Guards apply `L >= 2 N_guard` to steps, landings and voices, never to shots or glass. The wind word uses `gust_eta_s`: thin line 1.5 s ahead,
filled when the gust arrives (CRITIC-22).
ANSWER LETTER-8 (AMEND ARCH, AMEND LIGHT): CHANGE -> order Grade, Ink, Letter, Flash, FXAA; the pass reads the depth prepass itself; reticle and HUD stay above it; the UI-text path stays
compiled and selectable until the pass has run on all 12 levels. FX owns `letter_pass.rs`, LIGHT lands the empty node.
ANSWER LETTER-9 (CRITIC-18): CHANGE -> three voices replace my six classes: Danger 2 reserved, Action 3, Mood 2. Total 7 words, 96 glyphs, 8 % of the frame, 15 % for 0.6 s at
a blast. Kept: eviction by weight x remaining life inside a voice, 0.25 s minimum life, overlap rule, edge words.
ANSWER LETTER-11, row "drum rolls" (AMEND WORLD): CHANGE -> up to 3 m/s one syllable per turn (1.84 m), above that one per two turns, so 1.7 per s at the foot of the ramp
(MODEL). One word for the whole pile. This replaces the held band I proposed in part A.
ANSWER LETTER-12 (AMEND ARCH, AMEND STEALTH): CHANGE -> `surface_at(pos, y)` computed per solid at load; "under a roof" once per walk-grid cell at load. Prints are evidence: a guard
crossing a player print younger than 60 s off any patrol line turns Suspicious (0.30) once and looks along the toes. The ring buffer keeps owner and time for that.
ANSWER LETTER-13 (MIL): CHANGE -> shotgun hulls are paper (`pof`) on M1, M2, M3 and plastic (`TOP`) from M4 on.
ANSWER LETTER-14 (AGREE MIL): KEEP, now the only size law. M8 ticks (mechanical dial), M11 beeps and ends in one long tone, `B(II)P` held until the end.
ANSWER LETTER-15 (AGREE ANIM, AGREE SCULPT): KEEP with ANIM's timing: countdown = last `max(0.5 s, 25 %)` of the stun. Centre 0.10-0.12 m above the skull clears every hat
(SCULPT checked). With the player's 1.2 s stun each star has 0.17 s to leave.
ANSWER LETTER-16 (AMEND SCULPT): CHANGE -> plate shift is 0 on faces, hands and hats, x 0.5 on clothes. Overshoot reads `Baked.corners`, whose list is empty for heads, hands and hats.
ANSWER LETTER-17 (CONTEST CRITIC): CHANGE -> the dog leap is removed: CRITIC is right that a rich page would bury a danger. Five moments remain; none may start while a Danger word is live.
LETTER-1, -2, -4, -5, -7, -10, -18, -20, -21, -22: no contest received. KEEP. LETTER-19 (AGREE STEALTH, CRITIC): KEEP, underline only when a guard really heard it.

## C. Values valid after Round 2 (this list wins over LETTER.md)

| Constant | Value |
|---|---|
| Words live, Danger / Action / Mood | 2 / 3 / 2 |
| Glyphs live | 96 |
| Frame share, normal / blast for 0.6 s | 8 % / 15 % |
| Hidden rule | draw if `D_ear < audible_radius(L)` and `L >= 2 N_page` |
| Guard rule (steps, landings, voices) | heard if `L >= 2 N_guard` and `hear() > 0` |
| Bomb | LETTER-14 formulas; M8 tick, M11 beep |
| Stun ring | radius 1.6 x head radius + 0.04 m, 1.3 -> 0.5 turns/s, countdown `max(0.5 s, 25 %)`, max 6 rings |
| Drums | 1 syllable per turn up to 3 m/s, then 1 per 2 turns, 1 word per pile |
| Prints | 512, evidence for 60 s |
| Lavish page | 5 moments, 2.0 s, one per 45 s, never with a Danger word |
| Pass order | Grade, Ink, Letter, Flash, FXAA |

Still unmeasured: GPU and CPU cost of `LetterPass`, cost of the I4 changes. Nothing of mine has run in the game.

ROUND2 DONE
