# STEALTH — round 1 proposal (rows D1 D2 D3 E4 E6)

**Several numbers below changed in round 2. The valid list is `STEALTH-replies.md`, section C.**

Labels: OBSERVED = file:line or URL. INFERRED = my reasoning. MODEL = computed in a Python copy of `see` + `Mind::step`
(not the Rust code; re-run in `co_ai::table` before trusting the second decimal).

## 0. Facts the code shows today

| # | Fact | Source |
|---|---|---|
| F1 | The AI's sun is a constant, (30,50,20). Levels light from 4 other directions. Error: day 9 deg, dusk 57, night 67, dawn 96. In M2, M7 and M9 a guard judges "in shade" against a sun the player cannot see. | OBSERVED light.rs:18-20, palette.rs:41-46; angles computed |
| F2 | The AI treats every spot lamp as an all-round bulb: `WorldLights` carries no direction. Standing outside the drawn cone still counts as lit. | OBSERVED world.rs:291-307, state.rs:467 |
| F3 | By default no point lamp draws a shadow and at most one spot does. The sun always does, out to 90 m. | OBSERVED world.rs:281-303, 322-324 |
| F4 | Bots never write `aim.ads`, and write `aim.pitch` only when they fire. MOTION already poses from both. A visible weapons-up stage is mostly missing input, not missing animation. | OBSERVED bots.rs:1376, 1490; animation.rs:420, 460; locomotion.rs:881 |
| F5 | A walking player at 10 m by day goes from first glimpse to Combat in 1.57 s. From level 0.5 up, sight counts x3, so Searching and Alerted together last 0.4 s: nobody can read them. | OBSERVED mind.rs:172-173; MODEL |
| F6 | A bot runs for the alarm only in `Alerted`, never in `Combat`. The bot that sees you best is the one that never raises it. | OBSERVED behaviour.rs:93-112 |
| F7 | When the alarm rings, every bot is sent to the FIRST alarm in the list, not to the one that rang. M3 has two. | OBSERVED bots.rs:873, l03_base.rs:129-130 |
| F8 | A corpse is found in a single frame, from up to 30 m, and jumps the finder to 0.82. No noticing, no approach, no check. | OBSERVED bots.rs:1064-1075, mind.rs:200-209 |
| F9 | `StayUndetected` fails only on `Combat` or an alarm. A challenge stage below Combat is therefore a real second chance with no scoring change. | OBSERVED mission.rs:627 |

F1, F2 and F7 are defects. Fix them whatever the council decides on the rest.

## 1. What the genre knows that this ask misses

1. **Shadows as evidence are 25 years old, and rare since.** The 2001 sequel to the best-known infiltration series had shadows that
   enemies "could cast (and spot)". Its author showed on stage that a shadow could betray the player, or warn him of an enemy.
   OBSERVED https://www.gamedeveloper.com/game-platforms/gdc-how-kojima-defied-the-impossible-throughout-i-metal-gear-i-s-history
   and https://www.saint-ism.com/2009/03/kojimas-presentation-at-gdc . It works BOTH ways: guards' shadows must warn the player.
2. **What the player believes beats what is simulated.** "It's only important what's plausible from the player's point of view."
   OBSERVED (Walsh, Game AI Pro 2, ch. 28)
   http://www.gameaipro.com/GameAIPro2/GameAIPro2_Chapter28_Modeling_Perception_and_Awareness_in_Tom_Clancy's_Splinter_Cell_Blacklist.pdf
   With F3 this gives my first law: **a guard may only notice a shadow that is drawn on screen.**
3. **Few states, few inputs.** The 1998 light-and-sound thief game asked for "a limited number of player-perceivable inputs, and
   discrete valued results". OBSERVED
   https://www.gamedeveloper.com/programming/building-an-ai-sensory-system-examining-the-design-of-i-thief-the-dark-project-i-
   So the challenge is a phase between two existing states, not a sixth `Alert` value.
4. **The hold-up is as old as the genre.** In a 1981 castle game a guard could surrender to a pointed pistol, even an empty one.
   OBSERVED https://en.wikipedia.org/wiki/Castle_Wolfenstein . Disarm (E3) and surrender (E4) are one system.
5. **The search phase was invented in 1990**: the first game had only "chase" and "attack"; its sequel added "looking for the hero", and
   hearing. OBSERVED https://www.4gamer.net/games/048/G004886/20090327001 . Tension lives between seen and shot at: D2's territory.
