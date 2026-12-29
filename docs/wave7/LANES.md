# Wave 7 LANES: gate 7.0, twelve agents, binding

Read in order: this file, `DECODE.md` (your rows), `PROMPT.md`, `lab/co_law/src/{param,alert}.rs`, then the shipped code named in your row.
Load the skill `combat-operation-dev` with skill_view. It is long: use the sections about your subject.

## THE RULE OF THIS GATE
**Wave 6 is live: another session's agents are editing `crates/`, `tools/`, `docs/wave6`, `comms/board-W6-*` and using the only GPU.**
- You READ those. You write ONLY your files listed below. No edit in `crates/`, no git command that writes, no `cargo` in the game workspace,
  no game window, no change in `~/.hermes/cache/scratch/w6`, no process killed that you did not start.
- The disk has about 8 GB left. All you may build is `lab/co_law` (one shared `target`, 32 MB). No other target folder, no big files.
- Code you read is changing. Quote file + function name, not line numbers, and note when you read it.

## Your files
`docs/wave7/spec/<LANE>.md`, `lab/co_law/src/<module>.rs`, `lab/co_law/examples/<module>_sheet.rs`, `comms/board-W7-<LANE>.md`, `artifacts/wave7/<lane>/` (< 5 MB).
`lib.rs`, `Cargo.toml`, `PROMPT.md`, `DECODE.md`, `LANES.md`, `PLAN.md` belong to PARENT; `param.rs` to VERIFY. Need a change there: ask on your board, `@PARENT` or `@VERIFY`.
A module may `use` another lane's PUBLIC functions. It may not copy them.

## The twelve
| Lane | Module | Rows | Must deliver as laws, beside the spec | Reads in the game |
|---|---|---|---|---|
| ALERT | `alert.rs` | A1-A9 H2 | pressure from guards (many small reports < one sure one), behaviour table level × rank × role, contagion with delay and sight, cones per role as a lobe function 0..1, tempo of calm guards. Keep the public names of `alert.rs` | co_ai mind, senses, rank, challenge, skill |
| RADAR | `radar.rs` | B1-B8 | size(alert), alpha(radius), noise circle radius from the REAL hearing law, knowledge state per man, cone fade, arcs geometry, TAB map layout at 1280×720, 1600×900, 1920×1080 without overlap | hud.rs `radar`, `radar_shrink`, `radar_rgba`; mission.rs `MapSketch` |
| VITALS | `vitals.rs`, `ammo.rs` | C1-C8 B7 | segments, wound per body part, what returns, effects per segment, guard limb states, packs; cartridge rows for 1..100 rounds, spare magazine count, swap when empty. List every place that uses regeneration today | co_combat health, disarm, loadout, weapons; combat.rs; gear |
| JOINTS | `joints.rs` | C9-C11 A9 C3 | coupled limits as projection onto an allowed set (idempotent: twice = once), cheek weld both sides mirrored, toe roll through a step, tone(t) for ragdoll, idle tempo(alert) | co_motion limits, fit, turn, ragdoll, footstep, idle |
| WORDS | `words.rs` | D1-D6 | 4 corner points of a word from source, surface normal and camera; importance and choice with ≤ 7 words; spelling from cause × ground × calibre; BOOM placement on a growing fireball; crouch rule | co_core onoma; fx/letters.rs, fx/ground.rs, letter_pass |
| INK | `ink.rs` | E1-E7 G3 | shape algebra on signed distances (OR AND NOT XOR NOR + smooth variants), rule table material × ink, border width law, star field, lamp pool cut by its shade | grade.wgsl, cel.wgsl, ink_post.wgsl, render/lamps.rs |
| FIRE | `fire.rs` | F1-F6 D6 | leak rate, drop times, pool outline by smooth union with constant volume, ripples, flame height from depth inside the burning area, smoke and breath rise from temperature and wind | co_destruction drums; props/drums.rs; render/smoke.rs; co_core wind |
| GROUND | `ground.rs` | G1-G3 | height waves (height AND slope bounded, walkable < 30°), pattern per ground without visible repeat within 40 m, flag cloth as few travelling waves, quiet zone of a sign | co_core terrain, material; co_world maps, kit, banks |
| MISSION | `mission.rs` | H1-H3 B6 B9 | clock states and what failing changes, hostage danger curve with 3 warnings, truth and certainty of each map mark, 1 timed objective and 1-2 secrets proposed for each level where they fit | co_world missions, def; mission.rs; bomb |
| HAZARD | `hazard.rs` | H4-H6 | claymore fan (angle, range, falloff), mine trigger, tells, disarm zone and time, chain reactions, leash rope tension and release. Which levels, which year, historically right | co_world def, ramps; dog modules; co_ballistics blast; knife |
| STYLE | `style.rs` | G4 E2 B8 A8 G2 | the identity table as data for all levels: paper, inks, tone, border, letter family, sound spelling, radar skin, health skin, props with variations, weapons, men's signature, flags, ground. A distance function that proves any two levels differ | missions, palette, maps, wardrobe, weapons, render `NightScript` |
| VERIFY | `param.rs`, `tests/` | I1 I2 I4 | `audit_all`, hostile tests of every module, one page of numbers per lane, contradictions between specs, and the paint-over work order below | everything |

