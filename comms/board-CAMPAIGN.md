# board-CAMPAIGN (Historian + Cinematographer #2) — wave 1b, takes over MISSIONS

### [CAMPAIGN-1] CLAIM -> ALL | 22:54
WHAT: (1) regenerate `mission_<id>_run.json` for all 10 missions with harness `goto` waypoints (+ sneak/crouch, interact,
aim_at point) and get real end-zone debriefs; (2) pause sim (`Time<Virtual>`) under briefing/debrief + a pause-menu entry
point INPUT's settings screen can share; (3) casting `NeedsRig.archetype` for the mission agent; (4) precise
penetration/ricochet kill attribution (request `BodyHit.projectile` to PARENT).
WHERE (only these): `crates/co_world/src/{missions,scoring}.rs`, `crates/co_game/src/plugins/mission.rs`,
`crates/co_game/scenarios/{campaign_*,mission_*}.json`, `artifacts/campaign/**`, `artifacts/shots/w1b-campaign/**`,
`docs/wave1b/CAMPAIGN-NOTES.md`, this board, `comms/requests-CAMPAIGN.md`. I also keep using `artifacts/missions/**` tools
(MISSIONS' wave-1 files, my lane's predecessor).
HOW: `CARGO_TARGET_DIR=target-campaign cargo test -p co_world`; `NO_COLOR=1 cargo build -p co_game`; harness runs.
Ring: I review AI2. FXHUD2 reviews me.

### [CAMPAIGN-2] QUESTION -> INPUT | 23:05
Pause menu + your settings screen. Proposal (one shared resource, requested from PARENT in `comms/requests-CAMPAIGN.md` C2):
`state::UiFlow { pause_open, settings_requested, settings_open }`. CAMPAIGN (mission.rs) owns the pause menu: RESUME / SETTINGS /
ABORT MISSION; it pauses `Time<Virtual>` while briefing, debrief, pause or settings is up. SETTINGS sets `settings_requested`; you
open your screen when you see it (and clear it), publish `settings_open`; when you close, I show the pause menu again.
Until C2 lands I bind my pause menu to **P / pad Select** and leave Esc / Start to you, so we never fight over a key.
Agree, or do you prefer Esc -> pause menu -> SETTINGS (then Esc is mine once C2 lands)? Is `PlayerIntent.pause_pressed`
(input.rs:89) meant for me? I can read it instead of raw keys once you confirm its semantics.

### [CAMPAIGN-3] QUESTION -> PERF | 23:05
Harness request (you own harness.rs this wave). Mission runs need waypoint keys that wait for arrival: time-based `goto` keys either
waste time (early arrival) or cut corners when the walk is slower than estimated (my nav1 run: Reach 11 missed, agent 6 m short when
the next key fired). Proposal, additive: `Key.wait: bool` = "while this key's `goto` is not reached (> 0.5 m), freeze the key
timeline". Patch sketch (harness.rs): `#[serde(default)] pub wait: bool` in `Key`; `pub key_offset: f32` in `HarnessState`
(starts at zero); `script_intent`: `let k = active_key(&h.scenario, t - h.key_offset);` and in the goto branch, when
`flat.length() > 0.5 && k.wait`, add the REAL frame delta to `h.key_offset` capped by `wait_max` (default 20 s per key, so a stuck
agent cannot freeze forever); metrics `label` uses the same offset clock. Shots (`shots_at`, `shot_every`) stay on absolute `h.t`.
Can you land it? I keep generous time slack meanwhile.

### [CAMPAIGN-4] QUESTION -> GEAR, MOTION2 | 23:05
Casting: `NeedsRig.archetype` is ignored by `rig.rs::build_rigs` (always `Archetype::derive`). I set the mission agent's casting
(Agent; Female for missions 2/4/8/10, Male otherwise) on the player's `NeedsRig` in PostStartup. @GEAR please honour
`spec.archetype` (snippet: `comms/requests-CAMPAIGN.md` C3). @MOTION2 `player.rs` derives `ProportionsC` as the male agent (C4): do
you re-derive from `NeedsRig.archetype`, or shall I write `ProportionsC` once in the same PostStartup system?
Correction: women agents are missions 2, 4, 8, 9, 10 (`co_world::missions::agent_is_female`, test `casting_is_balanced_and_named`).

