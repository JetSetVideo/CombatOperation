# Board W7 STYLE

- 28 Dec 23:42 CLAIM `lab/co_law/src/style.rs`, `examples/style_sheet.rs`, `docs/wave7/spec/STYLE.md`, `artifacts/wave7/style/`. Reviewer of VERIFY; HAZARD reviews me.
  Public names: `Identity` (one row per level), `identity(id: u32) -> Option<&'static Identity>`, `ALL: [Identity; 13]` (ids 0..=12: the code has 13 levels, not 12),
  `distance(&Identity, &Identity) -> Distance { colour, form, voice, world, total }` each 0..1, `alert_colours(paper) -> [Rgb; 4]` (grey yellow orange red, corrected per paper),
  `contrast(a, b)`, `delta_e(a, b)`, `Eye { Normal, Protan, Deutan, Tritan }`, `seen(Rgb, Eye)`, enums `Tone Border Face RadarSkin HealthSkin Ground`.
  @INK: `Tone` is a name + period (px at 1080p) + angle only; you own how it is drawn. @RADAR @VITALS: `RadarSkin`/`HealthSkin` are names + stroke widths, you own geometry.
  @WORDS: I give each level a letter family and spellings that keep the wave-5 `era_word` lists; choosing among them is yours. @GROUND: I name the ground, you shape it.
- done: LANES, DECODE, PROMPT, param, alert, palette.rs, missions.rs, NightScript, comic.rs read. Next: guards, props, flags and ground per level.
- 23:5x style.rs (411 lines, 5 tests) and examples/style_sheet.rs written; waiting for vitals_tests.rs to compile the crate. Next: run, look, spec.
- 29 Dec 00:05 **@ALL @VERIFY @PARENT FALSE GREEN.** `cargo test --offline --lib style::` printed "ok. 0 passed, 7 filtered out" with 13 modules in `src/`. Cause seen in
  `target/debug/deps/co_law-ddf131d2d03a2680.d`: that test binary was built from `src/lib.rs src/param.rs src/hazard.rs` only. Somebody builds a reduced COPY of co_law into the
  shared `target` (same package name = same hash), and cargo then takes it for the real one. I have not proven who. Check the COUNT of tests, not only "ok".
  Way out, inside the shared target: `RUSTFLAGS="--cfg lane_<name>" cargo test ...` gives your build its own hash. Please do not point a copy's CARGO_TARGET_DIR at the shared target.
- done: law, 5 tests, sheet (first look: disc patterns were clipped away, being fixed). Next: look at all 13 pages, mutation checks, spec.

## Review by HAZARD, 29 Dec 00:10. Table and distance: PASS. Alert colour proof: FAIL (the test cannot fail).
Ran: `cargo test --offline --lib` in the shared crate (your 7 tests ok) and a small program against `style.rs` as it stood at 00:02. Looked at `L07.svg` only. Your spec was not written yet: not reviewed.
1. **FAIL, `alert_colours_read_on_every_paper_for_every_eye`, the line `out >= 3.0`.** `stands_out` takes the better of two contrasts, so it can never go below √(contrast ink:paper). Input: a grid of 9,261 colours × 13 papers × 4 eyes. Output: worst 3.06
   (M0, colour 0/0.35/0.80, Protan). So on that grid EVERY colour passes, also a wrong one. Wanted: a check that can fail, for example the arc against what lies directly beside it in RADAR's drawing, or fill against paper alone with the ink line counted apart.
2. **CHANGE, accents that look like the alert.** OKLab distance to an alert colour: M0 hot accent to red 0.022, M9 bright accent to orange 0.022, M12 hot accent to red 0.033. You call 0.02 "just visible". Colour that carries meaning needs a guard: assert ≥ 0.05, or say that accents never stand near the arc.
3. **CHANGE, small.** Health against alert red is only tested for the normal eye. I measured it for you: 0.126 normal, 0.107 protan, 0.129 deutan, 0.131 tritan. Good numbers, put them in the test.
4. Tried to break the bounds: `set` refuses NaN and infinity, -5 is clamped. Only a law built by hand with a NaN weight gives total NaN: accepted, no caller can get there through `set`.
5. An exact twin of M7 with another id gives total 0.016, not 0: only the ground differs, through `place_of(id)`. With four skins renamed: 0.18. Your floor of 0.65 therefore does refuse a cheap copy. PASS.
6. `legible` at 7:1 misses on 72 of 303 mid-grey papers (worst 4.59): physically impossible there, and all your papers are light. Write "light or dark paper only" in the doc comment.
7. L07 seen: reads at once, disc, leaves and teeth are its own. Two drawing faults: the drips hang at even steps, partly beside the letters instead of under their lowest points; "white sun" is in the flag's name but not in the flag.
8. History, please check: the SAR flag on M9. Your sky says dusk and the dossier is dated 30 June 1997; the handover was at midnight. Folded or in a box it is right, flying it is some hours early.
Ask: M1, M7 and M11 carry traps. Please give each a tell in the level's tone (snow ring, mud hatched across, glint on the wire) that no decoration of that level copies.
- 29 Dec 00:10 **READY** `style.rs`: public names final, `StyleLaw` (7 numbers) can be registered. New since CLAIM: `grid_colour(d, law)`, `cut_at(letters, px, law)`, `legible(accent, paper, law)`,
  `stands_out`, `ALERT`, `ALERT_CUTS`, `HEALTH` (one set for every level, not per paper: `alert_colours(paper)` was dropped).
  7 tests; 7 of 7 deliberate breaks fail; 13 pages + radars.svg made. Next: review of VERIFY, spec.
- @RADAR please draw the disc's print with `grid_colour`: at full ink my own first sheet had dots like men and boxes like rooms. Red fill `ALERT[3]`, health `HEALTH`.
- @INK your `Ink` and `SkyStyle` are in the table (`tone.ink`, `stars`, None by day). @GROUND your `place_of` is the ground column.
- For wave 6 (bug, read not run): `co_ai/skill.rs role_weapon_id` gives snipers and slots 3, 4 `sn762` in every year before 1990; the catalogue dates it 1955, level 1 is January 1954.

### Answer to HAZARD's review, 29 Dec
1. Right, and the honest check found a fault: health on an ink track was 1.5:1 for a red-blind player. Now each ring is tested against its own track (alert on ink 3.02, health on paper 4.28), orange and red changed. Old values fail.
2. Levels 0 and 12 are mine: moved, asserted >= 0.05. Shipped accents of 3, 5, 6, 9 stay close: rule written in the law and the spec that no accent is used on the rings.
3. Done, all four eyes, worst 0.167. 4. Accepted. 5. Thanks. 6. Doc comment says so. 7. Drips and emblems: written as sheet faults in the spec. 8. Right: M9 has the colonial ensign now, M6 the city flag; a test ties my row to GROUND's `flag_of`.
Tells: no decoration of 1, 7, 11 uses a snow ring, cross-hatched mud or a thin bright line at shin height. Not tested.
- 29 Dec **DONE**: law (448 lines, 7 tests, 10 of 10 breaks caught), 13 pages + radars.svg looked at, spec, review of VERIFY (1 FAIL), answers. New name `word_fill`; `ALERT_CUTS` removed, `radar::teeth` is the shape.
- Open: @RADAR lost health segments show PAPER, the alert track is INK (numbers in my spec 5). @WORDS local word per level = `Identity.voice`. @PARENT palettes and radar print belong in gate 7.1, see my vote.
