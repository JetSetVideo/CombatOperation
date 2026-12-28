# SCULPT: models, bodies, dog, hats (rows A1 A2 E7 H2)

**Read with `SCULPT-replies.md`, which wins on:** operator list and order (1), line weight (2), skin behind a switch (3), twist data (4),
body measurements (5), eye height (6), one dog breed (7), 1.5 m leash (8), hat shelter (9), bomb without wires (16).

Labels: OBSERVED = file:line, frame or URL. MEASURED = my own script on the repo's constants (no game run).
INFERRED = my judgement. Cost: S = one file, M = one lane, L = one lane plus changes in other lanes' files.

## 0. What the frames show today

1. **A soldier is 35 separate solids.** Every place where two solids touch, the ink pass finds a normal break and draws a line
   nobody asked for. `features/body_lineup_1` has a line across each knee, around each shoulder ball, across the ribs and across
   the seat. That is the "dummy-like" enemy of juror J24. OBSERVED frames, rig.rs:754-1021, ink_post.wgsl:332-339.
2. **The torso breaks in two when he aims.** Chest and belly are two rigid elliptical cones on two frames. With 45 deg of
   chest yaw, the chest seen from behind is 24.1 cm wide and the waist 28.6 cm, with steps up to 37 mm. Bending the spine
   30 deg opens a 38 mm wedge. MEASURED from rig.rs:754-763. Visible in `body_lineup_1`, `body_lineup_2`, `headshot_panels_2`.
3. **Knees have corners.** The thigh cone runs 30 mm past the joint, so its flat end stands 9.7 mm proud of the knee ball.
   MEASURED from rig.rs:998-1000.
4. **Polygons go to the wrong place.** The M0 guard costs about 18,800 triangles: 7,440 in the hands and their ink lines, 808 in
   the whole torso. MEASURED from the mesh calls in rig.rs.
5. **Body shape is spawn order, not role.** `bots.rs:425` sets height from `i % 4` and build from `i % 5`, and
   `archetype.rs:231-232` lets both override the role's preset. A Heavy can spawn at 1.72 m with build 0. OBSERVED.
   At the same spawn index the four armed roles overlap 81 to 97 % in front silhouette (intersection over union). MEASURED.
6. **There is no neck muscle.** The neck is a tube standing on a flat lid. This alone makes heads look stuck on. OBSERVED
   `hands_weapons_3`, `body_lineup_2`.

## 1. What the ask misses

1. **The ink reads normals, not triangles.** A line starts when normals differ by 20 deg and is full at 35 deg
   (thresholds 0.35 and 0.6, ink_post.wgsl:339). Modelling for this game means deciding where normals break. OBSERVED + arithmetic.
2. **Relief alone is not drawn.** The silhouette test needs a depth step of about 1.5 % of the distance to start and 5 % for full
   ink (ink_post.wgsl:130-131): 5.5 cm and 19 cm at 3.6 m, 15 cm and 53 cm at 10 m. A 2 cm pocket never gets a contour. It needs a
   normal break or a colour change. MEASURED.
3. **Shipped precedent, 2014.** The Guilty Gear Xrd team told GDC 2015 that automatic normals give accidental cel shadows. They
   edited normals by hand and copied them from simpler shapes, and kept line width in vertex colour. OBSERVED
   https://media.gdcvault.com/gdc2015/presentations/Motomura_Junya_GuiltyGearXrd.pdf
4. **Silhouette before detail, 2007.** Valve built the Team Fortress 2 classes to be identifiable in pure silhouette. OBSERVED
   https://steamcdn-a.akamaihd.net/apps/valve/2007/NPAR07_IllustrativeRenderingInTeamFortress2.pdf
5. **Men were shorter in 1954.** Conscripts averaged about 169.5 cm in France and 171.5 in Germany around 1950, and 175 and 177.5
   around 1990. OBSERVED https://staff.science.uva.nl/a.j.p.heck/Research/groei/Belgie/suzanne_et_al.pdf (read off a graph)
6. **`Pose` has positions only, no roll** (co_body/lib.rs:58-62). A forearm cannot turn palm up, a shin cannot turn on its foot.
   Row B1 asks for twist, so it cannot be built until roll exists as data. OBSERVED.
7. **A dog is not a small man.** Its "backward knee" is the ankle. Its shoulder blade is held by muscle only, with no collarbone
   joint, so the withers rise and fall at each step. INFERRED from general anatomy.
