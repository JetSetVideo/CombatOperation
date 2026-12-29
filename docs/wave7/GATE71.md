# Gate 7.1, "The page": brief, opens when wave 6 is committed and its session is quiet

Goal: the player reads health, alert, noise and what he knows about the guards from ONE circle. Packs are the only full healing.
Read: `DECISIONS.md` (wins), your spec, `docs/wave6/CONTRACT.md`. Each row has its switch in `CO_W7_OFF`; off = wave 6 exactly.

## AMENDED 29 Dec 17:15, wins over everything below
- **No game windows.** The owner: "write the code and finish the work. Stop playing the game." No scenario, mission run, capture or `tools/co smoke|look|play`, no way round the refusal.
  Proof = pure tests, `World` + `Schedule` tests of the real systems, and for EVERY new or changed system a test that initialises it (`IntoSystem::into_system(s).initialize(..)`)
  plus one that builds the real plugin schedule if it can be done without a window: query conflicts and set cycles otherwise appear only at start-up. Say what nobody has looked at.
- Base is 8805deb (wave 6 and wave 8, 1138 tests). Line numbers in all specs are old: search by name. `tools/co t all`, `tools/co t <crate> <name>`, `tools/co b`.
- E4 is DONE in `grade.wgsl` (`star_field`). Do not touch it.
- REQUEST-2 and D32 to D37 hold: calm guards are never slower than wave 6; a light wound returns by itself after 6 s at 1 hp/s, at most 40 %; one press of TAB opens the map, the next closes it.
- Light moon: DISC7 writes `RadarRing(Some(ring))` every frame after easing, keeps 180 to 240 deg outside the ring free, draws no own dots. Read `docs/wave8/spec/FOR-DISC7.md`, sections 1, 3, 5, 6.
  The ring reaches the headshot strip from 1080 rows upward: `hud.rs::strip_layout_for` and `co_ai/view.rs::HUD_BOXES` follow the new width (DISC7).
- Radar sight = `co_ai::view`, the same answer as camera and guards. Never a second ray law.
- Wave 8 carries ports of wave 7 laws (`co_core/gauge.rs::Ring` test port, `co_core/brush.rs` operators). Tie them to `co_law` by a test in co_game, do not make co_core depend on co_law.
- Acceptance 1 to 6 below are proven in system tests with fixed positions and times. Acceptance 3 (five screenshots read by a stranger) and 7 (frame time) stay OPEN until the owner allows a window.

## Step 1, CORE7 alone (others wait)
1. `E4` first: apply `spec/INK.md` section 1 to `grade.wgsl` if LIGHT has not. A/B/A time on M1 at night. A close-up looking north at 25 deg, 52 and 37 deg lens.
2. `lab/co_law` moves to `crates/co_law`. Twin types go (`Rank`, `Role` from co_core / co_ai); ported hearing functions go, the originals are called.
3. Resources with one writer each: `SceneAlertR {alert, latch}` (bots), `MemoryR` (hud/know), `BodyC` (combat), `Sheet {open, marks}` (mission).
4. `Action::Map` on TAB, `ShoulderSwap` on middle mouse and B, `SETTINGS_VERSION` step, help and codex texts.
5. `hud.rs` is 3600 lines: radar, detection marks, health card and weapon card move to `hud/{disc,know,cards}.rs` WITHOUT change of behaviour, proven by equal screenshots.
6. `w7_off()`, `CONTRACT.md`, stubs. Tests, tour, commit.

## Step 2, lanes in parallel (nobody shares a file; full table and seams: `CONTRACT.md`)
| Lane | Files | Rows |
|---|---|---|
| ALERT7 | `plugins/bots/alert.rs`, `crates/co_law/src/alert.rs` | A1-A4: reports, pressure, latch. No change of guard behaviour yet |
| DISC7 | `plugins/hud/disc.rs`, `plugins/hud.rs`, `crates/co_law/src/radar.rs` | B1 B2 B5 B7 B8: paper, arcs, circles, shrink. ALERT and NOISE bars and the health card go |
| KNOW7 | `plugins/hud/know.rs`, `co_net/server.rs::visible` | B3 B4, `detection_marks` leak |
| VITALS7 | `co_combat/health.rs`, `plugins/combat.rs`, `plugins/packs.rs` | C1 C2 C3, D6 |
| CARDS7 | `plugins/hud/cards.rs`, `plugins/props.rs` (`AmmoPicked`), `plugins/combat/ammo7.rs` | C6, ammunition pick-up works |
| SHEET7 | `plugins/mission.rs`, `plugins/hud/sheet.rs` | B6; B9 on M6 only |
| PLACES7 | `co_world/maps`, `missions.rs`, `palette.rs` | 29 packs, M4 crates, every place checked on the walk grid; paper and print per level (D20) |
| WORDS7 | `co_ai/senses.rs`, `co_motion/footstep.rs`, `fx/ground.rs` | D5: no word for crouched steps, loudness factor 0.8 to 0.70 in both crates |
| VERIFY7 | `tools/qa`, scenarios | the proofs below, on its own build |

## Passes when
1. Sprint toward a passive guard: first heard at 22.6 m +- 1 m, where the circle ends.
2. `radar.drawn_unseen` = 0 in all mission runs, ? and ! included.
3. Five screenshots: a reader who was told nothing gives health, alert colour and noise right, five of five. Day, night, snow.
4. Full red to calm in 43 s +- 2 s in the game with nobody reporting.
5. After a gut shot and 60 s of rest: hp unchanged. After a light arm hit: back up to the segment, not past it. After a pack: 100.
6. All 11 missions still end as in the wave 6 baseline with the switches off, and the differences with them on are listed.
7. Frame time within the wave 6 limit, measured with no other game window open.
