# ANIM — Round 1 (animation director, stunt coordinator, dog locomotion)

Rows: B1 B2 B3 E5 E7 H1. Labels: OBSERVED = file:line or URL. MODEL = computed from the code's own constants (1.80 m body, leg 0.90 m,
thigh 0.426, shin 0.393). INFERRED = my direction; play-test it. `L/` = `crates/co_motion/src/`, `P/` = `crates/co_game/src/plugins/`.
Round 2 changed ANIM-1, 2, 5, 6, 7, 9 and 10: where `ANIM-replies.md` part B differs from this file, part B wins.
Yaw sign: + = left. "Girdle" = shoulder line. Flexion 0 = straight leg.

## 0. Facts in the code today (please challenge)
| # | Fact | Source |
|---|---|---|
| F1 | **Limb twist cannot be drawn.** `Pose` = 29 positions, no rotation. Limbs are placed with the shortest arc, hand frames borrow the chest's right axis. Forearm, thigh, shin and neck have no roll. | OBSERVED co_body/src/lib.rs:58-64, rig.rs:645-650, rig.rs:609-633 |
| F2 | **Strafing left with a rifle at the hip twists the girdle 106 deg against the pelvis** (right: 43). The hips turn fully to the travel direction while the chest stays on the aim, and the rifle blade adds 31.5 deg. A human has about 35. | MODEL from player.rs:550-559, locomotion.rs:856-866 |
| F3 | The lowest spine bone takes 20 % of the twist: 21 deg in F2. A whole lumbar spine has about 5. | MODEL, locomotion.rs:870 |
| F4 | The pelvis never turns or lists in a gait; `pelvis` right = root right. Arms and hips do not counter-swing. | OBSERVED locomotion.rs:776, 790 |
| F5 | The knee always points along the body, whatever the planted foot does. When the body turns, the shin twists on a locked boot. | OBSERVED locomotion.rs:810 |
| F6 | Every step lands flat: the swing foot arrives with heel rise 0 and the ground's pitch. No heel strike, no toe-first stair step. | OBSERVED locomotion.rs:424-431 |
| F7 | **There are no slopes.** `ground_height` returns box tops, so the slope pitch of `plant_height` never runs in a level. | OBSERVED state.rs:321-333 |
| F8 | **Stairs are 0.40 rise x 0.40 run = 45 deg.** The leading knee needs 116 deg; on a 0.17 m riser it needs 75. | OBSERVED kit.rs:12-14; MODEL |
| F9 | **Blasts do not throw anyone.** ARMS computes 3.9 m/s for a 40 mm round at 0.5 m; it is passed on as energy, and `ragdoll_dv` turns it into 0.93 m/s on joints within 0.6 m of the chest. A barrel: 5.0 becomes 1.5. | MODEL from launcher.rs `blasts`, lib.rs `ragdoll_dv`, ragdoll.rs:156-163 |
| F10 | Ragdoll walls are collected once, within 2.5 m of the death spot. A body thrown 4 m passes through the next wall. Corpses ignore a second blast. | OBSERVED animation.rs:342-349, launcher.rs:324 |
| F11 | A living body cannot ragdoll. A knocked-down guard is lerped to the crawl pose, face down, even when kicked from the front. | OBSERVED animation.rs:335, bots.rs:1170-1174 |
| F12 | A bot's aim jumps to the target in one frame (`gaze_yaw = face(..)`, then `aim.yaw = gaze_yaw`). No D2 "tracking" can read until this is rate-limited. | OBSERVED bots.rs:1270, 1336, 1365, 1376 |

F2, F9 and F12 are the three that the owner sees most. Each is a small change.

