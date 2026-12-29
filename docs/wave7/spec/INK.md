# Wave 7 INK: E1-E7, INK side of G3

Law `lab/co_law/src/ink.rs`, sheet `examples/ink_sheet.rs`, pictures `artifacts/wave7/ink/*.svg`. [READ] = read in code on 28 Dec about 23:45,
[RAN] = a command printed it, [GUESS] = neither. No line of this has run in the game or on the GPU.

## 1. E4, the split night sky (bug, apply first)
What the owner sees: aiming north at night, stars left and right of the middle lean against each other, and every zoom deals new stars.

[READ] `grade.wgsl`, `fragment`, block "round stars": `q = vec2(atan2(dir.x, dir.z) * cos(el), el) * focal / cellpx`. Two faults:
`atan2` jumps from +pi to -pi along -Z (the default view), and `focal` scales the grid, so the cell under a star changes with the lens.

[RAN] `cargo run --offline --example ink_sheet`, port of that formula, lens 52 deg, 1800 rows, one pixel left / right of straight north:

| elevation | grid cell left / right | lean left / right | star length : width |
|---|---|---|---|
| 5 deg | -222.1 / +222.1 | -15.5 / +15.5 deg | 1.32 : 1 |
| 15 deg | -215.3 / +215.3 | -39.2 / +39.2 deg | 2.21 : 1 |
| 25 deg | -202.0 / +202.0 | -53.1 / +53.1 deg | 3.48 : 1 |
| 50 deg | -143.3 / +143.3 | -67.4 / +67.4 deg | 7.66 : 1 |

So "round stars" are streaks near north. Zoom, share of the hip stars still lit at the same place in the sky:

| lens | 51.5 | 51 | 50 | 44 | 37 | 16 deg |
|---|---|---|---|---|---|---|
| shipped | 1.3 % | 0.0 % | 0.5 % | 0.5 % | 0.0 % | 0.8 % |
| new | 100 % | 100 % | 100 % | 100 % | 100 % | 100 % |

Brightness step over 0.01 px across north: shipped up to 1.0 (a star cut in half), new 0.0; also 0 across all twelve cube edges (< 0.02 is the test).

**New field.** The view direction picks a cell on a cube nailed to the sky (6 x 96 x 96, warped to nearly equal cells). An integer hash decides
whether a star is there and where. The whole disc stays inside its cell, so the field is 0 on every border: no seam can exist. Its distance is
measured in page pixels, so stars are round at every angle and lens. Same count as today: 22062 on the sphere against 22152.
On zoom the same stars spread apart: fewer per page, as in a real sky (about 47 % of the hip count at 37 deg, 8 % in the 16 deg scope).

### Exact replacement
(a) In `grade.wgsl`, directly above `@fragment`, add:

