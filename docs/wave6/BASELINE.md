# Gate 6.0 baseline: every scripted mission once

Recorded 28 December 2026, 17:03 to 17:31, on the build after CORE step 1 (data and light truth) and before steps 3 to 5.
Binary `artifacts/perf/bin/w6core/step1`, 960x540, two or three missions at a time on one GPU, other lanes compiling meanwhile.
Logs `artifacts/qa/w5/missions_base1.log`, traces and shots `~/.hermes/cache/scratch/verify3/base1/m<id>/`.
Repeat one: `tools/qa/w5mission.py TAG ID --bin BINARY` under the GPU lock. Rebuild this table: `tools/qa/w6baseline.py`.
The `step1` binary reads the live shaders: it only starts while `grade.wgsl` and `flash.wgsl` lack the `muzzle_cols` tail added in step 5.

| Mission | Before (step 1 build) |
|---|---|
| M1 | completed, 235 s, B, alarm, 4521 pts |
| M2 | completed, 283 s, B, alarm, 4218 pts |
| M3 | DEAD, 70 s, F, alarm, 400 pts |
| M4 | completed, 249 s, A, no alarm, 5382 pts |
| M5 | completed, 279 s, B, alarm, 5236 pts |
| M6 | completed, 332 s, B, alarm, 4198 pts |
| M7 | completed, 448 s, B, no alarm, 5449 pts |
| M8 | completed, 343 s, A, no alarm, 5333 pts |
| M9 | completed, 352 s, B, alarm, 4169 pts |
| M10 | completed, 424 s, C, alarm, 3623 pts |
| M11 | DEAD, 192 s, F, alarm, 1400 pts |

## How to read it

- **M1, M4, M5, M7, M8 match wave 5** (`missions_fin3.log`: 235 s B, 249 s A, 279-281 s B, 447 s B, 345 s A). Step 1 did not move them.
- **M10 completes for the first time.** It used to stall at the 1.5 m gap near (-31.75, 4, 36.75) (VERIFY3-8). Six plank bridges, and the
  route no longer jumps.
- **M3 dies, and it also dies on plain HEAD** (8c67145 built apart, `missions_head3.log`: 90 s, F, alarm). An alerted guard raises the alarm
  about 28 s into the route. No older scripted M3 result was found, so this route has probably never survived. Not a regression, not fixed.
- **M11 has its first scripted route** (`routegen 11`). It reaches 2 objectives, then the agent is shot at (-5, 2.4, -1). No older result exists.
- M2, M6 and M9 had no older scripted result either; this is their first record.
- One run per mission. Agents do not shoot in these scripts, so kills are 0 everywhere and combat is not covered.

## After gate 6.0 (step 6)

Recorded 17:38 to 18:45 on the full build. Tags: `after1` (binary `step5`), `after2`, `rep1`, `rep3`, `rep4` (binary `final`). The two binaries differ
in M11's water sheet, a test hook and the guard for an empty lamp list. More than one line in a cell = more than one run.

| Mission | Before (step 1 build) | After (gate 6.0 build) | Same outcome |
|---|---|---|---|
| M1 | completed, 235 s, B, alarm, 4521 pts | completed, 235 s, B, alarm, 4522 pts | yes |
| M2 | completed, 283 s, B, alarm, 4218 pts | completed, 282 s, B, alarm, 4219 pts | yes |
| M3 | DEAD, 70 s, F, alarm, 400 pts | completed, 231 s, C, alarm, 4031 pts<br>DEAD, 77 s, F, alarm, 400 pts<br>DEAD, 78 s, F, alarm, 400 pts | NO |
| M4 | completed, 249 s, A, no alarm, 5382 pts | completed, 248 s, A, no alarm, 5384 pts | yes |
| M5 | completed, 279 s, B, alarm, 5236 pts | completed, 278 s, B, alarm, 5238 pts | yes |
| M6 | completed, 332 s, B, alarm, 4198 pts | completed, 357 s, C, alarm, 3761 pts<br>completed, 358 s, C, alarm, 3760 pts<br>completed, 358 s, C, alarm, 3761 pts | NO |
| M7 | completed, 448 s, B, no alarm, 5449 pts | completed, 447 s, B, no alarm, 5449 pts | yes |
| M8 | completed, 343 s, A, no alarm, 5333 pts | completed, 344 s, A, no alarm, 5332 pts | yes |
| M9 | completed, 352 s, B, alarm, 4169 pts | completed, 351 s, B, alarm, 4169 pts | yes |
| M10 | completed, 424 s, C, alarm, 3623 pts | DEAD, 301 s, F, alarm, 1400 pts<br>DEAD, 298 s, F, alarm, 1400 pts<br>DEAD, 297 s, F, alarm, 1400 pts | NO |
| M11 | DEAD, 192 s, F, alarm, 1400 pts | DEAD, 192 s, F, alarm, 1400 pts<br>DEAD, 196 s, F, alarm, 1400 pts | yes |

**Eight missions keep their outcome: M1, M2, M4, M5, M7, M8, M9, M11.** Objectives now need the key: 14 of 14 scripted presses
landed on a tag (`ctx_hand`), 0 hit nothing (`ctx_hand_void`). `ai_sun_err_deg` was 0 in all 11 missions.

- **M6, B to C: not a regression.** Plain HEAD gives the same 357 s, C, one hit of 12 (`missions_headr1.log`). The baseline run was the odd one.
- **M3: dies in every run but one** (HEAD 90 s; step1 70 and 78 s; final build 77 and 78 s; once completed in 231 s). The route is too exposed.
- **M10: changed by this gate, and the scripted run now dies.** All runs, same roof, same shotgun guard:

| Build | Guard already in Combat at 260 s | Survived |
|---|---|---|
| step1 | 3 of 3 | 2 of 3 |
| final | 0 of 3 | 0 of 3 |
| final, but entering bots left out of `snapshot_bots` (throwaway) | 3 of 3 | 1 of 3 |

  Cause: `snapshot_bots` now also lists bots that are still making their entrance (council ARCH-1: "same patch repairs `Entering` bots").
  Most likely guards no longer take the noise of their own reinforcements for an enemy; the mechanism inside is inferred, the effect is measured.
  They stay calm, the agent walks into two of them unwarned, and one burst takes 82 to 96 health. That burst also killed him in 3 of the 6 other runs.
  **Open decision for the parent:** keep the repair and give M10's route or that guard a fix (my advice), or add `Without<Entering>` to the
  query in `snapshot_bots`, which brings the old behaviour back.

Not covered: combat by the player, pad input on a real pad, frame time (other lanes were compiling, so no timing here is valid).
