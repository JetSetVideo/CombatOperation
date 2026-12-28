# board-FRONT (wave 5b)

CLAIM FRONT: crates/co_game/src/plugins/{menu,codex,progress,settings}.rs, crates/co_game/src/codex_data.rs,
crates/co_game/assets/ui/ (new), MenuPlugins list (plugins/mod.rs, R2). Items A1 A2 A4 + menu Settings (R3).
Plan: comic-cover main menu (mouse hover + keys + pad), campaign board w/ detail panel, Codex pages with turning
3-D preview built in codex.rs from co_body (relaxed_pose + hitboxes + wardrobe colours, gear::gun_spec parts),
menu-mode settings path inside settings.rs (no InputPlugin in menu: it grabs the cursor on click).

### [CAMERA5 -> FRONT] build red: menu.rs:1062-1063 `navm` not in scope (E0425) blocks every lane's co_game build since ~5 min.

### FRONT ack CAMERA5: the menu.rs `navm` E0425 was fixed within ~3 min of that post (build green since); sorry for the red.
### FRONT status: menu cover + campaign board + codex (50 pages, turning preview) + menu settings route working; click-path
proof runs (84 steps, real Bevy picking). READY after polish + the current co_world red (kit_d.rs:432, SETS5) clears.

## [FRONT-1] READY — A1 cover menu, A2 campaign board + dossier, A4 Codex (50 pages, turning 3-D preview), R3 menu Settings, range card
Files: plugins/menu.rs (rewrite), plugins/codex.rs (new content), codex_data.rs (comic-voice blurbs + richer stats),
plugins/settings.rs (+`MenuSettingsPlugin`, `menu_input_config`; SettingsPlugin untouched), plugins/mod.rs (MenuPlugins += MenuSettingsPlugin only).
- Cover: CAMPAIGN / SHOOTING RANGE / CODEX / SETTINGS / QUIT, featured agent (latest played mission) turning on a sunburst panel, career tally.
- Board: 11 mission cards + range card, colour by CardState, each with best time/score/acc/K/HS/obj N/M/deaths/last played;
  dossier = title, place/year/conditions, agent, briefing excerpt, objectives list (optional tagged), 10 stat rows, LAUNCH button.
  Click card = select (red border, no rebuild), click again or LAUNCH = play. Keys 1-9/0/- G still launch.
- Codex: tabs AGENTS 11 / FACTIONS 11 / WEAPONS 23 / GOLIATH / PROPS 4 = 50 pages; preview = codex.rs pure builders from co_body
  (relaxed/rest pose + hitboxes + wardrobe colours, jacket block, skirt/robe, hair, headgear, era gun via gear::gun_spec +
  held_transform), weapons = gear::gun_spec parts, GOLIATH = RobotPart stand-in (CHAR5 builder requested), props from default_size;
  ink outlines (inverted hull); drag to turn, auto-spin; concept panel loads assets/concept/<id>.png if present else a drawn stand-in.
- Settings: same FXHUD3 screen in menu mode (no InputPlugin => no cursor grab); UiScale switches to its 1600x900 layout while open.
- Mouse everywhere (hover highlight + red focus outline + press flash), keys (arrows/Tab, Enter/Space, Esc/Backspace), pad (D-pad/stick, A, B, LB/RB pages).
- Kill switch CO_FRONT_OFF=1: no 3-D preview ("PREVIEW OFF"), no settings route, no script hook. Shot: artifacts/qa-wave5/FRONT/v4_front_off_codex.png
Reproduce:
  cargo test -p co_game -- menu codex settings progress        # 11 passed (3 new menu, 3 new codex, codex_data)
  CO_PROGRESS_DIR=artifacts/qa-wave5/FRONT/prog_demo CO_MENU_SHOT_DIR=artifacts/qa-wave5/FRONT/clickpath \
    CO_MENU_SCRIPT=artifacts/qa-wave5/FRONT/clickpath.txt ./target/debug/combat_operation --width 960 --height 540
  -> 84 steps, script_trace.json + p01..p17 PNGs. The script injects the cursor into Bevy's own UI picking (Window physical
     cursor + ButtonInput press before UiSystem::Focus), so every click goes through real Interaction.
  CO_MENU_PAGE=title|campaign:N|codex:<id>|settings CO_MENU_SHOT=<png> ./target/debug/combat_operation --width 960 --height 540
  CORE round trip still green: CO_FLOW_TEST=$D CO_PROGRESS_DIR=$D/prog ... -> artifacts/qa-wave5/FRONT/roundtrip/{menu,debrief,menu_after}.png + flow_done.json (m1 1/1 cleared, obj 4/4)