```wgsl
// ---------------- W7 INK (E4): stars on a cube nailed to the sky. No azimuth, no lens: one continuous field ----------------
const STAR_CELLS: f32 = 96.0;
const STAR_W: f32 = 1.3476;
fn pcg3(p: vec3<u32>) -> vec3<u32> {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return v;
}
// x light 0..1, y seed 0..1. The whole disc lies inside its cell, so the field is 0 on every cell border and cube edge.
// Mirror: lab/co_law/src/ink.rs star_light (tested there).
fn star_field(dir: vec3<f32>, px: vec2<f32>, fdims: vec2<f32>) -> vec2<f32> {
    let a = abs(dir);
    let fx = a.x >= a.y && a.x >= a.z;
    let fy = !fx && a.y >= a.z;
    let m = select(select(dir.z, dir.y, fy), dir.x, fx);
    let uv = select(select(dir.xy, dir.xz, fy), dir.yz, fx) / abs(m);
    let face = select(select(4u, 2u, fy), 0u, fx) + select(0u, 1u, m < 0.0);
    let q = uv * (vec2<f32>(STAR_W) - (STAR_W - 1.0) * abs(uv));
    let cell = clamp(floor((q * 0.5 + 0.5) * STAR_CELLS), vec2<f32>(0.0), vec2<f32>(STAR_CELLS - 1.0));
    let h = pcg3(vec3<u32>(u32(cell.x), u32(cell.y), face));
    let present = f32(h.x & 0xffffu) / 65536.0;
    // 1.34 = just above the largest chance factor of any cell (1.336 at u = v = 0.22): most of the sky leaves here
    if (present > g.stars.x * 1.34) { return vec2<f32>(0.0); }
    let size = f32(h.x >> 16u) / 65536.0;
    let r = g.stars.y * mix(0.55, 1.35, size * size);
    let k = min((r + 1.25) / 13.4, 0.5);
    let o = vec2<f32>(f32(h.y & 0xffffu), f32(h.y >> 16u)) / 65536.0;
    let s = (cell + k + (1.0 - 2.0 * k) * o) * (2.0 / STAR_CELLS) - 1.0;
    let root = sqrt(max(vec2<f32>(STAR_W * STAR_W) - 4.0 * (STAR_W - 1.0) * abs(s), vec2<f32>(0.0)));
    let u = (vec2<f32>(STAR_W) - root) / (2.0 * (STAR_W - 1.0)) * sign(s);
    let inv = inverseSqrt(1.0 + dot(u, u));
    if (present >= g.stars.x * 2.185 * inv * inv * inv / max(root.x * root.y, 1e-3)) { return vec2<f32>(0.0); }
    let e = sign(m);
    let sd = select(select(vec3<f32>(u.x, u.y, e), vec3<f32>(u.x, e, u.y), fy), vec3<f32>(e, u.x, u.y), fx);
    let c = view.clip_from_world * vec4<f32>(sd, 0.0);
    if (c.w <= 1e-3) { return vec2<f32>(0.0); }
    let at = (c.xy / c.w * vec2<f32>(0.5, -0.5) + 0.5) * fdims;
    return vec2<f32>(band(distance(px, at), r * fdims.y / 1800.0, 0.75), f32(h.z & 0xffffu) / 65536.0);
}
```

(b) In `fragment`, replace everything from `// ---------------- round stars, fixed in the sky` up to and including the line
`skyc = mix(skyc, vec3<f32>(1.0, 0.98, 0.9), clamp(st, 0.0, 1.0));` (first match, inside `if (night)`) by:

```wgsl
            // ---------------- round stars, fixed in the sky (W7 INK E4) ----------------
            let sf = star_field(dir, px, fdims);
            let tw = 0.8 + 0.2 * sin(time * (1.5 + 3.0 * sf.y) + sf.y * 40.0);
            let st = sf.x * g.stars.z * tw * smoothstep(0.03, 0.15, el);
            skyc = mix(skyc, vec3<f32>(1.0, 0.98, 0.9), clamp(st, 0.0, 1.0));
```

No new uniform, no change in `render.rs`. `view.clip_from_world` is already in the bound `View`. LIGHT's private copy has the same block.
[RAN] naga 24 accepts the patched shipped file and the patched private copy of LIGHT; a deliberately wrong type is refused.
[RAN] The WGSL text above, translated line by line and run on 60000 samples (6093 on stars), gives the Rust law: largest difference 0.0007.
My first version failed this check (189 samples): its early exit used too small a bound. With 2.185 changed to 2.0, 817 samples differ.

**Cost: "as cheap" is NOT shown.** [RAN] CPU ports, no early exit in the new one: 41 ns old, 86 ns new per pixel (optimised build), so about twice.
The new WGSL has one integer hash and square roots in place of `atan2`, two `asin`, `cos` and eight float hashes, and about half of the pixels leave after
the hash, but the CPU cannot tell what a GPU makes of that. Context: the whole grade pass was 0.49 ms on M0 by day (INKPERF, 3200x1800) [READ]; stars run
only on night sky pixels. My guess is under 0.1 ms either way [GUESS]. LIGHT or INKPERF must run A/B/A on M1, camera on the sky.
Limits: my test covers `star_px` up to 2.3 and lenses up to 72 deg at 1800 rows. WORDS found no cut star up to 90 deg at 1800 rows; at 90 deg and 720 rows
some soft rims are shaved (error 0.14). Shipped `star_px` is 1.8.

## 2. E5, skies that are more than dots
`sky_ink(sky, dir, lens, law) -> (light, ink)`, both 0..1, mixed over the sky gradient, faded at the horizon.

