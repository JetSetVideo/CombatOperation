# CRITIC — Round 1 (game designer + producer, tie-breaker)

**Where this file and `CRITIC-replies.md` differ, the replies win** (CRITIC-1 -2 -3 -5 -6 -7 -9 -10 -11 -12 -15 -18 -19 -22 changed in Round 2).

Labels: OBSERVED = file:line or URL. INFERRED = my judgement; every number I propose is INFERRED until play-tested.
`P/` = `crates/co_game/src/plugins/`. Line numbers of 2026-12-28 16:02 (tree was being edited, see 0.1).

## 0. Facts that change the plan (please challenge)
1. **Input files changed while we read.** `Action::Kick` (G, no pad slot) landed uncommitted at 16:01: `bindings.rs:155-156` says
   "No free pad button: wave 6 puts the kick on the pad's context action". OBSERVED. My scheme (CRITIC-1) replaces that note.
2. **There is no context prompt in the game.** Wave 5 C3 promised one. No prompt text exists in `P/` outside settings/menu.
   `interact_pressed` is read by `mission.rs:654` (objectives), `player.rs:160` (documents), `range.rs:423` and net only.
   The player cannot open a door or flip a switch with F. OBSERVED by grep. The knife's 4 actions need this built FIRST.
3. **Objectives finish by standing still.** Retrieve/Sabotage/Rescue complete after 1.5 s in the radius without a key
   (`mission.rs:40,654`). A bomb built on that would defuse itself. OBSERVED.
4. **"Dogs" are already in M1-M7, as people.** `k.bot(.., "dog", ..)` in l01..l07 plus the M5 van; `bots.rs:332` gives them no
   cast, so they get a human rig and run at the player without attacking (`bots.rs:1144-1147,1350`). OBSERVED.
5. **Any hit fails the ghost objective.** `mind.rs` turns `s.hit` into Combat at once, and `mission.rs:627` counts any bot in
   Combat as detection. If darts, disarms or knife hits reuse that path, a silent dart fails "no alarm". OBSERVED.
6. **Impact frames last N rendered frames** (`fx/comic.rs:684-711`), not N ms: 2 frames = 11 ms at 5.4 ms/frame, 33 ms at 60 Hz.
   Their feel depends on the machine and will change with wave 6's own frame budget. OBSERVED.
7. **Lettering off hides information.** `fx.rs:1401` mutes all words when the setting is off. With no audio, a bomb tick or a
   growl drawn only as a word would vanish for that player. OBSERVED.
8. **Scoring already rewards zero shots** with 1500 accuracy points (`scoring.rs:9-10`). Knife and dart runs would all inherit it.

## 1. What this ask misses
- **P1. Seven new ways to neutralise a guard** (knife, shield, dart, disarm, stun, drums, dark) arrive on top of kick, guns and
  explosives. Without limits one of them wins. Players of the Metal Gear series describe that case: the tranquilliser was the
  dominant choice because sleepers woke with no alarm (https://mgsforums.com/is-the-mk-2-game-breaking-t26979.html; player
  opinion, not data). Our rule: **every silent tool leaves a problem behind.**