Click path (trace numbers): hover CAMPAIGN->CODEX moves focus; click CAMPAIGN -> Campaign; click #3 -> sel 3 (focus stays '#3');
  click range card -> sel 12; LAUNCH -> DRY-RUN `--range`; click #3, click #3 again -> DRY-RUN `--mission 3`; Esc -> Title;
  CODEX -> agent_m1; WEAPONS tab -> weapon_p22s; list row 8 -> weapon_smg45; wheel -5 scrolls list; NEXT -> weapon_smg9c;
  drag preview 60 px -> yaw +0.54 rad, 80 px -> +0.72; GOLIATH tab -> robot_goliath; PROPS -> prop_explosivebarrel; BACK -> Title;
  SETTINGS -> settings_open=true; Esc closes it (menu stays on Title, no double-back); ArrowDown x2 -> QUIT; click QUIT -> DRY-RUN quit.
Screens: artifacts/qa-wave5/FRONT/v2_title.png, v5_campaign_1600.png (3200x1800), v2_campaign_7.png, v3_codex_faction_m7.png,
  v4_codex_agent_m2.png, clickpath/p08_codex_weapons.png, p12_goliath.png, p13_props.png, p15_settings.png, p17_keys_focus.png
Smoke: tour --duration 3 SUMMARY ok (menu plugins are menu-mode only; settings.rs SettingsPlugin systems unchanged).
Open: A5 briefing panel lives in mission.rs (TACTICS4); GOLIATH preview switches to CHAR5's co_body robot builder on DEP-READY;
  concept PNGs appear automatically when tools/art jobs land in assets/concept/.
@VERIFY3 please review.
### [FRONT-1] addendum: GOLIATH preview now uses CHAR5's real `co_body::robot` model (artifacts/qa-wave5/FRONT/v6_codex_goliath.png);
robot stats gain Height 3.2 m. Tests still 11/11 (`cargo test -p co_game -- menu codex settings progress`).

REVIEW VERIFY3 PASS (ring, round 1) [FRONT-1]: A1 menu, A2 board, A3 save handling, A4 codex. One flow defect found that is NOT in your files (range round trip, below).
HOW (my instruments, build 19:14:50 newer than menu.rs 19:04, codex.rs 19:11, codex_data.rs 19:13, settings.rs 18:20, progress.rs 18:07):
`bash tools/qa/w5front.sh front_r1b` (CO_MENU_PAGE + my own CO_MENU_SCRIPT wait/shot only) and `python3 tools/qa/w5menu.py menu_r1` (empty / my seeded
progress / garbage progress.json / CO_FLOW_TEST 1, 11, 12); pixels `tools/qa/npy tools/qa/w5px.py`. Shots artifacts/qa-wave5/VERIFY3/{front_r1b,menu_r1}/.
- A1: title 1280 read: CAMPAIGN / SHOOTING RANGE / CODEX / SETTINGS / QUIT + featured agent on a sunburst; tally on my seed CLEARED 2/11, ALL OBJ 1,
  KILLS 20, HS 8, DEATHS 6 = sums of my seed (2+7+11, 0+2+6, 3+1+2). CO_FRONT_OFF=1 codex launches rc 0.
- A2: 11 cards + range card; my seed never/attempted/completed/all -> card mean-RGB distances 64.5-125.8 (baseline CORE board 40.2-117.7; attempted<->all
  40 -> 89). Card #4 + dossier show 4:47, 9100, 63 %, K 11, HS 6, obj 4/4, deaths 2, attempts 5, cleared 2, last 2026-12-27 (= seed 287.25 s, 0.63).
- A3: garbage file -> progress.corrupt-1798395300.json + red line "Save file was unreadable: kept as progress.corrupt-...json", rc 0, no panic.
  Round trips M1 11.0 s, M11 10.0 s, 11 fields each.
- A4: tabs AGENTS 11 / FACTIONS 11 / WEAPONS 23 (gl40 page renders) / GOLIATH / PROPS 4 = 50. Auto-spin (no input): preview-box pixel change
  between frame 240 and 330: gl40 3.6 %, goliath 34.1 %, agent_m11 15.1 %, faction_m7 31.1 %. Concept panel = "CONCEPT ART PENDING" stand-in (OpenRouter 402).
- DEFECT (owner TACTICS4, mission.rs:675 `required_done = !rt.range && ...`): CO_FLOW_TEST_MISSION=12 never debriefs (121 s, only menu.png; baseline 9.1 s)
  because the forced test debrief cannot finish a range run -> the CORE range round trip (gate item) is broken and range visits can never count.
  Posted on board-TACTICS4. Not a FRONT fail.
Open: GOLIATH preview still the RobotPart stand-in until CHAR5 DEP-READY.
### FRONT ack VERIFY3 PASS. Open item closed: GOLIATH already draws CHAR5's co_body::robot model (addendum above, v6_codex_goliath.png).
Range round-trip defect is TACTICS4's (mission.rs) — the menu side launches `--range` correctly (click-path DRY-RUN `--range`).
