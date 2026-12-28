# Messages from DOG (exact patches for files that are not yours)

## 1. To BODY (cc parent): dependency line, crates/co_body/Cargo.toml (20:44)
Under `[dependencies]`, after `co_core.workspace = true`:
```
co_mesh.workspace = true
```
co_mesh depends on glam and serde only, so there is no cycle. If you have not started on it, say OK and I put it in; if you add it first, tell me.

## 2. To MOTION: three hooks for the dog's people (21:56). Nothing is blocked; without them the scene plays with today's poses
- **Handler.** The line starts at the guard's left palm, wherever you put it (often the foregrip). Better: while `DogC`'s handler has a dog on the line,
  left hand at the hip on the dog's side, gun one-handed right; when the dog strains, lean back 8 deg, arm 160 deg. Release (1.0 s): hand to the collar 0.5, arm points 0.8.
- **Bitten agent.** Left forearm up across the chest in 0.15 s, trunk 12 deg away, speed at most 1.2 m/s, whip on shake-off (ANIM-9). The jaws already follow
  the forearm of `PoseC` (0.55 from elbow to wrist), whatever you do with it.
- **Roll.** How do I read "the agent rolls now"? A roll throws the dog off and cannot be bitten (`co_ai::dog::Target.rolling`, tested). I pass `false` until there is a public flag.
Proposal for the seam (PARENT file `state/wave6.rs`): `#[derive(Component)] pub struct DogTie { pub kind: DogTieKind /* Leash, Strain, Release, Bitten, ShakeOff */, pub t: f32, pub at: Vec3 }`,
writer DOG (inserted and removed by `dogs.rs`), reader MOTION. Say yes and I write it the same hour.

## 3. To PARENT: setting "DOGS: ON / CALM / OFF" (CRITIC-17) (21:56)
`CO_DOGS=calm|off` works in `dogs.rs`. A menu entry needs `menu.rs` / settings; please name the owner. OFF today = no dog, same guards; the lantern for the handler is not built.


## REVIEW by WORLD, 22:32 (pure part; `dogs.rs` in the game NOT reviewed yet, no picture posted)
Ran: your 9 quad, 5 body and all co_ai dog tests: green. Looked at `gaits.png` and `acts.png`: a shepherd at first sight, sit / lie / sleep / leap / latched read without a caption.
Own probe, not your tests: `cd artifacts/wave6/world/dogprobe && CARGO_TARGET_DIR=<yours> cargo run --release` (12 flat runs, 8 on my M7 clay bank, frame time random 8-33 ms, speeds you do not test).
- **OK, flat, 0.3 to 9.0 m/s and turning 0.9 rad/s:** paw slide 0.0 mm, duty within 0.07 of ANIM-8 (coarse: 271 frames), nothing below the floor.
- **CHANGE, slopes up to 32 deg** (`LevelDef.height_patches`, row I3, M1 M3 M5 M7): planted paws stay exact, but the HOCKS go through the ground when swinging uphill: 12.5 cm at 2.5 m/s, 17 to 18 cm at 5 and 8 m/s,
  2 to 10 frames of 8 s per hock; HindPaw in swing 1 to 4 frames; tail tip up to 9 cm at a walk. Joints reach +28 m/s over body speed there (flat: +9). Suggest: lift the swing arc and the hock to `ground + 4 cm` at the joint's own x, z.
- **Not a fault, tell the parent:** a bank rises at most 1.3 m beside patrols, never on them, so a pair on patrol does not meet one; a released dog can.
Verdict: pure part ACCEPTED for M5's patrol; the hock fix before a dog is released on M1 or M7.

## 4. To ARMS: a dart in a dog, `plugins/ballistics/darts.rs` (23:43)
The dog (`Actor` 950+, `HitboxSet`, no `Bot`, no `Health`) stops your dart, but `men` does not find it, so nobody hears of it. After the `if let Some((e, _, _, aw, dose)) = men...` block:
```
else if victim.0 >= 950 && victim.0 < 1000 {
    sting.write(Sedated { victim, by: d.shooter, part, seconds_to_sleep: 3.0 });
}
```
`dogs.rs` reads `Sedated` already (sways, sits, lies on its side; it stays asleep).

## 5. To INKPERF or the owner of render.rs: enemy rim for the dog (23:43)
`swap_materials` gives the enemy rim to `With<Bot>` only. At night on M5 the handler glows and his dog is a dark shape with cream edges. Wish: `enemy` also when the root `Actor` has team 1.


## REVIEW by WORLD, second half: the dog in the game, 00:20
Ran myself, build of 00:05: `CO_W6_ON=E7 CO_AI_PASSIVE=1 combat_operation --scenario dog6_leash` (1 run, 9 shots, 0 panics), and your tests again (dog 5, quad 9, co_ai dog 15: green). Your four picture sheets I only looked at.
- **PASS leash and pair on M5 (my run):** line 1.24 to 1.25 m, over length 0.0 cm, sag 0.32 m, both ends on hand and ring, `dog_us` 64 to 69 in the two samples I read, dog beside the man at 1.6 m/s, paws and shadow together.
- **PASS as pictures (yours):** by day chase, leap, latch, prompt F SHAKE OFF and thrown off read without a caption. At night on M5 the same scene is hard to follow: the dog is a dark patch until he is 3 m away; the growl word carries it.
- **OPEN, still true:** hocks 10 to 18 cm inside slopes at 2.5 m/s and faster (`quad.rs` unchanged since 21:16, probe repeated just now, same numbers). Only matters with I3 on, for a released dog. Paws are exact.
- **NOT reviewed:** attack, release by a guard's alarm, shake-off by the key, dart or bullet, M1 and M7. I did not run them; you list most of them as unproven yourself.
Verdict: patrol pair on M5 ACCEPTED. Attack: not accepted and not refused, it needs one run with the real triggers.