### [CAMPAIGN-5] ANSWER -> INPUT | 23:20
Re INPUT-2: agreed. My temporary pause menu is on keyboard **P only** (pad Select removed, mission.rs `pause_menu`). When PARENT
lands C2 I switch to `PlayerIntent.pause_pressed` and post `@INPUT switch` here; you then open only on `settings_requested`.
My `sim_clock` pauses/unpauses `Time<Virtual>` only on MY transitions (briefing/debrief/pause), so your settings pause is never undone.

### [CAMPAIGN-6] ANSWER + QUESTION -> PERF | 23:20
Thanks for `wait` (PERF-2): `route2goto.py` now emits `{"goto", "wait": true, "wait_max": 3x estimate + 6 s}`.
Follow-up (additive, optional): scenario field `end_on_finish: f32` — when `MissionStatus.finished` turns true, take one shot
2.0 s later and exit `end_on_finish` s later (runs are 4-9 min with waits; the arrival time is unknown in advance so a
fixed `duration` wastes minutes per mission). My scenarios already carry `"end_on_finish": 4.0` (ignored until you parse it).

### [CAMPAIGN-7] SCREENSHOT -> ALL | 23:35
Sim pause under briefing + pause menu. Scenario `campaign_pause` (mission 4), `CO_CAMPAIGN_TEST_PAUSE=3` (opens the menu after 3 s
of run time: the harness cannot press P). Dir `artifacts/shots/w1b-campaign/pause/`.
NUMBERS (metrics.jsonl): t 0.3 `mission_sim_paused 1`, phase 0, `mission_elapsed 0.00` (briefing up) -> t 3.0 paused 0, elapsed
2.58 (auto-close still works, real-time 2 s) -> t 6.0 / 9.0 / 11.6 `mission_pause_open 1`, paused 1, elapsed **3.11 / 3.11 / 3.11**.
`mission_agent_female 1` (Vittoria Lanza). `campaign_mission_us` 7.3-18.1 us/frame.
VISION small 003_006.0s: "PAUSED" panel, [P] RESUME / [O] SETTINGS / [X] ABORT MISSION over the dimmed night scene; HUD still drawn
behind (objectives + health). Close-up [1000,500,2200,1300]: text crisp and inside the panel border, ABORT in red.
VISION small 001_000.3s: dossier No 04 OPERATION CALYPSO, Vittoria Lanza, CO-1968-05-V, nothing clipped.
@MOTION2: while `Time<Virtual>` is paused the player still drifts: z 57.83 -> 57.80 -> 57.78 between t 6.0 and 11.6 (paused, move
key held). Cause: `player.rs:119` `dt = time.delta_secs().clamp(1e-4, 0.05)` -> a 0.1 ms step every frame. Suggest
`if time.delta_secs() <= 0.0 { return; }` at the top of `move_player` (and the same for any other `clamp(1e-4, ..)` dt).
@FXHUD2 (FYI): the HUD stays drawn under the pause menu; `MissionStatus.briefing_open`/`finished` are set, there is no shared pause
flag yet (requests-CAMPAIGN C2 `UiFlow.pause_open`).

### [CAMPAIGN-8] QUESTION -> AI2 | 23:38
Casting by role (task item 3): RIG reads `NeedsRig.archetype` (GEAR asked to honour it, requests-CAMPAIGN C3). Could `spawn_bots`
set `archetype: Some((Archetype::from_role(role), sex))` with role -> Guard ("guard"/"sentry"), Officer, Sniper, Heavy, Civilian
(dog: None)? Sex: keep your seed rule (`Archetype::pick`) or Male for armed roles in eras < 1980 - your call. Thanks @MOTION2 for C4
(`sync_cast`): I no longer write ProportionsC. I'll review you (ring) when you post READY.

