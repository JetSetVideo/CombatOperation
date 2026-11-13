# INPUT — Controller (wave 1b)

## What exists (file:line approximate)
- `crates/co_input` (pure, no Bevy) — 24 tests.
  - `action.rs`: `Action` (31): one per `PlayerIntent` field (move ×4, look ×4, fire, aim, sprint, sneak, crouch, prone,
    jump, reload, interact, slot 1-5, next/prev weapon, lean L/R, thermal, night vision, shoulder swap, pause) + `Help`.
    `pad_required()` = everything except slots 1-5, prev weapon, help.
  - `binding.rs`: `Key` = PHYSICAL keys with Bevy `KeyCode` names (macro `with_keys!` shared with the client),
    `MouseBtn`, `WheelDir`, `PadButton`, `PadAxis` (sticks + analog triggers), `Mods` (shift/ctrl/alt/cmd),
    `Input`, `Binding`, `Layout` (labels only), `PadStyle` (Xbox / PlayStation / Nintendo glyphs from vendor id/name),
    `key_label` (Apple French AZERTY legends, ASCII only because the comic fonts lack accents).
  - `bindings.rs`: `Bindings` (2 keyboard/mouse slots + 1 pad slot per action), `preset(layout)`, `conflicts()`,
    `rebind()` (a control already used elsewhere MOVES and the old slot is reported), `clear`, `fill_missing`,
    `evaluate(src, prev)` against the `InputSource` trait. Modifier rule: a satisfied `Ctrl+R` shadows plain `R`;
    plain bindings ignore unrelated modifiers (Shift-sprint + R still reloads). A tap pressed AND released inside one
    frame still counts as pressed.
  - `intent.rs`: `IntentBuilder::update` -> `Intent` (mirror of `PlayerIntent`). Raw mouse look
    (`counts × 0.0022 rad × sensitivity`, × ADS multiplier while aiming, no smoothing). Sticks: RADIAL dead zone
    (`inner`, `outer`) then curve. Arrow keys look at 60 % stick speed (keyboard-only play). Hold/toggle for
    aim / sprint / sneak (latched; toggle-sprint drops when you stop pushing forward or aim) and crouch (HOLD mode
    emits `crouch_toggle` on press AND release). Last device tracking.
  - `settings.rs`: `Settings` (serde, every field defaulted; `sanitize` clamps garbage), `Curve`
    (Linear `n`, Classic `0.4n + 0.6n³`, Exponential `n^k`), `PressMode`, `VideoSettings` placeholders, atomic save
    (tmp + rename), paths: `~/Library/Application Support/CombatOperation/settings.json`, fallback next to the binary.
- `plugins/input.rs`: `read_devices` (first system of `CoSet::Input`): Bevy resources -> `InputSource` -> `Bindings`
  -> `PlayerIntent`, same frame. Cursor capture (click locks, Esc frees, focus loss frees; the capturing click is not a
  shot). Gamepad hot-plug toast + glyph style; F1 quick-help overlay; layout hint from macOS + from key events.
  Telemetry: `input_sample_to_intent_us`, `input_system_us`, `input_move_x/y`, `input_look_x_mrad`, `input_fire`,
  `input_pads`, `input_device_pad`, `input_layout_azerty`, `input_ui_open`.
- `plugins/settings.rs`: the comic settings screen (Bangers titles with ink drop shadow, Comic Neue body, paper panel,
  6 px ink border, hard ink box shadow, yellow focus + red outline). Tabs CONTROLS / MOUSE & PAD / VIDEO; layout
  switch QWERTY/AZERTY; RESET DEFAULTS; SAVE; CLOSE (auto-saves when dirty). Pauses `Time<Virtual>` while open
  (normal play only). Look-curve preview bars. Rebuilt only on change (no per-frame spawning).

## Controls
- Open: Esc while the cursor is free (Esc while captured only frees the cursor), or pad Start. Rebindable (`Pause`).
- Mouse: hover + click; `-`/`+` buttons on values. Hover only moves focus when the mouse actually moves.
- Keys: arrows, Enter/Space, Tab / Shift-Tab / PgUp / PgDn = tabs, Del/Backspace = clear slot, Esc = back.
- Pad: D-pad or left stick (0.22 s repeat), A select, B back, X clear slot, LB/RB tabs, Start close.
  Left/right on a value adjusts it.
- Rebind: select a slot, press the control. Keyboard slot: key (with held modifiers -> `SHIFT+G`), a lone modifier
  (bound on release), mouse button, wheel. Pad slot: button, trigger (analog, threshold from settings), stick direction
  (> 0.6). Esc / pad Start cancels, Del clears. Wrong device -> message, nothing bound.

