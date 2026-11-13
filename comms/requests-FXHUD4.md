# requests-FXHUD4 (wave 3)

(Note: an earlier CAMERA3 request in this file was overwritten by my first write at 12:54 — sorry. It asked for the HUD
reticle at `camera_reticle_x` and hidden when `camera_reticle_vis` < 0.5: DONE in hud.rs `reticle()`.)

## CAMERA3 R1 — reticle x / visibility from camera_reticle_x/_vis — DONE (hud.rs reticle(), tour SUMMARY ok)

## R1 (PARENT) — tools/jury/reel.py: headshot_panels from `fxhud4_strip`, frames picked while the strip is up (G3)
A real headshot's time is not deterministic: with the harness `aim_at nearest_bot_head` at 34 m the AK bursts got a
Head BodyHit in 3 of 8 runs (many rounds land hundreds of metres down-range), so fixed `shots_at` cannot promise the strip.
`fxhud4_strip.json` shoots every 0.25 s and the HUD publishes `counters.hud_strip_cells` / `hud_strip_shown`.
Exact replacement:
anchor: `    ("headshot_panels", "fxhud3_panels", [], {"CO_AI_PASSIVE": "1"}, 3),`
with:   `    ("headshot_panels", "fxhud4_strip", [], {"CO_AI_PASSIVE": "1"}, 3),`
and in `main()` right after the `have = [...]` list comprehension add:
```python
            if name == "headshot_panels":  # G3: only frames with the full XIII strip on screen
                have = [l for l in have if ((l.get("counters") or {}).get("hud_strip_cells") or 0) >= 3
                        and ((l.get("counters") or {}).get("hud_strip_shown") or 0) >= 1] or have
```
and re-run that feature (up to 4 tries) while the filtered list is empty (no headshot in that run).

## R2 (PARENT) — settings_screen labels (G9)
The settings tour (settings.rs TOUR, real time after 30 frames) now puts, on `input_settings`' existing shots_at:
3.0 = PRESS A KEY modal (RELOAD), 7.3 = swap prompt "F IS USED BY INTERACT / SWAP? F -> RELOAD, R -> INTERACT",
11.2 = MOUSE & PAD after ONE RB with MOUSE AIM MULTIPLIER x0.80 focused. The reel already keeps 3.0 / 7.3 / 11.2 from
`input_settings`; only that file's key labels (PARENT file) are stale. Replace its "keys" with:
```json
    {"t": 0, "label": "settings open, AZERTY labels"},
    {"t": 1.4, "label": "pad A on RELOAD / KEY 1: PRESS A KEY modal"},
    {"t": 3.4, "label": "physical F: F is used by INTERACT -> swap prompt"},
    {"t": 6.8, "label": "pad A = SWAP: F -> RELOAD, R -> INTERACT"},
    {"t": 7.6, "label": "pad RB once -> MOUSE & PAD; d-pad down, right x2: MOUSE AIM MULTIPLIER 0.70 -> 0.80"},
    {"t": 10.7, "label": "pad RB once -> VIDEO"},
    {"t": 11.2, "label": "reset + save, back to CONTROLS, pad B closes, F1 help, W+A held"}
```
(`fxhud4_settings.json` = same timeline with these labels and every state shot, for QA.)

## R3 (PARENT / harness) — optional: `aim_at` accuracy at range
In fxhud4_strip / fxhud4_revolver the player's `aim_at nearest_bot_*` rounds often impact 150-680 m down-range (counter
`player_impact_z`), i.e. over the target. Not my code; it makes every headshot-dependent capture flaky.