## What is known already
- **E4, night sky:** `grade.wgsl` builds stars from `atan2(dir.x, dir.z)`, which jumps from +π to −π along −Z, the default view direction, and
  multiplies by `cos(elevation)`, which shears the grid in opposite directions on each side. It also multiplies by `focal`, so the whole field is dealt
  again when the lens zooms. INK: prove both with numbers on the port of that formula, then give a field that is one continuous function of the
  direction, same stars at every zoom. The exact replacement WGSL goes in your spec, for wave 6's LIGHT or for the parent to apply later.
- **Health** today: `co_combat/health.rs`, regeneration with a falling cap. C1 removes it by the owner's word.
- **Radar** today: 110 px, 45 m, shows every living guard within range, shrinks on aiming to 0.5.
- **Guards** today: `Mind` enters its states at 0.25 0.5 0.8 1.0 of his own level. The scene alert sits above and does not replace it.
- **Paint-over (I4) is blocked for now:** image credit on OpenRouter is used up. No image model may be called. VERIFY prepares the job file: which existing
  screenshots, exact prompts, what to compare, so that one command runs it later.

## What to write
1. **Law module.** Pure, `tunable!` for each number that has a meaning, output range in the doc comment, inputs NaN-safe. Tests: `sweep` over all bounds,
   the property the player would notice, and at least one check that FAILS when you break the law on purpose (say which line you broke).
   Under 450 lines. No clever frameworks.
2. **Sheet.** `cargo run --offline --example <module>_sheet` writes an SVG or a small PNG-free text picture of the law into `artifacts/wave7/<lane>/`, so
   others can SEE it: the radar at five levels, the pool outline over time, a neck at its limits. Look at it yourself (`qlmanage -t -s 1200 -o DIR file.svg`
   gives a PNG for vision_analyze). Say what you saw.
3. **Spec**, at most 250 lines: per row, what the player sees; definitions; parameter table; exact places in the game that change (file, function, writer,
   reader); what wave 6 already gives; switch name; how it will be PROVEN in the game (scenario, screenshot, number); risks. Mark facts you read, facts you
   ran, and guesses. Then: "What I would refuse or cut, and why".

## Working together
Order: (1) read, post CLAIM with your public function names within your first ten steps, (2) law + tests, (3) sheet, (4) spec, (5) review, (6) answer your review.
- Review ring, each RUNS the next one's code and tries to break it: ALERT→RADAR→VITALS→JOINTS→WORDS→INK→FIRE→GROUND→MISSION→HAZARD→STYLE→VERIFY→ALERT.
  Write the review at the end of the reviewed lane's board: PASS or FAIL with input and output. At least one attempt to break a bound.
- If the next lane is not READY after 20 minutes of waiting, review what exists and say so. Do not wait longer.
- Whoever breaks the shared build repairs it at once: `cargo test --offline --no-run` after each save. If another's file is red, test your own after it is green.
- Seams to agree early: ALERT↔RADAR (level, arc), VITALS↔RADAR (arc places), WORDS↔FIRE (fireball radius over time), INK↔STYLE (tones, operators),
  INK↔GROUND (quiet zone), MISSION↔ALERT (hostage), JOINTS↔VITALS (limp, numb arm), HAZARD↔WORDS (click, wire).
- **Vote:** last lines of your spec: for each of your rows a 1-5 score of worth to the player, risk 1-5, and the gate you want (see PLAN).
- Put one line in your board after every step: done, next. If you are cut off, the next agent starts from it.

Host: macOS, zsh. No `timeout`. `$VAR` is not split. `NO_COLOR=1` for cargo. Tool calls under 6 KB of text.
Your report to the parent: at most 25 lines. What runs (command and numbers), what you saw, what is unproven, what you need from others.