| Style | Drawn as | Extra work |
|---|---|---|
| Dots | the field above | none |
| Constellations | thin lines that stop short of larger stars: Plough, Cassiopeia, Orion, Southern Cross, true to latitude and hour | 21 segments; do it as a mesh |
| Milky | denser stars, pale river with a dark rift | 2 noise reads |
| Brush | dark dry strokes across the sky | 2 noise reads |
| Wash | two flat ink pools that hide the stars | 2 noise reads |
| Engraving | parallel lines that swell and thin | 1 noise read, 1 acos |
| Trails | broken arcs round the celestial pole | 1 noise read, 1 acos |

STYLE owns the choice. Its table now says M1 Engraving, M4 Constellations, M5 Wash, M8 Dots, M11 Brush. Milky and Trails are free.
Star positions of the figures were typed from memory, not checked against a catalogue.
In the game: one field `sky_style` in `NightScript`, one new vec4 at the END of `GradeSettings` (`stars.w` is taken: `update_grade_settings` puts rain there
[READ]). Rust first, shader second. Build each style as a shader_def variant, so a level pays only for its own.
Overlap: LIGHT's private copy has `clouds()`, `sky_page` in `ink_post.wgsl` has wash and brush for the sky. Brush and Wash here must REPLACE those on their level.

## 3. E1, E2, E7: shapes and operators
A shape is a signed distance, negative inside. OR = min, AND = max, NOT = a without b, XOR = one but not both, NOR = neither. `smooth_px` rounds the joints like wet
ink and moves a border by at most a quarter of its value (XOR: half). tone = ((cast `join` form) `light` highlight) `refl` reflection.

| Surface | cast + form | highlight | reflection | What it looks like |
|---|---|---|---|---|
| Stone | OR | NOT | OR | one mass, light cut out |
| Cloth | OR | none | OR | one mass, no shine |
| Snow | XOR | NOT | OR | where two shadows cross, paper returns |
| Metal | OR | XOR | XOR | shine turns shadow to paper and paper to ink |
| Wet | OR | NOT | XOR | reflection inverts what it crosses |
| Glass | - | in NOR | NOR | pale even tone (40 % of the usual) where there is neither light nor reflection; never solid black |

| Ink | Pattern | Solid black where |
|---|---|---|
| Brush | dry strokes | cast OR form |
| Dots | dot screen | cast AND form |
| Engraving | swelling lines | cast AND form |
| Wash | flat, uneven | never |

**Readable men (decision 5).** The contour is laid last: ink, or bare paper when both sides are dark. Tested for 101 x 101 pairs of tones: the line differs
from at least one side by 0.5. It compares the mean cel band, never the printed pattern, or it would flicker.
WORDS found the man on glass hard to see at first; glass was made paler for that. A paper contour should lie outside a thin limb, not across it: it eats legs.
**Reflection (E7).** The mirrored shape, sliced by gaps that open with the distance from its foot. The game has no mirrored shape today; see refusals.

**In the game.** Shadow maps give light or no light, not a distance. A usable one is `(value - edge) / fwidth(value)`, good for a few pixels beside the edge: enough for
borders, not for `smooth_px`. [GUESS, not tried.] Inputs, all in `cel.wgsl` `fragment`: cast = received light, form = N.L, highlight = `s` of the stamp.
LIGHT's `ink_shadow` in its private `grade.wgsl` already has a true distance `d` per body capsule: the best first place for borders.
The result must go into `tone`, which `ink_post.wgsl` reads from alpha. The surface kind goes in a free `CelParams` slot, written by `swap_materials` in `render.rs`.

## 4. E3: borders, tone in light. G3: quiet zones
- `border_width_px(throw, lens distance)`: heavy and wet at the caster's foot, 45 % as wide and dry from 3 m on; thinner far away, by the same taper as `ink_post.wgsl`.
- `dry_brush`: bristles break the outer side only; the core never breaks (tested).
- Tone inside light: 10 % coverage, faded to clean paper within 12 px of a highlight.
- `ink_at(.., quiet, ..)` multiplies tone by GROUND's `quiet`. Borders, solid black and contours ignore it. GROUND owns the zone.

