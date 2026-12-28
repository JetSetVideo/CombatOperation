# ANIM — Round 2

## A. My replies to the others
**CONTEST STEALTH-5** (`SLEEP_ONSET_S` head 1.0): one second is not enough to show a man falling asleep. The sting needs 0.4 s and the collapse 1.4 s, so a 1 s
dart reads as a silent bullet, which is what CRITIC-6 wants to avoid. Proposal: neck or head 3.0, torso 6.0, limb 8.0 s. "A second dart halves what is left" can stay,
with a floor of 1.8 s. Evidence: beat table in ANIM-6. The rest of STEALTH-5 (notice, approach, check, shake) is right, and I can pose it: check = kneel 0.5 s, two
fingers on the neck, eyes on the body, so his back is open for 2 s.

**CONTEST MIL-12** (frontal slash 0.6 s): cut it. It needs a block, a parry and a hurt pose on both sides, three era grips and a hit test, for the weakest use of the
knife. The kick already owns the frontal slot (contact at 0.25 s, action.rs). I side with CRITIC-4. **AMEND the times:** takedown 1.1 s (my beats: hand 0.25, strike 0.50, body on
the floor at 1.10), grab 0.70 s, defuse 4.0 s. The "target turns" case is good: he blocks with the forearm and shoves, 0.8 s. I will pose it.

**CONTEST CRITIC-19** (B1 in sub-wave 6.5): three small parts of B1 must come first. (a) Bots snap their aim in one frame (bots.rs:1270, 1336, 1365), so the D2 challenge
of 6.1 cannot show tracking until that is limited. (b) The 106 deg strafe twist is on screen every time the player walks left. (c) The single blast push (ARCH-7) is a
few lines. Put a+b+c in 6.0 or 6.1. Limb roll, slopes and stairs can wait for 6.5, because they need SCULPT-4 and ARCH-3.

**AMEND CRITIC-9** (leap: "0.5 s crouch"): keep the 0.5 s of warning, change its shape. A dog that stops and crouches at 8 m/s must brake first, which looks like a mistake and
gives the player about 1 s, not 0.5. Use the gather in ANIM-9: two short strides, head low, ears flat, 0.50 s and 3.5 m of ground. The leap adds 0.53 s in the
air, so the player has 1.0 s from first sign to bite. Side-step and roll still win every time.

**AMEND CRITIC-2** (roll): agree on trigger, 0.65 s, 3.2 m and no invulnerability. Two additions. Capsule rule: highest top <= 0.78 m, but only from 0.12 to 0.46 s; the dive and the rise are honestly
exposed. Direction: `sprint_held` only counts forward today (player.rs, `mv.y > 0.5`), so the trigger must read the KEY, not the gait, or side rolls never fire.

**CONTEST ARCH-8** (roll = jump while aiming or crouched): Space from a crouch already means "stand up" (player.rs, `headroom`), and aiming + jump is a jump on every other shooter the
player knows. CRITIC-2's crouch while the sprint key is down ends in the pose the key promises. Same pad cost: two buttons, no new action.