6. **Running for the alarm is a dilemma for the player** (1997): one guard runs, another attacks, "who to shoot first?" OBSERVED
   https://arstechnica.com/gaming/2022/07/book-excerpt-anti-game-design-and-the-making-of-goldeneye-007/ (quote from the search
   extract of that page). It needs ONE runner. Today every Alerted bot runs.
7. **A real sentry challenges with the muzzle up, at about 30 steps, and holds that position until the matter is settled**: port arms for
   a long gun, raised pistol for a handgun. OBSERVED (US manual text, secondary source)
   https://military-history.fandom.com/wiki/General_Orders_for_Sentries . So: challenge first, point second. MIL to confirm by era.
8. **One noise should not move the whole garrison.** A 2012 ninja platformer splits those who notice into sentry, investigator and
   bystanders, and each guard notices a given object once. OBSERVED (Miles, Game AI Pro, ch. 32)
   http://www.gameaipro.com/GameAIPro/GameAIPro_Chapter32_How_to_Catch_a_Ninja_NPC_Awareness_in_a_2D_Stealth_Platformer.pdf
9. **No real dart works in a second.** Darted moose took 5.0 min on average to go down. OBSERVED
   https://adfg.alaska.gov/static/home/library/pdfs/wildlife/research_pdfs/alces/6013.pdf . The game's delay is a design choice; say so.

## 2. DECODE rows rewritten

### STEALTH-1 (D1) Cast-shadow perception
**Definition.** A guard who cannot see the agent, but sees the agent's drawn shadow move, becomes suspicious and goes to look for whoever
casts it.

**Geometry** (new pure module `co_ai/src/shadow.rs`; 4 body points: head, chest, hips, foot)
1. Casters for the player: the `SHADOW_CASTERS` strongest among the sun and the lamps that are on, in range, whose cone contains him (F2)
   and whose shadow is drawn (F3). Strength of a lamp = `intensity * (1 - d/range)^2`, as in `light_level_at`.
2. The point must itself be lit: `visual_transmission(p, source) > 0.5`. A body half behind a wall casts half a shadow.
3. Ray direction. Sun: `r = -toward_sun` (LevelDef.sun_dir). Lamp at L: `r = normalize(p - L)`.
4. Shadow point `q` = first solid hit on the ray from `p` along `r`, within `SHADOW_THROW_M`. The base ground is NOT in `WorldSolids`
   (`ground_height` starts from 0, state.rs:321), so also intersect the plane y = 0 and keep the nearer hit.
5. The 4 points form a polyline. If the foot lands on the floor and the head on a wall, it folds at the wall by itself.
   Floor length for height h: sun `h / tan(elevation)`; lamp at height H and horizontal distance x: `x*h / (H - h)`.
   A 1.75 m agent: day 0.88 m, night moon 1.09, dawn 5.17, dusk 5.75; under a 4 m lamp at 2 m 1.56, at 4 m 3.11.

**Visibility test** (per guard, only when the direct sight score is under `sight_floor`)
- Cull by range and by the existing 180 deg field using the point nearest the gaze axis. No ray is cast for a culled shadow.
- One LOS ray from the eye to each of the 4 shadow points, stopped 0.05 m short of the surface, smoke included.
- `score = SHADOW_GAIN * contrast * (0.1 + 0.9*light_around) * motion * distance_falloff * acuity * los_fraction`
- `contrast = E_source / (E_source + E_rest) * hardness`, in `light_level_at` units; below `SHADOW_MIN_CONTRAST` it is ignored.
- `motion = SHADOW_STILL + (1 - SHADOW_STILL) * min(v_tip / SHADOW_TIP_V, 1)`; `v_tip` = speed of the fastest visible shadow point.

**Effect.** New `Stimuli { shadow, shadow_pos }` and `Cause::Shadow` ("shadow"). It adds `sight_gain * score * dt`, never the x3
multiplier, and stops at `SHADOW_CAP`: a shadow alone reaches Searching, never Alerted or Combat.

**Deduction.** The guard must NOT receive the player's position (today's sight path passes `ppos`, bots.rs:989). If the shadow's foot is
visible, he goes there. If not, he takes the lowest visible shadow point and walks from it toward the light, `SHADOW_LEAD_M` at most.
Rank decides how well he reasons (STEALTH-3).