8. **Seams belong where a tailor puts them:** jaw, collar, cuff, belt, boot top. Hide every joint between meshes under one of
   those, and the ink line that appears there is a correct line. INFERRED.

## 2. A1: the mesh-operator library

### SCULPT-1: `co_mesh`, a small pure crate (cost M)
**Definition:** functions that build and deform polygon meshes from numbers, with no Bevy and no files. It depends on glam only, so
co_body (bodies, guns), co_world (boats, plants, rocks) and co_game can all use it. One owner, one test suite.

```rust
pub struct PMesh { pub pos: Vec<Vec3>, pub uv: Vec<Vec2>, pub faces: Vec<Face>, pub skin: Vec<[(u8, f32); 4]> }
pub struct Face  { pub v: [u32; 4], pub rgb: [u8; 3], pub smooth: u16, pub tag: u8 } // triangle: v[3] == v[2]
pub struct Ring  { pub c: Vec3, pub q: Quat, pub half: Vec2, pub back: f32, pub sq: f32 } // sq 2 = ellipse, 4 = box-like
pub struct Sel(pub Vec<u32>);      // face ids
pub struct Loop(pub Vec<u32>);     // ordered vertex ids of an open edge

// make
pub fn loft(rings: &[Ring], seg: u16, caps: Caps) -> PMesh;
pub fn lathe(profile: &[Vec2], seg: u16) -> PMesh;                     // drum, scope, helmet, lamp
pub fn sweep(profile: &[Vec2], path: &[Ring], closed: bool) -> PMesh;  // strap, pipe, rail, hat brim
pub fn slab(size: Vec3, cuts: [u16; 3]) -> PMesh;
// edit
impl PMesh {
  pub fn select(&self, f: impl Fn(Vec3, Vec3, u8) -> bool) -> Sel;     // centre, normal, tag
  pub fn extrude(&mut self, s: &Sel, by: Vec3, scale: f32) -> Sel;     // returns the moved faces
  pub fn inset(&mut self, s: &Sel, width: f32, depth: f32) -> Sel;     // depth < 0 = cut in ("intrude")
  pub fn bevel(&mut self, tag: u8, width: f32, steps: u8);             // steps 1..=2
  pub fn bridge(&mut self, a: &Loop, b: &Loop, rings: u8);             // loft/join between two openings
  pub fn append(&mut self, o: PMesh); pub fn weld(&mut self, eps: f32);
  pub fn mirror_x(&self) -> PMesh;
// deform (rings must exist where it bends: >= 1 ring per 15 deg)
  pub fn bend(&mut self, at: Ring, angle: f32, span: f32);
  pub fn twist(&mut self, at: Ring, angle: f32, span: f32);
  pub fn taper(&mut self, at: Ring, curve: &[(f32, f32)]);
  pub fn displace(&mut self, f: impl Fn(Vec3, Vec3) -> f32);           // moves along the normal: folds, dents
  pub fn shell(&self, s: &Sel, ease: f32) -> PMesh;                    // garment = body + ease
  pub fn blend(&self, to: &PMesh, t: f32) -> Result<PMesh, Mismatch>;  // same topology only
// finish
  pub fn soften(&mut self, crease_deg: f32);                           // smooth below, split above
  pub fn borrow_normals(&mut self, from: &PMesh, within: f32);         // copy from a simple shape
  pub fn check(&self) -> Report;  // triangles, open edges, flipped faces, edges in the 20-40 deg band
  pub fn bake(&self) -> Baked;    // split vertices, ready for a Bevy Mesh
}
```
**Deterministic:** same numbers, same bytes. Random detail takes a seed.
**Test:** closed input stays closed after extrude, inset, bevel and bridge; `twist(a)` then `twist(-a)` returns within 0.1 mm;
`blend(t=0)` equals the input; `inset` with depth -0.01 lowers the volume; all level meshes build in < 150 ms (telemetry `mesh_build_ms`).

### SCULPT-2: the normal law (cost S, rule for every model in wave 6)
| Edge between faces | Normal | Result in the ink pass |
|---|---|---|
| Form (cheek, sleeve, belly) | shared, < 20 deg between taps | no line, clean cel band |
| Drawn line (lapel, finger, jaw, panel) | split, >= 40 deg | full line at any distance where both faces cover 2 px |
| 20 to 40 deg, split | forbidden | grey, flickering line |
- Interior taps are about 4 px apart at 3.6 m, so a bevel under ~8 mm is still one line. In portraits it opens into a highlight.
  Use 3-5 mm on guns, 10-20 mm on furniture and crates. INFERRED from the 7-9 px line width in wave 4.
