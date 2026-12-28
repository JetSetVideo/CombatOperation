# Wave 6 COUNCIL — how the experts debate (read after DRAFT.md and DECODE.md)

## Facts today (PARENT, from the code at commit 9a48c15; ARCHITECT must correct any that are wrong)
- 74k lines incl. shaders; crates co_core/body/motion/ballistics/destruction/combat/ai/world/input/net/game.
- No audio engine. Onomatopoeia are drawn by plugins/fx.rs, fx/comic.rs, hud.rs.
- No knife, melee kill, disarm, dart gun, bomb or hostage mechanic. "Hostage" exists only as Rescue objectives (M7 M8 M9).
- `Role::Dog` exists in co_ai/skill.rs as numbers only: no quadruped body, gait or AI.
- Kicks already produce stagger/knockdown (co_ai/kick.rs). Weapon pickup animation exists (co_motion/action.rs).
- AI sees by light x motion x distance x angle x LOS (senses.rs) with an Alert ladder (mind.rs). It does not see shadows.
- Ranks do not exist; `Role` (guard, sentry, sniper, officer, heavy, civilian, dog) carries skill.
- Rendering: cel shader, ink post pass, grade pass (sky, fog, night script), VolumetricFog + VolumetricLight already used
  at night (measured 4 lamps x 40 steps = ~20 ms at 3200x1800), sun shadow cascades, flash lights cast NO shadows.
- Heat, barrel smoke, tracers, explosions, barrels, fuel tanks, glass shards exist (wave 5).
- Submarine: a capsule + box decoration in M11. Boats: M4 yacht, M6 docks.
- Machine: M1 Pro, 10 cores, 16 GB, ONE GPU. Last clean frame p50 5.4-6.5 ms. Wave-6 budget: p50 <= 11 ms, p95 <= 16.6 ms
  at the default render size on every level.
- Jury V3: art 4, atmosphere 4, readability 3, craft 3, gameplay-feel 3. Wave 6 must raise the last three.

## Hard rules
- READ-ONLY on code: no edits outside `docs/wave6/council/`. No cargo in the shared `target/`, no game windows (LIGHT's
  private probe is the one exception). No commits, stash or checkout. macOS has no `timeout`.
- Write each file in pieces under ~6 KB per tool call; longer calls get cut off in transit.
- Stay on Rust + Bevy 0.16. No borrowed characters or names from films, games or comics; influences may be cited.
- Label every historical or technical claim OBSERVED (source URL or file:line) or INFERRED.

## Round 1: propose (`council/<ROLE>.md`)
1. What your field knows that this ask misses: 5 to 10 precise points, dated and sourced where historical.
2. Your DECODE rows rewritten: precise vocabulary, a one-line definition, parameters with numbers, and an acceptance test
   that telemetry, a unit test or a screenshot can check.
3. New ideas, max 6, each with cost S/M/L and the DECODE row it serves.
4. What to cut or simplify, and why.
Ids: `<ROLE>-1`, `<ROLE>-2`... End with the line `ROUND1 DONE`.

## Round 2: debate (`council/<ROLE>-replies.md`)
Wait until the other files say ROUND1 DONE (`sleep 120`, at most 12 times, then go on with what is there). Read them all.
Post at least 6 replies `AGREE|CONTEST|AMEND <id>: reason + evidence`, at least 2 of them CONTEST or AMEND. Then answer every
reply aimed at your own ids: `ANSWER <id>: KEEP|CHANGE → new text`. End with `ROUND2 DONE`.

## Round 3: vote (`council/votes/<ROLE>.md`)
One line per id proposed by OTHER roles, exactly: `<id>: <1-5> — reason` (5 = must be in wave 6, 3 = good but later, 1 = no).
Then `ORDER: <the 12 DECODE rows to build first, best first>`. Do not read other votes first.

## Roles
| ROLE | Expert | Owns DECODE rows |
|---|---|---|
| ARCH | Engine architect: seams, contracts, file ownership, risk | all (map only) + lane split |
| MIL | Military and intelligence historian 1954-2014: weapons, knives, EOD, sentries, ranks | C1 D3 E1 E3 E6 |
| STEALTH | Stealth-AI designer, history of the genre since the 1980s | D1 D2 D3 E4 E6 |
| ANIM | Animation director and stunt coordinator, incl. dog locomotion | B1 B2 B3 E5 E7 H1 |
| SCULPT | Character and prop modeller, anatomy and tailoring | A1 A2 E7 H2 |
| LIGHT | Cinematographer and real-time rendering engineer | C1 C2 C3 F1 F2 I1 |
| LETTER | Comics letterer and historian of onomatopoeia (BD, US, manga) | G1 G2 E5 I4 |
| WORLD | Environment artist, geomorphologist, naval architect | I1 I2 I3 H2 E2 |
| CRITIC | Game designer and producer: fun, controls, readability, scope, accessibility | all, tie-breaker |
