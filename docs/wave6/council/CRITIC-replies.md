# CRITIC — Round 2 replies

OBSERVED = file:line or a council file. ARITHMETIC = worked out from numbers in the repo or the council files. INFERRED = judgement.

## A. My replies to the others

**CONTEST ARCH-8 and MIL-12 (one new action `Knife`, with tap and hold):** no new key is needed. `Kick` is bound to G and has no meaning
behind an unaware guard, so G can be the knife there and the kick everywhere else. MIL's version also puts a kill on TAP and a grab on HOLD of
the same key: a slow finger kills the man you wanted alive. In CRITIC-1 the two outcomes sit on two keys (F grabs, G cuts), both printed on the
tag. On the pad, ARCH is right that nothing is free; merging the goggles frees one button, so no chord is needed.

**CONTEST ARCH-8 (roll = Jump while aiming or crouched):** Space from a crouch already means "stand up" (`player.rs:486-492`, OBSERVED), and it
would take jumping away from an aiming player. ANIM found the same.

**CONTEST ARCH-18 (6b: ten lanes land 28 rows at once, then 6c and one gate 6d):** the file split is right, the delivery is not. New dangers
(dogs, ranks, shadows) and new powers (darts, shield, disarm) would meet for the first time at the last gate, where nobody can tell which one broke
the balance. Keep the ten lanes and their files, but MERGE by the sub-waves of CRITIC-19, each with its own play gate. A lane may work ahead;
its rows stay behind `CO_W6_OFF` (ARCH-16) until their sub-wave opens.

**CONTEST MIL-15 (8 darts) and STEALTH-5 (head 1.0 s, sleep 120 s):** ARITHMETIC: 8 darts put 67-80 % of the guards of M1-M9 to sleep, and more
men than M10 has (6 placed bots). 120 s is half of M4's 240 s par time, so a sleeper is out for good. Keep 3 darts, 3 / 6 / 8 s (ANIM's numbers), 75 s.
Correction to my own text: M10 has 6 bots, not 10-12, so it gets 2 darts. **Also contest the slot:** replacing slot 4 takes the crossbow from M4, the
sniper rifle from M5 and M10. Put the dart gun in the sidearm slot that the level needs least; a silent level with two silent guns is no choice.

**CONTEST STEALTH-2 and its table (rank 1 keeps the warning burst after a challenge):** that is two courtesies. At 10 m by day a recruit already
needs 4.0 s to shoot, against 1.6 s now, then misses on purpose on top. With 60 % recruits in M1-M3 the first three missions lose their danger.
Rule stays one courtesy per contact (CRITIC-10). To keep the character: the recruit's courtesy is a nervous wild shot that ENDS his Hold at 1.2 s.
**AGREE** with everything else in STEALTH-2, above all "no sixth Alert value" and at most 2 challengers.

**CONTEST WORLD E2 (ramps on M0 M1 M3 M5 M6 M7 M11):** seven placements of one trick make it furniture. The second pile already bores, and each ramp
costs a patch, sight lines and a re-run. Wave 6: M0 (bench), M7 (the lesson, serves the depot), M6 (encore). The other four stay listed for later.
**AGREE** that a bullet does not light oil (WORLD-7), with one condition: the game must SAY so. First bullet into a puddle = a sad drawn "blp"
and the tag "NEEDS A FLAME"; otherwise players think the feature is broken. My "oil lit by tracer" (CRITIC-15, M7) is withdrawn.