- Two solids that must interpenetrate (ear and skull, thumb and palm) use `borrow_normals` over 1-2 cm, so no line appears.
- Extra ink control: vertex-colour alpha can carry a line weight, 0 = no interior line. That needs LIGHT's agreement (cel alpha is busy).
**Test:** `check()` reports 0 split edges in the 20-40 deg band; body on a test sheet: interior ink pixels inside the torso drop >= 60 %.

### SCULPT-3: one skin per soldier (cost L)
**Definition:** torso, arms, legs and boots become one lofted mesh, moved by 36 bones, coloured per vertex.
- Bevy 0.16 already skins the depth and normal prepass (prepass.wgsl:71-101) and batches skins where storage buffers exist
  (skin.rs:615-622). Vertex colour multiplies the base colour (pbr_fragment.wgsl:54-99), so cel.wgsl gets it without a change. OBSERVED.
- Stay separate: head, hat, hands, vest and pouches, cloth chains, weapon. Their seams sit under collar, cuff, strap and belt.
- Draws per soldier: 35 (57 with M7 tiger stripe) down to 8-9. Entities stay about equal, since 36 bones replace 35 pieces.
- Camouflage stops being 22 glued bands: one 256 px pattern per camo, generated at load, on the loft's own UV.
- Give the skin a fixed culling box of 1.3 m half size. The rest-pose box would hide a thrown body.

| Triangles | < 8 m | 8-25 m | > 25 m | Today |
|---|---|---|---|---|
| Body, clothes, boots | 4,000 | 1,600 | 600 | 6,876 |
| Head, face, hair, hat | 2,000 | 700 | 250 | 4,496 |
| Two hands | 1,800 | 500 | 100 | 7,440 |
| Vest, pouches, webbing | 900 | 300 | 0 | none on this guard |
| **Soldier** | **8,700** | **3,100** | **950** | **~18,800** |

Dog 3,000 / 1,200 / 400. Rifle 1,200 / 400. Pistol 500. Knife 250. Switch levels abruptly: a dithered fade would be inked.
**Test:** `rig_tris_near` <= 9,000; `rig_draws_per_actor` <= 10; `rig_update_us` p50 with 13 actors <= 1.5x today's 75-115 us.

### SCULPT-4: joints that keep their volume (cost M, inside SCULPT-3, serves B1)
**Definition:** each knee and elbow gets two helper bones turned 1/3 and 2/3 of the bend, each owning one ring of the skin.

| Bend | Plain two-bone skinning, thinnest ring | Two helpers, 6 rings, 12 sides |
|---|---|---|
| 60 deg | 0.87 of full thickness | 1.00 |
| 90 deg | 0.71 | 1.00 |
| 120 deg | 0.50 | 1.00 |
| 140 deg | 0.34 | 1.00 |

