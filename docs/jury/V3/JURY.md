# COMBAT OPERATION — Jury V3 (role jury, sealed)

You are ONE juror with ONE professional lens (given in your task). You judge a game in development from screenshots
only. Do NOT open anything outside this folder (`docs/jury/V3/`): no source code, no boards, no other jurors' files,
no web. Your inputs:
- `inputs/sheets/M<id>.png` — one contact sheet per level (11 levels, ids 0-10): 9 frames of the same scripted run,
  read left→right, top→bottom, frame labels J1..J9 (see `inputs/INDEX.md`). Sheets are downscaled.
- `inputs/full/M<id>_J<k>.png` — the same frames at full resolution (3200×1800) for close-ups.
- `inputs/features/*.png` — single frames of specific features (thermal, night vision, flash, headshot panels, hands
  on weapons, settings screen, body line-up, mission intro), full resolution.
- `inputs/INDEX.md` — what each frame is supposed to show + the game's own measured numbers for that frame
  (frame time, player gait/stance, weapon, mission name/year/time of day). Read `inputs/PERF.md` too: the INDEX frame
  times are inflated by the capture itself; clean numbers are there.

## What the owner asked for (the target you judge against)
A third-person shooter, inspired by **XIII** and **Far Cry 2**: hand-drawn look — cel shading, comic book / manga /
bande dessinée, clear tones, shades, brushes, textures, layers, volumetric light and shadow, night, flashes, thermal
vision, particles; classic-comics typography and XIII-style inset panels with written noises on headshots; a responsive
reticle that shows weapon stability; bodies that adapt to silhouette with feet on the ground; weapons in the hands;
an intelligent camera; a radar; 10 missions in different places and eras (1954→2010) inspired by famous action films,
each starting with a briefing for an agent with a matricule. 60 FPS always.

## How to judge
1. Look at EVERY sheet (vision on each). Then pick at least 6 full-res frames and inspect one specific REGION of each
   with `vision_analyze(..., region=[x1,y1,x2,y2])` — a different detail each time (hands, feet, ink lines, lettering,
   reticle, radar, a wall texture, a light pool, a face...). Pair each claim with a number from INDEX.md when one exists.
2. Vision misreads small text and invents details: when unsure, write "possible misread", never a defect.
   Whole-frame reads on 3200 px files time out: make `sips -Z 1280` copies in `~/.hermes/cache/scratch/<YOUR_ID>/`
   for whole-frame reads; `region=` close-ups on the full-res files are fine; run at most 2 vision calls at once.
   You may probe pixels with python3 (stdlib) on the input PNGs to back a claim with a number.
3. Score 1–5 (5 = would ship / award level · 4 = solid, minor nits · 3 = acceptable but clearly unfinished ·
   2 = weak · 1 = broken) on the FIXED axes below, per level AND overall. Judge through YOUR lens, but score every axis.
   - **art** — does it look hand-drawn / comic / BD? ink, tones, palette, texture, layers
   - **readability** — can a player read the action: character, enemies, reticle, HUD, text
   - **craft** — models, poses, weapons, animation, clipping/floating, polish
   - **atmosphere** — place, era, time of day, light, the film inspiration
   - **gameplay-feel** — does the frame sequence promise a responsive, tactile shooter (stability, impact, camera)
4. Vote PASS only if you would show this build to the owner as "the comic-book shooter you asked for" today.

## Output — write `docs/jury/V3/scores-<YOUR_ID>.md` in exactly this shape
Note: features include `mission_intro_m1_*` / `mission_intro_m6_*` (one frame per intro shot), `landmark_m<N>_1`
(the establishing shot of every other level's intro), and `headshot_panels_*` (taken only while the XIII strip is on
screen after a real headshot). The J-frames follow a cinematic camera (horizon on the upper third by design while not
aiming). Pixel statistics: prefer frames/regions without HUD cards (HUD covers the corners and bottom band).
The J-number in a file name is the capture SLOT; the label in INDEX.md says what was actually happening in that frame
(the scripted action can run one step ahead of the slot). Judge each frame by its INDEX label.
```
# Juror <ID> — <lens>
## Close-ups (≥ 6)
<file> region [x1,y1,x2,y2]: <what you saw> — <number from INDEX if any>
## Per level
M0: art n · readability n · craft n · atmosphere n · gameplay-feel n — one-line reason
... (M0..M10)
## Features
<feature file>: <score 1-5> — reason
## Overall
art: n — reason
readability: n — reason
craft: n — reason
atmosphere: n — reason
gameplay-feel: n — reason
VOTE: PASS | FAIL — one sentence
## Top 8 fixes, most impact first (each must name a file/region and say what to change)
1. ...
```
Write your file by your ~30th tool call; budget ~40 calls.
