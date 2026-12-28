# STEALTH — Round 2 replies

OBSERVED = file:line or URL. MODEL = Python copy of `see` + `Mind::step`, not the game. INFERRED = judgement.

## A. My replies to the others

**AMEND ARCH-1** (`Without<Puppet>` in `brain`): as written, a sleeping man can never be found. `ai.snaps`, the list guards search for corpses,
callouts and avoidance, is filled from the same filtered `bots` query (OBSERVED bots.rs:749, 858-865). Filter puppets out and the body
vanishes from everyone's senses. Fix in 6a: build the snapshot from a second, unfiltered read-only query, with `Condition` in `Snap`. The same hole
already exists for `Entering` bots. Accept: unit or bench test, a guard finds a man who is Asleep AND a Puppet.

**AMEND ARCH-2** (`Condition`): yes to one state and one writer; I drop my `BodyState`. Two additions. (1) `Surrendered` must be a kind, between Held and
Down, or the kneeling man goes on thinking and firing. (2) "Disarmed" is NOT a condition: he thinks and runs. It is `ArmClass::Unarmed`. Also state what each
kind may sense: Fine all; Surrendered sees and hears, reports only when freed; Held and Stunned freeze the mind; Asleep, Thrown and Dead nothing.

**AMEND ARCH map row D1** ("4 extra rays, 1 guard in 4 per frame"): at 60 fps that tests each guard 15 times a second, three times more than needed, and the rate
changes with the frame rate. Use time: 5 Hz per guard, at most 3 guards per frame. Average about 31 us on M11 (MODEL, 3 us per ray).

**AMEND ARCH-18** (BRAIN lane: D2, D3, D1, E4, H1): put the D1 geometry in its own first delivery, `co_ai/shadow.rs`, because LIGHT draws from it too (STEALTH-7). It is pure
code and needs nobody.

**AGREE ARCH-13, ARCH-14, ARCH-16.** ARCH-14's `claimed_by` is the reservation I asked for in E4.

**AGREE LIGHT-3, LIGHT-4, LIGHT-13.** Same findings as my F1 and F2, found separately. STEALTH-6 becomes "the AI side of LIGHT-13".

**AMEND LIGHT F2** ("nearest 1-2 spots cast, choice every 0.3 s"): the guard may only see shadows from the lamps on that list, so the list must be data the AI reads:
`draws_shadow: bool` per lamp, written by LIGHT. When a lamp leaves the list its shadow stimulus stops at once, but suspicion already earned stays.

**AGREE LIGHT-12** (crisper edge on a shadow that counts). It is the cheapest honest signal for D1. One condition: crisp = a guard's test succeeded in the last 0.2 s, not
merely "could".

