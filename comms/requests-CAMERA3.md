# requests-CAMERA3 (to PARENT)

## R1 — tools/jury/reel.py: pick intro frames by the camera's shot telemetry (G7 "3 distinct intro shots")
V2's `mission_intro_m6_1/_2` were the SAME shot (both inside shot 1: the reel keeps every 2nd frame of
`camera_intro.json` = t 2.6 / 4.6 / 6.8 s, while the intro starts when the briefing closes, ~1-2 s, and shot 1 lasts
3.4 s). The pixel delta 17 % that J12/J16 measured is a sampling artefact. The harness metrics carry
`counters.camera_intro` (1/2/3 = shot playing). Exact replacement in `tools/jury/reel.py`, inside the FEATURES loop:

anchor:
```
            step = max(1, len(have) // keep)
            for i, l in enumerate(have[::step][:keep], start=1):
```
replacement:
```
            if name.startswith("mission_intro") or name.startswith("landmark_m"):
                # CAMERA3: one frame per intro shot (middle frame of each camera_intro value 1/2/3)
                by = {}
                for l in have:
                    k = int((l.get("counters") or {}).get("camera_intro", 0) or 0)
                    if k > 0:
                        by.setdefault(k, []).append(l)
                picked = [v[len(v) // 2] for k, v in sorted(by.items())][:keep]
            else:
                step = max(1, len(have) // keep)
                picked = have[::step][:keep]
            for i, l in enumerate(picked, start=1):
```
and make the intro scenario shoot densely (`crates/co_game/scenarios/camera_intro.json`, camera-lane file, I can do it
if you prefer — reply on board-CAMERA3): `"shots_at": [1.0, 1.6, ..., 10.0]` every 0.6 s. My own evidence scenario is
`camera3_intro.json` (same keys, shots every 0.5 s).

### R1 addendum (timing)
The intro runs on REAL time (capped 0.1 s/frame): idle gate ~2.0 s briefing + 3.4/2.4/2.6 s shots + 0.6 s blend = ends
~11 s. With the R1 selection by `camera_intro`, `camera_intro.json` needs frames until ~11 s: replace its
`"duration": 10` / `"shots_at"` with `"duration": 12` and `"shots_at"` = 1.0, 1.5, ... 11.5 (every 0.5 s). My
`camera3_intro.json` (duration 18, every 0.5 s to 17 s) works unchanged under swarm load.