## 1. What animation knows that this ask misses
1. **Twist is a budget, not an effect.** Thoracolumbar rotation is about 35 deg a side, of which the lumbar spine gives 5
   (OBSERVED https://learnmuscles.com/blog/2017/08/30/motions-lumbar-spine). The neck gives about 70 a side
   (OBSERVED https://jtss.org/articles/normative-values-for-cervical-and-lumbar-range-of-motion-in-healthy-young-adults/doi/jtss.galenos.2023.33042),
   half of it between the first two vertebrae (OBSERVED https://www.physio-pedia.com/Cervical_Flexion-Rotation_Test). Past the budget the feet must move.
2. **A turn runs top-down.** Toward a target, eyes, head, trunk and feet start at about 0.5, 0.6, 0.7 and 1.1 s
   (OBSERVED https://research.birmingham.ac.uk/en/publications/gaze-displacement-and-inter-segmental-coordination-during-large-w/).
   The order is what makes a guard look alive; I compress the delays.
3. **The knee twists only when bent**: 8 deg of tibial rotation at full extension, 32 at 30 deg of flexion
   (OBSERVED, cadaver study, https://pubmed.ncbi.nlm.nih.gov/10693565/). A straight leg must turn from the hip or step.
4. **On stairs the forefoot lands first, up and down** (OBSERVED, 24/30/42 deg stairs, https://old.control.ee.ethz.ch/publications/2002/2276.html).
5. **Soft and stiff landings are told apart by the knee**: more or less than 90 deg of flexion after a 0.59 m drop
   (OBSERVED https://pubmed.ncbi.nlm.nih.gov/1548984). Weight is knee angle plus time, not camera shake.
6. **A faint is not a sleep.** In 42 filmed faints the eyes mostly stayed open, 90 % had jerks, and it lasted 12.1 s
   (OBSERVED https://pubmed.ncbi.nlm.nih.gov/8053660/). So a sleeper needs closed eyes, slow breathing and a side-lying pose to read as asleep.
7. **French army Malinois are measured**: 0.61 m at the withers, 28 kg, filmed from 0.4 to 10 m/s
   (OBSERVED https://pubmed.ncbi.nlm.nih.gov/18083742/). That is our dog: no guessing on size.
8. **A dog's walk becomes a trot within two strides**, near 0.9-1.2 m/s: the diagonal legs jump from 0.31 of a stride apart to 0.02
   (OBSERVED https://onlinelibrary.wiley.com/doi/10.1111/j.2042-3306.2001.tb05372.x). A slow blend gives a gait that no dog has.

## 2. DECODE rows rewritten

### ANIM-1 (B1) Twist budget: joint limits and who turns first
**Definition.** Aim yaw is shared out from the feet to the eyes inside human limits. When a limit is reached, the hips and feet move.

**Limits** (hard clamp; "comfort" is where the next segment starts to help)
| Joint | Comfort | Hard limit | Basis |
|---|---|---|---|
| Girdle against pelvis, yaw | 25 | 40 each way | 35 spine (source in 1.1) + 5 shoulder-blade glide, INFERRED |
| Same, flexion / extension / side bend | 30 / 10 / 15 | 60 / 25 / 30 | inside 85 / 40 / 45 of the same table |
| Skull against girdle, yaw | 45 | 63 | keeps `HEAD_YAW_MAX` 1.1 rad (face.rs); neck gives 70 |
| Skull pitch up / down | 20 / 25 | 40 / 45 | under 59 / 58 (same cervical source) |
| Hip flexion / extension | 90 / 10 | 130 / 17 | CDC, men 20-44 |
| Hip yaw (foot direction against pelvis) | 20 | 40 | INFERRED |
| Knee flexion | 5-110 | 0-138 | CDC |
| Shin yaw against thigh | - | 4 straight, 15 from 30 deg of flexion | half of the 8 / 32 deg ranges in 1.3 |
| Ankle up / down | 10 / 30 | 25 loaded / 50 | CDC passive 13 / 55; 25 loaded with a bent knee is INFERRED |
| Ankle roll in / out | 8 / 5 | 20 / 10 | INFERRED |

CDC = https://archive.cdc.gov/www_cdc_gov/ncbddd/jointrom/index.html (OBSERVED).

**Distribution of girdle yaw `T`** (|T| <= 40): SpineLower 0.12 T, SpineMid 0.35 T, Chest 0.75 T, Neck and shoulders 1.0 T
(today 0.2 / 0.45 / 0.7 / 1.0). At T = 40 the lumbar part is 4.8 deg. Skull yaw beyond the girdle: half neck, half skull.

**Hip rule** (replaces "hips face the travel direction" when a gun is in hand). Let `m` = travel yaw - aim yaw and `B` = blade (-31.5
long gun, 0 handgun). Pelvis yaw against aim: `p = clamp(m, B - 40, B + 40)`; when walking backward (|m| > 110), `p = 0` clamped the same way.
- Rifle, strafe right: p = -71.5. The agent almost runs, looking over the gun. Strafe left: p = +8.5, a true side-step.
- That asymmetry is real for a right-handed rifleman, and it tells the player which side is slower to turn. Handgun: +-40, symmetric.
- Sprinting, unarmed or gun slung: p = m, as today.

**Knee follows the foot.** Pole yaw = 0.6 foot yaw + 0.4 pelvis yaw, then the shin limit above. When a planted foot passes the hip-yaw or shin
limit, it lifts and steps within 0.22 s: also while moving, not only when idle.

**Order.** Turning to a new target: skull at 0 s, girdle +0.08 s, pelvis +0.20 s, first foot +0.28 s (compressed from 1.2).
Peak rates: skull 400 deg/s, girdle 250, pelvis 200. Bots: `aim.yaw` never exceeds the girdle rate and never jumps (fixes F12, serves D2).

**Gait counter-swing** (F4), walk / run / sprint: pelvis yaw +-4 / 7 / 9 with the swing leg, list 4 / 5 / 5 toward the swing side,
girdle opposite at +-4 / 7 / 9; halved at ADS, and the skull cancels all of it so the eyes stay on the target. INFERRED amplitudes.

**Contract.** `Pose` stays frozen. Beside it: `PoseTwist { neck: f32, forearm: [f32; 2], thigh: [f32; 2], shin: [f32; 2], foot_roll: [f32; 2] }`, rad, default 0,
so old code keeps working. RIG spreads each roll along the limb: 0 at the top end, full at the bottom. SCULPT-4 agreed to this form in round 2 and drops its own `Twist`.
Without it, forearm and shin twist stay invisible (F1).

**Accept.** `tests/motion7.rs::twist_budget`: 16 travel directions x {rifle, SMG, pistol} x aim pitch {-40, 0, 40} x {walk, run, ADS}, after 1 s:
every limit held within 1 deg, bore within 1 deg of the aim, both hands within the MOTION4 gaps. Telemetry `motion7.girdle_pelvis_deg`,
`motion7.lumbar_deg`, `motion7.shin_twist_deg`, and `motion7.limit_hits` = 0 on `tour`. Bots: max `aim.yaw` rate <= 250 deg/s over `tactics4`.
Screenshot: left-strafe side camera, before and after.

### ANIM-2 (B1) Feet on stairs, slopes and flat ground
**Definition.** The sole meets the real surface with the right part of the foot first, and the knee and trunk pay for the height.

| Ground | First contact | Ankle at contact | Lead knee peak | Trunk | Stride |
|---|---|---|---|---|---|
| Flat walk | heel, then sole flat by 12 % of the stride | toe up 15 to the floor | 18 loading, 60 swing | code lean | x1 |
| Flat run / sprint | midfoot / ball | 0 / heel 6 cm up | 40 / 45 stance, 95 / 115 swing | code lean | x1 |
| Sneak | outer ball, heel down over 0.15 s | toe down 10, roll in 6 | 45 | +7 | x0.8 |
| Up stairs | forefoot on the tread, 70 % of the boot on it | 0 to +10 | 95-100 | +12 | one tread per step |
| Down stairs | ball of the foot | toe down 20-25 | 90 trailing leg | -3, eyes 20 down | one tread per step |
| Up slope `s` (8-32 deg) | flat to forefoot | pitch = s, ankle up max 25 | 60 + 1.5 s in swing | +0.5 s | x(1 - s/60) |
| Down slope `s` | heel | pitch = -s | 20 + 1.0 s loading | -0.3 s | x(1 - s/45) |
| Cross slope `c` | uphill edge | roll = c, max 20 in / 10 out | uphill knee + 2 c | hips level, +0.3 c uphill | x0.9 |

Flat values follow textbook gait: knee 15-20 in loading (OBSERVED https://clinicalpub.com/principles-of-normal-and-pathologic-gait).
Stair knee range in healthy subjects: 8-94 up, 7-92 down (OBSERVED https://pmc.ncbi.nlm.nih.gov/articles/PMC6817922/). Tested ramps
went to 21 deg (OBSERVED https://pubmed.ncbi.nlm.nih.gov/15990102). The slope formulas are INFERRED; above 25 deg the heel lifts instead of the ankle bending more (WORLD allows up to 32).

**Two blockers outside my lane**
1. *Stairs* (F8). Keep the 0.40 collision steps. Draw each as **2 treads of 0.20** and give the feet a second height function,
   `foot_height(x, z)`, that returns the drawn tread. The knee drops from 116 to about 85-95 (MODEL). The body root moves on a smoothed
   line: pelvis bob under 3 cm per tread.
2. *Slopes* (F7). They need WORLD's I3 terrain as a height function. `plant_height` already reads any height, so I add only the roll and the
   trunk rules. Until I3 lands, prove them in unit tests with `ground = |x, z| x * tan(s)`.

**Accept.** Unit: synthetic ramps at -32..32 deg and cross slopes at 0..15: heel, ball and toe within 1 cm of the surface while planted, no limit hit.
Stair test 0.20 x 0.20: peak knee 80-100, forefoot first on 100 % of contacts, no toe through a riser. Flat walk: toe-up 10-20 at contact.
Telemetry `motion7.knee_l_deg`, `_r_deg`, `motion7.contact_kind` (1 heel, 2 flat, 3 forefoot). Screenshot: side camera on M8's stairs.

### ANIM-3 (B1) Side-step, jump, landing
**Side-step** (rifle left, aiming either way). Step-together, feet never cross (rule kept). Lead foot turned out 15 toward the travel, trail foot 0;
knees 30; pelvis 4 cm lower; pelvis lists 3 toward the travel; trunk leans 4 into the start and 4 against the stop, 0.15 s each.
Step width 0.35-0.70 leg. Pushing leg: ankle rolls out 8, knee inward no more than 5 (this protects the silhouette from knock knees).

**Jump** (code: wind-up 0.07 s, 4.6 m/s = 1.08 m apex, 0.94 s in the air; keep them)
| Phase | Time | Pose |
|---|---|---|
| Wind-up | 0-0.07 | knees 50, ankles up 15, trunk +15, gun drops 6 cm |
| Take-off | 0.07-0.17 | rear leg straight, ankle down 45; lead knee 80, thigh 60; pelvis +8 toward the lead leg |
| Rise | to apex | lead knee 90, rear 45; trunk +8; gun in tight |
| Fall | apex to -0.12 s | legs reach: knees 25, ankles down 20, feet 0.30 m apart, one 8 cm ahead; eyes on the landing spot |
| Contact | 0 | ball of the foot, heel down after 0.04 s |

**Landing: knee flexion tells the weight.** Today a jump on the spot gives about 71 and a 7.5 m/s fall 88 (MODEL).
| Impact m/s | Fall height | Peak knee | Time to peak | Extra | Recovery |
|---|---|---|---|---|---|
| 2.0 | 0.2 m | 45 | 0.10 s | none | 0.20 s |
| 3.4 | 0.6 m | 75 | 0.14 s | trunk +15 | 0.30 s |
| 4.6 | 1.1 m | 95 | 0.18 s | trunk +25, gun dips 10 cm | 0.40 s |
| 6.0 | 1.8 m | 115 | 0.22 s | support hand touches the floor, trunk +40 | 0.65 s |
| > 7.0 | > 2.5 m | - | - | landing roll (ANIM-4) if the move key is held, else hand + knee, 1.0 s | |

Load adds 10 % knee and 15 % time at full burden. Moving landings keep 80 % of the speed up to 4.6 m/s, 40 % at 6.
**Accept.** Unit: drops from 0.2, 0.6, 1.1, 1.8 m give the table +-8 deg and +-0.04 s, no joint under the floor, skull stays above the knees. Side-step
at 8 speeds: ball-to-ball distance never under 0.10 m, and each planted foot slides under 1 cm.

### ANIM-4 (B2) Dodge roll
**Definition.** A forward shoulder roll in the direction of travel that lowers the body, covers 3.2 m and ends in a crouch, weapon in hand.
I take CRITIC-2's trigger (crouch while sprinting), length and duration, so that we argue about one roll.

Contact path from the US Army forward rolling fall: hand, arm, across the back, opposite hip
(OBSERVED FM 21-150, 1992, 2-22 c, https://upload.wikimedia.org/wikipedia/commons/0/06/FM-21-150-Combatives.pdf). A body folded to 0.90 m
rolls 2.8 m per turn; with a 0.4 m dive step that is 3.2 m, so the roll does not skid.

| Phase | Time s | Turn | Pose |
|---|---|---|---|
| Dive | 0-0.10 | 0-50 | lead knee 90, trunk +60, chin on chest (skull +45), left hand reaches 0.5 m ahead, long gun across the chest |
| Shoulder | 0.10-0.20 | 50-140 | left arm rounded, elbow 100; back of the left shoulder touches; knees close to 110 |
| Back | 0.20-0.36 | 140-260 | contact runs from left shoulder to right hip; pelvis top 0.62 m; feet tucked, ankles 0.25 m from the pelvis |
| Hip and foot | 0.36-0.46 | 260-330 | right hip, then left foot flat under the pelvis, right knee 120 |
| Rise | 0.46-0.65 | 330-360 | crouch pose, support hand back on the gun at 0.60 |

- Speed: entry speed, at least 5.5 m/s for 0.36 s, then down to 3.0 at 0.65 s. The path stops at walls (capsule 0.75 m high) and at drops over 1 m.
- Roll axis is tilted 35 deg from the shoulder line, so the spine and skull never carry the body. Pistol: both hands stay on it, elbow leads.
- Directions: travel within 110 deg of the view = the body turns into the roll in the first 0.08 s. Straight back = the same roll reversed, 0.75 s, 2.4 m.
- The camera never rolls and never goes below 0.9 m.

**Invulnerability: none.** The roll protects by geometry:
1. Hit capsules follow the pose every frame. Highest capsule top <= 0.78 m from 0.12 to 0.46 s, so chest-height rounds pass over.
2. Bot spread x1.6 from 0.05 to 0.50 s; bots lead with the pre-roll velocity for one reaction time.
3. Bites and grabs lose their latch at 0.10 s. Blast damage stays full: rolling next to a grenade must kill.
4. A hit during the roll deals normal damage and does not stop the roll; leg hits lengthen the rise by 0.2 s.
5. Cost: no fire until 0.65 s, spread returns to normal at 0.95 s, 1.0 s before the next roll, noise of a run step at 0.12 and 0.46 s.
6. Assist setting (off by default): damage x0.5 from 0.10 to 0.36 s.

**Cancel.** Before 0.10 s: jump or a wall contact gives a crouch. After 0.46 s: fire, aim or move take over at once.
**Accept.** Unit: 3.2 m +-10 %; capsule rule 1 on every 1/120 s step; skull clearance over the floor >= 3 cm; rolling skid (hip path minus turn x 0.45 m)
under 15 %; gun clip 0 against the body; turn is monotonic. Game: 20 rolls on `tour`, no solid entered, `motion7.roll_top_m` max <= 0.78.
Screenshot: 6-frame side strip that reads as a roll in thumbnail.

### ANIM-5 (B3) Blast throw, settle, get-up
**Definition.** An explosion gives the whole body one launch velocity and one spin. It flies as a loose body, stops against real walls, comes to rest,
and gets up if it is alive. Being thrown by the blast wind is a medical category of its own (OBSERVED CDC, "tertiary",
https://stacks.cdc.gov/view/cdc/28987/cdc_28987_DS1.pdf); the distances here are comic, not real.

**Launch.** Use ARMS' impulse J (N s) directly, never energy (fixes F9). `dv = J / mass`, mass by body type (SCULPT's 3 types; 80 kg default).
| dv m/s | Result |
|---|---|
| < 0.35 | flinch |
| 0.35-1.4 | stagger, 1-2 catch steps (the `kick.rs` thresholds) |
| 1.4-2.5 | knocked over: ragdoll, feet barely leave the floor |
| >= 2.5 | **thrown**: dv x 1.3, max 6.5 m/s |

- Direction: away from the blast, lifted to at least 30 deg, max 55. At 6.5 m/s and 40 deg: 1.0 s of flight, 5.0 m, hips +0.9 m (MODEL). At 3.9 and 30: 2.2 m.
- Every joint gets the launch velocity (not a 0.6 m bubble) + spin `w x r` + 10 % seeded scatter on hands and feet.
- Spin: about the axis across the launch. A blast below the hips sweeps the legs out first. 90 deg/s per m/s of dv, max 400; at most 0.9 turn in flight.
  Add yaw = 60 deg/s x side offset (-1..1).

**Body in flight.** Pull toward a pose with strength `k` (0 limp, 1 posed): 0-0.10 s arch back, arms trail, k 0.35; flight k 0.15;
first contact k 0 if dead. Alive: k 0.30 all the way, chin tucked, forearms up to the head 0.15 s before contact.

**Limits to add to `ragdoll.rs`**: elbow hinge (0-145), hip extension max 20, hip spread max 50, shoulder cone 100 around forward-down,
skull yaw against the chest 75, knee hinge kept. Neck cone and spine cone stay.

**Contact and rest.** Refresh nearby walls every 0.1 s of flight, radius 2.5 m around the pelvis, max 16 (fixes F10). Bounce under 0.15 m,
slide under 1.5 m, at rest 2.5 s after first contact at most. A second blast wakes any corpse in range with the same rule. Cues for LETTER and FX:
`BodyLand { pos, speed, material }` on the first torso contact and `BodySlide`.

**Get-up** (alive; also replaces the face-down kick knockdown, F11). When at rest or after 1.2 s, read the chest's facing: up = supine, down = prone.
The new root goes under the pelvis; yaw faces the feet if supine, the head if prone (same rule as this open active ragdoll:
OBSERVED https://github.com/rmguney/active-ragdolls/blob/main/Packages/com.rmguney.activeragdoll/README.md). Blend 0.25 s from the lying pose to key 1.

| Key | Supine (total 1.70 s) | Prone (total 1.25 s) |
|---|---|---|
| 1 | roll to the right side, left knee 90, 0-0.45 | palms under the shoulders, elbows 100, 0-0.35 |
| 2 | right elbow then hand, trunk 45, 0.45-0.90 | arms push, right knee under the hip, 0.35-0.75 |
| 3 | half kneel, left foot flat, hand on the knee, 0.90-1.30 | half kneel, left foot flat, 0.75-0.95 |
| 4 | stand, trunk 20 to 5, gun last, 1.30-1.70 | stand, 0.95-1.25 |

x1.2 recruit, x1.0 regular, x0.8 veteran (D3). `kick.rs::GET_UP_S` (0.9) must read these values. Gun lost at dv >= 3.5: he looks for it (E4).
**Player**: never a long ragdoll. At dv >= 2.5 he is thrown at 60 % of the distance, does a shoulder roll and has control again within 1.2 s.

**Accept.** Unit: 45 g and 0.38 kg TNT at 0.5-6 m x 8 directions: distance within 15 % of the launch formula on open floor; spin <= 0.9 turn; bone error
<= 3 %; every limit within 5 deg; a 0.2 m wall 3 m away stops 100 % of bodies; rest in time. Both get-ups from 32 random rests: no pop over 4 cm per 1/60 s,
feet under the hips at the end. Telemetry `motion7.throw_mps`, `_dist_m`, `_turns`, `_rest_s`, `getup_kind`. Perf: 6 bodies at once <= 0.6 ms (measure).

### ANIM-6 (E5 E6) Stunned and put to sleep
**Stun** = conscious but useless. **Sleep** = down, breathing, can be woken. The two must never look alike.

*Stunned, standing* (CRITIC-8: guard 2.5 s, player 1.2 s max)
| Time | Pose |
|---|---|
| 0-0.15 | head snaps 25 away from the hit, knees 35, gun drops to 45 below level |
| 0.15 to end -0.5 | sway: pelvis circle of 6 cm, 0.7 Hz; trunk +-7; head lags 90 deg of phase, +-15; knees 25-40; one catch step of 0.20 m every 0.9 s; support hand off the gun |
| last 0.5 | hand to the forehead 0.2 s, one head shake +-20 at 3 Hz, gun back to low ready |

Stars for LETTER: anchor = `HeadTop` + 0.12 m, ring radius 0.22 m, tilted by half the head tilt, 1 turn/s, 3 stars at 120 deg.
The ring keeps turning on a body that is knocked over. In the last 0.5 s one star drops out every 0.16 s: the player reads the time left.
Player: same sway at 40 %, applied to the body, never to the camera.

*Dart to sleep* (`T` = CRITIC-6: 6 s torso, 3 s neck)
| Share of T | Pose |
|---|---|
| 0-0.4 s | sting: flinch away, left hand slaps the dart within 0.30 s, head turns to it |
| to 0.55 T | looks for the shooter, as a normal Suspicious guard; blink 0.3 s at 0.4 T |
| 0.55-0.85 T | gun sinks 20 deg, walk x0.6, feet 6 cm wider, sway +-5 at 0.4 Hz, head nods 20 and jerks up twice |
| 0.85 T-T | reaches for a wall or knee; right knee to the floor, trunk +30 |

*Collapse* 1.4 s: second knee 0.25, sits back on the heels 0.30, tips to the side 0.45 (hand slides, k 0.4), ragdoll with k 0.4 falling to 0.1, then blended
to one of 2 sleep poses. No impact word over size 1: a sleeper goes down softly. By contrast a knock-out drops in 0.5 s with k 0.
*Asleep*: side-lying, hips 45, knees 70, one arm under the head, eyes closed, chest rises 12 mm at 0.22 Hz, one twitch per 20-40 s. Clear of walls by 0.3 m.
*Woken*: shaken by the shoulder 1.0 s, eyes, elbow 0.6 s, then the prone or side get-up at x1.4.
**Accept.** Unit: sway keeps the centre of mass over the feet +-10 cm; collapse 1.4 s +-0.2, skull speed at contact < 2.0 m/s (knock-out: 2.5-5).
Vision test on 1280 px crops: "dead, asleep or stunned?" right in 9 of 10.

### ANIM-7 (E1) Knife, human shield, rope, bomb
**Seam first.** GEAR puts the weapon in the RIGHT palm. Every knife act therefore needs `ActionPose.right: Option<(Tgt, Tgt, f32)>` beside `left`, and a
stow rule: long gun swings onto its sling at the left hip in 0.25 s (muzzle down 70), pistol is pulled in to the chest in the left hand.
The knife appears in the right palm at 0.18 s. All acts below are new clocks in `action.rs::Driver`, contact points are `Tgt::World`.
MIL owns the technique and period; I own the pose. Tone: silhouette and timing, no wound detail.

**Two-body rule.** Both actors share one clock and one root. The victim's root is set by the act: agent root + 0.42 m forward, same yaw. Snap blend 0.15 s,
only if a 1.0 x 1.4 m floor box is free and the height differs by under 0.20 m; else no tag. Heights 1.65-1.95 m: hands aim at joints, never at fixed heights.

| Act | Total | Beats (s) | Pose at the key beat |
|---|---|---|---|
| Knife from behind | 1.10 | step in 0-0.25; left hand on the mouth 0.25; pull back 0.25-0.45; **strike 0.50**; hold 0.15; lower 0.65-1.10 | victim's trunk -20, knees 50; agent's knees 40, lead foot between the victim's feet; elbow 85; body lowered with k 0.3, skull < 1.5 m/s |
| Knife on a sleeper | 0.90 | kneel 0.35, strike 0.45, rise | right knee down, left hand on the shoulder |
| Grab (shield) | 0.70 | step 0.25; left forearm across the collarbones 0.40; pull in 0.70 | see below |
| Rope cut | 0.80 | grip 0-0.20; three strokes 0.25 / 0.42 / 0.60; free 0.65 | left hand holds the rope 10 cm above the blade; stroke 12 cm, 45 deg to the rope; trunk +20; step back 0.4 m by 0.80 |
| Bomb defuse | 0.6 in, 4.0 work, 0.5 out | open cover 0-0.8; look and trace 0.8-1.8; cut 1 at 2.2; cut 2 at 3.2; still 3.3-4.0 | left knee down, right knee 95, trunk +35, skull 40 down; palms within 3 cm of the panel, elbows on the thigh or 0.15 m from the ribs |

**Shield hold.** Captive 0.24 m ahead, 0.10 m to the left, so the agent's right eye and gun are free. Left forearm across the upper chest (elbow 75), fist at the
captive's right collarbone, never on the throat. Captive: trunk -12, skull -10, both hands on the forearm, knees 30. Agent: head 0.12 m right of the captive's, trunk turned
25 left, pistol beside the captive's right ear at arm extension 0.55, 0.95 when aiming. Exposed agent area from the front: 25-35 % of his capsules.
Walk: max 1.6 m/s (CRITIC-5), same feet in phase, stride 0.55 m, captive's step 0.05 s late, a stumble (hip drop 6 cm) every 4-7 s. Turn rate 120 deg/s.
Break-free, last 2 s: elbow jerks of 8 cm at 2 Hz, growing to 15. Release: shove 90 N s in the back, which `kick.rs` turns into a stagger.
Captive hit or asleep: he goes limp in the arm for 0.4 s, then is dropped.

**Defuse interrupts.** Leaving takes 0.25 s from any beat; the resume starts from the last finished cut. The skull may turn 63 to a noise while the hands stay.
The hands tremble 0-6 mm at 9 Hz with the clock's last 15 s.

**Accept.** Unit, agent 1.80 against captives 1.65 / 1.80 / 1.95 m: hand-to-target <= 2 cm at each contact beat; body-to-body capsule overlap <= 3 cm, no limit hit; both
clocks equal to 1/120 s. Shield walk of 10 m: captive's feet slide <= 2 cm. Rope: blade within 2 cm of the rope on all three strokes. Telemetry `motion7.act`,
`act_u`, `act_miss_cm`, `pair_overlap_cm`. Screenshots: side camera for each, plus the shield from the play camera (reticle not hidden).

### ANIM-8 (E7) Dog gaits: walk, trot, gallop
**Definition.** Four feet on one stride clock. Each gait is a table of touch-down phases and duty factors; speed picks the table. Skeleton and names: SCULPT-7,
withers `W` = 0.63 m. New `co_motion/quad.rs`, same design as `step()`: world-locked paws, arcs in swing, IK. Phases are shares of a stride from left-hind touch-down.

| Gait | Speed m/s | LH | LF | RH | RF | Duty fore / hind | Feet in the air |
|---|---|---|---|---|---|---|---|
| Walk (lateral sequence) | 0.2-1.2 | 0 | 0.18 | 0.50 | 0.68 | 0.65 / 0.60 | never all four |
| Trot (diagonal pairs) | 1.2-4.0 | 0 | 0.50 | 0.50 | 0 (-0.02..0.02) | 0.44 / 0.37 | two short floats, 6 % each |
| Slow gallop | 4.0-6.5 | 0 | 0.62 | 0.14 | 0.48 | 0.30 / 0.30 | one float, legs gathered |
| Fast rotary gallop | 6.5-9.0 | 0 | 0.60 | 0.12 | 0.46 | 0.19 / 0.18 | two: stretched after the hinds, gathered after the fores |

- Walk phase 0.15-0.20 and duty 0.61-0.69: OBSERVED https://pmc.ncbi.nlm.nih.gov/articles/PMC6871776 . Trot duty 43.5 / 36.7 %, Labradors: OBSERVED
  https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0145396 . At 9.2 m/s every paw touches for only 71-75 ms: OBSERVED
  https://journals.biologists.com/jeb/article/210/2/208/17106/Ground-forces-applied-by-galloping-dogs . Gallop phases are INFERRED between these.
- **Stride length** `W (1.04 + 1.36 U)`, `U = v / sqrt(g W)`: Malinois fit quoted in the first source above; using W as the length unit is my reading. At 1.0 / 2.5 / 5 / 8 m/s:
  about 1.0 / 1.5 / 2.4 / 3.4 m, so 1.0 / 1.7 / 2.1 / 2.4 strides per second.
- **Switching** with hysteresis: walk to trot at 1.3 up, 1.0 down; trot to gallop 4.0 up, 3.3 down. Phases slide in 1 stride, duty in 2. In between, never.
  Dogs trot near 3 m/s and gallop above 4 (OBSERVED https://journals.biologists.com/jeb/article/216/12/2257/11423/Gait-transitions-and-modular-organization-of).
  A handler patrolling at 1.1 m/s keeps the dog in a true walk; at 1.4 it trots. TACTICS: patrol pairs at 1.1.

| Body | Walk | Trot | Gallop |
|---|---|---|---|
| Spine flex (loin + mid-back) | +-3 | +-4 | -25 (stretched) to +40 (gathered) |
| Spine sway | 6 toward the stance hind | 3 | 0 |
| Head | nods 4 cm, twice a stride, low point at fore contact | steady +-1 cm | low, neck 15 above the back line, +-3 cm |
| Withers bone | +-2 cm | +-2 cm | +-3 cm |
| Paw height in swing | 0.08 W | 0.14 W | 0.25 W |
| Tail | hangs, sways 10 | level | level, counter-swings 15 in turns |

**Joint limits** (inside angle, flexed-extended, Labradors): carpus 32-196, elbow 36-165, shoulder 57-165, tarsus 39-164, stifle 42-162, hip 50-162
(OBSERVED https://www.researchgate.net/publication/11259558_Reliability_of_goniometry_in_Labrador_Retrievers). The carpus passes straight by 16-30 under load: keep it.
**Turns**: lead legs on the inside; lean `atan(v^2 / (g r))`, max 25 deg, so the tightest circle is 14 m at 8 m/s and 3.5 m at 4 m/s (MODEL). It must brake to turn: a side-step beats a dog.
**Stairs**: 0.40 steps are 0.63 W. Bound: both fores up, both hinds up, 0.45 s per step pair, max 3 m/s; on 0.20 treads, trot.

**Accept.** `tests/quad.rs` at 0.5, 1.0, 2.5, 5.0, 8.0 m/s: touch-down order and phases +-0.03, duty +-0.03, planted paws slide <= 1 cm, joints inside the limits,
hock always behind the stifle, wrist never bends forward in stance over 30. Speed ramp 0 to 8 to 0: exactly 6 gait changes, no flicker. Telemetry `dog_gait`, `dog_phase_err`,
`dog_slide_cm`. Vision test on an 8-frame strip: "walking / trotting / galloping dog", right in 9 of 10.

### ANIM-9 (E7) Dog acts: heel, alert, release, leap, bite, shake-off
| Act | Time s | Pose and numbers |
|---|---|---|
| Heel | loop | dog's shoulder at the handler's left knee, 0.35 m aside; leash slack 0.15-0.30 m of sag |
| Sit | 0.6 | hinds fold, stifle 45, back 50 to the floor; ears turn on their own |
| Alert | 0.4 | stops, weight +6 cm forward, ears up, tail up 40, one fore paw lifted 0.10 m, nose on the noise |
| Strain | loop | leash taut, chest down 5 cm, fores scrabble at 3 Hz; handler leans back 8, arm at 160 |
| Release | 1.0 | handler's hand to the collar 0.5, clip opens 0.7, arm points 0.8; dog drops 8 cm, then drives: 8 m/s after 1.8 s |
| **Gather** (warning) | 0.50 | two short strides, 8 to 6 m/s, head low, ears flat, eyes locked, chest at 0.45 W |
| Leap | 0.53 air | both hinds push within 0.03 s; 6.0 m/s forward, 2.6 up: 3.2 m long, body +0.34 m; fores tucked, elbow 60; jaw opens 45 deg at 0.30 s |
| Bite contact | 0.08 | jaw closes on the raised forearm (else upper arm, else calf); jaw point 1.0-1.3 m high |
| Latched | up to 4 s | hinds on the floor, fores off or on the thigh; body hangs 35 from the vertical; pulls back 0.10 m, shakes the head +-35 at 3 Hz for 0.4 s, rests 0.5 s |
| Miss | 1.0 | lands fores then hinds 0.09 s apart, slides 1.5-2.5 m, claws out, turns on the hinds |
| Shaken off | 0.60 | see below; then on its side or feet 1.2 m away, 0.8 s to recover |
| Kicked or stunned | - | short yelp pose, rolls once, stands in 0.9 s, limps on 3 legs for 3 s, goes back to the handler |
| Darted | 3 s | sways, sits, lies down on its side; ribs move 0.3 Hz |

**The leap is committed.** Aim point = the target's position at the end of the gather, corrected by at most 12 deg. So a roll or a side-step in the last 0.4 s always wins
(CRITIC-9). Starts only from 5.5-7.0 m (3.5 m of gather + 3.2 m of flight), with a clear arc and 1.3 m of headroom.

**The bitten player.** Left forearm comes up across the chest in 0.15 s (elbow 80, reads as a choice, not an accident). Trunk leans 12 away from the dog, feet 0.45 m apart,
speed max 1.2 m/s; the free hand keeps a pistol usable, a long gun hangs. Shake-off by one press: twist trunk 40 toward the dog 0-0.20, whip 60 back
0.20-0.40, arm straight and release at 0.42, dog leaves at 3 m/s. Contrast: a bot target falls to one knee, never shown on the face or throat.

**The dog's own shake** (after water, snow, a kick or losing sight): 4.5 Hz for 0.8 s, wave from head to tail with 0.05 s delay, spine +-30, drawn coat and ears up to
+-90, paws stay planted. OBSERVED for Labradors: 4.5 Hz, about 90 deg at the skin, about 30 at the spine
(https://pmc.ncbi.nlm.nih.gov/articles/PMC3481573/). Water, snow or dust flies off tangentially: a gift to LETTER and FX.

**Accept.** Unit: jaw point within 4 cm of the bite joint at contact, for targets of 1.65-1.95 m at 5.5-7.0 m; an evading target at 3 m/s sideways from the last 0.4 s is missed
100 %; leap start to bite >= 1.0 s (gather + air). Latch: jaw to forearm <= 2 cm on every frame, no paw under the floor. Shake 4.2-4.8 Hz.
Telemetry `dog_act`, `dog_leap_range_m`, `dog_bite_miss_cm`. Screenshot from the play camera: gather, mid-air, latch.

### ANIM-10 (H1 H2) Idle acts: each one opens a window for the player
**Definition.** A short, interruptible act with a start pose, one beat that can be read at 25 m, and a sight or hearing cost that STEALTH sets. Five acts, as ARCH asks.

| Act | Total s | Beats | Readable beat |
|---|---|---|---|
| Light a cigarette | 4.6, then a drag of 1.6 every 10-16 s | gun to the sling 0-0.6; pack from the chest 0.6-1.3; to the lips 1.7; lighter up 2.2; **flame 2.4-3.6** (3 in 10 fail once, +0.7); exhale 3.9-4.6 | both hands cupped 8 cm from the mouth, head 30 down, shoulders +3 cm, face lit |
| Warm the hands | loop 3.5 | rub at 2 Hz for 1.4, blow 0.9, stamp each foot once | hunched, elbows in, breath cloud |
| Lean on a wall or rail | in 0.8, out 0.4 | hip or both forearms on it, one foot crossed | diagonal body line of 12-18 deg |
| Talk in pairs | 6-20 | 1.1 m apart, turned 35 to the open side; speaker gestures every 2.2 s, listener nods at 0.4 s delay | one hand above the elbow |
| Stretch and yawn | 3.0 | arms up 1.0, back -15, hold 0.5, shake out | arms over the head |

**The hat** (SCULPT-9 mass and lift speed, WORLD wind). At 80 % of the hat's lift speed: one hand on the crown, elbow out, held while it blows. If the gust comes from under 50 % in
less than 0.4 s, he is surprised: hat leaves at 0; blink and duck 0.12; hand slaps the bare head 0.32; head follows the hat 0.45; body turns 0.8. One in four grabs at it
once (reach 0.9 m at 0.55 s) and gets it only if it is still under 1.0 m away. Then he looks for 1.0 s and walks after it (1.8 m/s, up to 10 m, never when Suspicious), bends (pickup clock 1.3 s), slaps the dust off
twice, puts it on 0.7. If not: he scratches his head and goes on bare-headed.

**Rules.** Any stimulus interrupts within 0.25 s: hands drop what they hold, gun up in 0.7 s from the sling (0.4 from low ready). Two men within 10 m never start the
same act within 5 s. One act per man per 20-45 s. Outdoors and cold for hands, never smoke within 6 m of fuel (or do, once, as a joke the player can use).
Cues: `Flame(on/off, pos)` and `Ember(pos)` for LIGHT, `Puff(pos)` for FX. The flame costs no shadow light.
**Accept.** Unit: hand to mouth, wall or hat <= 2 cm; no limit hit; interrupt to gun-up <= 0.95 s from any beat. On each of the 11 missions, a 60 s camera at the spawn sees >= 2 different acts.
Vision test at 25 m, 1280 px: cigarette, hands and lean named right in 8 of 10.

## 3. New ideas
- **ANIM-11, pose strips without the game (S, B1 B2 B3 E1 E7).** A test helper that writes 8-frame SVG strips (side, front, top) from capsules to `artifacts/strips/`. Every act
  above gets reviewed in seconds with no GPU and no sibling windows. It turns "looks wrong" into a picture in the pull request. Build it first.
- **ANIM-12, held key poses (S, B2 B3 E1).** Comics show the extreme, not the path. At strike, throw apex, landing and bite the pose eases to a stop for 0.05 s (animation clock only, never the game clock) and
  overshoots 6 %. INFERRED: the cheapest gain for gameplay-feel, now 3.
- **ANIM-13, suspicion in the body (S, D2 D3).** Four postures on the same skeleton: *calm* (low ready, weight on one leg), *curious* (head leads 20-45, gun still low), *searching* (knees 25, muzzle follows the eyes 0.2 s late,
  short steps), *challenge* (gun shouldered in 0.45 s, front foot 0.35 m ahead, trunk +10, free of sway). The change is visible at 25 m before any word. Needs F12 fixed.
- **ANIM-14, rank in the walk (S, D3 A2).** Recruit: trunk +6, head bob x1.4, gun 10 cm lower, looks at his feet on stairs. Regular: as today. Veteran: bob x0.6, knees +8, muzzle on every corner, raise time x0.7. Three rows of numbers, no new animation.
- **ANIM-15, the dog tells you what it knows (S, E7 D1).** Its nose points at the player's last scent or noise 1.0-1.5 s before the handler reacts. The leash angle does the same for a player who sees only the man.

## 4. Cut or simplify
1. **No balance-driven active ragdoll.** One pull-to-pose strength `k` is enough; muscles and balance are a project of their own.
2. **Invulnerable frames in the roll**: cut, geometry does it. The straight-back roll can come later.
3. **Shield walk on stairs**: not allowed on 0.40 steps. The tag disappears one metre before.
4. **Dog**: no pace, no canter, no transverse gallop, one leap. The slow gallop can share the rotary table at first.
5. **Finger animation**: swap hand shapes (pinch, fist, cup, open). Nobody sees a finger joint at 467 px per metre.
6. **More than five idle acts**: cut. Five good silhouettes, differently timed, beat fifteen.
7. If time is short, build in this order: F12, F9 + F10, ANIM-1 without limb roll, ANIM-3 landing, ANIM-4, ANIM-5 get-up, ANIM-6. Those need no new model.

**Honest gaps.** Nothing here was run: angles marked MODEL come from the bone lengths, INFERRED ones from direction experience. Frame cost of six ragdolls and two dogs is unknown. I found no measured timing
for a combat roll or for a dog's bite, so those times are designed for reading, not copied from life.

ROUND1 DONE
