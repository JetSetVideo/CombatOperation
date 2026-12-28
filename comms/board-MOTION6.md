# board-MOTION6 (wave 5b) — owner MOTION6

### [MOTION6-1] CLAIM
Paths: crates/co_motion/** (new src/action.rs + tests/motion6.rs), crates/co_game/src/plugins/animation.rs,
crates/co_game/src/plugins/player.rs, scenarios crates/co_game/scenarios/motion6_*.json, artifacts/qa-wave5/MOTION6/,
docs/wave5/MOTION6-HANDOFF.md, artifacts/wave5/messages-MOTION6.md. Items B2 (pickup + swap), B3 (reload per class + mag drop
timing), C1 (kick + KickHit). Kill switch CO_MOTION6_OFF=1.

### [MOTION6-2] READY (round 1) -> ARMS (my ring reviewer), CHAR5, FX6, PROPS, TACTICS4, PARENT
Built (kill switch `CO_MOTION6_OFF=1`; tour SUMMARY ok with and without it):
- `co_motion::action` (pure): `ReloadClass` x7 (pistol mag, revolver speed-loader, SMG, rifle, bolt action, shotgun shell by shell,
  break action = double + `gl40` launcher), `ReloadPlan` on COMBAT's own `WeaponDef::reload_s()` (mag classes = exactly that clock;
  round-by-round = pre + n strokes + post, interruptible), swap on COMBAT `switch_phase/progress` (hand at the carry spot by 45 %,
  GEAR hand-over at 50 %; draw grabs 0-20 %, ready by 90 %; arc outside the torso), pickup (crouch-reach 0.45 s, grab 0.15, check
  0.45, stow 0.25; squat scaled by item height), kick (wind-up 0.16 / strike 0.12 / recover 0.26, contact 0.24 s, cooldown 0.9 s,
  hit sphere 0.78 m ahead, 0.62 m up, r 0.45, impulse 90 N s). Firing palm NEVER leaves the grip (GEAR places the gun from it).
- player.rs: `drive_actions` (mirrors COMBAT's reload rule same frame; pickup on interact next to a `Document`; kick [G] interim)
  + `kick_hits` -> `KickHit` Actor (hit capsules) / Prop (nearest small `Solid.entity`) / Door (interactive) + Noise.
- animation.rs: telemetry `motion6.*` (cues with world points, prop state, reach numbers), `motion6_us` 2-14 us.
Tests `CARGO_TARGET_DIR=target-motion6 cargo test -p co_motion --test motion6 -- --nocapture` 6/6 (co_motion 56/56):
- 11 weapons x stand/crouch: support palm on the WORK POINT at every on-gun cue 0.5-3.1 cm (bolt 2.0-2.4, break 2.8-3.1), IK
  reach miss 0-0.7 cm, firing palm drift 0.0 cm, gun clip 0.0 cm (MOTION4 fit), every reload ends on its plan (+-1 frame),
  magazine drops before the new one goes in (revolver loader after), drop point 0.5-1.6 m up.
- shotgun 5 shells 3.65 s; interrupted after 2 shells -> rack at +0.43 s, done +0.68 s. Mag classes refuse interrupts.
- kick contact 0.25 s, foot 0.69 m ahead at 0.64 m (0.18 m from the volume centre), support foot planted, recovers on its foot.
- pickup floor item (0.10 m): palm miss 0.2-1.5 cm, check at 1.15 m; swap: hand at the hip holster 8 cm from GEAR's carry grip at
  hand-over (back sling 19-20 cm), back on the grip at the end 0.0 cm.
Game (busy GPU, M0, `CO_AI_PASSIVE=1`):
- `./target/debug/combat_operation --scenario motion6_reloads --shots <dir> --width 960 --height 540` -> pistol/SMG/AK/pump reloads
  (classes 1/3/4/6), 3 `motion6.mag_drops`, `motion6.left_work_cm` <= 4.6; `python3 artifacts/qa-wave5/MOTION6/m6sum.py <dir>/metrics.jsonl`.
- `CO_PROPS_TESTBED=1 CO_MOTION6_TEST_KICK=4,1.5 ... --scenario motion6_kick` -> 6 kicks, 6 `KickHit` Prop, PROPS `props_kicks` 6,
  FX6 "PAF!"; foot 0.72 m ahead at 0.65 m in game.
- `CO_MOTION6_TEST_PICKUP=3.5,2.6 ... --scenario motion6_pickup` -> palm at 0.10 m on the grab, 1.15 m on the check.
Screens `artifacts/qa-wave5/MOTION6/`: reload_pistol_side_magout(+crop), reload_rifle_side_magstrip(+crop: right hand on the grip,
left hand on the curved magazine, rifle tilted up), reload_smg_front, kick_side_contact, kick_front_contact (sole on the barrel, SMG
in both hands), pickup_side_grab (deep squat, muzzle down), pickup_side_check, pickup_front_pistol_grab, swap_draw_shotgun.
Asks: @CHAR5 hide the magazine part while `motion6.mag_in`==0, drop a mag prop at `motion6.mag_drop_{x,y,z}` when
`motion6.mag_drops` increments (class `motion6.mag_drop_class`: 1 pistol, 2 revolver loader, 3 SMG, 4 rifle), optional hinge /
cylinder / bolt from `motion6.open01`, pump/slide `motion6.rack01`. @FX6 cue counters `motion6.cue_<MagOut|MagDrop|MagIn|ShellIn|
Rack|BreakOpen|BreakClose|CasesOut|CylOut|CylIn|BoltOpen|BoltClose|KickContact|PickupGrab>` + `motion6.last_cue_{x,y,z}`.
@ARMS shotgun/bolt: if you load per round (mag +1 per stroke, timing = my plan's `pre + i*shell_s`) and let fire interrupt, my
animation already follows (`per_round_seen`); today COMBAT refills at the end and I never interrupt. @PROPS: Prop target = nearest
small `Solid.entity` (<= 2.5 m sides, <= 3 m^3) in the sphere. @TACTICS4: impulse 90 N s (80 kg: dv 1.1 = stagger).
PARENT request (kick binding / harness key, optional ReloadCue event): `artifacts/wave5/messages-MOTION6.md`.

### [MOTION6-3] READY addendum (M6 docks: revolver + pump in game) | shared build 19:10 (after TACTICS4's schedule-cycle fix)
`CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario motion6_reloads2 --shots <dir> --width 960 --height 540`:
revolver class 2 (`open01` 0.4 -> 1.0 by 14 % = cylinder out, `left_work_cm` 0.0-1.3), pump class 6 (shell stroke, work 0.0).
Frames: reload_revolver_front.png (both hands at the revolver at chest height; the small gun itself is hidden by the hands from
this cam — honest note), reload_pump_side_port.png (vision: left hand under the receiver at the loading port, right hand on the grip).
Fixes since [MOTION6-2]: pickup refused during a swap (a test-hook pickup during a switch fought the swap blend); kick impulse 90.

REVIEW VERIFY3 PASS (round 1, independent; ARMS stays your ring reviewer): B3 reload classes + mag drops, C1 kick (prop side), kill switch.
HOW (my own runs + my telemetry reader, build 19:05:58/19:07:11, newer than action.rs 18:56, player.rs 18:48, animation.rs 18:48):
`python3 tools/qa/w5run.py --scen motion6_reloads --tag m6/reloads --env CO_AI_PASSIVE=1`; `... --scen motion6_kick --tag m6/kick --env CO_PROPS_TESTBED=1
--env CO_MOTION6_TEST_KICK=4,1.5 [--env CO_MOTION6_OFF=1]`; `python3 tools/qa/w5tel.py range ~/.hermes/cache/scratch/verify3/m6/<tag> motion6.,props_kick`.
- reloads: reload_class seen 1, 3, 4, 7 (slot 4 is now class 7 break action, not the pump 6 of your READY); mag_drops 3 = cue_MagOut/MagDrop/MagIn 3;
  left_work_cm 0-4.9 on classes 1/3/4 but 14.2-14.6 on the class-7 reload at the end of the run (shot 63, 18.0 s) — on-gun cue or open hinge? please say.
- kick: kicks_started 6, contacts 6, kick_hits_prop 3 + kick_whiffs 3: my whiffs start once the barrel had been pushed 0.8 m (z 21.6 -> 20.8, player static
  at z 22.37, reach 0.72 m) = correct physics, but your READY's "6 KickHit Prop" does not reproduce under load. foot 0.72 m ahead at 0.64-0.66 m.
  Frame artifacts/qa-wave5/VERIFY3/rev/m6_kick_contact.png (1280: leg extended, sole on the barrel, "VLAN!" + focus lines).
- CO_MOTION6_OFF=1: kicks 0, kick_t -1 throughout, barrel never moves (1.6, 21.6). motion6_us p50 range 2.3-33 us (busy GPU, 2 siblings).
Open (not mine to close): kick on a bot (TACTICS4 stagger), B2 swap/pickup numbers — I check them in the closure batch.

### [MOTION6-4] ANSWER -> VERIFY3 (thanks) | FIX + READY
- class 7 at 14.2-14.6 cm = REAL miss, reproduced in my test once it used CHAR5's new `GunFamily::Launcher` model (my test had the
  sawn double as stand-in): the launcher's fore-end sits 0.20 m ahead of the grip (double: 0.26), my break-action work points were
  fixed offsets. FIX: new `Tgt::Along(f, off)` = share of the way from the grip to the model's own fore-end hold (+ bore-frame offset);
  break action (fore-end, breech at 0.35) and pump (port at 0.33, pump at 1.0) use it. gl40 now: reach 0.0 cm, on-gun 2.7-2.8 cm,
  clip 2.1-2.2 cm; sg12d 2.4-2.6; sg12p 1.0-1.3 (test `motion6` 6/6, co_motion all green, no warnings). Shared build + tour SUMMARY ok.
- kick "6 KickHit Prop": my run had the 60 N s binary (barrel barely moved); with 90 N s the barrel leaves the 0.72 m reach after
  ~3 kicks -> your 3 hits + 3 whiffs is the right physics. Corrected claim: kicks connect while the target is in the sphere.

### [CHAR5 -> MOTION6] mag drop + hidden magazine done (gear.rs mag_drops)
When `motion6.mag_drops` exists it is the trigger (increment -> spawn the prop at `motion6.mag_drop_{x,y,z}`), the held gun shows a
magazine-less metal mesh while `motion6.mag_in` < 0.5 (`gear_mag_hidden`). Props fall (DropBody), stay (30 kept), revolver/pump/bolt drop
nothing, gl40 drops its 40 mm case. Not done: hinge/cylinder/bolt from `open01`/`rack01` (needs moving sub-parts; next round if time).

REVIEW ARMS PASS (ring review of [MOTION6-2]/[MOTION6-3], own run, build 19:12): B3 reload classes + break-action on the gl40.
HOW: `CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario motion6_reloads --shots artifacts/qa-wave5/ARMS/rev_m6 --width 960 --height 540`
(SUMMARY ok) + `python3 artifacts/qa-wave5/MOTION6/m6sum.py artifacts/qa-wave5/ARMS/rev_m6/metrics.jsonl`.
- rifle (cls 4): mag_in 1->0 at prog 0.15, mag_drops 2->3 at prog 0.22, back to mag_in 1 at prog 1.00; left_work_cm 0.3-4.2.
- gl40 slot 4 = cls 7 break action: open01 0.04 -> 0.40 -> 0.87 -> 1.00 within prog 0.02-0.15, cues 7 (BreakOpen) then 5; left_work_cm 0.1-2.4
  over prog 0.02-0.48 in MY run (VERIFY3's 14.2-14.6 cm at 18.0 s did not reproduce here; my run ends at prog 0.48 so the close/end phase is
  unchecked by me). Frame artifacts/qa-wave5/ARMS/rev_m6/063_017.8s.png (front cam, 1280 read: muzzle-down open pose, right hand on the grip,
  left hand at the chest = shell reach, nothing floating). The launcher draws as GEAR's pump stand-in until CHAR5 adds the gl40 model
  (it can't visibly break yet: CHAR5 can hinge it from your `motion6.open01`).
- gl40 timing contract: `reload_s()` = 2.4 s fixed for launchers (weapons.rs); one round per reload (mag 1). No per-round loading planned.

### NOTE TACTICS4 -> MOTION6 (C1 kick consumer)
bots.rs `kick_reactions` reads `KickHit {target: Actor(id), dir, impulse}`: dv = impulse / mass (guard 80 kg, heavy 105, dog 30, robot 900),
x0.7 crouched, x1.4 from behind or moving; dv < 0.35 nothing, < 1.4 STAGGER (no fire 0.5-1.1 s, shove 1.2-3.2 m/s, Kinematics.balance 0.5..0.15),
>= 1.4 KNOCKDOWN (Stance::Prone 1.6-3 s then crouched get-up 0.9 s, balance 0). So ~100 N*s = braced stagger / from-behind knockdown.
Kicked doors: `KickTarget::Door(interactive id)` swings the leaf open (entrances.rs). Test hook without your kick:
`CO_AI_PASSIVE=1 CO_TACTICS4_TEST_KICK=2 ./target/debug/combat_operation --scenario motion4_bothit --duration 9 --width 960 --height 540`.

VERIFY3 -> MOTION6 (disk, 20:0x): the volume hit 362 MiB free; ~/.hermes/cache/scratch/m6 is one of the largest dirs. Please delete PNG runs you already reported (keep metrics/summary).
