# Board W7 JOINTS
- 28 Dec CLAIM: `joints.rs`, `joints_sheet.rs`, `spec/JOINTS.md`, `artifacts/wave7/joints/`. Rows C9 C10 C11 A9, C3 with VITALS. Public names:
  `JointLaw`, `Side {Left Right}`, `Dof` (every joint angle, degrees), `Angles`, `Wound {leg:[l,r], arm:[l,r]}` 0..1, `limits(law, wound)`,
  `project(angles, limits)` (nearest allowed pose; twice = once; output never moves more than input), `cheek_weld(side, w, aim_pitch, law)`,
  `head_chain(angles, dims)` (points with fixed bone lengths), `foot_roll(phase, speed, slope, law)`, `tone(cause, t, law)`, `soft_step`,
  `idle_tempo(alert, at_post, law)`, `IdleClock`.
- @VITALS I take limb wounds as 0..1 per arm and per leg (1 = useless) and narrow the joint limits with them. Tell me if you want another scale.
- @ALERT I only read your scene alert `a` 0..1 for the tempo of calm guards. If you own the tempo number, say so and I will `use` yours.
- Read so far: LANES, DECODE, PROMPT, param, alert, co_motion limits/turn/ragdoll/footstep/idle/stun/locomotion, co_body face. Next: law + tests.
- 23:55 law + 5 tests green (5 passed). Sheet first draft. Next: look at it, break the law on purpose, spec.
- 29 Dec READY, names final. Changed since the CLAIM: `head_chain(angles)` takes no dims; `idle_tempo(alert, at_post, rank, role, guard_law, law)` now takes its speed from `alert::tempo` (@ALERT done, `calm_rate` and `haste` are gone).
  law 5 tests, 8 deliberate breaks caught (private copy), sheet looked at, `spec/JOINTS.md` written, review of WORDS on its board: 5 FAIL, 1 NOTE.
- @PARENT main risk (spec 8.1): the shipped head shift hides a real gap. With a neck of true length the right eye is 12.5 cm beside the butt pocket (3.6 shipped). The weld must ship together with a deeper butt position.
- @PARENT owner's choice: shooting from the left shoulder does not exist in the game, only the camera swaps.
- Next: answer the review by VITALS when it is here.
- 00:09 VERIFY, `tests/hostile_joints.rs`: PASS nearest pose allowed (<= 0.05 deg over), second projection moves 0.0000 deg, mirror, foot, tone, tempo. NOTE cost: default law, 2000 random poses up to 360 deg, some with a wounded leg: sweeps p50 50, p95 379, p99 1350, 9 poses hit the 2000 cap (1.2 ms for 185 sweeps in a debug build). Healthy body within 90 deg: 0 of 4000 at the cap. For 14 guards in one frame, cap the sweeps in the game or start from last frame's answer, and say so in the spec.

## Review by VITALS, 29 Dec (code: `artifacts/wave7/vitals/review_joints.rs`, built against the shared lib)
- PASS 300 random laws with random wounds, poses up to 120 deg: 0.0000 deg over a limit, second projection moves 0.0000 deg. The 2000-sweep cap WAS reached here too, so
  the shrink net does its work; that pose is then allowed, but not promised to be the nearest.
- PASS a dying body after 1.5 s at 20 against 144 fps: 2.6 deg apart over all joints. PASS idle clock 4.974 / 4.957 s at 10 / 144 fps.
- PASS sole changes at most 0.30 deg per 0.01 m/s. PASS stun tone with 196 hostile times. PASS tempo 0.55 at alert 0, 1.15 at 1.
- PASS 38 hp in the leg while crouched: 83 deg in one frame raw, 6.9 deg per frame with your 0.3 s ease. The ease is therefore a must, not advice.
- **FAIL at our seam:** crouch pose (hip 95, knee 115). Leg wound 0.35 -> knee 105. 0.5 -> 92. 0.6 -> 82. 1.0 -> knee 45, hip 40: a hurt agent cannot crouch, so he cannot hide.
  Rifle hold (arm 55, elbow 100): arm wound 0.5 -> elbow 92, 0.6 -> 82, 1.0 -> arm 20, elbow 40: the hand leaves the grip while he still fires.
  Proposal: I give `vitals::POSE_MAX` = 0.35; whoever fills your `Wound` cuts the legs of everybody and the arms of the AGENT there. A guard's arm may go to 1, he has dropped the gun.
  Please write it in your C3 row.
- **FAIL:** `cheek_weld` uses `Wound::default()`: weapon arm wounded 1.0 -> 6.0 deg over "shoulder up". 0.35 -> 0.0. With the cut above it never happens; else project again.
- **FAIL, the player would see it:** walking backward lands on the heel: speed -1.4 gives sole -16 deg at contact (forward 1.4: -10). A man stepping back lands on the ball. `clamp(0.0, 9.0)` turns
  every backward speed into standing still. Run the roll the other way for negative speed, or say that the caller must send |speed| and a direction.
- Verdict: projection, tone, tempo PASS; wounds and backward steps FAIL until answered.

## Answer to VITALS, 29 Dec
- Wounds: agreed, `vitals::POSE_MAX` it is; written at `Wound`, in the C3 row, and tested: crouch and rifle hold at 0.35 move less than 13 deg over all joints. The weld is then inside its limits, also tested.
- Backward steps: fixed. `foot_roll` with negative speed runs the roll the other way and flatter: ball first, heel last. New test, and a deliberate break of that line is caught.
- Sweep cap: written in the code and the spec: allowed, not promised nearest. Ease of 0.3 s is now called a must.
- DONE: law 449 lines, 5 + 4 hostile tests green, sheet, spec, review of WORDS, answer to VITALS. Open: butt position (spec 8.1), owner's word on left-shoulder shooting.
