# BALANCE handoff (wave 6, round three)

PLAY = keys pressed in the real game, private build. TEST = a test. UNPROVEN = not run. No git writes.

## 1. Alarms on M4 and M7: the cause is not a row
**Each 0.4 m stair tread was a fall.** Going down stairs the agent left the ground on every tread and landed louder than a sprint. Guards up to
24 m away heard it, also with every row OFF. The rows only shift the guards' beats, so they decide whether somebody is near.
The premise "quiet with ALL off" does not hold: M7 rings with OFF=ALL in `gate61/pairs_1.jsonl`, 2 of 2 (291 and 294 s, at the same stairs).

**The fix is in `player.rs` (MOTION's file) and is NOT in the shared tree: PARENT, please apply `artifacts/wave6/player_stairs.patch`.**
A step down of up to 0.55 m keeps his feet on the ground; a higher ledge is still a fall. Two tests in the patch. It has no off switch: with
rows off, play then differs from today on stairs.

| Mission, CO_W6_ON=ALL | without the patch | with the patch |
|---|---|---|
| M7, to 300-312 s | mine: rang 0 of 2; WORLD2's `n1`, an earlier build, about 18 ms: rang 2 of 2 (293 s at the foot of the hut stairs, 183 s guard 111 on the trail) | rang 0 of 3 |
| M7, guard 108 at the hut stairs, 2.7 m away | peak level 0.79, 2 of 2 (0.80 sends him for the alarm) | peak level 0.00, 3 of 3 |
| M4 | rang 2 of 4 (192 and 222 s) | rang 0 of 3 |
Median frame 9 to 21 ms. Two of the four M4 runs without the patch were cut at about 200 s (one of them is the 192 s alarm). One more M7 run
without the patch rang at 181 s (guard 111); its frame time was lost when two of my queues overlapped, so it does not count.

Rows on M4, without the patch, one run each: only I3 on = quiet; all but I3 = quiet; OFF=ALL = quiet, but guard 103 goes from 0.18 to 0.51 on the
same landings at 184 s. So no row was found guilty. The other rows were not switched off one by one: the noise is there without any of them.

Not cured by the patch:
- M7 with OFF=ALL still rang, 1 of 1 (291 s): guard 108 walks into the hut and meets the agent at 0.1 m. That is his beat, not a noise.
- The meeting with guard 111 at 181 to 183 s did not come back in 3 runs, but nothing was changed about it. It hangs on where his beat stands.
- M2 rings at 78 s with and without the patch (a guard sees the agent in the light). M8: see "M8" below.

## 2 to 4, in the shared tree
| # | What | Where | TEST | PLAY |
|---|---|---|---|---|
| 2 | Leaves hide both ways, fading with depth (1 m lets 37 % through); never nearer than 3 m, never in Combat; sound and bullets pass | `co_ai/senses/foliage.rs`, `co_world/grown/foliage.rs`, `bots.rs::veil` | `leaves_hide_the_agent_too` + 5 | `brain6_leaves`: S3 off, seen and alarm at 11.2 s, 2 of 2; on, peak sight 0.067 -> 0.002, no alarm, 2 of 2 |
| 3 | Shot and strike heard within 1 s: he turns to the shooter; to the hole if he could not hear the shot | `bots.rs`, `shot_at` | `he_turns_to_the_shooter_not_to_the_hole` | UNPROVEN |
| 4 | A prisoner the agent lets go flees and tells nobody. One who tears himself loose may still ring. Any man without a gun stays below Combat | `bots.rs`, `bots/six.rs`, `knife/run.rs`, `mind.rs::at_most` | `a_released_prisoner_flees_and_rings_nothing` | `brain6_release`: gives up, held, let go, runs 55 m, sits, no alarm, 3 of 3. Old build: alarm at 3.1 s, 2 of 2, already at the disarm |

- Off switch `CO_W6_OFF=S3` for item 2. It is ON by default, not tied to a gate. Items 3 and 4 have no switch of their own (4 needs E3/E4 open).
- M7: of the 399 sight lines only the player lost, the guard is now blind on 244, dimmed on 151, clear on 4.
- On the scripted M7 route the leaves never decided anything (0 views denied): HERO is right about that.
- `CO_AI_LOG=1` prints every change of a guard's state with cause, sight, hearing and place.

## Tests
Both lanes' files plus the patch, whole workspace: 891 passed with rows closed, 891 with `CO_W6_ON=ALL`. For items 2 to 4 seven single changes were
undone one at a time in a copy, for the stairs one. The named test failed every time, as it should.

## Found, not fixed, for the PARENT to decide
1. **Guards are blind in the dark even at arm's length.** M4, 204 to 210 s: guard 103 walks 3 to 0.5 m behind the crouched agent, looking at him,
   level 0.00. Crouched and sneaking at light 0.05 he scores 0.035 at 0.5 m; the floor is 0.04. Old rule, no row. M4's quiet runs rest partly on it.
2. Solid-looking props without a collider still hide guards one way: thatch roof on M3 (272 lines), crates on M4 (108). The ruling named foliage only.
3. The HUD's SEEN bar ignores leaves: about two thirds full while nobody can see him (`artifacts/wave6/balance/s3_players_view_from_the_bush.png`).

## M8
With every row on, M8 rings at 330.0 s with the patch and at 330.5 s without it (one run each): the level's bomb (row E1) goes off at 312.5 s because
the scripted route never defuses it, and the blast wakes the guards. With `CO_W6_OFF=E1` and the patch: quiet to the end (344 s, one run). The route
is as it was; whether the script should defuse the bomb is the PARENT's call.

## Review of HERO (my own runs on the merged build)
| What | Run | Verdict |
|---|---|---|
| Agent's one-piece skin | `hero6_views`, 15 pictures: front, side, back, aim, crouch | no gap, shoulders right: accepted (man; woman not run by me) |
| He holds a guard | `arms6_grab` | arms and gun fit: accepted |
| Dog at night, from the front, about 13 to 10 m | `hero6_dog12` | eyes, collar, outline read as a dog: accepted |
| Dog at 12 m in the play view | `hero6_dog12_play`, 4 of its pictures | I could not make out the dog in them: NOT PROVEN |
| Guards' guns in the guards' rim, hit boxes | his tests only, in the 891 | not looked at by me |

## Reproduce
`artifacts/wave6/balance/run.sh TAG MISSION MAXS CO_W6_ON=ALL` (mission) and `scene.sh SCENARIO N BIN ENV...` (scene). Both expect a build under
`~/.hermes/cache/scratch/w6/balance/`; change `W`. Scenes: `CO_BRAIN6_GUARD=-10.8,14.2,90,2.5 CO_ARMS6_START=-19.8,14.2,-90` for `brain6_leaves`,
`CO_BRAIN6_RANK=0 CO_BRAIN6_GUARD=35,7,0,2.5 CO_ARMS6_START=38.2,6.4,90` for `brain6_release`.