**CONTEST SCULPT-6 (eye height follows the body, 1.50 to 1.75 m):** the player cannot see an 11 cm difference in a guard's eyes, so being spotted over
one wall and not the next will feel random. It also reopens cover posts on every level (SCULPT's own risk 2). Keep one gameplay eye of 1.62 m
for all, draw the eyes where they belong. **AGREE** with one ring table for the drawing and the hit boxes: that one the player does feel.

**CONTEST LETTER-17 (lavish page on the dog leap):** the leap is the one second in which the player must read the danger and roll (ANIM-9: 1.0 s from first
sign to bite). Heavier lines, extra hatching and bigger words for 2.0 s bury it. Replace it with "last star goes out" or "hat caught". The other
five moments are safe because the player has nothing to dodge.

**AMEND MIL-11 (rank marks per mission):** beautiful, and twelve different codes to learn. M5 gives a peaked cap to both Regular and Elite; M10 gives
the helmet to the Elite, M0 to the Recruit. Add one sign that never changes: **0, 1 or 2 blocks of colour on the upper arm**, as MIL already does for
M11, plus ANIM-14's walk. Costume then carries the period and the blocks carry the rule.

**AMEND MIL-18, MIL-19, MIL-21, MIL-22, STEALTH-10 (radio call, password, check-in, flare, missing comrade):** each is good; five together are a second
stealth game. One of them for wave 6: STEALTH-10, because it is small and gives body-finding its reason. Then MIL-18 first in the next wave.

**AMEND LIGHT-11 (flash photograph):** it keeps enemies lit for 0.4 s after each shot. In automatic fire that is a permanent light and it erases the
darkness the player bought by shooting lamps. Allow it for single shots only, at most once per 2 s.

**AMEND ANIM-5 (player thrown at 60 %, control back in 1.2 s):** yes, but the blast that threw him must also start CRITIC-8's stun immunity, or he
lands, sees stars and loses 2.4 s in a row. One loss of control per blast, 1.2 s in total.

**AGREE STEALTH-7, LETTER-19, LIGHT-12:** together these are the best idea of the round. What the guard sees and hears is drawn on the page, and
nothing else is. They turn D1 from a hidden rule into a readable one, so they outrank any lighting feature.

**AGREE ARCH-2, ARCH-7, ARCH-15, ARCH-16, MIL-8, ANIM-11, ANIM-13:** cheap, and each one prevents a class of bugs or proves a claim.

## B. Answers on my ids

**ANSWER CRITIC-1** (ARCH: one condition): KEEP, with the condition added. In 6.0 `mission.rs`, `player.rs` and `range.rs` act on `ContextAction` only;
`net.rs` keeps the raw key. Accept: one press performs exactly one action, tested with a document lying inside a Rescue radius.

**ANSWER CRITIC-2** (ANIM): CHANGE -> trigger reads the sprint KEY, not the sprint gait, so side rolls fire. Highest capsule top <= 0.78 m from 0.12 to 0.46 s;
dive and rise are honestly exposed. Straight-back roll comes later, as ANIM asks.

**ANSWER CRITIC-3** (ARCH): CHANGE -> the linger rule changes only together with a re-run of all 11 scripted missions, in the same patch, first in 6.0.

**ANSWER CRITIC-5** (ARCH-17.5, ANIM cut 3): CHANGE -> no stairs, no doors while holding a man; the GRAB tag goes away 1 m before a stair.

**ANSWER CRITIC-6** (MIL and ANIM agree on 6 s / 3 s / 75 s): CHANGE -> limb 8 s, head or neck 3 s, torso 6 s, floor 1.8 s with a second dart. 3 darts, 2 on M10. A vest,
plate or helmet stops a dart. A dart counts as `sting`: level 0.35 and a direction, no position (STEALTH's form).

**ANSWER CRITIC-7** (MIL): CHANGE -> a rifle, shotgun or .357 round BREAKS the gun, a pistol round knocks it away. The surrender odds are STEALTH-4's.
Still no disarm of the player.

**ANSWER CRITIC-9** (ANIM): CHANGE -> the warning is the gather: two short strides, 0.50 s, then 0.53 s in the air. Bite numbers unchanged. From M5 on the handler can recall.

**ANSWER CRITIC-10** (STEALTH): CHANGE -> the challenge publishes `Searching`, not `Alerted`. They are right: `behaviour.rs:93-95` sends an Alerted guard to the alarm, and
the HUD would print "!" while the player still has a chance. Times are `CHAL_*` of STEALTH-2, one courtesy per contact.

**ANSWER CRITIC-12** (SCULPT, MIL): CHANGE -> new text: "Three bodies, LEAN, STOCKY, BIG, no medium one. BIG always means heavy, LEAN sniper, STOCKY handler;
guards are LEAN or STOCKY from a level list. Body changes mass and speed, never health; extra health comes from a vest or helmet you can see. Rank is read from 0, 1 or
2 colour blocks on the upper arm in every mission, plus posture; hats carry the period. **A bare head means nothing**, because the wind takes hats."

**ANSWER CRITIC-13** (ARCH, STEALTH): KEEP, with ARCH's bus rule: darts, disarms and grabs never emit `BodyHit`.

**ANSWER CRITIC-14** (STEALTH): KEEP, plus: a guard refused by the budget takes the corner the player will leave by.

**ANSWER CRITIC-15** (WORLD, MIL): CHANGE -> M7 chute at (68, -12) rolling west onto the depot's barrels, so the drums do serve the objective. "Oil lit by tracer" becomes
"lit by flare, blast or cigarette". The practice stack stays 30 m away from any guard.

**ANSWER CRITIC-16** (ARCH, LIGHT-15): KEEP. One resource, LIGHT writes, `ask(kind, area, now) -> allowed strength`, lands in 6.0. MIL's rare fireball
counts as one of the three flashes.

**ANSWER CRITIC-17** (all agree): KEEP. No dog ragdoll is built.

**ANSWER CRITIC-18** (LETTER): CHANGE -> casings are Action while the gun fires; no transparent words, Mood is quiet by size and thin line; 96 glyphs at most in 7 words.

**ANSWER CRITIC-19** (ARCH, ANIM, SCULPT, WORLD, LETTER): CHANGE. Lanes keep their files for the whole wave (ARCH); 6.0-6.6 become **merge gates**, that is, the
order in which rows are switched on in the shared build. New content of the gates:

| Gate | Rows switched on |
|---|---|
| 6.0 | prompt, pad, flash limiter, `Condition`, `Launched`, one light truth, wind, `HeightPatch`, ground holes, MIL-8 data, 7 fake dogs -> guards, strafe twist and aim-rate fixes, M10 stall |
| 6.1 Eyes | D2 D3 D1 F2, G1 core, A2 on today's pieces with the shared hit table |
| 6.2 Hands | E1 B2 E5 H1 |
| 6.3 Chain | E2 B3 G2 H2 C2 |
| 6.4 Precision | E3 E4 E6 C1 C3 |
| 6.5 Dogs, joints | E7, rest of B1, A1: hands, heads, one skin if it has passed |
| 6.6 Page | F1 I1 I2 I3 I4 |

**ANSWER CRITIC-22** (LETTER, WORLD): CHANGE -> taught on M6. The word starts upwind as a thin line, 1.5 s ahead, and fills with ink when the gust arrives. Cover
works through LETTER-4's noise floor, not a switch.

### Second pass

**ANSWER CRITIC-19** (CONTEST LIGHT: contact ink is not a look): CHANGE -> contact ink moves to 6.1 beside the lamp cones, on LIGHT's own condition: a before/after pair that a
juror prefers, and a measured cost. The rest of F1 stays in 6.6.

**ANSWER CRITIC-19** (SCULPT: hands at 6.2): CHANGE -> hands move to 6.2, because knife and grab are judged on them there. Heads stay in 6.5, the one skin when it passes.

**ANSWER CRITIC-11** (STEALTH: cap 0.65, not 0.5): CHANGE -> 0.65. I set the cap on the threshold itself, which would flicker. The promise is the same: never above Searching.

**ANSWER CRITIC-8** (ANIM-5, LETTER-15): KEEP. A blast that throws the player starts the immunity; the ring counts down in the last 0.5 s.

**CRITIC-4, -20, -21, -23, -24, -25, -26:** no contest received. KEEP.

**MIL's contest of ANIM-10** (may Veterans lean?): I side with MIL. They lean with the gun in hand; they never smoke or stretch.

## C. Tie-breaker rulings, for the PARENT

1. **Keys:** HAND = F, STRIKE = G, roll = crouch with the sprint key down. No new action. Settled, no opposition left.
2. **M5 lamps, sodium orange or mercury white-blue:** the owner decides. Until he does, keep the orange. MIL's history is the better one, but the change is a full regrade of a
   page the jury praised for its colour identity, and it would hide what wave 6 really changed. The codex must not claim "1972 sodium".
3. **Bombs:** one, in M8, mechanical, ticking. M11's beep is written down for later.
4. **Drum piles:** M0 bench, M7, M6. **Dogs:** M5 first, then M1, then M7. In M1 the pair stands beyond the castle gate and is released only by the alarm, because M1 is the first
   lesson and its dog cannot be called back.
5. **First row to switch off** if p95 passes 16.6 ms: C3, then the second lamp shadow. Never the lamp cones or the drawn shadow a guard can see: those are rules, not looks.
6. **D1 without a drawn shadow is not shipped.** If STEALTH-7 slips, D1 works only under the two shadow-mapped lamps and the sun.
7. **Lettering fallback:** if `LetterPass` slips, ship LETTER-2, -3, -4 and -14 on today's UI words. The bomb and the growl do not wait for a renderer.

## D. What still worries me

- **The missions get easier.** STEALTH's model puts the first aimed shot at 10 m by day at 2.1-3.8 s after first sight, against 1.6 s now, before darts, grabs and disarms are added. Gate 6.1 must
  replay M1, M5 and M8 with a human or a fight-back script, not only with the passive runs.
- **There is no trusted frame time today.** LIGHT's machine failed its own control (12.7 ms where the clean gate gave 5.4-6.5). No "it fits" claim in these files is proven. 6.0 needs one clean baseline.
- **Everything about feel here is on paper.** No role ran the game. The numbers are starting points, and the owner's thumb outranks all of them.
- **Text volume:** nine roles wrote about 250 KB. PROMPT.md should carry the "valid after round 2" lists and nothing that a later answer withdrew.

ROUND2 DONE