| Constant | Default | Unit |
|---|---|---|
| `SHADOW_CASTERS` | 2 | casters, sun included |
| `SHADOW_THROW_M` | 12.0 | m |
| `SHADOW_GAIN` | 0.8 | ratio |
| `SHADOW_MIN_CONTRAST` | 0.20 | ratio |
| `SHADOW_STILL` | 0.25 | ratio |
| `SHADOW_TIP_V` | 1.5 | m/s |
| `SHADOW_CAP` | 0.65 | level 0..1 |
| `SHADOW_LEAD_M` | 2.5 | m |
| `SHADOW_GEOM_HZ` / `SHADOW_SENSE_HZ` | 10 / 5 | Hz |
| `SHADOW_BOTS_PER_FRAME` | 3 | bots |
| `SHADOW_HARD_CLEAR / OVERCAST / SNOW / RAIN / STORM / FOG` | 1.0 / 0.35 / 0.35 / 0.30 / 0.20 / 0.15 | ratio (sun only) |

**Resulting times** (MODEL, guard looking at the shadow, all 4 points visible)

| Case | Score | Suspicious | Searching |
|---|---|---|---|
| Lamp shadow, 6 m, agent walking | 0.265 | 0.7 s | 1.5 s |
| Lamp shadow, 6 m, agent sneaking | 0.198 | 1.0 s | 1.9 s |
| Lamp shadow, 6 m, agent still | 0.066 | 2.9 s | 5.8 s |
| Lamp shadow, 12 m, walking | 0.085 | 2.3 s | 4.5 s |
| Clear dusk sun, 10 m, walking | 0.080 | 2.4 s | 4.8 s |
| Moonlight 8 m; rainy dusk 10 m | under 0.04 | ignored | ignored |

**Cost.** One ray costs about 3 us on 370-430 solid levels (INFERRED from `ai_light_us` p50 28.6 us on M1 and 35.0 us on M8,
artifacts/qa-wave5/SETS5/top/m1 and m8). Worst case: 4 rays per guard per test, and 16 per geometry update
(2 casters x 4 points x one ray to the light + one ray to the surface).

| Level | Bots | Average per frame |
|---|---|---|
| M1 | 10 | about 18 us |
| M4, M7 | 12 | about 20 us |
| M11 | 23 | about 31 us |

That is about 1.0 us per guard per frame plus 8 us shared. Spike with 3 guards and a geometry update in one frame: about 84 us.
Budget `SHADOW_US_BUDGET` = 100 us p95, telemetry `ai_shadow_us`.

**Where it plays.** With these numbers the sun qualifies only on the clear levels: M2, M3, M10. Overcast (M6) and rain (M7, M9) fall under
`SHADOW_MIN_CONTRAST`, moonlight under the noise floor. Everywhere else the feature needs lamp shadows, and today at most one spot per level
draws one (F3). See STEALTH-7: without it, D1 exists at one lamp at best on 8 of 11 levels.

**Acceptance**
- Unit `shadow_geometry`: the five floor lengths above within 0.05 m; a wall 1 m behind the agent folds the polyline.
- Unit `shadow_never_sees_the_agent`: no line of sight to the body, shadow visible -> Searching within 2.5 s, level <= 0.65 after 60 s, and
  `last_known` more than 0.5 m from the agent when the foot is hidden.
- Unit `no_drawn_shadow_no_stimulus`: lamp off, destroyed, not drawn or cone missed -> `shadow` = 0.
- Unit `sun_matches_level`: for all 11 levels the AI sun and `LevelDef.sun_dir` differ by less than 0.1 deg (fixes F1).
- Harness scenario `stealth6_shadow_corner`: `ai_cause_shadow` >= 1 while `ai_sight_max` stays under 0.04; one screenshot with shadow and
  guard's reaction in the same frame.

### STEALTH-2 (D2) Alert ladder with a visible challenge
**Definition.** Between "I saw something" and "I shoot", the guard raises his weapon, tracks the target and hesitates. The player sees it
happen and can still answer.

`Alert` keeps its 5 values (HUD, missions and network read them). The challenge is `Mind.challenge: Off | Raise | Hold` plus
`Activity::Challenge`; the published state stays `Searching`. `activity_counts` and `ACT_KEYS` have fixed length 10 (bots.rs:213, 1550):
grow both in the same patch.

