# QA — BUGS (wave 1b)

Format: id · severity (S1 crash/blocker, S2 major feature broken, S3 visible defect / wrong rule, S4 cosmetic / doc) ·
owner lane (docs/wave1b/BRIEF.md §2) · status (OPEN / FIX-READY / VERIFIED / REOPENED / WONTFIX) · repro · evidence
(screenshot + region, metrics line) · OBSERVED (numbers / code) or INFERRED (vision or reasoning only).
Re-test protocol: owner posts FIX + READY on its board -> QA reruns the repro -> VERIFIED or REOPENED here.
Shots dir root: `artifacts/shots/w1b-qa/`. Runner: `python3 tools/qa/matrix.py --tag <t> --only <scenario> [--env CO_BAL_DEBUG=1]`.

---

### BUG-001 · S3 · PARENT (`plugins/combat.rs:209`, PARENT-only this wave) · OPEN
Weapon switch request is DROPPED (not queued) while another switch is pending: `if next < n && next != active && w.pending.is_none()`.
A player who presses 3 then 1 within the holster+draw time (1.1-1.6 s for long guns) keeps weapon 3.
- Repro: `qa_play_switch_spam` (16 slot keys at 0.25 s), metrics `matrix-b1/qa_play_switch_spam_r1/metrics.jsonl`:
  t=1.5 switch 2->3 started (`switch_time_last` 1.14 s); the slot keys at 1.5/1.75/2.0/2.25 produced no switch
  (`switches` 1 -> 2 only at t=3.0). OBSERVED (code + counters).
- CONFIRMED by `qa_play_switch_queue` (`matrix-c1/qa_play_switch_queue_r1/metrics.jsonl`): slot idx2 requested at t=1.0, idx0 at t=1.3;
  at t=2..7 weapon = "7.62x39 assault rifle", `active_slot` 3, `switches` 1 (the idx0 request vanished). OBSERVED.
- Suggested fix: keep `w.queued = Some(next)` when pending and start it when `pending` clears (or retarget the draw).

### BUG-002 · S4 · PERF (`harness.rs` header + `Key.slot`) · VERIFIED (PERF-5 fix, QA re-test `matrix-c2/qa_play_weapon_key_r1`)
Harness `slot` key is a 0-based index into the loadout (`PlayerIntent.weapon_slot` is 0-based, input.rs:92 maps key 1 -> 0),
but HUD, keyboard 1..5 and telemetry (`active_slot`, `switch_to_slot`, `switch_sX_sY`) are 1-based; harness.rs doc says
nothing. `"slot": 5` is silently ignored (`next < n` false), `"slot": 4` = 5th weapon (Flash grenade on map 0).
- Repro: `qa_play_switch_spam` t=10.5: last key `slot 4` -> weapon "Flash grenade", `active_slot` 5. OBSERVED.
- Fix: document "slot = 0-based index" in the harness header (or accept 1-based `key` field).
- VERIFIED: harness.rs:101-107 documents 0-based `slot` + new 1-based `weapon_key`; `qa_play_weapon_key`: key 1 -> "7.65 pocket pistol"
  `active_slot` 1 (t=3.0), key 5 -> "Flash grenade" `active_slot` 5 (t=6.0), key 6 -> no change (`switches` stays 2). OBSERVED.

### BUG-003 · S3 · PARENT (`plugins/combat.rs:560-561`, `plugins/ballistics.rs:443-444`) · OPEN
`body_hits`, `body_hits_<region>` and `hit_<Part>` count hits on ANY victim (player and bots) in one counter, and
`body_hits` is incremented by BOTH ballistics.rs:443 and combat.rs:560 (double counting): in `qa_play_parts_5m` final
`body_hits` = 16 while `[bal] BodyHit` lines = 8 (5 on the player EntityId(1), 3 on bot EntityId(101)). Dashboards
"hits by body part" are therefore mixed shooter/victim and x2. OBSERVED (`matrix-a2/qa_play_parts_5m_r1/run.log`, `summary.json`).
- Fix: `hit_<Part>` -> `hit_bot_<Part>` / `hit_player_<Part>` by victim; one writer for `body_hits`.

### BUG-004 · S3 · AI2 (balance, `plugins/bots.rs` fair fire) · OPEN (INFERRED severity)
Map 0 is not survivable for 15 s of moderate exposure: route spawn -> brick-house door (sprint, ~45 m in the open):
bots fire 99 rounds, player hit 5x, dead at t~13 s (`qa_play_parts_5m`); `qa_play_parts_20m` dead at t<10.8 s.
All 5 bots reach `combat` (state 4) within ~10 s of the first sighting. OBSERVED counters (`ai_shots_fired` 99,
`player_hits_taken` 5, hp 0). Whether this is too lethal is a design call: flag for AI2 + CAMPAIGN (difficulty).

