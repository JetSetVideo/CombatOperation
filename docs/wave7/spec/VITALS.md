# VITALS: health, wounds, marks, ammunition (C1-C8, B7)

Code: `lab/co_law/src/vitals.rs`, `ammo.rs`. Sheets: `artifacts/wave7/vitals/vitals.svg`, `ammo.svg` (+ `.png`).
[READ] = read in the game on 28-29 Dec 2026, it may have changed since. [RAN] = a number from a program I ran. [GUESS] = my judgement.

## 1. What the player sees
- **C1** Health does not climb back. A pack takes 3.5 s standing or kneeling still, then everything is whole again. A hit or a step breaks it off and
  the pack is not used up. A healthy man cannot waste one.
- **C2** After a light limb hit (15 hp or less) a pale piece lies behind the red. After 6 s without a hit, the red fills it at 1 hp/s: 40 % of that hit, never
  into a lost part. Gut, torso, neck, head: no pale piece, and such a hit removes one that was there. Two stings never add up, the larger one counts.
- **C3** With each lost part the aim sways more, breath is drawn faster, a hit holds the trigger longer, the page edge reddens. At 1 hp he still runs.
- **C4** The mark sits where the round went in and moves with the limb: blood soaks to twice its size, cloth tears, a weak hit is a graze, armour shows dust.
  Marks stay for the mission. A pack puts a bandage on: the soaking stops, the marks stay.
- **C5** A guard hit in the arm drops his rifle; one with a pistol changes hands. Feeling returns after some seconds, his aim stays worse. A leg hit makes him limp.
- **C6** One drawn cartridge per round, in fives, shape by calibre. Spent = outline, last quarter = red.
- **C7** Spare magazines hang on the left of the belt. One leaves per reload.
- **C8** Empty and no spare: click. Second pull within 1.2 s: the gun is thrown away. Take another from the floor, or open a case (1.6 s).
- **B7** Five red parts round the radar and the number. RADAR owns the place, VITALS the fill.

## 2. Definitions
- `segment` = max / 5 = 20 hp. `segment_fill(hp, max)` gives 0..1 per part; index 0 is lost last, the order `radar::Arcs::segment` uses.
- `sting` = hp that may return. `returns_to = min(hp + sting, top of the current segment)`.
- A limb has `shock` (numb, gone after `numb_s`) and `wound` (stays until a pack). `bad = max(shock, scar x wound)`, 0..1, 1 = useless.
- `s` = parts lost / 4, so 1 hp gives `s` = 1. `speed = max(1 - 0.10 s - 0.25 x worst leg, 0.70)`.
- Guard: `may_hold(long)` needs both arms under 0.6, a pistol one. `hit(part, damage, armed)` returns `None`, `Drop` or `ChangeHand`.
- Mark = (hit capsule, share along it, angle round it). The angle is carried from a limb that hangs half forward; it turns over only up and behind.
- Reload takes the FULLEST spare, and only if it holds more than the gun. An empty magazine falls; a part-full one goes back into the pouch.

Map of the 39 `BodyPart`s: Head -> Head. Neck -> Neck. Chest, Heart, UpperBack, MiddleBack, Shoulder* -> Torso. Abdomen, LowerBack, Hips, Groin, Buttocks -> Gut.
UpperArm*, Elbow*, LowerArm* -> Arm. Hand*, Fingers* -> Hand. UpperLeg*, Knee*, LowerLeg* -> Leg. Ankle*, Foot*, Toes* -> Foot.
Blasts, drums and the gas of a grenade report `Abdomen` [READ], so nothing of a blast returns.

## 3. Parameters that decide the feel (all 33 with bounds are in the code)
| id | value | bounds | why this value |
|---|---|---|---|
| segments | 5 | 3..8 | fits RADAR's arc down to 720p |
| light_hp | 15 hp | 4..25 | [RAN] 40 of 87 recorded hits on the agent were 15 or less |
| sting_share / wait / rate | 0.4 / 6 s / 1 hp/s | 0..1 / 1..20 / 0.2..5 | [GUESS] today: 100 %, 5 s, 10 hp/s |
| k_damage | 1.0 | 0.25..3 | the one difficulty number per level |
| speed_floor | 0.70 | 0.62..0.9 | 6.8 m/s sprint x 0.62 = 4.2 = a guard's run, WITHOUT a heavy load, see 8 |
| scar | 0.35 | 0..0.55 | must stay under 0.6, or a guard never holds a rifle again (found by RADAR) |
| guard_arm_hp / hand_hp | 16 / 7 hp | 8..40 / 3..20 | 9 mm in the arm: 14-25 hp = drop. .22: 8-14 hp = often not |
| pack_s | 3.5 s | 1.5..8 | [GUESS] long enough to need cover |