- **P2. Context buttons work when the label is on screen.** Ocarina of Time (1998) used one button plus an on-screen Action Icon
  (https://gamefaqs.gamespot.com/n64/197771-the-legend-of-zelda-ocarina-of-time/faqs/20240). The label is the feature.
- **P3. Holds and mashing exclude players.** Xbox guideline 107 says to avoid rapid presses, long holds and simultaneous presses
  (https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/107). Defuse and dog must need neither.
- **P4. Flashing is a safety matter.** WCAG 2.3.1: at most 3 general flashes in any second above the area limit
  (https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold). Xbox 118 gives about 20 % of the screen
  (https://learn.microsoft.com/en-us/xbox/accessibility/xbox-accessibility-guidelines/118). On 16 Dec 1997 a cartoon with 12 Hz
  red/blue flashes sent 685 viewers to hospital
  (https://www.soumu.go.jp/main_sosiki/joho_tsusin/policyreports/english/group/broadcasting/final_report.html).
- **P5. Hurting dogs is a known sore point.** The Last of Us Part II's team discussed an option to remove it and the director
  refused, for story reasons (https://screenrant.com/last-of-us-2-optional-dog-violence-companion). Our tongue-in-cheek tone has
  no such reason, so we can be kind by default.
- **P6. The jury's weak scores are readability, craft and feel (all 3).** M2's death came 2.4 s after first contact, M3/M6/M9 had
  0 hits, enemies were lost in the dark (docs/jury/V3). New threats must not land before the player can read the old ones.
- **P7. All missions are unlocked from the start** (wave 5 A2). "Taught in mission N" only works if the lesson follows the
  player's first encounter, whichever mission that is.

## 2a. Controls: one scheme, no new key

**CRITIC-1 (E1, all): HAND and STRIKE.** Two verbs the game already has, each with one constant meaning.
- **HAND** = `Interact` (F, same physical key on AZERTY): do what the tag says with my hands.
- **STRIKE** = `Kick` (G, same on AZERTY): hit what is in front of me. It is the knife when the tag says KNIFE, else the kick.
- One tag on screen at a time, drawn as a speech-tag on the target with the key glyph of the last device used.

| Prio | Situation | Range | HAND (F) | STRIKE (G) |
|---|---|---|---|---|
| 1 | Dog on your arm | latched | SHAKE OFF | SHAKE OFF |
| 2 | Holding a man | held | LET GO (shove, he staggers) | KNIFE |
| 3 | Bomb | 1.5 m | DEFUSE | kick (never the bomb) |
| 4 | Guard, valid grab (CRITIC-4) | 1.3 m | GRAB | KNIFE |
| 5 | Rope | 1.5 m | CUT | kick |
| 6 | Objective | its radius | objective verb | kick |
| 7 | Dropped weapon, document | 1.6 m | TAKE | kick |
| 8 | Door, switch, lamp switch | 1.5 m | OPEN / SWITCH | kick |

- Choice: highest priority inside range, within 60 deg of the view and with a clear line; ties go to the smallest angle to the reticle.
  A new tag must win for 0.15 s before it replaces the old one. The press acts on the tag DRAWN that frame.
- In combat (any bot in Combat within 20 m) rows 7-8 show only within 15 deg of the reticle.
- Pure function `context::pick(&[Candidate], view, prev) -> Option<Tag>` in co_core or co_input; one writer; lanes only submit candidates.
- **Pad, solved without double duty.** There are 14 buttons + 2 triggers and 15 button actions once Kick exists. Merge the
  goggles, then every action has its own button:

| Pad | Today | Wave 6 |
|---|---|---|
| North (Y) | next weapon | **HAND** (thumb already there, stick stays free) |
| R3 | shoulder swap | **STRIKE** |
| D-pad right | interact | next weapon |
| D-pad left | night vision | shoulder swap (automatic most of the time) |
| D-pad up | thermal | goggles: off -> thermal -> night vision -> off |

- Migration: a saved `settings.json` keeps the old pad slots, because `fill_missing` only adds absent actions
  (`bindings.rs:252`). Bump `SETTINGS_VERSION` and move only slots still equal to the old preset; never touch a custom one.
- Accept: `presets_have_no_conflicts` green with Kick on the pad; a unit test per table row; `ctx_tag` telemetry never changes twice
  in 0.15 s; a scripted run performs all 8 rows with F and G only; a v1 settings file migrates and a customised slot survives.

**CRITIC-2 (B2): roll = crouch while the sprint key is down.** Shift + C, or L3 then B. No new key, no double tap.
- Direction = the move keys, so forward, side and back rolls all work. You end crouched, which is what the crouch key promised.
- 0.65 s, 3.2 m, no firing, 1.0 s before the next roll, noise like a run step. **No invulnerability**: the hit boxes really go low,
  and bot spread is x1.6 during the roll. A roll throws off a dog (CRITIC-9).
- Stops at walls and at drops over 1 m. Not while holding a man, defusing, or in water over knee depth.
- Accept: distance 3.2 m +-10 % on the flat; hip capsule top under 0.75 m mid-roll; crouch without sprint never rolls; in HOLD
  crouch mode, releasing the key after a roll stands the player up.

**CRITIC-3 (E1, G2): one press, then stay.** Defuse, cut and objective work start on one press and continue while you stay put.
Moving, firing or pressing F again cancels; progress is kept. No long hold, no mashing, no wire quiz under time pressure.
- Defuse 4.0 s, rope 0.8 s. The view stays free so you can watch the door. Being hit costs 0.5 s of progress and does not reset it.
- Remove the 1.5 s linger auto-complete for bombs and Sabotage; keep it for Retrieve and Rescue behind an assist setting.
- Accept: standing 10 s beside a live bomb without a press leaves it live; two interrupted halves add up to one defuse.

## 2b. Balance: every silent tool leaves a problem behind

**CRITIC-4 (E1): knife.** Valid when the guard is Unaware or Suspicious and you are in his rear 120 deg, or he is asleep.
- 1.1 s, both actors locked, camera stays in play. Noise 0.12, so a guard within about 4 m can hear it. The body stays and is found.
- Never on civilians or men who surrendered: no tag, G does nothing to them. Asleep targets give no stealth points.
- From the front, G is the kick. A knife duel would add a third melee system for no gain.

**CRITIC-5 (E1): human shield, called GRAB.** The word "hostage" stays for people we rescue (M3 M7 M8 M9).
- Valid like the knife, plus from any side on a stunned or surrendered man. Not on heavies, dogs, civilians or GOLIATH.
- You keep a one-handed sidearm, walk at 1.6 m/s max, no sprint, jump, roll or prone. He breaks free after 12 / 8 / 5 s by rank;
  the tag shakes for the last 2 s.
- Others react by rank: recruits hold fire, regulars hold fire and flank, veterans hold fire 2 s and then shoot at exposed parts only.
- Accept: a shield is never a safe place for more than 12 s; frontal pistol rounds hit him, rounds from behind hit you.

**CRITIC-6 (E6): darts.** 3 per mission, single shot, 2.5 s reload, no pickup, useful to 20 m.
- Sleep after 6 s (torso or limb) or 3 s (neck). For those seconds he is still a guard: he feels the sting, turns Suspicious, looks
  for you. If he is in Combat the delay doubles, so a dart never ends a firefight. Heavies need 2. No effect on GOLIATH.
- Sleeps 75 s. A colleague who finds him wakes him in 3 s and both start Searching. He wakes Searching, never fresh.
- Accept: with 10-12 bots per level, 3 darts neutralise 30 % at most, and one dart fired in Combat saves no one within 6 s.

**CRITIC-7 (E3 E4): disarm.** Deterministic, no dice: a pistol round on hand or weapon drops a one-handed gun; long guns need a rifle
round or 2 hits within 2 s. Hand damage stays low so it is a choice against the kill.
- The gun lands 1.5-3 m away and is a real pickup for both sides. The man is staggered 0.6 s, then acts by rank: recruit surrenders or
  runs, regular fetches a gun within 12 m or goes for the alarm, veteran draws a sidearm in 1.5 s.
- The same man can be disarmed once. A surrendered man left alone for 20 s runs for the alarm: tie the loose end or move on.
- The PLAYER is never disarmed: losing the gun you are aiming reads as a bug.

**CRITIC-8 (E5): stun.** One state for everyone, three stars, two rules.
- Enemy: 2.5 s; again within 10 s = half; a third time = immune for 10 s. Sources: kick, flash, near blast, drum. No bullet stuns.
- Player: 1.2 s max, then immune 8 s. You keep the camera and walk at 50 %; only firing is blocked. Bots may only suppress for that
  time, reusing the fair-fire rule in `co_ai/view.rs`. The camera never spins and the screen never flashes.
- Accept: no sequence of kicks holds one man over 4 s in any 12 s; no player death inside a stun in 1000 simulated fights.

**CRITIC-9 (E7): dogs.** A dog is a clock, not a bullet sponge. Always with a handler, at most 1 pair alive, 2 pairs per level.
- Release only in Alerted or Combat, with a drawn bark and a 1.0 s unclip gesture. Leap: 0.5 s crouch, then a straight committed jump.
- Answers, all taught: side roll or step (it slides 1 s), kick (knockdown already works, `kick.rs` DOG_KG), dart (3 s), a closed door,
  a ledge over 1.2 m, stunning the handler (the dog goes back and sits).
- Bite: 8 HP, then 4 HP/s, 25 HP cap per latch, and it can never take the last 10 HP. One press shakes it off after 0.6 s; it lets go by
  itself at 4 s. One dog latched at a time, 6 s between latches. Bots only suppress while it is on you.
- Until the quadruped is in, the 7 fake dogs are removed or turned into guards (fact 0.4).

**CRITIC-10 (D2): one courtesy per contact.** Today the first burst is a deliberate miss (`skill.rs:9-13`). Adding a challenge on top makes
guards harmless. So: challenge OR warning burst, never both.
- Challenge: gun up, "HALT!", he tracks you for 1.4 / 1.0 / 0.6 s by rank, only within 20 m, on first sight, before any shot by you.
- Break line of sight: he Searches. Stop moving: +1.0 s once. Raise your gun, sprint or close in: it ends now.
- It is Alerted, not Combat, so it does not fail "no alarm". That is what makes it fun: a real second chance.
- Accept: median time from "HALT!" to first aimed round 1.0-2.5 s on every level; M2's first contact kills no one in under 6 s.

**CRITIC-11 (D1): the shadow is a clue, not a second body.** It can raise a guard to Searching (0.5) and never higher.
- Counts only when his view of YOU is blocked, the shadow falls inside his central cone within 12 m on a lit surface, and you move.
- Tell the player: his "?" points at the shadow and the SEEN bar shows a shadow icon while it counts.
- Accept: M3, M6 and M10 (day) complete with no more detections than before +10 %.

**CRITIC-12 (A2 D3): body tells the job, head tells the rank.** 3 bodies x 3 ranks x 6 armed roles is unreadable as free combinations.
- Body = role: lean = runner and handler, medium = guard and officer, broad = heavy. Hit points and speed follow the body.
- Rank = headgear outline + posture: recruit soft cap, slouched, looks around; regular helmet or peaked cap; veteran bare head,
  beret or balaclava by era, weapon always at low ready. A sleeve badge is for the Codex, not for play.
- Accept: on 1280 px copies, blind readers name the body and the rank of a guard at 15 m in 8 of 10 crops, day and night.

**CRITIC-13 (E1 E3 E6 E5): "handled quietly" is its own signal.** New stimulus separate from `hit` in `Mind::step`: sting -> Suspicious,
stun or grab -> state frozen, disarm -> Alerted. Only wounds and shots seen or heard set Combat (fact 0.5).
- Accept: a full run with 3 darts, 2 knives and 1 grab, unseen, still ends with "no alarm" done.

**CRITIC-14 (all AI rows): one threat budget.** A level never aims more than this at the player at once: 2 shooters allowed to hit, 1 dog
loose, 1 alarm runner, 1 flanker. Others suppress, hold or reposition. Rank counts: at most 1 veteran per 4 men before M8, 1 per 2 after.
- Accept: telemetry `threat_{shooters,dogs,runners}` never above the cap; scripted runs of M1/4/5/7/8 keep their grade within one letter.

## 2c. Teaching

**CRITIC-15 (all): one new lesson per mission, taught at the first encounter.** `progress.json` stores `seen_<verb>`. The first time a
mechanic comes up in ANY mission, a one-panel card slides in: a drawing, one line of 8 words or fewer, one key glyph. No pause, gone after
use or 6 s, and never while someone is shooting at you. Each lesson has a safe rehearsal, then a real use, then a twist.

| Mission | New lesson | Safe rehearsal in the first 60 s | Also seen, never required |
|---|---|---|---|
| 0 Proving Ground | HAND and STRIKE, roll | straw man, rope, door | stars on a kicked dummy |
| 1 Castle 1954 | Knife | lone sentry facing away, snow hides your steps | footprints: yours and theirs |
| 2 Villa 1959 | Shadow, and "HALT!" | guard faces a white wall, low sun behind you | body types |
| 3 Base 1963 | Stun | flash or kick near a single guard | roll between sandbags |
| 4 Yacht 1968 | Darts + shoot the lamp | a bored guard under one lamp | a smoker's glow |
| 5 Rail yard 1972 | Dog and handler | caged dog barks at the fence first | sodium cones in fog |
| 6 Docks 1977 | Disarm | officer with a pistol, back to the quay | mistral takes a hat |
| 7 Jungle 1985 | Rope and drums | a small stack on the south bank, nobody below | oil lit by tracer |
| 8 Tower 1988 | Bomb | a small drawn "tik" two rooms away, no clock running yet | glass, lift squad |
| 9 Mall 1997 | Grab (human shield) | a guard at the balcony, back turned | mirrors, stand-off |
| 10 Medina 2010 | Veterans | one veteran alone, visible, before any pair | sun shadows |
| 11 Lair 2014 | none: the exam | all verbs, two ways into each room | submarine |

- M7 drums serve the existing objective "Blow the fuel depot": two solutions to a required goal, so nobody can get stuck. The 4 m ridge
  passes 27 m from the depot (`l07_jungle.rs:41,98,126`): the height is there, the SLOPE is not. Solids are upright boxes, so WORLD must
  add a chute and the drums need a sloped collider or an authored path. The objective must also complete on the depot's explosion.
- M8 bomb = 5th objective, optional, 500 points, "Stop the bomb (party floor)". The 90 s clock starts when you enter the floor, never at
  mission start. Failure costs the objective and the windows, not the mission.
- The range gets a "tricks" lane: straw man, rope, dart target, gun-hand target.
- Accept: with a fresh profile, every card shows once, on the right frame; with a full profile, none show; no mission needs a verb it
  has not rehearsed.

## 2d. Accessibility

**CRITIC-16 (C1 C3 E5 F1 G1): one flash limiter for the whole page.** Every lane that brightens the page asks `FlashBudget` first.
- Safe by DEFAULT, not in a menu: at most 3 general flashes in any 1 s over 20 % of the screen or more, and no saturated red flash of
  that size. Today's impact cooldown of 0.35 s lets 3 impacts start in one second, each with a dark step and then a bright step
  (`comic.rs:394,398-415`), before any muzzle light. That can exceed the limit (INFERRED, needs a capture).
- Full-page impact frames: 1.0 s apart, and timed in ms (50 ms per step), not in rendered frames (fact 0.6).
- Automatic fire (9-13 Hz here, see LIGHT-9): the first shot lights the room, later shots hold a glow until the burst ends, so the
  page swings by less than 0.10 relative luminance between shots (start with a floor at 75 % of the peak, then measure). Shadows then hold steady instead of strobing. The small star at the muzzle may still flicker.
- Setting "REDUCE FLASHES": no impact frames, glow at 40 %, lightning and explosions fade in over 0.2 s.
- Accept: a luminance script counts opposing changes of 10 % or more per 1 s window on captured frames of the worst case (SMG burst +
  headshots + explosion, night, small room): 3 or fewer. Shots must be taken at 30 fps or more; the usual 5 fps cadence proves nothing.

**CRITIC-17 (E7): dogs get hurt feelings, not wounds.** Default for everyone: a dog that takes a bullet, blade or blast yelps, drops
the bite, limps back to the handler and lies down, out of the fight. No blood, no ragdoll, no corpse, no points.
- Settings: "DOGS: ON / CALM / OFF". CALM = they bark, point and hold you at bay but never bite. OFF = the handler carries a lantern
  and spots further, so the level keeps its balance.
- The codex and store text can say it plainly: no dog dies in this game.
- Accept: no code path sets a dog to dead; an OFF run spawns 0 dogs and the same number of guards.

**CRITIC-18 (G1 G2): lettering has a budget and three voices.**

| Voice | Examples | Live at once | Rule |
|---|---|---|---|
| Danger | bomb tick, dog growl, "HALT!", grenade | 2 reserved | never recycled, never hidden, off-screen = edge arrow |
| Action | your shots, hits, breaks | 3 | one word per burst, grows instead of repeating |
| Mood | steps, wind, casings, drips | 2, none in Combat | first to go, 50 % opacity max |

- Total stays near today's cap of 6 (`fx.rs:244`), one more. All words together cover 8 % of the frame at most, 15 % for an explosion.
  No word enters a disc of 12 % of frame height round the reticle or covers a bot's head within 25 m.
- "Onomatopoeia OFF" hides Action and Mood only; Danger becomes a plain icon with a distance (fact 0.7).
- Setting "LETTERING: FULL / CALM / DANGER ONLY". Danger words also differ by SHAPE, not only by colour.
- Accept: telemetry `words_{danger,action,mood}` and `words_area_pct`; a worst-case scene (bomb + burst + wind + glass) stays inside.

## 2e. Score

**CRITIC-20: pay for style, not for one tool.** Darts count as shots for accuracy. A run with takedowns but no shot gets the accuracy points
only if no body was found. Lines: CLEAN CUT 150 (knife, unseen), HANDS OFF 150 (disarm), SWEET DREAMS 100 (dart), DOMINO 200 (drums),
and none for dogs. Repeating one tool pays 100 %, 75 %, 50 %, then 25 %.

## 3. All 28 DECODE rows judged (nothing dropped)
Fun 1-5. Read = helps (+) or risks (-) readability. Load = extra control load on AZERTY / mouse / pad. Cost S M L XL.

| Row | Fun | Read | Load | Cost | Verdict |
|---|---|---|---|---|---|
| A1 mesh operators | 2 | + | 0 | L | Tool, not a goal. Build only what dog, 3 bodies, knife, boats and plants need. |
| A2 three bodies | 4 | ++ | 0 | M | Yes, tied to role (CRITIC-12). Hit boxes in the same change or bullets lie. |
| B1 twist, feet | 3 | + | 0 | L | Fix stairs and strafing first: seen every second. Twist is the polish. |
| B2 roll | 4 | 0 | 0 | M | Yes, CRITIC-2. |
| B3 blast bodies | 5 | + | 0 | M | Yes. Survivors get up stunned, which also teaches E5. Max 4 ragdolls at once. |
| C1 flash colours | 3 | +/- | 0 | M | Weapon sets shape and size, weather sets the hue. Under the flash limiter. |
| C2 gun smoke | 3 | - | 0 | S | Yes. Never denser than 30 % over the reticle; wind-driven. |
| C3 flash shadows | 4 | - | 0 | M | Yes, 1 caster: the shot nearest the camera. Off by default if it breaks the budget. |
| D1 shadow seen | 5 | - | 0 | M | Yes as a clue (CRITIC-11). Needs the AI sun to match the drawn sun (LIGHT-3). |
| D2 challenge | 5 | ++ | 0 | S | Best value of the wave: poses exist, it buys the player time to read. |
| D3 three ranks | 4 | +/- | 0 | M | Yes. Behaviour first, aim second. A rank nobody can see is unfair. |
| E1 knife, 4 uses | 5 | + | 0 | L | Yes, on HAND/STRIKE. Prompt system first (fact 0.2). |
| E2 rolling drums | 5 | + | 0 | L | One great staged place (M7) and one encore (M6 or M11), not a general sim. |
| E3 disarm | 5 | + | 0 | M | Yes. The reward for good aim the jury missed. |
| E4 finds a gun | 4 | + | 0 | M | Yes with E3, never without: a man with no gun and no plan looks broken. |
| E5 three stars | 4 | ++ | 0 | S | Yes, early: it is the label for five other rows. |
| E6 sleep darts | 4 | 0 | + slot | M | Yes, scarce (CRITIC-6). Uses an existing weapon slot, not a sixth. |
| E7 dog + handler | 5 | - | 0 | XL | Yes, most expensive row. Own sub-wave; fakes out on day one. |
| F1 AO, blur, HDRI... | 2 | - | 0 | L | Bundle of 7. AO as ink and roughness bands first; motion blur only as speed lines. |
| F2 cones, lamps | 4 | ++ | 0 | M | Yes: a cone you can SEE is a stealth rule you can read. The AI must use the same cone. |
| G1 lettering engine | 5 | +/- | 0 | L | The game's only voice. Yes, with the budget (CRITIC-18). |
| G2 snow, brass, bomb | 5 | + | 0 | M | Yes. Footprints work both ways: guards may follow yours. |
| H1 directed idles | 4 | + | 0 | M | Yes. Each idle is an opening for the player: smoking = 6 s of looking away. |
| H2 hats and gusts | 4 | + | 0 | S | Yes. The gust is a tool (CRITIC-22). |
| I1 skies | 3 | + | 0 | M | Yes, but the horizon stays 20 % lighter or darker than a guard's outline. |
| I2 boats, submarine | 3 | 0 | 0 | M | Submarine in M11 first: it ends the campaign. Then the M4 yacht. |
| I3 plants, erosion | 2 | - | 0 | L | Outside the walkable area first. Inside only where routes are re-proven. |
| I4 wobblier ink | 3 | - | 0 | S | Yes, with a rule: "mistakes" never on faces, reticle, guards or tags. |

Control load total: **zero new keys**, two sentences to learn ("F uses my hands, G hits"), one fewer goggles button on the pad.

## 4. Build order

**CRITIC-19 (all): seven sub-waves, each one shippable.** A sub-wave closes only when the owner could play all 12 levels that evening.

| Sub-wave | Player gets | Rows | Kept playable by |
|---|---|---|---|
| 6.0 Foundations | doors open with F, pad kick, flash safety | prompt + pad (CRITIC-1), linger fix, quiet signal (13), limiter (16), fake dogs out, sun/lamp mismatch (LIGHT-3, -4), clean frame-time baseline | Nothing new to fight. Old saves migrate. |
| 6.1 Eyes | guards who notice, challenge and differ | D2, D3, D1, F2, G1 core with Danger voice | Difficulty may only go DOWN here: the challenge gives time. |
| 6.2 Hands | knife, grab, roll, stars | E1, B2, E5, H1 (idles = openings) | Every verb optional on every mission. |
| 6.3 Chain reactions | drums, bomb, thrown bodies | E2, B3, G2, H2, C2 | Drums are a second way to a goal that already works. |
| 6.4 Precision | disarm, darts | E3, E4, E6, C1, C3 | Silent tools arrive after guards got smarter (6.1), so they are not free wins. |
| 6.5 Bodies and dogs | three builds, handler and dog | A1 (needed parts), A2, B1, E7 | "DOGS: OFF" is the kill switch, with the lantern handler. |
| 6.6 The page | skies, submarine, plants, wobble | F1, I1, I2, I3, I4, rest of A1 | Pure looks. Cut line if time runs out: the game is complete without it. |

- Art lanes do not wait: A1, I1, I2, I4 start in 6.0 in their own files and MERGE in 6.5-6.6, so the owner's first request (models) is
  worked on from day one. ARCH decides the file split.
- Exit gate for each: all tests green; scripted M1/4/5/7/8 complete 3 of 3; no M10 stall (known since wave 5, VERIFY3-8; fix in 6.0);
  p50 <= 11 ms and p95 <= 16.6 ms on all levels alone on the GPU; the sub-wave's kill switch returns the old behaviour; one fresh-player
  reel judged on readability, craft and feel. **If one of those three medians falls, the next sub-wave starts with the repair.**
- Budget by sub-wave: no one spends more than 1.5 ms of the headroom before 6.6 without a council yes.

## 5. New ideas (6)
- **CRITIC-21 (E7, S): GOOD BOY.** End a mission with every dog unhurt: +200 and a paw-print stamp on the campaign card. Kindness is a skill.
- **CRITIC-22 (H2 G1, S): the gust is a cover.** 1.5 s before a gust the word "wooOOO" grows across the page; during it your steps are
  covered and shadows and smoke jump. The player learns to move on the wind. M6 mistral and M1.
- **CRITIC-23 (H1 D2, S): "Got a light?"** M5's briefing says "Trust nobody who offers you a cigarette". A smoker's glow is a tiny light the
  player can aim at in fog, and it lights his face: one free identification of body and rank.
- **CRITIC-24 (all, M): Rehearse panel.** From the pause menu, any card you have seen can be replayed in a 10 m white-page room.
- **CRITIC-25 (E3 E4, S): the gun counts too.** In M10-M11 taking the gun a guard is running to makes him surrender on the spot.
- **CRITIC-26 (all, S): Story difficulty.** Three sliders, nothing hidden: guard aim, time to notice, damage taken. No reward removed.

## 6. What to simplify, and why (no row dropped)
1. **F1** becomes 3 deliveries: ink AO, roughness as 3 bands, sky-baked ambient. Motion blur = existing speed lines and smears: real blur
   smudges ink. Volumetrics = drawn cones. Noise is a means, not a feature.
2. **E1 hostage-taking is not a dialogue system.** No demands, no negotiation. Stand-offs come from the rank table.
3. **E2** drums follow one authored chute with light variation. Free barrel physics on stairs gives comedy bugs and stuck routes.
4. **G2 bomb**: one bomb, in M8. A second one is cheap later; two badly placed clocks are only stress.
5. **D3** ranks change three behaviours only: when he shoots, whether he goes for the alarm, what he does when disarmed.
6. **E7** starts with 2 levels (M5, M7) and grows to 4. The dogs of M2, M3, M4 and M6 become guards; M1 gets its pair last.
7. **I3** erosion shapes the far landscape and slopes nobody walks on. Walkable relief stays authored, so routes stay proven.

ROUND1 DONE
