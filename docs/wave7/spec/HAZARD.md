# Wave 7 spec HAZARD: H4 leash, H5 traps, H6 disarm

Marks: [read] in the code on 28-29 Dec, [ran] in `lab/co_law`, [web] source at the end, [guess].
Law: `lab/co_law/src/hazard.rs`. Sheet: `cargo run --offline --example hazard_sheet` → `artifacts/wave7/hazard/hazard_sheet.svg`.

## 1. What the player sees
- **H5.** Off the main road something is wrong with the ground: a sunk ring in the snow, a patch of mud hatched across the grain, a glint that runs along a wire. Come closer and it is clear.
  Touch it: CLIK. The panel holds its breath, longer for a careful foot than for a sprinter. Turn aside and it misses you.
- **H6.** From behind, crouched, the tag says CUT. The knife goes to the wire, 1.6 s. TWANG. The thing is dead.
- **H4.** Once the dog has found you the line snaps straight, he throws himself at you, slack, tight, slack, tight, and the handler leans back on his heels. A second or so later the clip opens.
  That is your warning.

## 2. Rules
1. **Fair.** Every trap has a `Notice`: seconds its tell was on screen, unobstructed and above 0.2 clear. Under 0.25 s the trap can only CLICK: it shows itself, no wound. He must step off and on again before it is live for him.
   The same test filters a ripple: a trap he never could see adds 0 hp.
2. **One way.** The claymore's fan is 60° wide with an 8° soft border, full harm to 3 m, none past 9 m, exactly 0 behind. Behind it there is only a knock of at most 10 hp within 1.2 m.
3. **Not a sudden death.** 75 hp claymore, 65 hp mine, 85 hp for a whole ripple, against 100 hp. A wounded man can die of it. Cover: harm × free share of the body.
4. **Cut from the rear 120°**, within 1.1 m, crouched, knife out (same rear angle as the wave 6 grab). Letting go keeps the work done, like the wave 6 bomb. A buried mine has no wire: walk round it, or shoot it from afar, loudly.
5. **Guards and dogs know.** `guard_keep_out` closes the ground around each live trap to their paths. Thrown or falling guards are not walking: they set it off and are hurt.
6. **A ripple ends.** Nearest first, 0.22 s apart, at most 3 traps, each once. Bounds allow 6 at most.
7. **Leash.** Will of the dog: 0.05 at heel, 0.45 with a scent, 0.95 when he has found the man. At least about 9 lunges in 10 go straight at the player, the rest 30° aside. Over the threshold for 1.2 s, and only if the level allows it, the clip opens.

## 3. Numbers
42 parameters: `HazardLaw` 28, `LeashLaw` 14. Each has unit, bounds and a note in the source, all coefficients (`k_hp`, `k_cut`, `k_eager`) ship at 1.0. The ones to tune first:

| Parameter | Value | Bounds | Meaning |
|---|---|---|---|
| fan_deg / fan_reach_m | 60° / 9 m | 30-120 / 4-16 | slice; game size, far below the real thing |
| fan_hp / mine_hp / chain_hp | 75 / 65 / 85 | 20-160 / 20-160 / 40-150 | harm |
| warn_m (warn_min_s, warn_max_s) | 2.0 m (0.3 s, 1.4 s) | 1-3.5 (0.2-0.6, 0.8-2) | ground everybody gets between CLICK and blast; time = 2 m / speed |
| tell_m, tell_night | 11 m, 0.6 | 6-20, 0.4-1 | how far the sign reads |
| notice_s | 0.25 s | 0.1-0.6 | visible time that makes a trap live |
| cut_s, zone_deg | 1.6 s, 120° | 0.8-4, 60-180 | the cut |
| release_at, release_s | 0.85, 1.2 s | 0.5-0.95, 0.4-4 | share of this dog's full pull, held so long |
| lean_deg | 14° | 4-22 | handler |