MEASURED on a 62 mm limb. The collapse is a known limit of linear skinning (Kavan 2007, OBSERVED
https://users.cs.utah.edu/~ladislav/kavan07skinning/kavan07skinning.pdf). Helpers avoid touching Bevy's shader.
- **Twist:** forearm and upper arm carry one extra bone each, so roll is spread along the limb. A 90 deg turn at a single joint
  keeps 0.71 of the thickness; split in three steps it keeps 0.97.
- **Spine:** 3 bones share the yaw 25 / 35 / 40 % from pelvis to chest. The torso step of section 0 disappears.
- **Shoulder:** clavicle bone takes 1/3 of any arm lift above 60 deg. The trapezius is part of the loft.
- **Kneecap and elbow point:** one ring pushed 8 mm forward, so a bent knee keeps an angular, inked silhouette.
- **Data ANIM must supply:** `Twist { head: Vec3, spine_yaw: f32, forearm: [f32; 2], shin: [f32; 2], foot: [Vec2; 2] }`, next to
  `Pose` and not inside it, because `Pose` is frozen. Missing twist = zero, so old code keeps working. Bone frames are computed
  once in co_body and shared with GEAR, hit boxes and cloth.
**Limits the mesh accepts:** head yaw 70 deg, pitch -40/+50, roll 35; forearm roll 150 total; knee 145; ankle pitch -25/+45, roll 20;
spine yaw 50, side bend 30. INFERRED, a little inside human range.
**Test:** over 200 random poses inside the limits, every ring keeps >= 0.90 of its rest thickness, no open edges, no flipped face
outside the fold side. Screenshot `sculpt_joints`: crouch, prone, roll tuck, aim up 50 deg, all from the shoulder camera.

## 3. A2: three soldier bodies

### SCULPT-5: LEAN, STOCKY, BIG (cost M)
**Definition:** three body types that differ in height, mass, posture and outline, recognisable as black shapes at 25 m.
None is average, because the average man looks like all the others.

| Measure (dressed, 1990 and later) | LEAN | STOCKY | BIG |
|---|---|---|---|
| Height | 1.83 m | 1.68 m | 1.94 m |
| Mass (kick, ragdoll, drag) | 68 kg | 86 kg | 112 kg |
| Outer shoulders | 50 cm | 56 cm | 67 cm |
| Chest, width x depth | 34 x 22 cm | 38 x 26 cm | 45 x 29 cm |
| Waist, width x depth | 27 x 19 cm | 34 x 29 cm | 34 x 25 cm |
| Neck, diameter | 8.5 cm | 13.5 cm | 15 cm |
| Thigh, diameter at the top | 15 cm | 18 cm | 21.5 cm |
| Hip height / height | 0.53 | 0.465 | 0.49 |
| Head height / height | 0.118 | 0.140 | 0.118 |
| Resting arms | hang close | 13 deg out | 20 deg out, never touch the ribs |
| Posture | 6 deg stoop, head forward 3 cm | belly leads, feet turned out 15 deg | chest up, head low between the shoulders |

Real soldiers for scale (US Army, 2012, men, 5th / 50th / 95th percentile): height 164.8 / 175.5 / 187.0 cm, shoulders 45.9 / 50.9 /
56.7 cm. OBSERVED https://ergoassessment.cam/ansur-2-data-explorer/ BIG goes past the 95th on purpose: this is a comic.

`Proportions` for the three, so the frozen struct stays (height, build, shoulder, leg, arm, head, muscle):
LEAN 1.83 .10 .15 .53 1.04 .94 .25 · STOCKY 1.68 .85 .60 .465 .97 1.12 .55 · BIG 1.94 .70 .80 .49 1.05 .94 .95.
Belly, neck, trapezius and posture live in a `BodyShape` ring table chosen by `Morph { Lean, Stocky, Big }`.

- **Overlap, front outline, feet aligned:** LEAN/STOCKY 0.64, LEAN/BIG 0.48, STOCKY/BIG 0.47. Today's roles: 0.81 to 0.97.
  MEASURED on simple outlines with the arms as in the table, so the final meshes must be re-measured.
- **Casting:** Heavy = BIG. Sniper = LEAN. Dog handler = STOCKY. Guard and Sentry = LEAN or STOCKY by a level list, never by index.
  Officer = any of the three. **Body is never rank:** rank reads on headgear and one large colour area.
- **Women:** the same three, height x0.93, shoulders x0.85, hips x1.06. Six meshes per outfit at most.
- **Period height:** x0.970 in 1954, x0.985 in 1972, x1.000 from 1990, following the conscript figures in section 1.
- **Hit reaction:** same force, different result through mass only. BIG staggers where LEAN falls. No hidden health bonus.

**Test:** unit: pairwise overlap of the final meshes <= 0.70 in front view and <= 0.75 from behind. Blind read: 9 black figures at
25 m, a vision pass names the body 8 times out of 9. `bots.rs` no longer derives height or build from the index.

### SCULPT-6: one ring table for the drawing, the hit boxes and the eyes (cost M, needs ARCH and STEALTH)
**Definition:** hit capsules, ragdoll girth, cloth colliders and gun clearance are all read from the same `BodyShape`.
Today four files carry their own radii: hitbox.rs:103-190, settle.rs:11-35, rig.rs:966-1000, plugins/gear.rs:90. OBSERVED.
- The 39 `BodyPart` stay. Capsule radius = drawn radius minus 0 to 10 mm, clothes such as coat skirts and pouches excluded.
- **Eye height must follow height.** `senses.rs:60-66` fixes it at 1.62 m standing, and the muzzle at eye - 0.2 (bots.rs:1463). With my
  bodies the eyes sit at 1.65 / 1.51 / 1.75 m (0.90 x height). If this stays fixed, STOCKY sees from 11 cm above his drawn eyes.
  Consequence to accept: STOCKY cannot see over a 1.6 m wall and BIG can.
**Test:** 2,000 rays per body, front, side and back: drawn-hit and box-hit disagree on <= 3 %. Eye point within 3 cm of the drawn eyes
in stand, crouch and prone. `co_ai` cover posts still valid for the 1.51 m and 1.75 m eyes on every level.

## 4. E7: the dog

### SCULPT-7: one dog skeleton, three breeds (cost L with ANIM)
**Definition:** a skinned quadruped with 28 joints, 3,000 triangles and its own hit capsules. M1 to M7 already place a "dog", drawn
today as a person (bots.rs:332; CRITIC section 0.4).
Side view, in fractions of the withers height W, x forward from the withers, standing alert:

| Joint | x | y | Joint | x | y |
|---|---|---|---|---|---|
| Withers | 0 | 1.00 | Hip | -0.72 | 0.80 |
| Neck base | 0.14 | 0.93 | Stifle (true knee) | -0.60 | 0.49 |
| Skull base, alert | 0.38 | 1.22 | Hock (heel) | -0.94 | 0.26 |
| Skull base, running | 0.50 | 0.98 | Hind paw | -0.90 | 0 |
| Shoulder point | 0.22 | 0.72 | Tail root | -0.84 | 0.86 |
| Elbow | 0 | 0.53 | Breastbone tip | 0.25 | 0.72 |
| Wrist | 0.02 | 0.20 | Rump end | -0.88 | 0.78 |
| Front paw | 0.06 | 0 | Tail length | 0.62 | |

- Other joints: mid-back, loin, jaw, nose, two ear tips, two tail joints. Head length 0.40 W, muzzle half of it. INFERRED layout,
  built to match the shepherd standard: withers 60-65 cm, body 10-17 % longer than high, chest depth 45-48 % of the height,
  30-40 kg. OBSERVED https://www.fci.be/nomenclature/Standards/166g01-en.pdf
- **Withers bone** slides +-3 cm. It is what makes the walk look like an animal.

| Breed table | Withers | Mass | Outline | Use (MIL decides) |
|---|---|---|---|---|
| Shepherd | 63 cm | 34 kg | upright ears, sloped croup, bushy tail | default, every era |
| Rottweiler | 65 cm | 50 kg | drop ears, wide skull, deep chest | M5: line dogs, below |
| Dobermann | 70 cm | 42 kg | tall, tucked belly, thin neck | private estates M2, M4 |

Sizes OBSERVED: https://fci.be/Nomenclature/Standards/147g02-en.pdf and https://fci.be/Nomenclature/Standards/143g02-en.pdf
East German border troops also used Rottweilers, Great Danes and giant schnauzers. OBSERVED
https://berliner-zeitung.de/article/die-hunde-der-grenzer-108478
- **Coat:** three flat colours per vertex (saddle, tan, pale chest) and a dark mask. Fur is drawn by the outline: 12 tufts of 3 cm or
  more on ruff, breeches and tail. No fur shader.
- **Face shapes, swapped like hands:** calm, alert (ears forward), snarl (lip up, 6 teeth), bite (jaw 45 deg).
- **Hit parts:** 14 capsules that reuse existing `BodyPart` names (Head, Neck, Chest, Abdomen, Hips, legs), so no exhaustive
  match breaks. `DOG_KG` 30 becomes the breed's mass.
**Test:** a vision pass says "dog", not "person" or "crate", at 25 m in 9 frames of 9, day and night. Standing paws within 1 cm of the
ground. Body length / withers between 1.10 and 1.17. Ring thickness >= 0.90 at gallop extremes.

### SCULPT-8: harness, leash and handler (cost S)
**Definition:** a leash is a line with two ends and a fixed length, drawn slack or straight.
- Handler's left hand to collar ring, 1.8 m long, drawn 12 mm thick. Slack = parabola with the missing length, resting on the ground.
  Taut = straight, and the handler leans 8 deg against it. `cloth.rs` chains have one anchor only, so this is a small new function.
- Release has to be visible: snap hook opens, the line falls and stays in the handler's hand for 1 s.
- Handler reads before the dog does: STOCKY, leather gauntlet, short lead over the shoulder, SMG in the right hand.
- M5 can use a **line dog**: leash clipped to a cable run, no handler. Around 1,000 dogs served like that on the Berlin border.
  OBSERVED https://thewallmuseum.com/en/animals-on-the-border-patrol
**Test:** drawn leash length = 1.8 m +-2 % while held; both ends within 2 cm of hand and ring in every frame.

## 5. H2: hats

### SCULPT-9: every hat is an object (cost S for the model)
**Definition:** headgear is its own entity with mass, area and a grip. A gust, a hit or a knife grab can take it off.
Hair is already built under every hat except the hood (rig.rs:926-934), so a bare head costs nothing. OBSERVED.

| Hat | Mass | Lifts at | | Hat | Mass | Lifts at |
|---|---|---|---|---|---|---|
| Fedora | 0.12 kg | 11 m/s | | Peaked cap | 0.20 kg | 17 m/s |
| Boonie, cord loose | 0.10 kg | 11 m/s | | Flat cap, ball cap | 0.12 kg | 17 m/s |
| Beret | 0.09 kg | 17 m/s | | Helmet, beanie, hood, hard hat | - | never |

INFERRED: `v = sqrt(2 (m g + 3 N) / (1.2 x 0.7 x area))` with the drawn brim areas. 11 m/s is Beaufort 6, "umbrellas used with
difficulty" (OBSERVED https://en.wikipedia.org/wiki/Beaufort_scale), so the threshold is one players already know.
- Models need an inside: sweatband ring and dark lining, because they land upside down half the time.
- Drawn flight 1.5-3 s, spin about the vertical axis, then a roll on the brim. WORLD owns the wind value, ANIM the reaching hand.
**Test:** at a 12 m/s gust, fedoras and loose boonies leave and helmets stay; the hat's rest position is on a walkable surface within 12 m.

## 6. Hands and faces (row A1)

### SCULPT-10: hands that are drawn, not gapped (cost M)
**Definition:** four fingers and a thumb on one closed mesh of 900 triangles, fingers separated by normal breaks instead of air.
Wave 4 widened the air gaps to 15 mm so the outline would not swallow them (rig.rs:382-386), and juror J24 still called every hand a mitten.
A split-normal groove gives a line without needing any gap, because the crease test does not look at depth.
- Built by `slab` for the palm, `extrude` per finger in 3 segments, `bend` per joint, then `soften`. Size: 19.3 cm long and 8.8 wide
  (US Army male median, OBSERVED, link in SCULPT-5) x 1.10. Drop today's separate ink-line mesh.
- **Eight shapes:** pistol grip, support cup, handguard, pump, knife (hammer grip), fist (leash, rope), pinch (cigarette, syringe, bomb
  wire), open. All eight share one topology, so `blend` gives in-betweens baked at load (2 steps per change).
- In a grip only two things leave the outline: the index finger along the frame, and the thumb.
- Gloves = the same mesh, `shell` with 1.5 mm ease and a cuff ring.
**Test:** at 3.6 m on a 1920 px wide frame, a crop of each grip shows >= 3 finger lines and a separate index; vision names
"fingers" in 8 of 8; palm to grip distance unchanged (`gear_bot_fore_gap_max_cm` 0).

### SCULPT-11: faces that act (cost M)
**Definition:** one head mesh of 1,200 triangles, lofted from chin to crown, with brow, nose, cheek and jaw as planes.
Today it is five overlapping spheres with boxes laid on top, 3,732 triangles (rig.rs:265-339).
- Cheeks and forehead `borrow_normals` from an egg shape: one clean shadow edge down the face. Hard breaks only at brow ridge, nose
  side, eyelid, mouth and jaw.
- **Variety:** 3 skulls (one per body) x 3 noses x 3 brows x 2 jaws, picked by seed: 54 men with one topology.
- **Six expressions, swapped whole:** calm, wary (narrow eyes, D2), shouting, pain, stunned (E5), asleep (E6). A guard's state then
  shows on his face within 10 m, before any icon.
- A neck and trapezius, from SCULPT-4. This is the cheapest single gain on the whole figure.
**Test:** the first kill-strip panel shows a face, eyes and mouth named by vision in 10 of 10 kills; wary and calm told apart at 6 m.

## 7. New ideas

- **SCULPT-12, tailored clothes (M, A1 A2):** a garment is a `shell` of the body with its own ease: shirt 1 cm, field jacket 3, greatcoat
  6, parka 8. Cuffs, collar, vent and hem come from `extrude` and `inset`. 3 or 4 drawn folds at elbow, crotch and knee, placed by hand
  as split normals. It replaces the box vest that J21 criticised on M7 with a curved carrier, shoulder straps and 3 pouches.
- **SCULPT-13, the model sheet (S, A1 A2 E7):** a harness scene that prints front, side and back views, black silhouette, wireframe count
  and the joint-limit poses for any model. Every lane posts it before READY. It would have shown the torso step in wave 1.
- **SCULPT-14, guns with moving parts (M, E3 E6):** bolt, slide, cylinder, pump and launcher hinge as separate parts driven by the
  reload values MOTION6 already publishes. It closes the open item in CHAR5-HANDOFF.
- **SCULPT-15, dents (S, E2 F2):** `displace` baked in 3 stages for drums, lamps and helmets. A shot swaps the stage. No runtime deform.
- **SCULPT-16, the wave-6 prop list (M, E1 E2 E6 G2):** knife 250 triangles (era grips: 1950s stacked leather, 1980s hollow handle, 2010
  folder), dart pistol 600, syringe 60 with a red tuft, time bomb 700 with a readable clock face and 3 wires, drum 400 with rolling
  hoops, rope with a cut end, cigarette 24.

## 8. Cut or simplify

- **No general boolean cutter.** Slow to make robust, and `inset` plus `borrow_normals` cover what we need.
- **No runtime morph targets.** Bake `blend` at load and swap meshes, as the hands do now (rig.rs:1293-1298).
- **No dual-quaternion shader.** The helper bones already reach full thickness.
- **No fur, no separate skeleton per breed, no women's skeletons.** Tables only.
- **Leave GOLIATH alone.** 82 hard pieces are right for a machine. It gets `bevel` at the end if there is time.

## 9. What to rebuild first

### SCULPT-17: rebuild order
Ranked by screen time x visible defect / cost. INFERRED ranking, evidence beside each.

| # | Model | Why this place |
|---|---|---|
| 1 | Player and soldier body with joints (SCULPT-3, 4) | about half the frame height in every play frame; torso, knee, neck and boot seams |
| 2 | Three bodies and hit table (SCULPT-5, 6) | same meshes, so nearly free once 1 exists; fixes "same mesh" enemies |
| 3 | Hands (SCULPT-10) | named by J21 and J24; 40 % of today's triangles for the worst result |
| 4 | Head, neck, hats (SCULPT-9, 11) | kill-strip close-ups; "faceless" enemies in M4, M8, M9 |
| 5 | Dog and leash (SCULPT-7, 8) | nothing to replace, and the owner asked for it by name |
| 6 | Coat, field jacket, vest (SCULPT-12) | period reading; box vest on M7 |
| 7 | Knife, dart pistol, bomb, drums (SCULPT-16) | needed by E1, E2, E6; start as soon as SCULPT-1 is green |
| 8 | Rifles and SMGs, bevels and moving parts (SCULPT-14) | silhouettes already read right (J24 on the AK) |
| 9 | Boats and submarine hull | lofts, WORLD owns them; same library |
| 10 | GOLIATH | already suits its subject |

**Order of work:** SCULPT-1, 2 and 13 first, alone, until the tests are green. Then 3 + 4, then 5 + 6 in the same meshes. Hands, heads and dog
can run in parallel after that. The old rig stays behind `CO_RIG=old` until the new one passes, so other lanes keep a working game.

**Main risks**
1. Skinning meets three systems at once: the cel material swap (render.rs:530), night rim materials keyed on `Bot`, and ragdolls whose
   pose is in world space (rig.rs:1190-1221). First milestone = one skinned guard standing, walking and falling. Nothing else until it works.
2. Taller and shorter eyes move bot sight lines. Cover posts need a re-check on every level.
3. Gun fit is tuned to today's girths (`co_motion::fit::body_caps`). Re-run `tests/motion4.rs` and `motion5.rs` for all three bodies.
4. I have run no game and no GPU timing. Triangle counts and joint numbers are calculated; frame cost must be measured at the gate.

ROUND1 DONE