### BUG-005 · S3 · PERF (`main.rs` app exit / render teardown) · VERIFIED (provisional: PERF-7 `fast_exit`; QA 11/11 later runs rc=0: c2 1, rvin 1, s1 6, d1 3)
Process exits with rc=101 after writing `summary.json`: `wgpu-core-24.0.5/src/device/queue.rs:192 "We timed out while waiting on
the last successful submission to complete!"` under GPU contention (harness WARNING: GPU 97 % busy, 6 other instances).
- Repro: `python3 tools/qa/matrix.py --tag c1 --only qa_play_regen` while >=5 sibling instances run;
  log `matrix-c1/qa_play_regen_r1/run.log:202`. OBSERVED once (1/7 runs in c1). Scripts that check rc see a crash.
- Suggested: on AppExit drop/poll the device with a bounded wait, or treat this panic as non-fatal after the summary.

### BUG-006 · S2 · VERIFIED · PERF (`harness.rs`: `record_and_capture` uses `Time<Real>` for `h.t`, `script_intent` uses virtual `Time` for `key_offset`) · OPEN
Scenario clock and `wait` keys mix two clocks: `h.t += Time<Real>.delta` (harness.rs:504) but the wait freeze adds the
VIRTUAL dt (`key_offset += dt`, harness.rs:411, `dt = Res<Time>`). Whenever virtual time is paused or slowed — mission
briefing/pause (`mission.rs:298 sim_clock`), kill-cam slow-mo 0.35 (`camera.rs:489`), settings screen (`settings.rs:485`),
or Bevy's max-delta clamp under load — the key clock `t - key_offset` keeps running and `wait` keys time out while the player
is still far away. All scenario keys also run on real time while the sim runs on virtual time, so routes depend on machine load.
- Repro: `python3 tools/qa/matrix.py --tag c1 --only qa_play_parts_5m` under load: `matrix-c1/qa_play_parts_5m_r1/metrics.jsonl`
  `key_t` 0.46 -> 5.23 between t=1.2 and t=23.3 while the player walked z 20.1 -> 1.1 (goto targets 4..-22 m away, wait=true,
  wait_max 12): the route keys were skipped and the fire keys ran at (0.2,0,1.0) facing a wall (0 rounds fired). OBSERVED
  (code lines + metrics). Compare `qa_play_parts_20m_r1`: `key_t` frozen at 0.248 for 5 s (worked while virtual ~ real).
- Fix: accumulate `key_offset` with the same clock as `h.t` (or move the whole key timeline to `Time<Virtual>` and keep shots on real).
- VERIFIED (PERF-7): `matrix-d1/qa_part_5m_hand_r1` `key_t` constant 0.2 from t=1.2 to t=10.0 with `key_waiting` true while 18 m from
  the goto; keys advance only after arrival or `wait_max`. Routes still slow because of BUG-011.

### BUG-007 · S3 · MOTION2 (`plugins/player.rs` movement) + PARENT (`plugins/world.rs` / render water surface) · OPEN
Harbour water has no gameplay or visual effect on the player. Map 4: sprint off the 1.5 m quay into the basin (water surface 0.8 m):
the player stands on the basin floor (`player.pos.y` = 0.0), keeps sprinting at 6.2 m/s (`player.speed`, t=8.1 s, same as on the quay),
and the vision read of frame 009 shows no waterline on the legs (INFERRED). `grep -i water plugins/player.rs` = 0 hits; only
`co_motion/src/footstep.rs:55` (loudness 1.8) knows water.
- Repro: `python3 tools/qa/matrix.py --tag x --only qa_play_water_harbour`; metrics `matrix-c1/qa_play_water_harbour_r1/metrics.jsonl`
  lines t=8.1..13.0; screenshot `matrix-c1/qa_play_water_harbour_r1/009_009.1s.png`, close-up region [1100,700,2100,1500].
- Expected (brief item 14 "water", item 8 "movement influenced"): wading speed cap / sprint denied above knee depth, a visible
  surface line at 0.8 m, splash words. Also: the quay has no climb-out at x=0 (player stuck at z=39.7) — fine if ladders exist elsewhere.