**AMEND SCULPT-4** (spine yaw 25 / 35 / 40 % and a limit of 50): the lowest share is too high. 25 % of 50 is 12.5 deg; a whole lumbar spine gives about 5
(https://learnmuscles.com/blog/2017/08/30/motions-lumbar-spine). Use 12 / 23 / 40 / 25 % for SpineLower / SpineMid / Chest / Neck, limit 40. Your mesh may accept 50 as a
margin. Head: I ask for 63, you accept 70, fine. Please add `thigh: [f32; 2]` to `Twist`; without it the kneecap cannot follow the pole when the foot is planted and the hips turn.

**AGREE ARCH-7** (one blast path). My F9 is a fourth reason: even the good formula is lost, because the impulse travels as energy and comes back as 0.93 instead of 3.9 m/s. Your `Launched
{ victim, velocity, spin, lethal }` is exactly what I need. Send it for corpses too (launcher.rs:324 skips them).

**AMEND ARCH-2** (`Condition`): agree with one state and one writer. Two transitions need a rule, or bodies pop. *Held to Asleep or Dead*: the captor keeps the weight for 0.4 s, then lets go (ANIM-7).
*Thrown to Down*: only when the ragdoll is at rest or after 1.2 s; the pose, not a timer, decides supine or prone. Add `pose_ready: bool`, written by MOTION, read by `status.rs`.

**AMEND ARCH-18** (MOTION lane): B1, B2, B3, knife, idles, `player.rs` and `camera.rs` in one lane is the longest queue of the wave, and `step()` is one function of about 740 lines. Split by file, not by row:
`co_motion/{roll,thrown,pair,idle}.rs` as new pure modules, each returning a pose layer. Then a second person can write `pair` (knife, shield) and `idle` (H1) without touching `locomotion.rs`.

**AMEND ARCH-3** (`HeightPatch`): agree, and it is the only way B1's ankles get anything to stand on. Add one function beside it, `foot_height(x, z)`, that also returns the drawn half-treads of stairs. Today a 0.40 m riser
bends the lead knee to 116 deg (MODEL); with 0.20 treads it is 85-95, near the 94 measured on real stairs (https://pmc.ncbi.nlm.nih.gov/articles/PMC6817922/).

**AGREE STEALTH-2** (Raise and Hold): your `CHAL_TRACK_DEG_S` 90 / 140 / 200 stays under my girdle limit of 250, good. You asked for the challenge pose of the manual, here it is.
First half of Raise: port arms, bore 45 up and across the chest, left hand at chin height; pistol: muzzle 60 up beside the right shoulder. Second half: the bore swings down onto the chest in an arc, head already still.
Front foot 0.35 m ahead, trunk +10. Conscript only: muzzle tremor 1.5 deg at 6 Hz. Veteran: no port arms, straight from low ready in 0.30 s.

**AGREE LETTER-15** (stun ring): it is better than my anchor numbers. I withdraw mine and only supply the head bone and the body sway. Phase-lock one thing: the head lolls at 0.7 Hz, so keep the ring's own wobble (0.5 Hz)
off that value, as you did. The last-quarter countdown starts with my "hand to the forehead" beat at 0.5 s before the end.

**AGREE CRITIC-17** (dogs are hurt, not killed): it also saves a quadruped ragdoll, which would be the most expensive part of E7. I replace it with four poses: yelp, limp on three legs, lie down, sleep.

**AMEND LIGHT F1** (2-frame stretched ghost for thrown bodies and dogs): yes, with the shape taken from the pose: ghost = the capsules of 33 ms ago, on limbs moving over 5 m/s relative to the body, never on the head.
Otherwise a thrown man grows a second skull.

**CONTEST WORLD H1** (twelve scenes, one per level): the scenes are the best writing of the round, but as written they need about twenty separate acts (toast, boot off, cigar lit for another man, shaving, tea poured
from high up, cap wrung out, awning poked...). ARCH caps H1 at 5 and each act is posed by hand. Proposal: every scene is built from my five acts plus ONE new general act,
*hand to a point* (either palm goes to a named point, holds a prop, 3 keys: reach 0.5 s, hold, return 0.4 s). That gives, with no new pose work: M1 brazier (warm), M2 last light (lean + smoke), M5 one match (talk + smoke), M8 steam vent (warm),
M11 no smoking (smoke), M4 toast, M10 tea, M7 mirror, M9 awning (hand to a point). M3 boot and M6 notes flying need their own act: do them last.

**AMEND WORLD H2** (hat beats): same order as mine, so merge. Yours wins on physics (12 m/s, front that arrives, 2 s with his back turned, fetch under 12 m). Mine adds the readable parts: hand on the crown from 80 % of the lift
speed, duck 0.12 s, hand slaps the bare head 0.32 s. Save chance 30 %. Fetch uses the pickup clock that exists (1.3 s, action.rs).

**AMEND WORLD E2** (drum hits): "knocks down / kills" must go through ARCH's `Launched`, or a man hit by 190 kg falls like a man who fainted. Velocity = 0.7 x drum speed along the roll, lift 15 deg, spin forward (the legs are hit
first): 120 deg/s. The drum then rolls OVER or beside him: add the drums to the ragdoll colliders, refreshed every 0.1 s (ANIM-5). The jump-clear needs 0.55 m of clearance: our 1.08 m jump has it for 0.6 s.

**AGREE WORLD-1 and the hollow-way trick in I3**: forcing the path to y = 0 keeps every scripted run. For my feet, two numbers: keep drawn slopes under 25 deg where men walk often (above that the ankle is at its limit and the heel lifts), and
round each patch edge over 0.4 m, one boot length, or the foot flickers between two pitches.

## B. Answers to replies on my ids
**ANSWER ANIM-1** (STEALTH: split eyes and gun; SCULPT takes the struct): CHANGE → two yaws per bot. `gaze_yaw` = eyes and skull, max 400 deg/s, feeds the senses. `muzzle_yaw` = girdle and gun, 90 / 140 / 200 deg/s by rank, feeds
`aim`. Firing needs the muzzle within 5 deg of the target. If the two differ by more than 63, the skull waits at its limit and the feet step. My "250 for bots" is dropped; 250 stays the player's girdle rate. The shared contract is
`PoseTwist { neck, forearm: [2], thigh: [2], shin: [2], foot_roll: [2] }`; ANIM-1 now says so.
Test added: `gaze_yaw` and `muzzle_yaw` never jump more than rate x dt on any frame of `tactics4`.

**ANSWER ANIM-2** (ARCH: feet only, no props): CHANGE → only foot planting calls `foot_height`; rays, nav and the body root keep the 0.40 step. The pelvis is smoothed on its own spring, so it does not jump 0.40. The half treads are drawn inside
the stair mesh, not as props (M1 has 4 props left). Until that mesh exists, feet use the 0.40 steps and the knee peak is allowed to reach 120.

**ANSWER ANIM-3** (no reply): KEEP.

**ANSWER ANIM-4** (CRITIC changes CRITIC-2 to match, ARCH withdraws ARCH-8): KEEP → one roll for everybody: crouch pressed while the sprint KEY is down; 0.65 s, 3.2 m; no invulnerability; capsule top <= 0.78 m from 0.12 to 0.46 s. Straight-back roll later.

**ANSWER ANIM-5** (ARCH agrees; CRITIC: one loss of control per blast): CHANGE → a blast that throws the player also starts the 8 s stun immunity, so the total loss of control is 1.2 s, once. Input arrives as `Launched { velocity, spin, lethal }`, for
corpses and drum hits too, and bypasses `ragdoll_dv`. Thrown to Down goes through `pose_ready`. Max 4 loose bodies at once (CRITIC B3): a fifth takes the oldest corpse's slot, which freezes where it lies if it is slower than 0.5 m/s.

**ANSWER ANIM-6** (LETTER: jitter, slowing ring, countdown; STEALTH and CRITIC: delays): CHANGE → stars are LETTER-15's: 1.3 falling to 0.5 turns/s, gaps 120 +-8, last max(0.5 s, 25 %) of the stun with one star out per third. I supply the head bone and the sway.
Sleep delay T = 3 s neck or head, 6 s torso, 8 s limb, never under 1.8 s. The beat table is in shares of T, so it does not change; under T = 3 s the "looks for the shooter" beat is skipped.

**ANSWER ANIM-7** (MIL: no wire cuts; SCULPT: more body sizes): CHANGE →
- Bomb: same pose and 4.0 s, MIL's beats: lift the cover 0-0.8, hand flat on the case and listen 0.8-1.8, stop the clock 2.2, pull one large plug 3.2, hold still to 4.0. The resume starts from the last finished beat.
- Shield offset is no longer 0.24 m flat: `(agent chest depth + captive chest depth) / 2 + 0.02 m`, read from the hit capsules. That is about 0.24 for LEAN and 0.27 for STOCKY (his belly pushes the hips 3 cm further). BIG cannot be grabbed.
- Test captives: 1.54, 1.67, 1.80, 1.94 m x the three girths. Knife times stand (MIL and CRITIC agree on 1.10, 0.70, 0.80, 4.0).

**ANSWER ANIM-8** (SCULPT keeps withers 0.63 m): KEEP.

**ANSWER ANIM-9** (SCULPT: coat limit; MIL: Recall; LETTER: cue): CHANGE →
- Shake: spine +-30, chest rings +25 more, so +-55 drawn, ears +-90. The real 90 deg of loose skin is left to the flying drops. Frequency stays 4.5 Hz.
- New act **Recall**, M5 and later: handler's arm goes up 0.3 s, whistle word; the dog opens its jaw in 0.15 s, turns 180 on its hinds in 0.50 s, trots back at 3 m/s, sits in 0.6 s. If the handler is down it lies beside him and barks. In M1-M4 the act is absent.
- Wounded dogs never ragdoll: yelp, limp, lie down (CRITIC-17).

**ANSWER ANIM-10** (STEALTH: cost of each act; MIL: veterans): CHANGE → STEALTH's table of sight, field and hearing multipliers is part of the act record. A Veteran never smokes, stretches or leans; he warms his hands with his head up. Hat beats are
the merged list of my reply to WORLD H2. Sixth act added: *hand to a point*, which carries most of WORLD's scenes.

**ANSWER ANIM-11, -13, -15** (CRITIC, MIL agree): KEEP. MIL's note on -15 is a gift: early warning was the historical job of these dogs.

**ANSWER ANIM-12** (LIGHT: 2-frame ghost): KEEP → the hold (0.05 s) and the ghost (33 ms) never overlap: ghost on the way in, hold at the extreme.

**ANSWER ANIM-14** (CRITIC pairs it with arm blocks; SCULPT gives posture to rank): KEEP → posture and walk belong to rank only, never to body type. LEAN loses his stoop.

**ANSWER ANIM-10, second time** (MIL contests "a Veteran never leans"): CHANGE → accepted. Veterans may lean, with both hands on the gun, the head turning every 3-5 s and one foot ready to push off (0.25 s to upright, not 0.4). They
still never smoke and never stretch. In numbers: lean angle 12, not 18, and STEALTH's floor of x0.85 on their senses holds.

**Settled with WORLD H1**: twelve scenes stand on five acts + *hand to a point*. M3 (boot) and M6 (notes flying) are done last and may drop out without breaking the row.

**Still open, for the PARENT**: (1) SCULPT wants the three bodies and the hands before knife and grab are judged; I support that, because my 2 cm contact tests depend on girth. If the bodies slip, build the acts on
today's body and re-run the tests: targets are joints and capsules, not fixed offsets. (2) Nobody has measured six loose bodies or two dogs on this machine, and LIGHT's probe failed its own control run. Measure both alone on the GPU before gate 6.3.

ROUND2 DONE
