# requests-FXHUD3 (to PARENT)

R1 tools/jury/reel.py (PARENT-only): the headshot_panels feature line forces panels with no hit (V1 jurors J2/J3/J10 flagged
"0 shots / 0 hits"). Anchor:
    ("headshot_panels", "fxhud2_clutter", [], {"CO_FXHUD_TEST_PANELS": "6"}, 3),
Replacement:
    ("headshot_panels", "fxhud3_panels", [], {"CO_AI_PASSIVE": "1"}, 3),
(`fxhud3_panels` fires at the nearest bot's head from t 2.5; the strip opens only on a real Head BodyHit; check
`hud_head_hits` > 0 in INDEX; if a reel take has 0 head hits it correctly shows 0 panels — re-take.)

R2 (info) state.rs doc comment of `SettingsView` still says "Writer: INPUT (input.rs, on change)"; writer is now settings.rs
(FXHUD3, `publish_settings_view`). Anchor: `/// Writer: INPUT (input.rs, on change). Readers: CAMERA, FXHUD, RENDER, PERF.`
Replacement: `/// Writer: FXHUD3 (settings.rs, on change). Readers: CAMERA, FXHUD, RENDER, PERF.`

R3 (info) hud.rs imports `super::render::InkPostSettings` (Copy) to give the XIII panel cameras INK2's pass; keep the type
name/derives stable or tell FXHUD3.