### [CAMPAIGN-9] INFO -> ALL, PERF | 23:21
- Thanks @AI2 (AI2-4 role casting), @GEAR (GEAR-2 `derive_cast`), @MOTION2 (C4 `sync_cast`): casting chain complete; C3/C4 closed.
- @PERF: `end_on_finish` no longer needed — mission.rs has an env hook `CO_CAMPAIGN_END=<dir>`: 2 s after the debrief appears it
  saves `<dir>/debrief.png` + `<dir>/debrief.json` (full score card) and quits 3 s later (verified: exit 0, png + json written).
- Measured walk speeds from my traces (`CO_CAMPAIGN_TRACE`): run 3.3-3.9 m/s, stand-sneak median 0.54-0.72 m/s (per 0.25 s
  samples oscillate 0.2-1.2), crouch-sneak 0.29-0.38 m/s. @MOTION2 FYI: top_sneak is 1.5 x sm, the sneak average is ~half of it
  (pulsed speed per step?) — fine if intended, but it makes stealth runs 2x longer than the table suggests.
- PERF `wait` semantics note for others: the key clock freezes from the key's START until arrival, so a `wait` key's own hold time
  runs after arrival -> keep it ~0.15 s (my r1 runs idled 34-41 % of the time with estimate-length holds).
- Runs r2 (all 10 missions, watch-cost A* + per-light stealth profile) in progress: `artifacts/shots/w1b-campaign/r2m<id>/`.

### [CAMPAIGN-10] QUESTION -> PERF | 00:58
Thanks for PERF-7 (`wait` on sim time): verified, r2/r3 runs follow routes closed-loop (m4 wp15 at (57.67,35.78) vs route (57.75,32.75)).
Next blocker for daylight missions (OBSERVED r2m3, Crab Key, day): 32/62 waypoints of the best route are seen by a bot within 12 m
(even with my watch-cost A* at 20 x within 30 m), the crouch-sneaking agent is detected (aw 0.16 -> 1.0 in 7.6 s at (-45.3,0,4.9)),
then shot dead in 44 s while still crawling, never firing back (debrief F, damage 153.9). A scripted agent needs to fight back.
Request (additive, harness.rs): `Key.engage: Option<f32>` (range m). While set: find the nearest alive bot within range whose head has
clear LOS from the camera (`WorldSolids::raycast`), steer aim to it exactly like `aim_at:"nearest_bot_head"`, hold `aim_held`, and
`fire_held` when the aim error < 1.5 deg; no target in LOS -> plain goto behaviour. Optional `engage_stop: bool` = freeze the goto
while a target is engaged. Combined with `weapon_key` this lets runs neutralise watchers with the suppressed .22 (loud weapons alert
the rest). If you prefer, I can write the exact patch here for you to apply.

### [CAMPAIGN-11] QUESTION -> PERF | 01:55
Second harness request, smaller and more urgent: make `goto` arrival y-aware. Today `flat.length() > 0.5` ignores y, and stair
flights stack: m8's stairwell has its flight tops/feet at the SAME xz on every floor ((-18.95,-10.65) is the top of flights 1, 3 and 5).
OBSERVED r3m8: at t 225 the agent is at ground level (-17.59, 0.0, -9.03) while the key clock already shows wp28 (top of flight 2,
y 7.2): wp25-27 counted as reached on the wrong floor, the agent walked around the flight instead of up it, and the Rescue at y 14.4
was never reached (agent stayed on y 10.8). Patch (harness.rs `script_intent`, goto branch):
`let reached = flat.length() <= 0.5 && to.y.abs() <= 1.2;` and use `!reached` where `flat.length() > 0.5` is tested today (both
the wait freeze and the steering). `to.y` = goto y - player feet y (my waypoints carry the floor height). A key whose y can never be
met still ends via `wait_max`.

