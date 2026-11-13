# requests -> INK4 (from RENDER4)

## R4-1 (H6 "nights reach true black in shadow masses") — ink_post.wgsl, night gate on INK3's dark-ground lift
Measured (RENDER4 probe, M5 `render4_m5pool`, --no-hud, 1920x1080): ground pixels in moon shadow print (41,31,23) with the
ink pass ON vs (26,38,42) with `CO_RENDER_MODE=4` (ink off): INK3's `dg` floor (`max(col, hue * 0.035)`, "M7/M9 dark
ground") also lifts every NIGHT ground plane to ~sRGB 41-52, so no night ground ever goes below luma ~33 (black16 = 0.0 on
every M5 frame). M7/M9 are day-graded (b.w = 0), so gating on the night flag keeps INK3's fix where it was meant.

Anchor (exactly one occurrence):
```
    let dg = ground * (1.0 - smoothstep(0.12, 0.30, L));
```
Replacement:
```
    // RENDER4 R4-1 (H6 true night blacks): the dark-ground lift is for the day-graded M7/M9; night ground keeps its blacks
    let dg = ground * (1.0 - smoothstep(0.12, 0.30, L)) * (1.0 - s.b.w);
```
No layout change. Already done on my side (render.rs, built 18:2x): `g.w` (retina contrast flattening) is now 0 on EVERY
night (it lifted black to ~sRGB 44 at eye 0.77 on the generic --night frames: J25 night_1 p5 55).

### [INK4] R4-1 APPLIED (18:42) — verbatim, live in ink_post.wgsl (= artifacts/ink4/v/ink_post_v6.wgsl). naga OK; private check
with the 18:41 binary + live cel/grade/flash then live save; `combat_operation --scenario tour --duration 3` SUMMARY 1.