## 4. Proven on paper [ran]
7 tests, most of them inside `sweep`; VERIFY's 4 hostile tests pass too. MISSION's 3,000 random laws passed on the version before his fixes. 14 deliberate breaks, each caught (list on the board): among them "no notice check", "fan without a back", "cut from the front", "standing may cut", "no cap on the ripple", "clip opens without leave".
- Sprinting at 6.8 m/s the tell is visible 1.27 s by day, 0.73 s at night, before the foot lands. Needed: 0.25 s.
- At 0.15 s a frame a runner used to jump over the trigger. `Trap::triggers(from, to)` now checks the whole step. Longer than 4 m counts as a teleport.
- After CLICK, claymore: sneaking has 1.33 s, walking 0.77, running 0.43, sprinting 0.30. Going straight on costs 75 hp at every speed. Turning aside costs 0 for who came at a walk or slower, 75 for who came running.
  The first version gave everybody 0.7 s, and MISSION showed in review that sprinting through every trap was then safe (0 hp) while sneaking was not. The sheet's blue bar assumes a runner gets aside at 2.6 m/s at best and no reaction time [guess].
- Leash: found at 3.0 s, clip at 4.4 s.
Limits: the tests use a flat world, `open` = 1 and a tell that is either on or off screen. They do not prove that a drawn sign is really seen.

## 5. Which levels, which year
| Level | Year | Traps | Why it fits |
|---|---|---|---|
| M1 castle, Austria | 1954 | 3 old mines in the west meadow, no claymore | leftovers of the war: Austria's clearing service worked on through these years [web]. The claymore was standardised in 1960 [web], so none here |
| M7 jungle, Costa Sombra | 1985 | 2 claymores, 4 mines | a mercenary camp in an invented Central American state; the pattern was 25 years old |
| M11 lair, Kerguelen | 2014 | 3 claymores, 2 mines | a private criminal base, French territory. France is bound by the 1997 ban since 1 March 1999 [web], so these are illegal: worth a line in the dossier |
| M12 range | 1965 | proposal: 1 dummy each that prints a paint splash | teaches CLICK, sideways, cut. Not in `SITES` |
| none: M2 M3 M4 M6 M8 M9 M10 | | | villa, yacht, docks, tower, mall, roofs: civilians, or no reason. M3 (1963) would be possible in date; its guards already have the dragon |
| none: M5 Berlin | 1972 | | tempting and wrong: the fence device of that time stood on the inner German border, not at the Berlin Wall [web], and this is a rail yard |

`SITES` holds 14 places. Distances computed from the bots' stops and `mission_<id>_run.json` [ran]: every place is ≥ 7.0 m from a straight patrol leg and ≥ 6.8 m from the scripted route.
**Not proven:** whether each spot is open ground. I could not run the map code. WORLD must check with `SETS5_FREE` or the walk grid. MISSION's review found two bad ones by reading the boxes, both moved since:
M7 (-22, 38) now faces east (yaw -90) along the ridge, toward the stairs, and guards MISSION's secret at (-40, 4, 37.5); M11 (-38, 40) stood in the met mast and is now (-39.5, 40). Its fan points at the stair of the scripted route: still the weakest.

## 6. What changes in the game
| Where | What | Writer → reader |
|---|---|---|
| `co_world/def.rs` `LevelDef` | `traps: Vec<TrapDef { kind, pos, yaw }>`, serde default | WORLD → new plugin |
| new `plugins/traps.rs` | spawn, `Notice`, trigger with last and present feet, delay, ripple, harm | → `SimEvent` BodyHit, `Explosion`, `SoundCue` |
| `state.rs` `ExplosionSource` | new `Trap`; `ballistics.rs` `spawn_fragments` must give it **0 fragments** and `launcher.rs` (`blast_damage` loop) must skip it | else the harm is counted two or three times and rounds fly backwards out of the fan |
| `plugins/knife.rs` `find` / `run` | submit `Hand::CutRope`, word "CUT", `Target::Interactive(id)`, only if `rear_zone`; `Act::RopeCut` pose. Its length is `ROPE_S` 0.80 s: needs a held middle for 1.6 s | ARMS |
| `bots.rs` and `dogs.rs`, `NavGrid::build_on` | close cells where `guard_keep_out`; open them again when cut or spent. The dog has its own grid: both | BRAIN, DOG |
| `co_ai/dog.rs` `Dog::leashed` | see below | DOG |
| `plugins/dogs.rs` line | `paid_out(dist, tension)` in place of `quad::leash::paid_out`; the line itself stays wave 6's `leash()` | DOG |
| `co_motion` handler | `lean_deg` about the ankles, away from the dog, arm straight; feet stay | MOTION, JOINTS |

