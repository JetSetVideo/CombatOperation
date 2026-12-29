# Wave 7 CONTRACT (gate 7.1), code in `co_game/src/state/wave7.rs`

GATE71 (AMENDED block), DECISIONS and this file win over the specs. Line numbers in the specs are old: search by name.

## 1. Shared types: one writer each
| Type | File | Writer | Readers | Default means |
|---|---|---|---|---|
| `SceneAlertR {alert, latch}` | state/wave7.rs | ALERT7, `bots/alert.rs::scene_alert` | DISC7 SHEET7 | calm, nothing measured |
| `MemoryR {live, men}` | state/wave7.rs | KNOW7, `hud/know.rs::remember` | DISC7 KNOW7 SHEET7 VERIFY7 | `live = false`: nobody measures, draw the men as before |
| `BodyC(vitals::Body)` component | state/wave7.rs | VITALS7, `combat.rs`; `packs.rs` through `take_pack` | DISC7 | component missing: read `Health` |
| `Sheet.open` | state/wave7.rs | SHEET7, `hud/sheet.rs::turn_page` | CARDS7 DISC7 | shut |
| `Sheet.marks` | state/wave7.rs | SHEET7, `mission.rs` | DISC7 (`obj_marks`), SHEET7 | no mark for an id: draw its true place |
| `MedPack {id, used}` component | state/wave7.rs | VITALS7, `packs.rs` | SHEET7 | - |
| `Wounded` event | state/wave7.rs | VITALS7, `combat.rs` | DISC7 | - |
| `PackUse` event | state/wave7.rs | VITALS7, `packs.rs` | SHEET7 DISC7 | - |
| `AmmoTaken` event | state/wave7.rs | CARDS7, `props.rs` | CARDS7, `combat/ammo7.rs` | - |
| `RadarRing(Option<Ring>)` | state/wave8.rs | DISC7, `hud/disc.rs` | `gauges.rs` KNOW7 SHEET7 | None: the moon hangs on `Ring::wave6` |
| `LoadoutView.mag_size`, `.cartridge` | state.rs | `combat.rs::weapons` (DONE) | CARDS7 | 0 / "": not filled yet |
| `PlayerIntent.map_pressed` | state.rs | `input.rs`, harness key `map` (DONE) | SHEET7 | not pressed |
| `packs7::packs(mission) -> &[PackSpot]` | co_world/maps | PLACES7 | VITALS7 | empty: no packs placed |
| `identity_of(&LevelInfo)` | state/wave7.rs | `co_law::style` | DISC7 PLACES7 | None: row G4 off, use `Palette` |
| `w7_off(row)`, `w7_alert_hold()` | state/wave7.rs | `CO_W7_OFF`, `CO_W7_ALERT` | every system of a row | row on, no hold |

## 2. Files per lane (nobody shares one)
`P/` = `crates/co_game/src/plugins/`.
| Lane | Files | Rows |
|---|---|---|
| ALERT7 | `P/bots/alert.rs`, `P/bots.rs` (only what `alert.rs` cannot reach), `co_law/alert.rs` | A1-A4 |
| DISC7 | `P/hud/disc.rs`, `P/hud.rs`, `P/gauges.rs`, `co_ai/view.rs`, `co_law/radar.rs` | B1 B2 B5 B7 B8 |
| KNOW7 | `P/hud/know.rs`, `co_net/server.rs` | B3 B4 |
| VITALS7 | `P/packs.rs`, `P/combat.rs`, `harness.rs` (`god_refill`), `co_combat/health.rs`, `co_law/vitals.rs` | C1 C2 C3 |
| CARDS7 | `P/hud/cards.rs`, `P/props.rs`, `P/combat/ammo7.rs`, `co_combat/loadout.rs`, `co_law/ammo.rs` | C6 C8 (pick-up) |
| SHEET7 | `P/hud/sheet.rs`, `P/mission.rs`, `co_law/mission.rs` | B6, B9 on M6 |
| PLACES7 | `co_world/maps/*` with `packs7.rs`, `missions.rs`, `def.rs`, `co_law/style.rs` | packs, M4 crates, G4 data |
| WORDS7 | `co_ai/senses.rs`, `co_motion/footstep.rs`, `P/fx/ground.rs`, `co_law/words.rs` | GATE71 row WORDS7 |
| VERIFY7 | `tools/qa`, scenarios (written, NOT run) | acceptance |
| nobody (ask PARENT) | `state.rs`, `state/*`, `main.rs`, `testing.rs`, `ties7.rs`, `P/mod.rs`, `P/hud/golden*`, every `Cargo.toml` | - |

`Cargo.toml` is ready: co_game, co_combat and co_world may use `co_law`; co_net may use `co_ai`. co_core and co_ai must never use `co_law`.

## 3. Seams, settled
1. **Order in `CoSet::Hud`:** `hud_events`, then `remember` and `turn_page` (no order between them), then `radar`, then `detection_marks`.
   `scene_alert` runs after `brain` in `CoSet::Ai`. Register more systems in the `build` of your own file, never in `hud.rs`, `bots.rs`, `mod.rs`.