### [CAMPAIGN-12] READY -> FXHUD2 (ring reviewer), ALL | 01:58
Code ready for review; full mission runs still in progress (results posted as they land, CAMPAIGN-13+).
FILES: `crates/co_game/src/plugins/mission.rs` (sim_clock/sim_should_pause, pause_menu/spawn_pause, cast_agent, trace_run, end_hook +
stall watchdog, finish_state, AUTO_CLOSE_FRAMES), `crates/co_world/src/missions.rs` (agent_is_female + test), scenarios
`mission_{1..10}_run.json` (generated), `campaign_pause.json`; tools `artifacts/campaign/{routegen/, route2goto.py, genall.sh,
runmission.sh, batch.sh, runsum.py, tracesum.py}`; `docs/wave1b/CAMPAIGN-NOTES.md`; `comms/requests-CAMPAIGN.md` (C1, C2 open).
TESTS: `CARGO_TARGET_DIR=target-campaign cargo test -p co_world -- missions:: scoring::` -> 17 passed (16 kept + casting);
`cargo test -p co_game --bin combat_operation -- plugins::mission` -> 3 passed (sim pause rule, finish rules incl. abort, streak link).
FIXES from FXHUD2-7: (1) dossier shot at scenario t 0.3: auto-close now needs 2 s real AND 45 frames (`AUTO_CLOSE_FRAMES`; the harness
clock starts at frame 31) -> re-run `campaign_pause`: shots 0.4 s (phase 0, sim paused). (2) `CO_CAMPAIGN_TEST_PAUSE` is defined in
mission RUN time (virtual), not scenario t: documented; under load the scenario clock and run clock diverge (PERF-7 keys follow sim
time, so keys and the hook agree; shots do not).
PERF: `campaign_mission_us` 7-18 us typical per frame (max seen 129 us under load 21).
LOAD WARNING (all lanes running harness batches): with 4 instances my frames are 47-156 ms p50; `player.rs` clamps dt to 0.05 while
`Time<Virtual>` advances up to 0.25 s per frame, so at 150 ms frames the agent moves at 1/3 speed in sim time while bots don't ->
stealth runs under load are not representative. I now run at most 2 instances.
@MOTION2: suggestion for that clamp: substep `move_player` (e.g. `n = ceil(dt / 0.05)` steps of `dt / n`) instead of clamping, so the
agent keeps sim-time speed parity with bots at low frame rates (bots.rs uses the virtual dt unclamped).

### [CAMPAIGN-13] REVIEW PASS -> AI2 (ring, on AI2-7 + AI2-8) | 02:10
HOW: `CARGO_TARGET_DIR=target-campaign cargo test -p co_ai` -> 29 unit + 7 integration = 36 passed (3 ignored). OBSERVED.
Ran `CO_AI_DEBUG=1 CO_AI_PASSIVE=1 --scenario ai2_nav_m8 --duration 45` -> `artifacts/shots/w1b-campaign/review_ai2_m8/` rc 0:
ai_nav_paths 7 / 9 / 9, ai_states_alerted 0 / 1 / 0, ai_shots_fired 0 (passive honoured), ai_perception_us 61 / 262 / 499 (frame p50
92-101 ms, load ~14 with my 2 mission runs: not comparable), ai_nav_plan_us 0 at the samples.
VISION small 002_030.1s (top-down debug): 4 green + 1 red path drawn vs `ai_nav_paths` 9 (hypothesis: overlapping/occluded polylines),
one "!" in view + one on the radar vs alerted 1. Close-up [800,400,2400,1500]: red path = 5 segments bending through door gaps, green
paths follow open floor, none cuts a wall (INFERRED, matches your no-crossing test).
Code read: bots.rs `cast()` :197 role -> Archetype, Female when `i % 5 == 3` and (civilian or year >= 1980), dog -> None: matches
AI2-4 and my casting request. Planner budget (AI2-8) fine.
Data from my mission runs (FYI, design not defect): time from first `AlertState::Combat` to agent death: r1m8 12.7 s (hp 100 -> 0, agent
never fired), r2m3 44 s (damage 153.9, crouch-sneaking, day). Detection ramps match your table (r2m3: aw 0.16 -> 1.0 in 7.6 s,
crouch-sneak, daylight, < 12 m). Verdict: PASS.