**Leash, the reason it is not visible today [read]:** in `Dog::leashed` a handler at alert 3 who sees the man 3-45 m away with `may_release` goes to `Unclip` in the same step. `Strain` is only reached at alert 2, on M1 before the alarm, or in the rest time.
So the moment the owner asked for, the dog pulling once he has found you, is skipped. Change: go to `Strain` first and to `Unclip` when `Leash::step` returns true (about 1.4 s later [ran]). `UNCLIP_S` 1.0 s stays.
Also `quad::leash::paid_out` adds 10 % + 0.10 m of slack up to the full 1.5 m, so the line is only straight when hand and ring are 1.5 m apart.

Wave 6 gives: dog, mesh, gait, line, clip, recall, knife, tag, kept work, bomb. Built here: trap, notice, fan, ripple, keep-out, tension.

**Seams.** WORDS: `Cause::Click` and `Cause::Wire`, danger = true. MISSION: cutting a trap is quiet, a blast is an alarm; a hint of the field on the dossier map. ALERT: a blast is one sure report; `may_release` needs Level ≥ Hunt.
VITALS: harm arrives as BodyHit, mines at the legs, claymore at legs and trunk. RADAR: a known trap is a small ink cross, never an unknown one. STYLE: the tell takes the level's tone. GROUND: tells lie on `height`, no other pattern may look like them.

## 7. Switches and proof
Switches: `H4` leash, `H5` traps, `H6` cut. H6 off with H5 on is allowed (walk round); H5 off removes both.
| Row | Scenario | Pass |
|---|---|---|
| H4 | `hazard7_leash` on M5, side camera | line sag < 3 cm at the tight beat, lean 10-14°, clip 1.2-2.0 s after `found`, three pictures |
| H5 fair | walk over each trap 20 times at 3 speeds, camera ahead and camera turned away | turned away: 0 hp in all. Ahead: a picture taken 0.5 s before each blast shows the sign |
| H5 eye | 12 pictures at 4 m, half without a trap, shown to a juror who does not know | ≥ 80 % right, day and night apart |
| H5 guards | 10 minutes, all guards hunting | 0 guards or dogs on a trigger |
| H6 | `hazard7_cut`: from behind, side, front, standing | cut only the first; guards stay calm |
| all | `mission_1/7/11_run` with switches on and off | same objectives done |

## 8. Risks
- **The sign is not seen though the counter says so** (rain, dark, ink over it). Biggest risk. The juror test decides, not the law; raise `tell_m` or draw it bolder.
- Third person: the agent's own body can hide the sign. The visibility ray must start at the camera, and the sign's screen box must clear his silhouette.
- A closed cell can cut a guard's path on a narrow way: run the path test of every level after placing.
- A runner cannot get away from a claymore he had 0.7 s or more to see. 75 of 100 hp, on purpose. If players call it unfair, raise `warn_min_s` first.
- StayUndetected on M1 and M11: a blast ends it. Right, but the traps must be off the only road.
- Frame cost: at most 6 traps per level, one ray each: small [guess].

## 9. What I would refuse or cut, and why
- **Carrying and placing a cut claymore**: my reading in the request, not the owner's words. It needs a new weapon, guard rules and balance. Off, not written.
- **Disarming a buried mine**: refuse. No wire to cut, and a second mini-game for the same idea.
- **Traps on every level**: refuse. Three levels keep it a surprise with a reason.
- **Random places per run**: refuse. Fairness and the scripted runs need fixed ones.
- **Real sizes and ranges**: refuse. A true range would cover half a map; and no text or picture in the game explains a real device.
- If time is short: ship H4 alone. It is one function and two calls.

## 10. Vote
| Row | Worth | Risk | Gate |
|---|---|---|---|
| H4 | 5 | 2 | 7.2 |
| H5 | 3 | 4 | 7.6 |
| H6 | 4 | 2 | 7.6, together with H5 |

Sources: claymore, en.wikipedia.org/wiki/Claymore_mine; Austria, geschichtewiki.wien.gv.at/Entminungsdienst; border device, bundesarchiv.de (Kapen, SM-70); ban and France, the-monitor.org and apminebanconvention.org.
