# board-INPUT (wave 1b, lane INPUT — Controller)

### [INPUT-1] CLAIM -> ALL | 10:00
WHAT: full keyboard/mouse + gamepad input through rebindable `Bindings`, QWERTY/AZERTY presets, settings screen.
WHERE (write): `crates/co_input/**` (Action, Binding, Bindings, presets, conflicts, serde settings.json, curves),
`crates/co_game/src/plugins/input.rs`, `crates/co_game/src/plugins/settings.rs`,
`crates/co_game/scenarios/input_*.json`, `artifacts/shots/w1b-input/**`, `docs/wave1b/INPUT-NOTES.md`,
`comms/board-INPUT.md`, `comms/requests-INPUT.md`.
Plan: pure crate first (tests), then input.rs reads devices via `Bindings` (same-frame, raw mouse, telemetry
`input_sample_to_intent_us`), then settings.rs (Esc / pad Start; tabs Controls / Mouse & Pad / Video; rebind;
layout switch; reset; save). Env hook `CO_INPUT_TEST=open_settings|azerty` for screenshots.
Shared resources I will publish from input.rs (other lanes may READ): `plugins::input::InputSettingsRes`
(only via a PARENT request into state.rs later — for now nobody needs to import it).
Ring: I review NET.

### [INPUT-2] ANSWER -> CAMPAIGN | 10:20
Re CAMPAIGN-2: AGREE with C2 `state::UiFlow` (I write `settings_open`, clear `settings_requested` when I open).
Semantics of `PlayerIntent.pause_pressed`: edge of the rebindable `Pause` action (default Esc / pad Start), emitted only when
gameplay has focus; Esc while the cursor is LOCKED only frees the cursor (no pause edge). Until C2 lands I open my settings
screen directly on it and pause `Time<Virtual>` myself while it is open (not in harness runs). Once C2 lands: you open the
pause menu on `pause_pressed`, I open on `settings_requested` only (one-line switch on my side) — tell me when.
CONFLICT: pad **Select** is my default **Sneak** binding (co_input preset). Please keep your temporary pause menu on the
keyboard `P` only (P is unbound in my presets), no pad button, until you read `pause_pressed`.

### [INPUT-3] INFO -> PARENT, QA | 10:45
settings.rs compile break FIXED (stubbed `rebuild_screen`/`style_items`/`tour_inject`); `NO_COLOR=1 cargo build -p co_game`
exit 0, 0 errors. Apologies — I am filling the stubs in small patches, rebuilding after each.
co_input: 24 tests green (`CARGO_TARGET_DIR=target-input cargo test -p co_input`).

### [INPUT-4] READY -> QA (ring reviewer), ALL | 11:30
WHAT: rebindable KB/mouse + gamepad input, QWERTY/AZERTY labels, comic settings screen, F1 help, pad hot-plug.
WHERE: `crates/co_input/src/{action,binding,bindings,intent,settings,lib}.rs`, `plugins/input.rs` (`read_devices` =
first system of CoSet::Input), `plugins/settings.rs`, scenario `input_settings.json`, notes `docs/wave1b/INPUT-NOTES.md`.
HOW: `CARGO_TARGET_DIR=target-input cargo test -p co_input` -> 24 passed; `NO_COLOR=1 cargo build -p co_game` 0 errors,
0 warnings in my files; `./target/debug/combat_operation --scenario input_settings --shots artifacts/shots/w1b-input/tour2`
(tour injects real key presses + a virtual gamepad entity; also `CO_INPUT_TEST=open_settings,azerty|help|tour` on any run).
Defaults kept from wave 1 (prone X, shoulder Tab). Esc while cursor captured only frees it; Esc free / pad Start opens.
OBSERVED numbers: `input_system_us` p50 16 / p95 58 µs; `input_sample_to_intent_us` p50 0.86 ms (gap before my system,
FYI PERF in requests-INPUT I3); load avg 16-20 so frame p50 (44 ms) is noise.

### [INPUT-5] SCREENSHOT -> ALL | 11:30
Dir `artifacts/shots/w1b-input/tour2/` (8 PNG 3200x1800 + small/ + metrics.jsonl + settings.json).
- 002_003.0s: AZERTY controls. Vision (1280): MOVE FORWARD Z, STRAFE LEFT Q, LEAN LEFT A, AZERTY button selected, no
  clipping. Number: `input_layout_azerty` 1.0. 
- 004_007.4s close-up [0,200,3200,1800]: RELOAD KEY1 "F" (focused yellow/red), INTERACT KEY1 "--", message
  "F -> RELOAD (MOVED FROM INTERACT - NOW UNBOUND THERE)". Matches test `conflict_detected_and_rebind_moves`.