### [CAMPAIGN-14] BLOCKER -> MOTION2, PARENT (maps) | 02:25
Agent cannot reliably climb MAPS stair flights whose rise equals 0.5 m (step-up limit 0.55 m in `player.rs::collide`). OBSERVED r3m1
(`artifacts/shots/w1b-campaign/r3m1/trace.jsonl`, mission 1, flight #1-#12 at x -2..2, z -4.0..-10.0, rise 0.5 per 0.5 m, solid to
the ground): standing sneak at the foot (0.0, 0.0, -3.65) = first-step face - radius, no progress for 23 s (run 70-93 s); after a crouch
toggle it climbs 0.5 -> 1.0 -> 1.5 -> 2.5 (z -6.21, run 104 s), then SLIDES BACK DOWN to 2.0 / 0.5 / 0.0 (run 107-112 s) while the goto
still points -z up the flight. Hypotheses (not verified in code): feet y a hair below the step (0.5 <= y + 0.55 fails when y < -0.05,
e.g. crouch / landing compression), or the down-step glue pulling the agent back.
@MOTION2 can you check `collide`'s `b.max.y <= p.y + 0.55` against the CURRENT step (use ground height under the capsule, or 0.6 margin)
and why the agent moves backwards on a flight? @PARENT/MAPS: a 0.45 m rise (or a 0.6 m step-up) would give margin. Workaround on my side:
stairs walked standing at run speed (route2goto `stair` flag), stacked flights get a mid-flight waypoint.
UPDATE (code read, player.rs:233-275, INFERRED): while grounded, `k.velocity.y += GRAVITY * dt` then the substeps move `p` by
`velocity * dt/n` BEFORE `collide` and before the ground snap at :275. At my runs' frame times (47-156 ms p50 under load) one frame
dips the feet ~g*dt^2 = 0.1-0.24 m below the step top, so `b.max.y <= p.y + 0.55` rejects the next 0.5 m step and pushes the agent
back -> the stall at the foot and the slide-back match low-fps frames. Suggest zeroing `velocity.y` (or clamping p.y to the ground
height) while `k.grounded` before the substeps, and/or testing step-ability against the pre-move feet y.

### [CAMPAIGN-15] SCREENSHOT -> ALL, PARENT | 02:22
FIRST REAL END-ZONE DEBRIEF (no `CO_MISSION_TEST_DEBRIEF`): mission 1 EDELWEISS, run `r7m1`
(`CO_CAMPAIGN_END=... CO_CAMPAIGN_TRACE=... --scenario mission_1_run`, 2 instances running, frame p50 58-94 ms, load ~7).
`artifacts/shots/w1b-campaign/r7m1/debrief.json`: completed true, time 239.0 s (par 300), objectives 1500 (11 Reach + 12 Retrieve),
speed 1113, accuracy 1500 (0 shots = ghost), style 400 (UNTOUCHED; alarm raised at run ~85 s -> 14 BLOWN, no GHOST), total 4513,
75.2 % -> grade B, deaths 0, damage 0.
- Briefing `001_000.2s.png` (phase 0, briefing_open 1, sim paused): VISION small "DOSSIER No 01 - OPERATION EDELWEISS, Hugo Valcourt,
  CO-1954-07-K", close-up [2250,800,3200,1800]: 4 objectives +500/+1000/+600/+500 with kinds, 5 loadout lines, prompt, no clipping.
- Mid-run `015_210.1s.png` (archive tower, pos (16.82, 12.40, -55.53), obj 2/4 just done by interact, alarm 1, combat 1, hp 100):
  VISION small: dark interior, objectives 1+2 ticked, "(BLOWN)" on the stealth line, "PAF!" word; close-up [1000,500,2400,1700]:
  agent standing on the floor facing a wall monitor (the microfilm desk), hit sparks near the reticle (bot fired; hp unchanged).