| Rung | Enters at | What the player SEES | Time | Way out |
|---|---|---|---|---|
| 0 Unaware | level 0 | Patrol, weapon slung or low, H1 idle life | | |
| 1 Suspicious | 0.25 | Stops, head turns first, body follows; "?" | stare 1.5 s (`STARE_TIME`, exists) | decays |
| 2 Searching | 0.50, target not in sight | Weapon at low ready, walks to the clue, checks 4 points | until the level decays | one rung down |
| 3a Challenge: Raise | 0.50, target in sight | "HALT!" lettered; muzzle travels from low ready to the chest | `CHAL_RAISE_S` | sight lost |
| 3b Challenge: Hold | after Raise | Muzzle follows the target, feet planted, no shot | `CHAL_HOLD_S / clarity` | see below |
| 4 Alerted | 0.80, no target in sight | Runs to the alarm or to cover | | decays |
| 5 Combat | end of Hold, or a skip rule | Fires | | 6 s without sight (exists) |

`clarity = clamp(sight_score / CHAL_CLEAR_SCORE, CHAL_CLARITY_MIN, CHAL_CLARITY_MAX)`: close and lit shortens the hesitation, far and dark
lengthens it. During Raise and Hold the level is held at 0.79, so the old x3 climb cannot jump the stage (F5).

**What ends the Hold early**
- Sight lost for `CHAL_LOST_S`: back to Searching, weapon stays up toward the last seen point for `CHAL_COVER_CORNER_S`.
- The agent aims at him, shoots, throws, or comes within `CHAL_RUSH_M`: Combat at once.
- The agent is a human shield's holder (E1): the Hold does not expire while the hostage covers the chest line.

**Skip the challenge completely** when: hit; shot fired within earshot in the last `CHAL_SKIP_SHOT_S`; the alarm is up; an ally in earshot is
in Combat; this guard was in Combat with the agent less than `CHAL_SKIP_MEMORY_S` ago; a sniper (a hidden marksman does not shout).
At most `CHAL_MAX_GUARDS` guards challenge at once; the others take low ready and spread out.

**First burst.** Today's first burst is a deliberate miss. After a completed challenge the player HAS been warned, so ranks 2 and 3 skip
the warning burst; rank 1 keeps it. When the challenge was skipped, everybody keeps it. The on-screen fair-fire rule (view.rs) stays.

| Constant | Default | Unit |
|---|---|---|
| `CHAL_RAISE_S` rank 1 / 2 / 3 | 0.60 / 0.45 / 0.30 | s |
| `CHAL_HOLD_S` rank 1 / 2 / 3 | 1.8 / 1.2 / 0.6 | s |
| `CHAL_CLEAR_SCORE` | 0.35 | score |
| `CHAL_CLARITY_MIN / MAX` | 0.6 / 1.4 | ratio |
| `CHAL_LOST_S` | 0.5 | s |
| `CHAL_COVER_CORNER_S` | 2.0 | s |
| `CHAL_RUSH_M` | 3.0 | m |
| `CHAL_SKIP_SHOT_S` / `CHAL_SKIP_MEMORY_S` | 3.0 / 20.0 | s |
| `CHAL_MAX_GUARDS` | 2 | guards |
| `CHAL_FIRE_DELAY_S` | 0.15 | s, replaces the reaction time already spent |
| `CHAL_TRACK_DEG_S` rank 1 / 2 / 3 | 90 / 140 / 200 | deg/s |