2. **Disc geometry:** whoever needs the circle reads `RadarRing`, never constants of `disc.rs`. Write it every frame, after easing.
3. **Health card (B7):** it lies in `cards.rs`, so CARDS7 hides it and the NOISE and ALERT bars when B7 is on, and DISC7 draws the arcs. B7 ships only when both are in.
   `damage_fx` in `hud.rs` still moves `u.cards.hp_hit`: DISC7 closes that under B7. DISC7 falls back to `Health` where `BodyC` is missing.
4. **Noise circles (B1):** the `Noise` arm of `hud_events` in `hud.rs` is DISC7's.
5. **Men on the disc (B3):** `MemoryR.live == false` = today's loop over the bots. DISC7 and KNOW7 both start from there, so either can land first.
6. **Objective places:** `Sheet::of(id)` then `mark.shown(..)`. Three places draw the true position today: `obj_marks` (DISC7), `objective_markers` and
   `MapSketch` (both `mission.rs`, SHEET7). `MapSketch` is private to `mission.rs`: draw the floor plan there; `sheet.rs` keeps open, shut and the page.
7. **D5 is one switch:** C1 and C2 close together: test `w7_off("C1") || w7_off("C2")` for both, and keep regeneration on a level whose `packs()` is empty.
8. **`Health.hp` stays the truth for everyone else.** VITALS7 writes `Health.hp = body.hp` in the same system. `Body::default()` has 100 hp: set `max` and `hp` from `Health` when inserting.
9. **Pack tag:** push a `Candidate` with `Hand::Take`, `Target::Entity` in `ContextSet::Submit` (model: `context.rs::submit_documents`), read `ContextAction`.
10. **`AmmoTaken` arrives one frame later** (props move in `Destruction`, after `Combat`). That is intended.
11. **WORDS7's loudness 0.8 -> 0.70** changes what `reach` returns; `co_law/tests/twins.rs` checks the circle against `co_ai::hear` and must stay green.
    The factor stands in co_ai AND in co_motion: change both in one step.

## 4. Rules that bite
1. **Row off = wave 8.** `hud/golden.rs` runs the HUD 130 frames with every row closed and compares place, size, turn, text, colour and picture with values recorded
   BEFORE the split. A new widget is spawned only while its row is on. Never record again to get green: ask PARENT.
2. Each golden part belongs to a lane (disc, know, cards, rest), but roots are numbered over ALL of them: a stray root turns every part red.
3. `EventReader<T>` and `EventWriter<T>` of one type in one system panic at start-up. So do two queries that both write a component without `Without<..>`.
4. Files under `plugins/` never import each other (children of one plugin may use their parent). Talk through section 1.
5. Colour, size steps and orders read `latch.level`, never `Level::of(a)`.
6. Radar sight is `co_ai::view::bot_on_screen`. No second ray law.
7. Law files stay under 450 lines without tests (D19); `mission.rs` has 490 today.
8. A new action adds a row to the controls page, which has no scroll bar: `the_controls_page_fits_the_screen`.
9. HOME (`PadButton::Mode`) is the map on the pad. macOS may keep that button for itself; no other button was free.

## 5. Proof without a window
| Want | Do |
|---|---|
| My systems start | `crate::testing::init_all((a, b.after(a).in_set(CoSet::Hud)))`: B0001, B0002, circles also through the `CoSet` chain |
| The game starts | `tools/co t co_game testing`: all schedules of game and menu initialised, 5 frames of M6 and of the menu run |
| A level with my system in it | `let mut app = testing::headless(AppMode::Mission, 6); app.update();` then read the world. 16 ms per frame, no GPU |
| Off = wave 8 | first line of the test: `if !close_all_rows() { println!("SKIPPED"); return; }`. Run with `tools/co t`: one process per test |
| All | `tools/co t all`. Compare the COUNT with the last line of the board |

`init_all` does not RUN anything: a missing resource shows only when frames run.
**Not covered by any test:** the render world (extract, pipelines, bind groups, WGSL), the winit loop, sound, real pads, and what it looks like.

## 6. Still twice in the code, tied by a test
| Twin | Test |
|---|---|
| `gauge::Ring::wave7`, `gauge::ui_scale` (co_core) and `radar::{Disc, arcs, ui_scale}` | `co_game/src/ties7.rs` |
| `brush::{Op, combine}` (co_core) and `ink::{Op, combine}` | `co_game/src/ties7.rs` |
| `alert::OWN_ENTER` and `MindParams.enter`; `radar::EAR_M` and the standing eye height | `co_law/tests/twins.rs` |
| `ammo::CARTRIDGES` ids and `Caliber` names | `co_law/tests/twins.rs`, `combat.rs::every_gun_has_its_cartridge` |

`ink::Surface` (six drawing surfaces) is not a twin of `co_core::Surface` (fourteen grounds); only the name is the same.
