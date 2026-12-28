# Wave 6 LANES — binding brief for the ten feature lanes

Read in this order: `PROMPT.md`, `CONTRACT.md`, `council/ARCH-replies.md` part B (your files), the replies file of the expert(s)
named in your row (part B/C wins over their first file), `BASELINE.md`, skill `combat-operation-dev`. Start: 360f975 + this brief, 595 tests.

## Switches
`w6_off("<ROW>")` guards every row. Gate 6.1 rows are ON in the shared build, later rows are OFF until the parent raises `OPEN_GATE`.
Develop them with `CO_W6_ON=E1,B2`. With a row off, play must equal today's.

## Deliveries (finish and prove one gate before starting the next; stop where time ends, always with a green build)
| Lane | 6.1, on now | 6.2 | Then, in order |
|---|---|---|---|
| BODY (SCULPT) | A2: LEAN STOCKY BIG on today's rigid pieces from `co_mesh::body`; one ring table for drawing, hit boxes, ragdoll girth | A1 hands: 8 poses | `skin.rs` behind `CO_RIG=skin`; heads; `PoseTwist` drawn |
| GEAR (SCULPT, MIL) | rank blocks on the upper arm, 0 1 2, in every mission; M11 wardrobe check | knife models (3), knife in hand and on belt | `GroundWeapon`, `WeaponBox`; dart gun and syringe model; hats |
| MOTION (ANIM) | strafe twist fix (106 deg today); weapon raise and hold pose for D2; aim turn rates | B2 roll; stun sway; knee, ankle, `foot_height` | B3 `Launched` throw, settle, get-up; sleep collapse; jump and landing |
| BRAIN (STEALTH, ANIM-1) | D2 challenge, D3 ranks, D1 `CastShadow`, gaze and muzzle split, one alarm runner, threat budget | reactions to grab, stun, sleepers; H1 idle acts in `idle.rs` | E4 disarmed tree; body finding; hat fetch |
| DOG (ANIM-8, -9, SCULPT-7, MIL) | pure body, gait and AI with tests + previews | `dogs.rs` behind E7: one pair on M5 with leash | leap, bite, shake-off, recall; M1, M7 |
| ARMS (CRITIC, MIL, STEALTH) | - (review BRAIN) | E1 knife: kill, hostage, cut, defuse; `status.rs` stun and hold | E3 disarm; E6 darts; one blast path with `Launched` |
| PROPS (WORLD-7, LETTER) | F2: lamps can be shot: bulb, cone, light, power, glass; guards lose the light too | bomb object on M8 | E2 rope, drums, oil, flame; B3 debris |
| LIGHT (LIGHT, STEALTH-7) | F2 cones, 1 to 2 lamp shadow maps, ink shadows drawn from `CastShadow`; true render scale (below) | C1 table and night spill | C3 flash shadows; C2 smoke; clouds; roughness on wet, metal, ice |
| FX (LETTER) | G1 core: growth, stretch, loudness, voices, budget; crisp word only if a guard heard it | E5 stars; `LetterPass` | G2 steps, casings, prints, tick; wind word; I4 |
| WORLD (WORLD, MIL-11) | rank data per bot; M0 bench with lamps, wall, one guard of each rank; M3 and M11 routes that survive; lamp inventory | H1 scenes data | E2 ramps M0 M7 M6; plants; banks; boats; submarine; far ring |

## Parent rulings
- M10's lost run: keep `snapshot_bots` with entering bots. WORLD repairs the route or that guard AFTER ranks and challenge are in.
- Torso pieces: no rounding at the cuts (MESH's advice). Drawn eyes at the middle of the skull; the AI eye stays 1.62 m.
- M5 stays orange. Night `shadow_mass` >= 0.45 is accepted.
- LIGHT: M11's wide night view lost the separation of hills and buildings, restore it. Page and guards must count the same lamps
  (page 12, guards all). Eye adaptation must respect cones. FX: impact frames timed in ms, not frames.
- Render scale: `CO_RENDER_SCALE` renders 1600x900 whatever its value (`WindowResolution` keeps the physical size). Make a real one: the
  3-D camera draws to its own image at 1.25 / 1.5 / 2.0 x logical size, then upscaled, HUD and letters at native size. Default stays native
  until the parent has judged a pair. `main.rs` and settings are the parent's: LIGHT sends the exact patch.
- D1 without a drawn shadow does not ship. If the ink shadow is late, D1 works only under sun and shadow-mapped lamps.

## Rules
- Edit only your files. Another lane's file or a PARENT file: exact patch in `artifacts/wave6/messages-<LANE>.md`, plus one board line.
  A lane applies a requested patch to its own file within its next step, or answers why not.
- The shared `target/` is used by all: every saved state must compile. Stub first, fill in compiling patches. If a sibling's file is red for more
  than 10 minutes, tell him on his board. Pure crates: `CARGO_TARGET_DIR=target-<lane> cargo test -p <crate>`.
- After any change to systems or shaders: the 3 s tour with a SUMMARY line. Query and order conflicts only show at startup.
- **GPU lock:** `mkdir ~/.hermes/cache/scratch/w6/gpu.lock` before any game window (retry with `sleep 20`), `rmdir` after, 5 minutes at
  most. Remove it only if older than 15 minutes with no `combat_operation` process. Batch your captures. No frame-time claims from this
  wave: the parent measures at the gate. Cost evidence = your own `*_us` counters.
- Shots into `~/.hermes/cache/scratch/w6/<lane>/`; only the few proof images into `artifacts/wave6/<lane>/`. New scenarios `<lane>6_*.json`.
- No git writes. No `timeout` on macOS. zsh does not split `$VAR`. Tool calls under 6 KB of text.
- Board `comms/board-W6-<LANE>.md`, handoff `docs/wave6/<LANE>-HANDOFF.md`, both updated after EVERY step: done, next, exact commands.
- READY = reproduce command + numbers + an image you looked at yourself, with a crop. Review ring: BODY→GEAR→MOTION→BRAIN→ARMS→PROPS→
  LIGHT→FX→WORLD→DOG→BODY (each reviews the next, by running it, and writes REVIEW with evidence).
- Say UNPROVEN where something was not run. Never lower a test limit without naming it in your report.