## 4. Every place that uses regeneration today [READ]
| File | What | Change |
|---|---|---|
| co_combat `health.rs` | `RegenConfig`, `Vitals::step`, `regenerating`, `regen_cap`, `regen_cycles`, `healed_this_run`; tests `regen_*` | replace by `Body`; tests follow |
| co_combat `health.rs` `Injuries::heal` | arm, hand, leg wounds heal ONLY while hp regenerates | silent trap: with regeneration simply off, wounds never heal. `Limb::step` replaces it |
| co_combat `lib.rs` | exports `RegenConfig`, `VitalEvent` | |
| plugins/combat.rs | `RegenCfg`, `regen_and_stress`, `apply_damage`, `CombatBody.healed_run`, `self_test` | runs for EVERY actor with `Health`: **guards regenerate too** |
| co_ai `behaviour.rs` `FLEE_HEALTH` | a guard under 25 % flees; after 5 s he heals and returns | he now stays out of the fight. BRAIN must decide: hide, surrender or fetch help |
| state.rs `Health` | `regen_cap`, `regen_cycles`, `since_damage` | keep the fields until the switch is gone, `regen_cap = max` |
| plugins/hud.rs `health_stealth`, `dev_string` | bar, `hp_lost`, `hp_cap_tick` | goes with the card (B7) |
| harness.rs | `god_refill`, field `regen_cap` | keep; refill limbs and marks as well |
| plugins/robot.rs | `Health { regen_cap: 1e6 }` | only the field |
| tools/qa `trace.py`, `collect.py`, `gen_scenarios.py`; scenarios `qa_play_regen`, `combat_regen`; `CO_COMBAT_SELFTEST` | read or wait for regeneration | new scenario `vitals7_wounds` |
Not affected: co_net sends hp only; dogs have no `Health`; score counts `damage_taken`, not hp.

## 5. Difficulty of the twelve missions (0-11)
**What I ran.** The 80 mission traces left by VERIFY3 (`scratch/verify3/*/m*/trace.jsonl`), hits replayed WITHOUT any return (worst case).
| M | runs | hit | died today | dies under the new rule | returned today, most in one run |
|---|---|---|---|---|---|
| 0 | 0 | - | - | - | - |
| 1 | 9 | 1 | 0 | 0 | 44 hp |
| 2, 4, 7, 8, 9 | 26 | 0 | 0 | 0 | 0 |
| 3 | 7 | 6 | 5 | 5 (two of them 1 and 8 s earlier) | 74 hp |
| 5 | 13 | 1 | 1 | 1 | 0 |
| 6 | 6 | 5 | 0 | 0 | 45 hp |
| 10 | 16 | 9 | 6 | **7** | 134 hp |
| 11 | 3 | 3 | 3 | 3 | 25 hp |
Deaths 15 -> 16 of 80. **This proves little:** the scripts sneak, most never fight back, and five missions were never hit. A person who fights is the
real case, and nobody has measured one. What is certain: today a careful player has endless health (the cap stops at 45 hp, reached after ten recoveries).
Under the new rule he has 100 hp + 100 per pack + at most 40 % of light limb hits. **Packs are now the difficulty setting.**
Two things make it easier at the same time: guards stop healing, and their wounds last.