**Seconds from first glimpse to first shot** (MODEL; "now" = Combat, before today's 0.35-0.65 s reaction)

| Case | Now | Rank 1 | Rank 2 | Rank 3 |
|---|---|---|---|---|
| Day, 5 m, running | 0.7 | 2.7 | 2.0 | 1.3 |
| Day, 10 m, walking | 1.6 | 4.0 | 3.0 | 2.1 |
| Day, 10 m, crouched sneak | 3.6 | 6.9 | 5.3 | 3.7 |
| Day, 20 m, walking | 3.7 | 7.0 | 5.4 | 3.8 |
| Dusk, 10 m, walking | 6.2 | 9.2 | 7.2 | 5.3 |

**Weapon pose.** Write `aim.ads` 0 -> 1 over Raise and `aim.pitch` every frame toward the chest (F4). By the sentry manual the shout comes with
the muzzle up (port arms, raised pistol); if ANIM has that pose, use it for the first half of Raise.

**Acceptance**
- Unit `no_combat_by_sight_without_challenge`: over all distances, lights and gaits of `co_ai::table`, sight alone reaches Combat only
  through Raise and Hold, and Hold never lasts under 0.4 s.
- Telemetry `ai_challenges`, `ai_challenge_escaped`, `ai_challenge_to_fire_s`; in Hold the angle muzzle to chest is under 5 deg.
- Screenshot at mid-Hold: a juror who does not know the game says "he is aiming but has not fired".

### STEALTH-3 (D3) Three ranks
**Definition.** Rank is a second axis next to `Role`: role = the job, rank = how well he does it and what he DECIDES. A rank must be legible in
two ways: on the uniform at 10 m (MIL, SCULPT) and in the first 3 seconds of a contact.
Working names: 1 Conscript, 2 Regular, 3 Veteran (MIL owns the final names and insignia).

Rank multiplies the `Role` skill, it does not replace it. Rank 2 = today's values, so existing balance stays the reference.

| What | 1 Conscript | 2 Regular | 3 Veteran | Constant |
|---|---|---|---|---|
| Aim skill added to role | -0.15 | 0 | +0.20 (cap 0.90) | `RANK_AIM_ADD` |
| Sight gain | x0.85 | x1.0 | x1.2 | `RANK_SIGHT_MULT` |
| Reaction when no challenge | x1.3 | x1.0 | x0.8 (never under 0.35 s) | `RANK_REACT_MULT` |
| Raise / Hold | 0.60 / 1.8 s | 0.45 / 1.2 s | 0.30 / 0.6 s | STEALTH-2 |
| Pause on finding the agent | freezes 1.2 s | 0.4 s | 0 s | `RANK_FREEZE_S` |
| Alarm | goes only if nobody armed is within 15 m to follow | goes if the path is under 25 m | goes at once if the path is under 40 m, even from Combat | `RANK_ALARM_PATH_M` 0 / 25 / 40 |
| Runs to the alarm | 4.2 m/s, straight line | 4.2 m/s | 5.0 m/s, breaks line of sight first | `RANK_ALARM_SPEED` |
| A shadow makes him | walk to the shadow itself (wrong place) | walk from the shadow toward the light | aim at the corner the agent must come from | `RANK_SHADOW_GUESS` |
| Search points / look behind | 2 / never | 4 / 1 in 3 stops | 6 / every stop, checks behind cover | `RANK_SEARCH_N` |
| Search lasts | 15 s | 25 s | 45 s | `RANK_SEARCH_S` |
| On finding a body | shouts, stands 1.5 s, then runs to a friend | checks it, calls | takes cover first, checks, then alarm | STEALTH-5 |
| Surrender chance when disarmed and covered | 0.70 | 0.35 | 0.05 | `RANK_SURRENDER_P` |
| Weapon search radius when disarmed | 6 m | 10 m | 14 m, and has a backup pistol | `RANK_REARM_M` |
| Cover | uses it only once hit | today's rule | today's rule + moves after 2 bursts | `RANK_COVER` |

**One runner.** `ALARM_RUNNERS_MAX` = 1 guard holds the alarm ticket. If he dies, the next one may take it after `ALARM_TICKET_GAP_S` = 4 s. The
others cover him. Today every Alerted bot runs (F6). The alarm sends guards to the alarm that rang (fixes F7).

**Mix per level** (`BotSpawnDef.rank`, default by role: guard 1 or 2, sentry 2, heavy 2, officer 3, sniper 3): M1-M3 60/30/10 percent, M4-M7
35/45/20, M8-M11 15/50/35. Difficulty shifts the mix, never the hidden numbers.

**Acceptance.** Unit `ranks_are_ordered`: over 200 seeds, median time to first shot and to alarm strictly falls and hit rate strictly rises from
1 to 3. Unit `veteran_goes_to_the_alarm`: with an alarm 30 m away, rank 3 starts moving within 0.5 s of Combat, rank 1 does not.
Telemetry `ai_rank_n_{1,2,3}`, `ai_alarm_runner_rank`. Blind test: shown three 5 s clips, a juror orders the ranks correctly.

### STEALTH-4 (E4) What a disarmed guard does
**Definition.** A guard whose weapon is knocked away holds his hand for `DISARM_SHOCK_S`, then picks the first option of this list that is
possible. He looks again every `DISARM_REPLAN_S`. He is `ArmClass::Unarmed` meanwhile.

```
hit on hand or gun -> drops it (E3) -> DISARM_SHOCK_S, cannot act
 1 Agent aims at him, under SURRENDER_M, seen, no armed friend within SURRENDER_ALLY_M?
      roll RANK_SURRENDER_P once per disarm -> yes: hands up, kneels        no: go on
 2 Backup pistol (rank 3)?                         -> draws it in BACKUP_DRAW_S -> Combat
 3 Agent within MELEE_M and not aiming at him?     -> melee or grab
 4 Free weapon within RANK_REARM_M (walked path), and he gets there before the agent?
                                                   -> runs, picks up in PICK_TOTAL (exists) -> Combat
 5 Alarm silent, ticket free, path under RANK_ALARM_PATH_M?  -> runs to the alarm
 6 Armed friend within ALLY_M?                     -> runs behind him, shouts, points at the agent
 7 Otherwise                                       -> Flee (exists), then hides
```
- Choice in 4: lowest `path_m + REARM_EXPOSED_COST * share of the path the agent can see`. His own gun is a candidate like any other. One
  weapon is reserved by one guard.
- A surrendered guard stays down while the agent sees him or for `SURRENDER_HOLD_S`. Then he restarts at step 3, and a friend who finds him
  frees him. He is worth points alive (CRITIC).
- The player must be able to read step 4: the guard LOOKS at the weapon for `REARM_TELL_S` before he runs, so the player can shoot it away,
  pick it up or cut him off.

| Constant | Default | Unit |
|---|---|---|
| `DISARM_SHOCK_S` | 0.8 | s |
| `DISARM_REPLAN_S` | 0.5 | s |
| `SURRENDER_M` / `SURRENDER_ALLY_M` | 8 / 15 | m |
| `SURRENDER_HOLD_S` | 12 | s |
| `BACKUP_DRAW_S` | 1.2 | s |
| `MELEE_M` / `ALLY_M` | 3 / 20 | m |
| `REARM_EXPOSED_COST` | 8 | m |
| `REARM_TELL_S` | 0.4 | s |

**Needs** a dropped-weapon entity (`GroundWeapon { id, pos, ammo, reserved_by }`). None exists: the range's pickup is a separate request
(range.rs:88-104). ARCH decides its owner.
**Acceptance.** Unit `disarmed_tree`: one test per branch, same seed gives the same choice. Unit `never_fires_unarmed`. Scenario
`stealth6_disarm`: over 10 seeds at least 3 different branches occur; telemetry `ai_disarm_{surrender,backup,melee,rearm,alarm,ally,flee}`.

### STEALTH-5 (E6) Sleeping and dead bodies are found, checked, woken
**Definition.** A body on the floor is a clue. A guard notices it, goes to it, checks it, and only then knows whether the man is dead or asleep.

| Step | What happens | Constant | Default |
|---|---|---|---|
| Notice | Existing vision score over 0.05, now held for a time | `BODY_NOTICE_S` | 0.5 s |
| Who goes | Nearest guards only; the others stop and look outward | `BODY_FINDERS_MAX` | 1 guard |
| Approach | Walks at 2.2 m/s, weapon at low ready, level raised to | `BODY_LEVEL` | 0.55 (Searching) |
| Check | Crouches within 1.2 m, a hand on the body | `BODY_CHECK_S` | 2.0 s |
| Dead | Shout; Alerted for all in earshot; alarm by rank | exists: 0.82 | |
| Asleep | Shakes him awake; both search | `WAKE_SHAKE_S` | 2.5 s |
| Woken man | Groggy (cannot fire), then Suspicious, not Alerted | `WAKE_GROGGY_S` | 3.0 s |
| Again | The same body never surprises the same guard twice | exists: `corpses_seen` | |

The player's window is Approach + Check. Today it is zero (F8). Killing or darting the finder before the end of the check keeps the secret.
The genre precedent: a man put to sleep by a dart knows nothing when a comrade kicks him awake; one knocked out by hand remembers.
OBSERVED https://ign.com/wikis/metal-gear-solid-the-twin-snakes/Stealth_Tactics

**The dart.** `SLEEP_ONSET_S` head 1.0, torso 4.0, limb 7.0 s; a second dart halves what is left. During the onset he sways, aim spread
x `SLEEP_WOOZY_SPREAD` 2.5, and may still shout; a rank 3 pulls the dart out and goes for the alarm if he can. Sleep lasts `SLEEP_S` 120 s.
Falling is heard: loudness `BODY_FALL_LOUD` 0.10, radius 3.5 m by the existing formula. Asleep = no senses, still a body for others.
A vest stops a torso dart (MIL to confirm). Asleep, stunned (E5) and disarmed are three different states: one enum, `BodyState`.

**Acceptance.** Unit `body_notice_needs_time`; unit `asleep_is_woken_dead_is_not`; unit `finder_killed_mid_check_raises_nobody`. Scenario
`stealth6_sleeper`: telemetry `ai_bodies_noticed`, `ai_bodies_checked`, `ai_woken`; screenshot of the check pose.

## 3. New ideas

| Id | Idea | Cost | Serves |
|---|---|---|---|
| STEALTH-6 | **Repair what the AI believes about light**: pass `LevelDef.sun_dir` to `light_level_at`; add spot direction, cone angle and `draws_shadow` to `WorldLights`; send guards to the alarm that rang. F1, F2 and F7. Do it first: D1, F2 and the light meter all stand on it. | S | D1 F2 D3 |
| STEALTH-7 | **Ink shadows drawn from the AI's own geometry.** For lamps without a shadow map, draw the agent's shadow as a flat ink shape on the floor and wall from the same `co_ai::shadow::cast` polyline, width scaled by `dist(L,q)/dist(L,p)`. At most `INK_SHADOWS_MAX` = 4 in the frame. What the guard sees and what the player sees are then the same thing by construction, and no shadow map is rendered. LIGHT owns the drawing. | M | D1 C3 F2 |
| STEALTH-8 | **Their shadows warn you.** The same drawing for the 2 guards nearest the agent within `GUARD_SHADOW_M` = 10 m: a guard's shadow slides round the corner before he does. Turns D1 from a punishment into a tool. | S after 7 | D1 |
| STEALTH-9 | **The ghost outline.** While guards search, a thin broken ink outline of the agent stands where they BELIEVE he is (`last_known`), and fades with `memory_confidence`. Precedent 2010: https://www.gamespot.com/articles/splinter-cell-conviction-updated-impressions/1100-6210610 (OBSERVED). Shows the player that a shadow misled them. | S | D1 D2 |
| STEALTH-10 | **The missing comrade.** Two guards within earshot for `MISSING_NEAR_S` = 10 s, then one is silent for `MISSING_SILENT_S` = 8 s: the other calls, then goes to look. Cooldown 60 s. Precedent: 10 s + 5 s in a 2013 stealth game (Walsh, 28.5.3, OBSERVED). A body is then found even when hidden. | S | E6 D3 |
| STEALTH-11 | **A dead lamp is a clue.** The first guard to see a lamp go out or find it broken walks under it (level 0.35, Suspicious), once per lamp. Shooting lamps then helps and costs something. | S | F2 D1 |

## 4. Cut or simplify

- **No sixth `Alert` value.** HUD, missions and network match on five. A phase inside Searching gives the same picture (STEALTH-2).
- **No shadows between guards, no false alarms from a friend's shadow.** Costs 10x the tests and the player reads it as a bug.
- **No shadow perception from muzzle flashes (C3).** 0.07 s of light, and the shot is already heard at 70 m.
- **No soft shadow edges in the AI.** One hardness number per weather is enough.
- **No radio network, no lockers for bodies, no blood trails in wave 6.** Good, but each needs its own animation set.
- **Dogs ignore shadows.** They hear and smell; one rule less for E7.
- If time runs short, cut in this order: STEALTH-11, STEALTH-10, melee and grab in the disarmed tree, STEALTH-8.

## 5. Build order and seams for ARCH

1. STEALTH-6 (light.rs, state.rs, world.rs, bots.rs) 2. STEALTH-2 with ranks as data (mind.rs, behaviour.rs, skill.rs, bots.rs)
3. STEALTH-3 (co_world def and missions, wardrobe) 4. STEALTH-7 then STEALTH-1 (shadow.rs, render) 5. STEALTH-5 6. STEALTH-4 after E3.

`bots.rs` is 2133 lines and every item above touches `brain`. ARCH should give it ONE owner in wave 6, or split it first.

ROUND1 DONE