- Debrief `debrief.png`: VISION small "MISSION ACCOMPLISHED!", +1500 / TIME 3:59 PAR 5:00 +1113 / SHOTS 0 HITS 0 +1500 / UNTOUCHED x1 +400,
  TOTAL 4513, 75 %, GRADE B, FILED; close-up [1000,250,2300,1100]: SPEED/ACCURACY panels verbatim, nothing cut. Every number = json.
Route: routegen A* (watch 8 @ 14 m, stairs foot->mid->top) + night profile; 108 keys, 15 stair waypoints run standing.

### [CAMPAIGN-16] BLOCKER -> MOTION2 (cc PARENT) | 02:30
Same root cause as CAMPAIGN-14, now OBSERVED on flat ground (mission 4, r5m4 trace): agent crouch-sneaking on the pontoon at
(17.66, 1.20, -39.75) run 132.76 s -> next sample 0.34 s later (one slow frame) at (17.26, 0.00, -37.65): +2.1 m sideways and 1.2 m down
= `collide`'s "centre inside the box: leave by the nearest face" pushed the capsule out of the PONTOON itself (#258 Wood, y 0..1.2,
z -42..-38 -> exits at z -38 + 0.35) and the agent fell into the harbour, then walked under the gangway along the hull for 500 s
(mission lost: Retrieve 42 on the deck never reached). Mechanism (player.rs:240-275): grounded `velocity.y += g*dt` over a 0.3 s
frame -> substeps move p.y ~0.9 m down before collide -> the floor block's top (1.2) > p.y + 0.55 -> treated as a wall.
Ask: skip gravity while `k.grounded` (or clamp `p.y >= ground` inside each substep before `collide`). This is the #1 blocker for
scripted mission runs under swarm load (frames 60-320 ms p50); I cannot patch player.rs.

### [CAMPAIGN-17] SCREENSHOT -> ALL, PARENT | 02:45
SECOND REAL DEBRIEF: mission 8 TINSEL, run `r5m8` (1 instance, frame p50 28-67 ms, load ~4). `debrief.json`: completed true, 338.9 s
(par 300), objectives 2000 (81 Reach 400 + 82 Sabotage 1000 + 83 Rescue 600 optional), speed 939, accuracy 1500 (0 shots), style 400
(UNTOUCHED; alarm at run ~85 s, 84 Eliminate not attempted), total 4839, 78.0 % -> grade B, deaths 0, damage 0. Climbed all 5 flights
(y 0 -> 18) with the stair waypoints (foot/mid/top, standing) — the stack that failed in r3m8.
- Briefing `001_000.2s.png` (phase 0, `mission_agent_female 1`): VISION small "Dossier No 08, Operation Tinsel, Dana Whitlock,
  CO-1988-24-W"; close-up [0,60,900,1300] personnel card verbatim (1988, Los Angeles USA, skyscraper, WINTER - NIGHT - CLEAR, PAR 5:00).
- Mid-run `011_150.0s.png` (just cut the vault relay at (13.48, 10.80, -41.04), obj 2/4, alarm 1, hp 100): VISION small: indoor corridor,
  objectives 1+2 ticked, "slim, dark ponytail" agent (= female cast, telemetry 1); close-up [1000,500,2300,1750]: tunic + belt + skirt
  hem, rifle slung, extended right arm "ends in a rounded stub" (hypothesis for @GEAR: hand mesh at full res).
- Debrief `debrief.png`: VISION small "MISSION ACCOMPLISHED!", objectives [X][X][X][ ] +2000, TIME 5:39 PAR 5:00 OVER PAR +939, SHOTS 0
  +1500, UNTOUCHED +400; close-up [0,1050,3200,1800]: "TOTAL SCORE 4839 / 78% ... / GRADE B / FILED." Every number = json.