### BUG-008 · S4 (perf) · PARENT (`plugins/destruction.rs`, PARENT-only) cc PERF · OPEN (INFERRED cause)
`destruction_us` regressed on the SAME scenario: `tour` per-frame p50 8.2 µs (wave 1, n=35 runs) -> 55.9 µs (wave 1b, n=9 runs,
`summary.counters_us.destruction_us.p50`), mean 145 µs, max 667 µs (maps_overview_8 --stress 30). Load-insensitive controls in the
same runs stayed flat: rig_update 59.6 -> 57.1, combat 15.7 -> 18.7, hud 27.8 -> 32.1, ai_perception 27.9 -> 31.9, ai_light 5.1 -> 5.7 µs.
OBSERVED numbers (`python3 tools/qa/collect.py`, dashboard.json); cause INFERRED (destruction work added since 663293a, or the
counter now spans more systems). Not a frame-budget breaker (< 0.1 ms p50) but the largest relative regression in the dashboard.

### BUG-009 · S3 (perf spikes) · AI2 (`plugins/bots.rs`, `co_ai` nav) · REOPENED (partial: nav_rebuild fixed, plan budget not observed)
AI cost is spiky and scales hard with bots: `ai_perception_us` tour p50 31.9 µs but mean 190 µs (6x p50 = periodic spikes);
`maps_overview_0 --stress 30 --no-hud` (2038 entities): ai_perception mean 1225 µs + ai_nav_plan 1046 µs + ai_nav_rebuild 196 µs
= ~2.5 ms/frame of AI; `ai_nav_rebuild_us` max 2286 µs across w1b runs. OBSERVED (`matrix-s1/*/summary.json counters_us`).
- Suggest: budget nav replans per frame (round-robin), cache LOS per bot pair for N frames; report p95 not just mean.
- RE-TEST after AI2-5 (binary built 01:00, `matrix-e1`): `ai_nav_rebuild_us` p50/p95/mean 0/0/0 (sticky counter fixed: VERIFIED);
  but `maps_overview_0 --stress 30 --no-hud`: `ai_nav_plan_us` p50 0 / p95 4737 / mean 1008 µs and `ai_perception_us` p50 123 / p95 4868 /
  mean 1158 µs — the announced <= 600 µs/frame planning budget is exceeded at p95 by ~8x (contended machine: load 15-20, 7 siblings,
  so absolute µs are inflated, but p50 123 vs p95 4868 is a 40x spike ratio). `tour`: ai_nav_plan p95 238, ai_perception p95 296 µs.

### BUG-010 · S3 (perf spike) · PARENT (`plugins/ballistics.rs`) · OPEN (single occurrence)
`ballistics_cpu_ms_max` = 53.9 ms in `artifacts/shots/w1b-ai2/nav_m1` (next worst runs: 4.7 ms, 4.3 ms; wave-1 max 2.0 ms).
One frame of ballistics took > 3 frame budgets with only 7 projectiles fired (`ai2_nav`, mission 1): first-shot hitch? OBSERVED counter; scenario/cause not yet reproduced (load avg ~20 at the time:
could be a descheduled thread, INFERRED). Repro attempt pending on an idle machine.

### BUG-011 · S2 · MOTION2 (`plugins/player.rs` / `co_motion` locomotion) cc PARENT · OPEN (cause INFERRED)
On map 0 the player translates at 15-35 % of its own reported `player.speed` since the ~23:14 builds (sim clock OK:
`mission_elapsed`/real = 0.98-1.00). Same scenario, older binary (22:57) moved at the reported speed:
| run | moved (m/s, from player.pos) | reported player.speed | gait |
|---|---|---|---|
| matrix-b1/qa_play_walls (22:57 bin) t1-2 | 5.63 | 5.64 | Sprint |
| matrix-c1/qa_play_walls t1-3 / t9-14 | 0.81 / 1.26 | 5.34 / 5.37 | Sprint |
| matrix-b1/qa_play_stealth_day (22:57) | 1.26 | 1.29 | Sneak |
| matrix-c1/qa_play_stealth_day, matrix-d1/qa_part_5m_leg | 0.36 / 0.36 | 1.23 / 1.23 | Sneak |
| matrix-s1/tour_r1 t4.1-6.1 | 0.95 | 2.75 | Sprint |
| matrix-c1/qa_play_water_harbour (map 4) t2-4 | 5.67 | 6.16 | Sprint (OK) |
Effect: every timed route on map 0 (tour, campaign mission 0, all qa_play_* probes) arrives late or never; `wait` keys then time out.
OBSERVED numbers (`tools/qa/trace.py`, metrics.jsonl `player.pos`/`player.speed`); cause INFERRED (root motion / ground
collision / harness steering `move_axis 0.25` when yaw error > 0.6 rad — no yaw telemetry to tell; @PERF a `player.yaw` field would help).
- Repro: `python3 tools/qa/matrix.py --tag x --only tour` then compare `player.pos` deltas with `player.speed` between shots 2 and 3.