**CONTEST MIL-10**, 20 % chance for a Recruit to fire at a shadow (kept in MIL's round 2 as a warning shot). A gunshot has loudness 1.0 and is heard at 70 m (OBSERVED senses.rs:91-98), so one
die roll at the player's shadow alerts the level. That breaks STEALTH-1's promise and CRITIC-11's: a shadow never goes above Searching. The player would lose "no alarm" without having been seen.
Counter-offer: the Recruit CHALLENGES the shadow: "HALT!" at an empty wall. Same comedy, and it tells the player where he stands.

**AGREE MIL-12** (silenced .22 from 0.05 to 0.20). Checked: radius 1.5 m becomes 8.6 m (MODEL). At 1.5 m the pistol is quieter than a walk (5.9 m) and stealth has no price.

**AGREE MIL-18** (radio alarm from M8). It gives back what a wall button cannot: a 3 s window in which any quiet tool stops the call. The ticket rule stays: one caller at a time.

**CONTEST MIL-22** (signal flare with moving shadows). A drifting light moves EVERY shadow on the page. Then D1's rule "a shadow that moves is a man" stops being true for guard and player
alike. Keep the flare as light only: `light_level` up for 20 s, casts no gameplay shadow.

**CONTEST CRITIC-10** in one word: the challenge must publish `Searching`, not `Alerted`. In `Alerted`, `choose()` sends the guard to the alarm before anything else (OBSERVED behaviour.rs:93-95) and the HUD
prints "!" instead of "?" (OBSERVED hud.rs:2535), so the player reads "too late" at the very moment he still has a chance. I take the rest: never challenge AND warning burst, 20 m limit, stop moving = +1.0 s once.

**AGREE CRITIC-11** and I change my own rule for it: central cone only, 12 m, moving shadows only (see answer below).

**AGREE CRITIC-13** (handled quietly is its own signal). It is a precondition for E1, E3 and E6. Precise form: `Stimuli.sting` raises to 0.35 and gives a direction but no position; only `hit` from a wounding round sets Combat.

**AGREE CRITIC-14** (threat budget), with one line more: a guard refused by the budget must still LOOK busy, i.e. he takes the corner the player will leave by.

**AMEND ANIM-1** (bots' `aim.yaw` limited to 250 deg/s): right, and it exposes a deeper knot. Eyes and gun are one value today: `aim.yaw = br.gaze_yaw`, and `see` uses the same `gaze_yaw` (OBSERVED bots.rs:977, 1376).
Slow the gun and you blind the guard. Split them: `gaze_yaw` (eyes, 400 deg/s, feeds the senses) and `muzzle_yaw` (90 / 140 / 200 by rank, feeds `aim`). Firing needs muzzle within 5 deg of the target.

**ANSWER to ANIM-10's open question** (what each idle act costs the guard's senses; the act must be visible for the cost to be fair):

| Act | Sight range | Field | Hearing | Lasts after the act |
|---|---|---|---|---|
| Light a cigarette, flame on, dark place | x0.3 | central cone only | x1.0 | x0.6 for 3 s (night eyes) |
| Drag on a cigarette | x0.85 | full | x1.0 | - |
| Warm the hands | x0.5 | central cone only | x0.7 | - |
| Lean on a rail or wall | x1.0 | 120 deg instead of 180 | x1.0 | - |
| Talk in pairs | x0.8 | full | x0.5 | - |
| Stretch and yawn | 0 for 0.5 s, then x1.0 | full | x1.0 | - |

A Veteran never smokes on post (MIL on WORLD H1) and keeps x0.85 or better in every act. Constants `IDLE_SIGHT_MULT`, `IDLE_FIELD_DEG`, `IDLE_HEAR_MULT`, `NIGHT_BLIND_S` = 3.0.

**AMEND LETTER-6 and WORLD-12** (wind covers steps): I take LETTER's noise floor for guards, so no switch: a sound is heard only if `L >= 2 N`. Two limits. N for guards = weather + wind + machines, WITHOUT gunfire: a guard who hears
shots is alert already, and gunfire must not become a way to sneak. And the gate applies to steps, landings and voices only, never to shots or glass. Rain (N 0.06) then hides a sneak and a walk on dirt, not a run.

**AGREE LETTER-19** (underline on the word a guard heard). It does for hearing what LIGHT-12 does for shadows. Same trigger rule: only when it was really heard.

**AMEND LETTER-12** (footprints): in M1 a fresh trail is evidence, and a player will ask why guards walk over it. Smallest honest version: a guard who crosses a player print younger than 60 s, off any patrol line, turns
Suspicious (0.30) once and looks along the toes. He does not follow the trail. Cost S: the ring buffer already holds position, yaw and time.

**AMEND WORLD-14** (moon in and out on M11): good game, but the AI cannot feel it today. The sky term is clamped to at least 0.05, and full moonlight computes to 0.02 (0.014 in M11's rain), so moon and no moon are both
0.05 (OBSERVED world.rs:311-316, MODEL). Needs a night sky range of its own: moon out 0.15, covered 0.05. Moon shadows still stay under the noise floor, which is right.

**AMEND SCULPT-6** (eye height follows the body): agreed, because "what is drawn is what he sees" must hold here too. But the detection table is tuned at 1.62 m; keep it as the reference and test only that the three eyes
(1.50 / 1.67 / 1.75) change no time by more than 10 % on open ground. My shadow lengths must use the real height as well.

**AGREE CRITIC-19** (6.0 light repair, then 6.1 D2 D3 D1), and support ANIM: the turn-rate limit belongs in 6.0 or 6.1, because D2 without tracking is a guard who snaps.

## B. Answers to replies on my ids

**ANSWER STEALTH-1** (AMEND WORLD; CRITIC-11; ARCH row D1): CHANGE →
1. Moving shadows only: `SHADOW_STILL` 0.25 -> 0. Standing still is a full answer. A sneak at 1.0 m/s under a lamp 6 m away now scores 0.176: Suspicious after
   1.1 s, Searching after 2.2 s (MODEL). The "agent still" row of my table is void.
2. Central cone (`SHADOW_CONE_HALF_DEG` 55, the value in senses.rs:137) and `SHADOW_RANGE_M` 12, not the 180 deg field.
3. Sun hardness follows the moment: `min(SHADOW_HARD_<weather>, 1 - 0.65 * cloud_cover)`, from ARCH-11's `cloud_cover`. Full cover = 0.35, my overcast value.
4. `SHADOW_CAP` stays 0.65. CRITIC says 0.5, but 0.5 is the threshold itself: the first frame of decay would drop him back to Suspicious. 0.65 is still only Searching.

**ANSWER STEALTH-2** (CONTEST CRITIC, AMEND MIL, AMEND ARCH, AGREE ANIM): CHANGE →
1. One courtesy per contact. Recruit: Raise 0.60, Hold 1.2 (was 1.8, no clarity factor), then a nervous wild shot that ends the Hold; the first aimed round comes
   `CHAL_WARN_TO_AIM_S` 0.6 s later. Regular and Veteran: no warning burst after a challenge.
2. M5: every rank fires that one round, upward, as MIL asks. I contested a shot at a shadow; here the man has been seen and challenged, so the noise is earned.
3. New, from CRITIC-10: `CHAL_RANGE_M` 20. Beyond it I had no rule. Now: he raises the weapon without shouting, holds `CHAL_FAR_HOLD_S` 0.6, and his courtesy is today's
   warning burst. The weapon is therefore always seen coming up, at any distance.
4. New: standing still (under 0.2 m/s) adds `CHAL_FREEZE_BONUS_S` 1.0 to the Hold, once.
5. `CHAL_CLARITY_MIN` 0.6 -> 0.8, so no Hold passes 1.5 s without that bonus.
6. `BOT_KEYS` grows with the two arrays (ARCH), and the enum arm lands in 6.0. The pose is ANIM's.

Seconds from "HALT!" to the first AIMED round, and in brackets from first glimpse (MODEL):

| Case | Recruit | Regular | Veteran |
|---|---|---|---|
| Day, 5 m, running | 2.4 (3.0) | 1.5 (2.0) | 0.9 (1.3) |
| Day, 10 m, walking | 2.4 (3.8) | 1.9 (3.0) | 1.1 (2.1) |
| Day, 10 m, crouched sneak | 2.4 (5.5) | 2.1 (4.8) | 1.2 (3.4) |
| Day, 20 m, walking | 2.4 (5.7) | 2.1 (4.9) | 1.2 (3.5) |
| Dusk, 10 m, walking | 2.4 (7.8) | 2.1 (6.7) | 1.2 (5.1) |

All medians fit CRITIC-10's window of 1.0-2.5 s; one single case, a Veteran at 5 m against a runner, is under it.

**ANSWER STEALTH-3** (CONTEST MIL on the name; AGREE on the runner): CHANGE → Recruit / Regular / Veteran. Marks: 0, 1 or 2 blocks on the upper arm (CRITIC-12), headgear by
era (MIL-11), walk (ANIM-14). MIL's chance to fire at a shadow or noise: 0 % for all three ranks (reason in part A). Own correction: `RANK_FREEZE_S` 1.2 / 0.4 / 0
applies only when the challenge is SKIPPED; added to the Raise it would count the same hesitation twice.

**ANSWER STEALTH-4** (CRITIC-7, CRITIC-13, MIL-14, ARCH-2, ARCH-14): CHANGE →
- A `broken` gun is never a candidate in step 4. If his own gun broke, he goes on to the next free one.
- `DISARM_SHOCK_S` 0.8 -> 0.6, `BACKUP_DRAW_S` 1.2 -> 1.5, `SURRENDER_HOLD_S` 12 -> 20: CRITIC's and MIL's values, no reason to keep three versions.
- After 20 s unwatched he goes to step 5 (alarm) first, not to step 3.
- Being disarmed sets Alerted, never Combat, and sends no `BodyHit`. "Surrendered" is ARCH-2's kind; "disarmed" is `ArmClass::Unarmed`.
- One disarm per man. `RANK_REARM_M` stays 6 / 10 / 14: the ranks must differ, and ARCH's single 12 m would hide them.

**ANSWER STEALTH-5** (CONTEST ANIM, CONTEST CRITIC, CONTEST ARCH, AMEND MIL): CHANGE → all four are right.
- `SLEEP_ONSET_S` head or neck 3.0, torso 6.0, limb 8.0; a second dart halves the rest, floor `SLEEP_ONSET_MIN_S` 1.8; delay doubled in Combat. `SLEEP_S` 120 -> 75.
- Three darts, two on M10. Vest, plate and helmet stop a dart; a 1954 greatcoat adds 2 s.
- A dart is a `sting`: level 0.35, a direction, no position. `BodyState` is withdrawn for ARCH-2's `Condition`.
- `WAKE_SHAKE_S` 2.5 -> 3.0. The woken man is groggy for 3.0 s, then Searching, because his comrade has told him.
- Kept: notice 0.5 s, one finder, check 2.0 s with his back open (ANIM's kneel is inside the 2.0 s).

**ANSWER STEALTH-6** (AGREE ARCH, LIGHT, WORLD, LETTER): KEEP, plus: delete `co_ai::light::sun_dir()` and pass the direction in; `cloud_cover` dims the AI's sun only by the
factor that dims the drawn one.

**ANSWER STEALTH-7** (AMEND LIGHT, AMEND SCULPT, AGREE ARCH, CRITIC): CHANGE → LIGHT is right that my cost argument is not proven: the probe shows 2 shadowed spots inside the
noise. (That machine failed its control, and world.rs:281 measured one spot at +5.6 ms in a debug build, so repeat the A/B at gate 6.1.) New text: each lamp has
`draws_shadow: Map | Ink | None`. The 2 lamps nearest the player use shadow maps, the others ink, never both. The ink drawing is SCULPT's union of the 16 largest hit
capsules. The guard's test keeps 4 points; they lie inside that outline, so he never sees a shadow the player cannot. ARCH's `CastShadow` is the seam.

**ANSWER STEALTH-8** (AMEND SCULPT): KEEP, with the capsule outline, hat brim included.

**ANSWER STEALTH-9** (CONTEST LETTER): CHANGE → a pale blue pencil figure, no ink line: pencil = what they think, ink = what is. Shown only while guards search, one figure at most.

**ANSWER STEALTH-10** (AGREE MIL, AMEND CRITIC): KEEP, as the ONE check-in rule of wave 6. MIL-18, 19 and 21 come later. It leaves my cut list; STEALTH-11 is still the first to go.

STEALTH-11 received no reply: KEEP as an option.

## C. Constants valid after round 2 (this list wins over STEALTH.md)

R / G / V = Recruit / Regular / Veteran.

| Shadow (D1) | Default | Unit |
|---|---|---|
| `SHADOW_CASTERS` | 2 | casters |
| `SHADOW_THROW_M` / `SHADOW_RANGE_M` / `SHADOW_LEAD_M` | 12 / 12 / 2.5 | m |
| `SHADOW_CONE_HALF_DEG` | 55 | deg |
| `SHADOW_GAIN` / `SHADOW_MIN_CONTRAST` / `SHADOW_STILL` | 0.8 / 0.20 / 0 | ratio |
| `SHADOW_TIP_V` | 1.5 | m/s |
| `SHADOW_CAP` | 0.65 | level |
| `SHADOW_GEOM_HZ` / `SHADOW_SENSE_HZ` | 10 / 5 | Hz |
| `SHADOW_BOTS_PER_FRAME` | 3 | bots |
| `SHADOW_LIT_MIN` (body point counts as lit) | 0.5 | transmission |
| `SHADOW_SURFACE_GAP_M` (ray stops short) | 0.05 | m |
| `SHADOW_HARD_{CLEAR,OVERCAST,SNOW,RAIN,STORM,FOG}` | 1.0 / 0.35 / 0.35 / 0.30 / 0.20 / 0.15 | ratio |
| `SHADOW_COVER_DIM` | 0.65 | ratio |
| `SHADOW_US_BUDGET` | 100 | us, p95 |
| `INK_SHADOWS_MAX` / `INK_SHADOW_CAPSULES` | 4 / 16 | count |
| `GUARD_SHADOW_M` / `GUARD_SHADOW_N` | 10 / 2 | m / guards |

| Challenge (D2) | Default | Unit |
|---|---|---|
| `CHAL_RAISE_S` R / G / V | 0.60 / 0.45 / 0.30 | s |
| `CHAL_HOLD_S` R / G / V | 1.2 / 1.2 / 0.6 | s |
| `CHAL_WARN_TO_AIM_S` (Recruit; all ranks on M5) | 0.6 | s |
| `CHAL_FIRE_DELAY_S` | 0.15 | s |
| `CHAL_RANGE_M` / `CHAL_FAR_HOLD_S` | 20 / 0.6 | m / s |
| `CHAL_FREEZE_BONUS_S` / `CHAL_FREEZE_V` | 1.0 / 0.2 | s / m/s |
| `CHAL_CLEAR_SCORE` | 0.35 | score |
| `CHAL_CLARITY_MIN` / `MAX` (Regular, Veteran) | 0.8 / 1.4 | ratio |
| `CHAL_LEVEL_HOLD` | 0.79 | level |
| `CHAL_LOST_S` / `CHAL_COVER_CORNER_S` | 0.5 / 2.0 | s |
| `CHAL_RUSH_M` | 3.0 | m |
| `CHAL_SKIP_SHOT_S` / `CHAL_SKIP_MEMORY_S` | 3 / 20 | s |
| `CHAL_MAX_GUARDS` | 2 | guards |
| `CHAL_TRACK_DEG_S` R / G / V | 90 / 140 / 200 | deg/s |
| `GAZE_DEG_S` / `FIRE_ALIGN_DEG` | 400 / 5 | deg/s / deg |

| Ranks (D3), R / G / V | Default | Unit |
|---|---|---|
| `RANK_AIM_ADD`, `RANK_AIM_CAP` | -0.15 / 0 / +0.20, cap 0.90 | aim skill |
| `RANK_SIGHT_MULT` | 0.85 / 1.0 / 1.2 | ratio |
| `RANK_REACT_MULT`, `REACT_MIN_S` | 1.3 / 1.0 / 0.8, never under 0.35 | ratio, s |
| `RANK_FREEZE_S` (challenge skipped only) | 1.2 / 0.4 / 0 | s |
| `RANK_ALARM_PATH_M` | 0 / 25 / 40 | m of path |
| `RANK_ALARM_SPEED` | 4.2 / 4.2 / 5.0 | m/s |
| `RANK_FOLLOW_M` (Recruit follows an armed man instead) | 15 | m |
| `RANK_SEARCH_N` | 2 / 4 / 6 | points |
| `RANK_LOOK_BEHIND_P` | 0 / 0.33 / 1.0 | chance per stop |
| `RANK_SEARCH_S` | 15 / 25 / 45 | s |
| `RANK_SURRENDER_P` | 0.70 / 0.35 / 0.05 | chance |
| `RANK_REARM_M` | 6 / 10 / 14 | m of path |
| `RANK_SHADOW_FIRE_P` | 0 / 0 / 0 | chance |
| `RANK_MIX` M1-M3, M4-M7, M8-M11 | 60/30/10, 35/45/20, 15/50/35 | % |
| `ALARM_RUNNERS_MAX` / `ALARM_TICKET_GAP_S` | 1 / 4 | guards / s |
| `RANK_SHADOW_GUESS` | goes to the shadow / walks toward the light / aims at the corner | mode |
| `RANK_COVER` | only once hit / today's rule / today's rule + moves after `COVER_MOVE_BURSTS` = 2 | mode, bursts |
| `IDLE_SIGHT_MULT`, `IDLE_FIELD_DEG`, `IDLE_HEAR_MULT` | per act, table in part A | ratio, deg, ratio |
| `NIGHT_BLIND_S` / `NIGHT_BLIND_MULT` | 3.0 / 0.6 | s / ratio |

| Disarmed (E4) | Default | Unit |
|---|---|---|
| `DISARM_SHOCK_S` / `DISARM_REPLAN_S` / `REARM_TELL_S` | 0.6 / 0.5 / 0.4 | s |
| `SURRENDER_M` / `SURRENDER_ALLY_M` | 8 / 15 | m |
| `SURRENDER_HOLD_S` | 20 | s |
| `BACKUP_DRAW_S` (Veteran) | 1.5 | s |
| `MELEE_M` / `ALLY_M` | 3 / 20 | m |
| `REARM_EXPOSED_COST` | 8 | m |

| Bodies and darts (E6) | Default | Unit |
|---|---|---|
| `BODY_NOTICE_SCORE` / `BODY_NOTICE_S` | 0.05 / 0.5 | score / s |
| `BODY_FINDERS_MAX` | 1 | guard |
| `BODY_APPROACH_V` / `BODY_CHECK_M` | 2.2 / 1.2 | m/s / m |
| `BODY_LEVEL` | 0.55 | level |
| `BODY_CHECK_S` / `WAKE_SHAKE_S` / `WAKE_GROGGY_S` | 2.0 / 3.0 / 3.0 | s |
| `SLEEP_ONSET_S` head or neck / torso / limb | 3 / 6 / 8 | s |
| `SLEEP_ONSET_MIN_S` / `SLEEP_COMBAT_MULT` | 1.8 / 2 | s / ratio |
| `SLEEP_COAT_ADD_S` (1954 greatcoat) | 2 | s |
| `SLEEP_S` | 75 | s |
| `SLEEP_WOOZY_SPREAD` | 2.5 | ratio |
| `STING_LEVEL` | 0.35 | level |
| `BODY_FALL_LOUD` | 0.10 | loudness |
| `MISSING_NEAR_S` / `MISSING_SILENT_S` / `MISSING_COOLDOWN_S` | 10 / 8 / 60 | s |
| `DEAD_LAMP_LEVEL` | 0.35 | level |
| `PRINT_FRESH_S` / `PRINT_LEVEL` (footprints, part A) | 60 / 0.30 | s / level |

**Still open, for whoever builds it.** (a) All times are MODEL: run them in `co_ai::table` first. (b) 3 us per ray is INFERRED. (c) The challenge raises the time to the first
shot at 10 m by day from 1.6 s to 2.1-3.8 s, so missions get easier; gate 6.1 must check that with CRITIC-14's threat budget switched on.

ROUND2 DONE