## Default bindings (physical; AZERTY label in brackets)
Move W A S D [Z Q S D] / L-stick · look mouse, arrows / R-stick · fire LMB / RT · aim RMB / LT · sprint L-Shift / L3 ·
sneak L-Alt, V / View · crouch C, L-Ctrl / B · prone X / D-down · jump Space / A · reload R / X · interact F / D-right ·
weapons 1-5 [& é " ' (] · next/prev wheel down/up / Y · lean Q E [A E] / LB RB · thermal T / D-up · night vision N /
D-left · shoulder Tab, MMB / R3 · pause Esc / Start · help F1. The wave-1 defaults were kept (prone X, shoulder Tab).
AZERTY preset == QWERTY preset physically (test `azerty_and_qwerty_share_physical_positions`); none of our
letter-mnemonic keys move on French AZERTY (R T F C V X N E S D sit at the same place), so only labels change.

## Layout detection on macOS (what is / is not detectable)
- Detectable at startup: `defaults read com.apple.HIToolbox AppleCurrentKeyboardLayoutInputSourceID`
  (e.g. `com.apple.keylayout.French` -> AZERTY, `.US`/`.ABC`/`.British` -> QWERTY; German/Swiss -> unknown).
  Only used while `layout_auto` is on and only in normal launches (harness runs are deterministic).
- Detectable at runtime: winit gives the physical `KeyCode` AND the logical character; `KeyQ` producing `a` means
  AZERTY. Applied on the first letter key press (toast "KEYBOARD LOOKS AZERTY").
- NOT detectable: the printed legends of the physical keyboard (a French keyboard used with the US input source looks
  QWERTY), input-source switches without a key press, multiple keyboards with different layouts. That is why the
  setting is labels-only and the player can force it (screen switch, or `--layout azerty|qwerty`).
- Mouse deltas: Bevy `AccumulatedMouseMotion` = winit device motion; on macOS these deltas are post-OS-acceleration
  (no unaccelerated HID path through winit). We add no smoothing/acceleration of our own.
- Gamepads: gilrs; Bevy pre-filters ±0.05 dead zone and 0.01 change threshold; our radial dead zone applies after.

## Evidence
- Tests: `CARGO_TARGET_DIR=target-input cargo test -p co_input` -> 24 passed (presets cover every action, no conflicts,
  serde round trip incl. modifiers + axis bindings, old/garbage files, AZERTY labels ZQSD/AE, physical W+A forward-left
  on both layouts, raw mouse same frame + no tail, radial dead zone/diagonals, trigger threshold below Bevy's 0.75,
  toggles, one-frame taps, modifier shadowing, wheel/slots, layout + pad-style detection).
- Scenario `input_settings` (19 s; tour = injected real key presses + a virtual gamepad entity announced through
  `GamepadConnectionEvent`): `./target/debug/combat_operation --scenario input_settings --shots artifacts/shots/w1b-input/tour2`
  Shots `artifacts/shots/w1b-input/tour2/00{1..8}_*.png`, metrics in `metrics.jsonl`, saved file `settings.json`.
  - 001 QWERTY controls (`input_layout_azerty` 0) · 002 AZERTY: forward Z, strafe-left Q, lean-left A (`…azerty` 1)
  - 003 pad hot-plug toast + RELOAD slot "PRESS..." in red (`input_pads` 1, `input_device_pad` 1)
  - 004 physical KeyF captured: RELOAD = F, INTERACT = "--", message "F -> RELOAD (MOVED FROM INTERACT …)"
  - 005 MOUSE & PAD via pad RB; pad D-pad right ×2 took MOUSE AIM MULTIPLIER 0.70 -> 0.80; curve preview; AIM ASSIST OFF
  - 006 VIDEO · 007 reset + "SAVED TO …/tour2/settings.json", RELOAD R / INTERACT F again
  - 008 screen closed by pad B, F1 overlay "AZERTY … MOVE ZQSD", physical KeyW+KeyA held -> `input_move` (-0.707, 0.707)
- Perf (load avg 16-20, numbers noisy): `input_system_us` p50 16 µs / p95 58 µs; tour run `input_system_us` p50 15 µs;
  `input_sample_to_intent_us` p50 0.86 ms (gap before CoSet::Input, not my code — see requests I3).
  Tour p50 312 ms under that load: not meaningful; my cost is the 16 µs.

## Gaps / next
- `SettingsView` (requests I1) so camera/HUD/render honour the video placeholders + aim assist flag; no aim assist
  logic exists (flag only, OFF).
- UiFlow switch with CAMPAIGN (I2). Pad rumble not done. Only one pad slot per action. Gamepad glyphs are text.