**Where packs go.** One pack = one spare life. Rule: after a danger, not before it; seen from the route but 5-15 m off it; never in the line of a sniper; none within
20 m of the end zone. The points are on the scripted route, so a body can stand there [READ from `mission_<N>_run.json`, M0 from `l00_proving.rs`]. The exact
spot beside each must be found with the `SETS5_FREE` probe, which I may not run in this gate.
| M | packs | near (x, y, z) | reason |
|---|---|---|---|
| 0 | 1 | brick house (-14, 0, -22) | teaches the pack |
| 1 | 2 | (15.8, 0, -5.3); (-38.8, 6, -40.3) | the one recorded hit is 5 m from the second |
| 2 | 2 | (-64.8, 1.5, 7.8); (-9.8, 6.4, -32.8) | quiet level, pistols |
| 3 | 3 | (-20.8, 0, 17.8); (41.8, 0, -1.3); (36.8, 0, -23.3) | hits at 26-33 % and 90 % of the way. The first fight kills: `k_damage` or one guard less there |
| 4 | 2 | (57.8, 1.5, 32.8); (44.3, 1.5, -42.8) | also has NO ammunition crate, see 6 |
| 5 | 2 | (32.3, 0, 22.3); (20.8, 0, -21.3) | after the signal box (100 hp lost there in 2 s) |
| 6 | 2 | (2.3, 0, 34.8); (-34.8, 0, -17.3) | after the office stairs |
| 7 | 3 | (37.8, 0, 6.3); (-19.3, 0, -35.8); (-78.3, 0, -47.8) | rifles: 28-52 hp in the thigh |
| 8 | 2 | (-19, 1.8, -8.2); (10.3, 10.8, -37.8) | vertical, no way back down |
| 9 | 2 | (17.8, 10, -20.3); (-36.8, 5, -1.8) | crowded, short ranges |
| 10 | 4 | (57.3, 0, -24.8); (76.8, 0, 49.3); (-32.3, 4, 31.3); one before the roofs near (-11, 4, 62) | 770 m, all hits on the roofs at 82-86 % |
| 11 | 4 | (-24.3, 2.4, 42.3); (-10.3, 2.4, -2); (-21.6, 0, -17.2); one in the arena, 10 m from the boss spot, behind cover | GOLIATH hits for 26-28 |
29 packs in all. [GUESS] on the counts: they need three people playing each mission once.

## 6. Places in the game that change
| Row | File, function | Writer -> reader |
|---|---|---|
| C1-C3 | plugins/combat.rs `apply_damage`, `regen_and_stress`; `CombatBody` holds `Body` | COMBAT -> `Health.hp`, `LoadoutView.limp`, `StabilityInput` |
| C3 | plugins/combat.rs `weapons`: `sway` x effect, `arm_injury` = numb; `fire`: `pause_s` | stop the old `limp_speed`, never use both |
| C3 | co_motion `locomotion.rs` | today it derives the LIMP from the SPEED factor: (1 - limp) / 0.45. My speed also falls without a leg wound, so a gut shot would limp. Pass `limp[side]` beside the speed |
| C1 | new `MedPack` component; context.rs `submit_documents` as model, `Hand::Take`; MISSION's map mark | WORLD places, COMBAT heals |
| C4 | rig.rs: marks as children of the drawn limb; `BodyHit.pos` + `HitboxSet` give (u, angle) | FX/RIG. A child of the mesh needs no angle law at all; use `to_world` only if a mesh has no frame |
| C5 | plugins/bots.rs (`BodyHit` branch), bots/six.rs `Dis`; send wave 6's `Disarmed { broken: false }` | BRAIN. Ask `may_hold` before `Plan::Rearm` |
| C5 | bots: spread x effect on `co_combat::bot_spread`; `MotionExtra.limp` | **today bots never limp:** they have no `LoadoutView`, so `load_mults` gives 0 |
| C6, B7 | hud.rs `"{} / {}"` and health card go; RADAR draws the arc | HUD |
| C7 | co_combat `Loadout.reserve` pool -> `Gun.feed`; gear.rs `CarrySpot` + slots of `belt_slots`; `mag_drops` keeps the falling one | GEAR |
| C8 | plugins/combat.rs reload branch -> `dry_trigger`; GEAR spawns `GroundWeapon { rounds: 0 }` (it writes a FULL magazine today) | |
| C8 | plugins/props.rs `PEvent::AmmoPicked { .. } => {}`: **picking up spilled ammunition does nothing today** | call `Gun::take` |
| C8 | `AmmoCrate` stands in M0-M3 and M5-M11. **M4 has none** | WORLD adds two |

**Wave 6 already gives:** gun shot out of the hand, jolt on the first pistol hit, broken guns, what a disarmed guard does, guns on the floor, picking up,
the falling magazine, the F tag. This lane adds the ARM (wave 6 looks at gun and hand only) and never drops a second time: skip `GuardLimbs` when `DisarmMemory` acted.