## 5. E6: lamp pools
`lamp_pool(rel, lamp, law)`: exactly 0 at and above the bulb and outside the shade's angle, for every parameter (3000 directions x each bound x 3 shades).
Dish gives a disc, Box a rectangle, Lantern a disc with four bars. The mast cuts a wedge that opens away from the bulb. The same function on a wall
gives the arch; no second law.
Wave 6: LIGHT turns street lamps into spots pointing down, with cone and shadow map for the nearest two (its board, not landed) [READ]. So "no light
upward" is mostly solved there. Left to do: shade shape, and the mast wedge for lamps without a shadow map.
Place: beside `ink_shadow` in `grade.wgsl`, on the lamps in `ink_pairs`. **The guards read light from the same cone:** if the wedge is drawn, the light truth in
`WorldLights` must include `mast_shadow`, or a guard sees a man who stands in drawn darkness.

## 6. Parameters (defaults; bounds in `tunable!`)
| Law | Parameters |
|---|---|
| ink | line_px 2.6, k_line 1, throw_m 3, dry 0.7, smooth_px 6, light_cov 0.10, tone_cov 0.45, tone_px 13, guard_px 3 |
| sky | density 0.35, star_px 1.8, band_w 0.20, k_band 1, line_px 1.6, engrave_deg 1.6, wash 0.5 |
| lamp | cut_deg 58, soft 0.10, reach_m 16, k_mast 1 |

STYLE's tone period is in px at 1080 rows; mine are at 1800 rows (x 1.67).

## 7. Budget [GUESS until timed]
The ink pass meets its 2.5 ms goal on M0 only: 2.67 on M5 up to 4.26 on M7 [READ, INKPERF]. So nothing here may simply be added.

| Item | Guess at 3200x1800 | Paid by |
|---|---|---|
| Stars | -0.1 to +0.1 ms | itself |
| One sky style | 0.1 to 0.3 ms, sky pixels only | replaces brush and wash of `sky_page` |
| Operators and border in `cel.wgsl` | 0.2 to 0.4 ms | drops the mid-band dots where a border is drawn |
| Pool shape, mast | under 0.1 ms | the ink pairs already there |

## 8. Proof in the game
Switch `CO_W7_OFF=E1,E3,E4,E5,E6,E7`, like wave 6's `w6_off`.
- E4: M1 at night, static `cam` straight north, el 25, lens 52 then 37, `--no-hud`. Pass: no vertical break; the stars of the 37 deg picture, scaled by the ratio of focal
  lengths, lie on those of the 52 deg picture within 1 px.
- E1, E3: M1 (snow), M8 (glass), M9 (wet), switch on and off, crops at full size. Man against background at least as strong as before in every pair.
- E5: one sky picture per night level; a juror names the level without text. E6: M5 and M8, lamp from below, side and above.
- All: strict A/B/A timing, 3 s tour after each shader save.

## 9. Risks
Operators can make noise where many small shadows meet (jungle M7): keep Stone rules there. XOR on snow can look like a hole: judge on M1 before it ships.
Borders from `fwidth` can shimmer on thin shadows. The star field will look thinner in the scope; if the owner misses stars, raise `density` with zoom, never re-deal.

## 10. What I would refuse or cut, and why
- True mirrored images on wet ground, metal, glass: they need a second view or a screen search. Draw only lamps and windows as streaks, from the lamp list.
- Seven skies in one shader: one variant per level.
- Milky band over Monaco or Los Angeles: city light hides it. Good for M1 or M11.
- Constellations in the pixel shader: 21 segments for every sky pixel; a small line mesh is cheaper.
- Smooth joints on shadow-map edges: no real distance there. Only for body shadows from capsules.

## Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| E1 | 4 | 4 | 7.4 |
| E2 | 4 | 3 | 7.4 |
| E3 | 5 | 3 | 7.4 |
| E4 | 5 | 1 | now, once `grade.wgsl` is free |
| E5 | 3 | 2 | 7.4 |
| E6 | 4 | 2 | 7.4 |
| E7 | 2 | 4 | 7.4, streaks only |
| G3 (INK side) | 4 | 1 | 7.4 |
