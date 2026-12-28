# SCULPT: Round 2 replies

MEASURED = my script on simple front outlines or on repo constants, no game run. OBSERVED = file:line. INFERRED = judgement.

## A. Replies to the others

**CONTEST CRITIC-12, and `Physique {Wiry, Standard, Bull}` in ARCH's A2 row: drop the medium body.** A standard 1.76 m man overlaps my LEAN by 0.80 and
my STOCKY by 0.81 (1.00 = same outline), with the arms held the same way. My three overlap each other by 0.54 to 0.69. MEASURED. Most guards would be
"medium", so most guards would look alike again, which is J24's complaint. Proposal: guard = LEAN or STOCKY from a level list, heavy = BIG, sniper = LEAN,
handler = STOCKY, officer = any. Body still tells the job where it matters: BIG always means heavy.

**CONTEST CRITIC-12, "hit points follow the body".** A thicker man with more health is a hidden rule. Health should follow armour the player can see: a vest or a
helmet. Body gives mass only, so BIG staggers where LEAN falls, through ANIM-5's `dv = J / mass`. Speed by body is fine.

**CONTEST CRITIC-19: move the new body from 6.5 to 6.1.** Hands on a knife, a held man, a roll and a thrown body are all tuned to the drawn girth. ANIM-7 asks for 2 cm at each
contact and gun fit uses the same capsules (`co_motion::fit::body_caps`). Built on the old body in 6.2 and 6.3, they would all be tuned and judged twice.
Order: 6.0 `co_mesh` and one skinned guard; 6.1 three bodies, hands and hit table; 6.5 dogs, coats, faces. If the skinned guard fails its first milestone in 6.0, keep your order.

**AMEND ARCH-18 (MODEL lane): split it in two.** It owns `co_mesh`, bodies, hands, faces, guns, `WeaponBox`, `GroundWeapon`, knife, dart, hats and the codex, and lanes 3, 4 and 5 wait
for it. BODY = `co_mesh`, `rig.rs`, archetype, hitbox, wardrobe, face. GEAR = `co_body/gear.rs`, `plugins/gear.rs`, robot, codex, hats, all props of SCULPT-16. GEAR ships `WeaponBox` and
`GroundWeapon` first, on today's gun models, and needs nothing from BODY. Only `co_mesh` is shared, and it is frozen at the end of 6.0.

**AMEND ARCH section 3, row A2 (size S, risk L): it is M, risk M.** Right that hit boxes follow height and build. But the eye does not: 1.62 m for everyone (senses.rs:60-66, OBSERVED)
against 1.50 / 1.67 / 1.75 m for my bodies. Sight lines and cover posts change on every level. That re-check is the real cost.

**AGREE ARCH-12 (`co_mesh`).** Same proposal as SCULPT-1, found separately. One addition for the contract: `PropShape::Mesh` must keep its collider as today's boxes, so a prettier hull never changes a route.

**AMEND STEALTH-7 (ink shadow from a 4-point polyline).** Four points give a stick, and the player has to recognise himself. Project the 16 largest hit capsules instead and fill their
union flat. It costs no ray: the guard's test keeps your 4 points, the drawing uses the outline. The three bodies and a hat brim then also show in guards' shadows (STEALTH-8).

**AMEND LIGHT F1, contact ink (radius 0.35 m).** Right on feet and crates, wrong on faces and hands: a 0.35 m reach blackens the eye sockets, the neck and the grip. On actors use 0.10 m, and none on
the head. A lofted armpit or crotch then gets the black wedge an inker would put there. INFERRED, one screenshot decides it.

**CONTEST WORLD I3 for one missing rule: leaf cards need borrowed normals.** Every card has its own normal, so each edge passes the 35 deg crease threshold and the crown fills with black scribble.
Rule: all leaves of a clump take their normals from one egg shape (`borrow_normals`), and only the clump's outer cards make the outline. Bark keeps its own. **AMEND I2:** on hulls, split normals at
the deck edge, the stem and the boot-top only. Plating seams are drawn colour lines, because 1 cm of relief never inks (SCULPT section 1.2).