## 7. Switches and proof in the game
Switches: `W7_C1` regeneration off + packs (one switch: without packs it is unfair), `W7_C3`, `W7_C4`, `W7_C5`, `W7_C6`, `W7_C7`, `W7_C8`. Off = today's behaviour.
| Row | Scenario | Passes when |
|---|---|---|
| C1 C2 | `vitals7_wounds`: leg 12 hp, gut 25, arm 10, pack | hp 88 -> 92.8 -> 67.8 -> 57.8 -> 60 -> 100 in metrics; no other rise |
| C3 | same, `hp` forced to 1 | `move_speed_mult` >= 0.70 x load, sway x1.6; screenshot of the page edge |
| C4 | 3 hits, walk, crouch, jump | close-up at full size: mark on the same place of the limb, 4 poses |
| C5 | CO_AI_PASSIVE=1, 9 mm in the arm of a rifleman | one `Disarmed`, one gun on the floor, he takes none for 3 s |
| C6 C7 | M7: fire a 30-round magazine, reload | screenshot 1280x720 and 1920x1080; icons = `ammo_in_mag`; pouches 3 -> 2 |
| C8 | empty gun, two pulls, open a case | gun on the floor with 0 rounds; case at 0, 0.8, 1.6 s |
| difficulty | `w5mission.py` for all, switch on and off, 3 runs each; then people | deaths per mission |

## 8. Risks
1. **Speed under load.** 0.70 beats a guard's 4.2 m/s run only for a light kit. `gait.rs` gives sprint 6.8 x (1 - 0.42 load): from load 0.28 on (computed), a man at the floor is
   slower than a guard. He cannot run away with a .50 rifle and a dead leg. I find that right; the owner may not.
2. **JOINTS.** At wound 0.5 and above its limits forbid a crouch and a two-handed hold (review on its board). Cut `limp` and the agent's `numb` at `POSE_MAX` = 0.35.
3. Thin rifle rounds are 4 px wide in a 220 x 44 px box [RAN]. Readable as a row, not as a calibre. A larger box is RADAR's and STYLE's choice.
4. Spare magazines with their own counts change play: reloading early no longer merges rounds. If players hate it, refill the pouch on reload.
5. A shotgun sends one `BodyHit` per pellet. Nine light pellets in one leg cost all nine and return the sting of one. Intended.
6. Red page edge and red arc together: keep the edge out of the middle and under the flash limit of wave 6.

## 9. What I ran
- `cargo test --offline`: 6 tests in vitals, 5 in ammo. Each parameter at low, middle, high, then all low and all high.
- 1..100 rounds x 14 shapes x all bounds: every icon inside the box, none touching.
- 16 deliberate breaks in a private copy. Three were not caught at first (a reload to a worse magazine, full launcher drawn red, thin rounds spread); each got a
  check, and in the last run all 16 are caught.
- RADAR's review: 5 defects, all repaired, its program run again: PASS. The thigh mark moved 9.6 cm per degree, now 0.4 cm.
- Sheets, looked at: arc with the pale piece beside the gut case without it; new line below today's line; marks on the same limb place in both poses; cartridges told
  apart by silhouette from 12.7 mm to .22; pouches leave from the back one first. I repaired two faults seen there (spread rifle rounds, red launcher).
- NOT proven: anything in the game, any feel, pack spots, pack counts.

## 10. What I would refuse or cut, and why
- **Limping from low hp alone.** A gut shot should not limp. Legs limp, the rest breathes and shakes.
- **The agent dropping his own gun when hit.** It takes control away. Guards only.
- **Blood on the lens or in the middle of the page.** It hides the enemy exactly when he matters.
- **Healing by eating, sleeping, waiting.** The owner said packs only.
- **Counting rounds in a dropped enemy magazine one by one on the floor.** Nobody sees it.
- If time is short, cut C7's pouch order and `ChangeHand` first. Never ship C1 without the packs.

## Vote (worth 1-5, risk 1-5, gate)
| Row | Worth | Risk | Gate |
|---|---|---|---|
| C1 packs only | 5 | 4 | 7.1 as in PLAN, but ONLY with the packs placed in the same gate; else 7.2 |
| C2 sting | 3 | 1 | with C1 |
| C3 effects | 4 | 2 | with C1 |
| C4 marks | 4 | 3 | 7.3 |
| C5 guard limbs | 5 | 3 | 7.2 |
| C6 round icons | 4 | 1 | 7.1 |
| C7 belt magazines | 3 | 3 | 7.3 |
| C8 empty gun, cases | 4 | 3 | 7.3 |
| B7 arc | 5 | 2 | 7.1, with RADAR |
