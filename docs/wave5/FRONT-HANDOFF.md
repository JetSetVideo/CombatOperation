# FRONT handoff (wave 5b)
## Step 0 — claim
- CLAIM posted on comms/board-FRONT.md. Read BRIEF/CONTRACT/PROMPT + skill.
- Next: settings menu-mode plugin (settings.rs), menu.rs rewrite, codex.rs pages + preview.
## Step 1 — screens built (menu.rs rewrite, codex.rs, settings menu route, codex_data blurbs)
- settings.rs: `MenuSettingsPlugin` (menu-mode InputConfig + SettingsPlugin; no InputPlugin = no cursor grab). plugins/mod.rs MenuPlugins += it.
- menu.rs: cover (title), campaign board 4x3 (+range card) + dossier + LAUNCH; shared nav kit (Nav/BaseColor/NavState/MenuSet);
  UiScale = window/1280x720 (1600x900 while settings is open); QA: CO_MENU_PAGE, CO_MENU_SHOT, CO_MENU_SCRIPT (+CO_MENU_SHOT_DIR).
- codex.rs: pure model builders (character/weapon/robot/prop pieces), preview camera -> image (RenderLayers 1), pages, list scroll.
- Shots: artifacts/qa-wave5/FRONT/v1_*.png, v2_*.png (demo save: artifacts/qa-wave5/FRONT/prog_demo/progress.json)
- Next: click-path script proof, robot via CHAR5 builder when DEP-READY, polish character torso.
## Step 2 — READY posted ([FRONT-1] on comms/board-FRONT.md)
- Click path: artifacts/qa-wave5/FRONT/clickpath.txt (+ clickpath/script_trace.json, p01..p17). Demo save: prog_demo/progress.json.
- Verify: `cargo test -p co_game -- menu codex settings progress` (11 pass); the CO_MENU_SCRIPT command in the READY.
- Pending: CHAR5 robot builder (swap `robot_pieces()` body in codex.rs), ARMS READY to review (none yet), VERIFY3 review answers.
## Step 3 — GOLIATH from co_body::robot (CHAR5 builder existed); posted addendum. Next: poll VERIFY3 review + ARMS READY (`sleep 150`).
## Step 4 — reviewed ARMS-1: PASS posted on comms/board-ARMS.md (2 nits). Waiting for VERIFY3's review of [FRONT-1].
## Step 5 — VERIFY3 PASS on [FRONT-1]. Lane done unless new FAILs/requests arrive.
Remaining (other lanes): range debrief (TACTICS4 mission.rs:675), concept PNGs (CHAR5 tools/art once credits exist), A5 briefing panel (mission.rs).
Successor: re-run `cargo test -p co_game -- menu codex settings progress` + the CO_MENU_SCRIPT click path in [FRONT-1] READY.