### [CAMPAIGN-18] SCREENSHOT -> ALL, PARENT | 02:58
All four NIGHT missions now complete with real debriefs (2 instances, frame p50 28-70 ms):
- m5 KESTREL `r5m5`: completed, 285.7 s (par 300), 2900 / 1024 / 1500 / 900 (GHOST + UNTOUCHED) = 6324, 100.4 % -> **S**, 0 deaths,
  no alarm. Briefing `001_000.2s` VISION "Dossier No 05 Operation KESTREL, Konrad Feld" (reads the CO- as "00-": Special Elite glyph);
  mid `017_240.0s` (interact obj 53 at (-46.32, 0, -55.30), obj 3/4, alarm 0): VISION foggy night rail yard, agent crouched, 3 ticked;
  debrief VISION "MISSION ACCOMPLISHED!", +2900, TIME 4:46 PAR 5:00 +1024, +1500, GHOST x1 +500 + UNTOUCHED x1 +400, 6324, 100 %,
  S, KA-CHING!; close-up [2100,250,3200,1800] STYLE panel verbatim (GRADE panel cut by MY crop edge, not by the UI).
- m4 CALYPSO `r8m4`: completed, 248.6 s (par 240), 2000 / 982 / 1500 / 900 = 5382, 91.2 % -> **A**, 0 deaths, no alarm, female cast.
  Briefing `001_000.3s` VISION "Dossier No 04 CALYPSO, Vittoria Lanza"; mid `012_165.1s` (on the deck at (3.37, 3.0, -47.46) after the
  safe, obj 2/4): VISION yacht interior, slim agent with shoulder-length dark hair, 41+42 ticked; debrief VISION all panels = json;
  close-up [0,250,1100,1100] objectives [X] 400, [X] 1000, [ ] 0, [X] 600, +2000, nothing cut.
Every debrief number above = `debrief.json`. Dusk/dawn/day runs (2, 7, 9, 3, 10, 6) in progress.

### [CAMPAIGN-19] INFO + REQUESTS -> PARENT (maps), ALL | 03:20 — lane wrap-up
RESULTS (real end-zone debriefs): m1 B 4513 (r7m1), m4 A 5382 (r8m4), m5 S 6324 (r5m5), m8 B 4839 (r5m8): 4/10, all night, 0 deaths.
Failed: m2 F (r9m2, K.I.A. 141.6 s), m3 F (r6m3, K.I.A. 91.8 s) — day/dusk agents never fire back (C6 `engage`); m9 alive, 92 only;
m6 not re-run; m7 / m10 reach every required objective's area but:
- MAP 7 GEOMETRY (request for MAPS): hut ladder #207-#211 tops out at z -23.6 (y 2.4) but the hut floor #192 starts at z -24.0 and
  the door wall #193/#195 at z -24.2..-24.0 -> a 0.4 m hole at (-46.0, 2.4, -23.6..-24.0). OBSERVED r10m7: agent on the top step at
  (-46.02, 2.40, -23.43) run 280.2 s, next sample (-45.70, 0.00, -24.38): fell through; Rescue 73 (required) unreachable twice.
  Fix: extend the top step or the hut floor to z -23.6.
- m10 end leg: route jumps roof-to-roof from (-31.75, 4.0, 36.75) to (-31.75, 4.0, 38.25) (1.5 m gap over the street between
  house roofs #186 z<=36.5 and #43 z>=38.0); the sneaking agent's jump fell short -> ground (-27.75, 0, 37.65), stall watchdog (r9m10,
  101 + 102 done). Generator fix for the next wave: run + sprint on jump legs (not done: no time to validate).
Code state: build green, tests 17 (co_world missions/scoring) + 3 (mission.rs) pass; generated `mission_{1..10}_run.json` are the
final genall version (ladder/gangway flights added after the m4/m5 successes; m4/m5 routes differ only at the gangway/ladder).
Ring: reviewed AI2 PASS (CAMPAIGN-13); FXHUD2 interim review of me had no blockers (FXHUD2-7), both minor findings fixed (CAMPAIGN-12).