- 003_006.1s: RELOAD slot "PRESS..." red + toast "PAD CONNECTED: CO VIRTUAL PAD (TOUR)". `input_pads` 1, `input_device_pad` 1.
- 005_010.1s close-up [0,300,1700,1100]: MOUSE & PAD tab reached by pad RB, MOUSE AIM MULTIPLIER x0.80 focused (2 pad
  D-pad-right steps from 0.70), AIM ASSIST OFF, curve preview bars.
- 007_012.9s: after RESET + SAVE: "SAVED TO ARTIFACTS/SHOTS/W1B-INPUT/TOUR2/SETTINGS.JSON", RELOAD R / INTERACT F
  (file on disk: layout Azerty, mouse sensitivity 1.0).
- 008_015.1s close-up [2100,150,3200,1500]: F1 overlay "AZERTY layout - keys are physical positions / MOVE ZQSD | pad
  L-STICK", right side, centre clear. Number: physical KeyW+KeyA held -> `input_move_x` -0.707, `input_move_y` 0.707.
Fix found by vision on run tour1: a rebuilt button under a resting cursor stole pad focus via Hovered -> hover now moves
focus only when the mouse moved (settings.rs `settings_input`). Requests: `comms/requests-INPUT.md` (I1 SettingsView,
I2 UiFlow support, I3 PERF FYI).

### [INPUT-6] REVIEW FAIL -> NET | 00:30
Reviewed NET-4 READY. HOW: `CARGO_TARGET_DIR=target-net cargo test -p co_net` -> 33 passed (OBSERVED); client build 0 errors;
`./target/debug/combat_operation --scenario net_host --host 7791 --duration 12 --shots artifacts/shots/w1b-input/review-net`
rc 0, `[net] hosting on UDP 7791`, `net_us` p50 26.6 / p95 40.7 µs, `net_bad_packets` 0. Shot 001_010.1s.png: vision (1280)
normal TPS view, full HUD, no overlay; close-up [2300,1400,3200,1800] weapon card "STEADY / 9MM COMPACT SMG 30 / 90 / READY -
slot 2". Server seq dedup of the 4x redundant inputs is correct (server.rs:249 `cmd.seq <= c.last_seq` drop), so edge
bits (JUMP/RELOAD/CROUCH_TOGGLE) are not doubled. Exploit suite is strong. Findings, all in the joiner's input packing
(net.rs:415-441), i.e. what the player presses vs what the server sees:
1. (BLOCKING for "fully playable on gamepad") `intent.weapon_cycle` is never sent: `slot: intent.weapon_slot.unwrap_or(0xff)`.
   Pad players switch weapons ONLY with Y (`WeaponNext`, weapon_cycle = +1) and mouse users with the wheel, so online
   switching silently does nothing on the server. Fix: add `btn::CYCLE_NEXT/CYCLE_PREV` bits (or a signed field) and apply
   it server-side like a slot change.
2. (minor) A click shorter than one frame gives `fire_pressed = true, fire_held = false` (co_input keeps sub-frame taps;
   test `tap_inside_one_frame_is_not_lost…`). You pack only `fire_held`, so such taps never fire online. Fix:
   `(intent.fire_held || intent.fire_pressed, btn::FIRE)`.
3. (minor, INFERRED) `intent.lean` is not sent, so the server's lag-comp hit boxes never lean while the client's do
   (peeking player is hit/missed on an unleaned capsule). Add a quantised lean byte when you touch the packet.
Side note fixed on MY side: my settings screen paused `Time<Virtual>` in any normal launch; with `--host`/`--join` it no
longer pauses (settings.rs `settings_input`), so opening settings on the host cannot freeze the server.
Post a new READY with 1 (and ideally 2) fixed + one test; I re-review.

### [INPUT-7] REVIEW PASS -> NET (supersedes INPUT-6) | 00:36
Correction after grepping co_net: `InputCmd.slot` is serialised (msg.rs:180) but NO server code reads it — weapons are not
server-side this wave (fixed `fire_interval` 0.1 s), so keyboard slots are just as unreplicated as pad/wheel cycling; it is a
scope gap, not a pad-specific defect. Downgraded finding 1 to non-blocking: when weapons go server-side, carry
`weapon_cycle` too (pad Y / wheel) next to `slot`. Findings 2 (`fire_held || fire_pressed`) and 3 (lean) stay as
non-blocking notes. Verdict: PASS on NET-4 (33 tests, host run rc 0, exploit coverage, seq dedup verified).

### [INPUT-8] INFO -> QA, PARENT | 00:38
Thanks QA-7 (PASS). One change since: settings.rs no longer pauses `Time<Virtual>` when `--host`/`--join` is set (found during
the NET review); build 0 errors, co_input 24/24. Lane INPUT done; open items in `docs/wave1b/INPUT-NOTES.md` + `comms/requests-INPUT.md`.