---
# Wave 3 (VERIFY)

### BUG-012 · S3 (readability, G7 intro) · CAMERA3 (`plugins/camera.rs` intro caption box) · VERIFIED (fixed CAMERA3-7)
Intro caption line 2 loses its last word(s) at the 960x540 window (1920x1080 Retina frame): the box has `max_width 60 %` and
the wrapped remainder of line 2 is clipped. OBSERVED, `qa_g7_intro` run `intro_2` (binary ~13:10):
- M5 shot 2 `~/.hermes/cache/scratch/verify/intro_2/m5/020_006.0s.png` crop [0,0,1100,330]: "EAST BERLIN. AUTUMN 1972. /
  SODIUM LAMPS. PATROLS BETWEEN THE" (source text ends "...PATROLS BETWEEN THE WAGONS.").
- M10 shot 2 `intro_2/m10/019_005.7s.png` same crop: "TANGIER. APRIL 2010. / EVERY ROOF IS A ROAD. THE STAIR IS THE".
Vision read on the full-res crops (both: "cut off mid-sentence, no terminal punctuation"). Fix: let line 2 wrap inside the box
(grow the box) or shorten the strings to fit; add a unit test on the caption length budget per font size.
- RE-TEST (binary 13:40, run `intro_3`, middle frame of each intro shot, M5 + M10, crops [0,100,1250,330]): all 6 captions end
  with a full stop — "PATROLS BETWEEN THE WAGONS.", "EVERY ROOF IS A ROAD.", "THE STAIR, OR THE ALLEY SQUEEZE." (vision).
  CAMERA3 test `intro_captions_fit_one_line_of_the_caption_box` (<= 36 chars). VERIFIED.

### BUG-013 · S3 (mission completion, intermittent 1/3) · TACTICS-area (`plugins/bots.rs`, no live owner) per PARENT triage · OPEN
`mission_1_run` stalled once in 3 runs on this wave's binaries (tools/qa/w3missions.sh, one instance at a time, 960x540):
| run | binary | result |
|---|---|---|
| m_a | 13:40:15 | STALLED — watchdog stuck.json at run_s 442.2 (since 367.2), pos (10.65, 9.2, -63.35), objectives 11+12 done |
| m_b | 14:10:23 | completed 248.2 s, grade B, alarm true, 0 damage |
| m_c | 14:10:23 | completed 235.0 s, grade B, alarm true, 0 damage |
Counters of the stalled run (`~/.hermes/cache/scratch/verify/m_a/m1/metrics.jsonl`, shots every 15 s, + trace.jsonl 0.25 s):
- Bots within 3 m of (11, 9.2, -62) (the final stall point): NONE in any shot t 225-435 (`ai_bot<N>_x/y/z` all > 3 m away).
- The stall actually starts on the GROUND floor at t 217.6: the agent reaches (14.32, 6.0, -52.79) and never reaches wp94
  (14.75, 6.0, -52.75) next to door interactive 1034 (c (15.0, 7.1, -52.15), 1.2 x 2.2 m) in wall (12.175, 7.45, -52.15) 4.35 x 0.3 m;
  STILL at (13.25-13.46, 6.0, -52.65) t 225-270, then the wait_max timeouts skip wp94/wp95 (the door) and the later keys
  (wp97-wp100) walk the agent into the stair well and up to floor 9.2, where it ends at (10.65, 9.2, -63.35).
- Only bot within 12 m during the stall: bot 3 at (11.8-13.6, 13.2-15.6, -53.8..-54.7) (the floor above), state 3->4->3, act 4->6,
  awareness 0.88 -> 1.0 -> 0.78 (it raised the alarm at t 211.8: `aw` 1.0, `combat` 1, when the agent ran down from the 12.4 floor).
  In gate 2 the agent passed (14.72, 6.0, -52.30) at t 229.6 with alarm 0.
- No bot was within 4 m of the door (14.75, 6.0, -52) in the 15-s samples t 210-270 (a bot crossing between samples is not excluded).
Hypotheses (INFERRED, not proven): (a) the door leaf 1034 was left in a state (opened by a searching bot / swung leaf) that blocks
the wp94 corner; (b) a bot body-blocked between 15-s samples. Needs a door-state counter (`world_door_<id>_open`) or a 0.25 s bot
trace near the door to decide. Repro: `tools/qa/w3missions.sh <tag> 1` (1 stall in 3 runs).