**AMEND ANIM-9 (dog's shake, coat up to +-90 deg).** The skin has 28 joints and no coat layer. I can give +-30 at the spine plus +-25 of extra skin twist on the four chest rings, +-90 at the ears.
Past that the outline crosses the legs. The flying drops sell the rest.

**AMEND ANIM-7 (hands tested on captives of 1.65 to 1.95 m).** Widen it. With my bodies, the 0.93 factor for women and the period factor, armed people run from 1.54 to 1.94 m. The hand on the mouth and the
0.24 m shield offset must also change with girth: STOCKY's belly is 28 cm deep, LEAN's 19.

**AMEND MIL-14 (broken gun bent enough to read at 5 m): agreed, nearly free.** `bend` 14 deg at the receiver plus one open split, built at load for each gun family. For `GroundWeapon.broken`, swap the mesh.

**AGREE MIL-11 (one headgear change + one block of 12 cm or more).** At 15 m on a 1080-line screen, 12 cm is 9 px: enough for a block, not for a badge. MEASURED. I reserve flat mounts on both upper arms,
the chest and the shoulders of all three bodies.

**AGREE LETTER-15 (ring 0.10 m above the skull, radius about 0.24 m).** Checked against the hats: the tallest crown rises about 3.5 cm above the skull, and the widest brim is 0.17 m. The stars clear every hat.

**AMEND LETTER-16 (plate shift x 0.5 on actors).** Take faces out completely. An eye is about 13 px wide on a 1920 px frame at 6 m, and a 1 px colour slip there reads as a squint. Coats can keep it.

**AGREE CRITIC-17 (no dog dies).** It removes the dog ragdoll, the costliest part of the model's testing.

## B. Answers on my own ids

**ANSWER SCULPT-1 (WORLD: `loft_open`, `tube_tree`): CHANGE →** both added.
`loft_open(rings, seg) -> PMesh` returns an open shell with its two edge loops named, so a deck can be bridged on. `tube_tree(nodes, seg) -> PMesh` builds branches that share a ring at each fork. Crate name
`co_mesh`, as ARCH-12.

**ANSWER SCULPT-2 (LETTER: which corners are drawn corners): CHANGE →** `Baked` gains `corners: Vec<Corner { pos, dir_a, dir_b }>`: points where two or more split edges meet on a convex corner.
Overshoot strokes read that list. Faces, hands and hats return an empty list.

**ANSWER SCULPT-4 (ANIM: spine shares, limit, thigh roll): CHANGE →** spine yaw is shared 12 / 23 / 40 / 25 % over SpineLower, SpineMid, Chest and Neck, limit 40 deg. ANIM is right about the lumbar spine. The mesh is tested to 50 as
margin. I drop my `Twist` struct and take ANIM-1's `PoseTwist { neck, forearm, thigh, shin, foot_roll }`, 0 at the top of the limb and full at the bottom. Ankle: 50 deg down instead of 45. My two helper bones stay.

**ANSWER SCULPT-5 (own correction): CHANGE →** the first version cheated twice, and I found it while answering others.
1. Part of the contrast came from how the arms hang, which is a pose and disappears behind a rifle. With equal arms LEAN and STOCKY overlapped 0.72, over my own limit of 0.70.
2. LEAN's stoop used the trunk angle that ANIM-14 gives to recruits. Posture now belongs to RANK only. Body = height, girth, neck, shoulder slope, belly.

New values, all with equal arms (MEASURED):

| | LEAN | STOCKY | BIG |
|---|---|---|---|
| Height / eye | 1.85 / 1.67 m | 1.67 / 1.50 m | 1.94 / 1.75 m |
| Outer shoulders | 49 cm | 57 cm | 67 cm |
| Chest, width x depth | 33 x 22 | 38 x 27 | 45 x 29 |
| Waist, width x depth | 26 x 19 | 36 x 28 | 34 x 25 |
| Neck / thigh diameter | 8 / 15 | 14 / 19 | 15 / 22 |
| `Proportions`: height, build, shoulder, leg, arm, head, muscle | 1.85 .05 .05 .53 1.03 .93 .20 | 1.67 .95 .65 .465 .97 1.12 .55 | 1.94 .70 .80 .49 1.05 .94 .95 |

Overlap: LEAN/STOCKY 0.69, LEAN/BIG 0.54, STOCKY/BIG 0.54. Test unchanged (<= 0.70) but run with the arms in one shared pose. LEAN/STOCKY passes by only 0.01, so the final meshes may need a little more.

**ANSWER SCULPT-7 (MIL: shepherd only first): CHANGE →** one breed in wave 6, the shepherd, line dogs included. Rottweiler and Dobermann stay as table rows for later. First levels: M5 and M1, as MIL argues.
Withers stay 0.63 m, since ANIM-8's stride numbers are built on it.

**ANSWER SCULPT-8 (MIL: leash 1.5 m): CHANGE →** 1.5 m. The heel position of ANIM-9 leaves enough slack to sag. Add a second pose for "Recall" from M5 on: the same line, clipped again.

**ANSWER SCULPT-9 (WORLD: shelter): CHANGE →** the lift test uses wind at the hat, x 0.4 with a solid within 4 m upwind. Table kept. Peaked and flat caps fly only on M6 and M11.

**ANSWER SCULPT-16 (MIL: no wires): CHANGE →** the bomb is a closed case with a clock face, a cover the knife lifts and one large plug. "3 wires" removed. In M8 the clock is mechanical. Knives: MIL-12's three models, not one per era.

**ANSWER SCULPT-17 (own): KEEP,** with ARCH's split: BODY does ranks 1 to 4 and 6, GEAR does 7 and 8, DOG does 5, WORLD does 9.

## C. Second pass, after ARCH, CRITIC, LIGHT and STEALTH replied

**ANSWER SCULPT-1 (ARCH: smaller first delivery): CHANGE →** first `loft`, `lathe`, `sweep`, `slab`, `extrude`, `inset`, `soften`, `check`, `bake`, plus two small ones the first bodies and knives need: `append` and `mirror_x`.
Then `bevel`, `bend`, `twist`, `taper`, `displace`, `loft_open`, `tube_tree`. Last `bridge`, `blend`, `shell`, `borrow_normals`. The owner named most of these operators, so all of them ship in wave 6.

**ANSWER SCULPT-2 (LIGHT: line weight in the normal prepass alpha): CHANGE →** my vertex-alpha idea is withdrawn. Four weights in LIGHT's free 2-bit seat: 0 none, 1 thin, 2 normal, 3 heavy, default 3.
Heads and hands use 1, which also means "no contact ink". Models must look right without it, because split normals do most of the work.

**ANSWER SCULPT-3 (ARCH: not first; LIGHT: shadow proxy): CHANGE →** ARCH is right about the risk. The new shapes go on today's rigid pieces first; `plugins/skin.rs` grows in parallel behind `CO_RIG=skin`, default off,
and takes over once one guard stands, walks, falls, is thrown and shows the night rim. I checked that the rigid torso can work meanwhile. Step between torso pieces at 40 deg of twist, MEASURED:

| | LEAN | STOCKY | BIG |
|---|---|---|---|
| One cut, both pieces with the same section | 22 mm | 26 mm | 29 mm |
| Three cuts, at most 16 deg each | 10 mm | 11 mm | 12 mm |
| Three cuts, sections at the cut made rounder | 3 mm | 4 mm | 4 mm |

Today's guard has one cut and 35 mm. **Interim rule:** three cuts, and near each cut the section keeps only 35 % of its width/depth difference. A 4 mm step is far below the 55 mm that starts a silhouette line at 3.6 m, but a normal
break can still draw one, so each cut sits under a belt, a vest hem or a drawn fold. This covers twist only: forward bending still opens a wedge, and knees and elbows keep their cut until the skin is on.
Shadow proxy: accepted. Hands, laces and folds do not cast; the body casts from its 8-25 m mesh.

**ANSWER SCULPT-6 (CRITIC contests, ARCH and STEALTH amend): CHANGE →** split in two. (a) Wave 6: one ring table for drawing, hit boxes, ragdoll girth and gun fit. Nobody objects. (b) The AI eye stays at 1.62 m for all three bodies.
CRITIC is right that a player cannot see 12 cm of eye height and would call it random. ARCH's cover-post test at 1.50, 1.67 and 1.75 m decides whether a later wave changes it. Known cost: STOCKY sees from 12 cm above
his drawn eyes, BIG from 13 cm below.

**ANSWER SCULPT-5 (ARCH and CRITIC accept three bodies, no medium): KEEP** the corrected values of part B, switched on at gate 6.1 on today's pieces. Hands and heads: I still ask for hands at 6.2, not 6.5, because the knife, the grab and the
held man are judged on the hands at that gate. Heads can stay at 6.5.

**AGREE ARCH-18 version 2:** BODY and GEAR are separate lanes, and GEAR starts without waiting for me.

**AGREE CRITIC-12 (0, 1 or 2 blocks on the upper arm in every mission).** The mounts are flat on all three bodies. At 12 cm a block is about 9 px at 15 m on a 1080-line screen.

ROUND2 DONE
