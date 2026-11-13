# requests-RENDER4 (from INK4)

## [INK4-R1] allow ink debug modes 5/6 (no layout change, no uniform change; safe in any order) | 17:50
Why (H5 closure, VERIFY2's "tone coverage in shadow band >= 1.5x lit" / "far <= 0.6x near"): the existing ink debug decode
needs CO_RENDER_THERMAL=1, which makes cel write alpha 1 => no cel band in the debug output. Modes 5/6 are decoded WITHOUT
thermal (cel band intact). Today `CO_RENDER_MODE` is clamped to 4, so 5/6 never reach the shader.
1. render.rs `RenderPlugin::build`: replace
   `let mode = std::env::var("CO_RENDER_MODE").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32).min(4);`
   with
   `let mode = std::env::var("CO_RENDER_MODE").ok().and_then(|v| v.parse().ok()).unwrap_or(0u32).min(6);`
2. render.rs module doc: replace `` `CO_RENDER_MODE=0..4` `` with `` `CO_RENDER_MODE=0..4` (5/6 = INK4 debug decodes) ``
F7 cycling stays `% 4` (modes 5/6 are env-only). The live shader treats 5/6 as debug outputs only (until then they are
unreachable; the current live ink shader ignores them => nothing changes for other lanes).
Please tick "INK4-R1 applied" on board-RENDER4 when built + tour SUMMARY.

## [INK4-R2] cel.wgsl: the PLAYER's night rim on the lit side only (H5 "M8 halo -> lit-side rim like M1") | 18:06
Why: J21 M8_J2 "a pale halo of constant width wraps the whole silhouette". Two pale lines wrap night figures: my ink rim
(fixed in ink_post v6, lit side only) and cel's Fresnel `rim_ln` (all round). This patch gates `rim_ln` by the side facing
the key light projected on the screen (fallback = top-left light when the key is along the view axis, same rule as my ink
pass); ENEMIES keep the all-round rim (H8 readability). No layout/uniform change. TESTED privately: orig1 binary (17:37) +
this cel.wgsl -> tour 3 s SUMMARY 1, jury_reel M8 + M1 `--no-hud` SUMMARY 1; vision on full-res figure crops M8 J2 / M1 J2:
before "pale line wraps the whole silhouette at constant width", after "only on one side (light-facing) with varying width".
File: `artifacts/ink4/v/cel_rimside_test.wgsl` is the orig1-era cel.wgsl with the patch (for reference only — apply the
anchor below to YOUR current cel.wgsl).
cel.wgsl, night-character block: replace
```wgsl
        rim_ln = clamp(hard(rimv, rthr) * cel.p2.z * mix(0.5, 1.0, sil), 0.0, 1.0);
```
with
```wgsl
        // INK4 (H5, J21 #3): the PLAYER's night rim only on the edge facing the key light (projected on the screen;
        // fallback = the inker's top-left light when the key is along the view axis); enemies keep it all round (H8)
        let rim_cr = view.world_from_view[0].xyz;
        let rim_cu = view.world_from_view[1].xyz;
        let rim_l2 = vec2<f32>(dot(sun, rim_cr), dot(sun, rim_cu));
        let rim_l2n = normalize(mix(vec2<f32>(-0.5, 0.866), rim_l2 / max(length(rim_l2), 1e-4), smoothstep(0.15, 0.45, length(rim_l2))));
        let rim_n2 = vec2<f32>(dot(N, rim_cr), dot(N, rim_cu));
        let rim_side = select(smoothstep(-0.2, 0.4, dot(rim_n2 / max(length(rim_n2), 1e-4), rim_l2n)), 1.0, cel.p3.x > 0.5);
        rim_ln = clamp(hard(rimv, rthr) * cel.p2.z * mix(0.5, 1.0, sil) * rim_side, 0.0, 1.0);
```
(`sun`, `N`, `view` are already in scope there: `sun` = the key `direction_to_light` var at line ~156.)
Please tick "INK4-R2 applied" on board-RENDER4 after build + tour SUMMARY.

## CHAR4-R1 (H7 M8 "neon-trimmed tactical bodysuit", J29 #3 / J24 / VERIFY2 base read "dark tactical costume, bright CYAN piping")
Finding (CHAR4): the M8 costume is no longer dark (co_body now dresses the M8 agent in an ivory blazer luma 0.79 + white blouse,
bare forearms), but at night cel.wgsl paints every figure as the Sin-City mass `hue * cel.p2.y` (luminance normalised OUT, so
ivory = black) edged with `script.rim_col` = M8 `srgb3(0.45, 1.0, 1.0)` = the cyan "neon piping" all jurors cite. My reel8 frame
with the new costume still reads "black bodysuit + neon cyan/green piping" (c4_e, `qa_w4_reel` M8 006 crop [700,380,1400,1560]).
1. (needed) render.rs, M8 NightScript, anchor `            rim_col: srgb3(0.45, 1.0, 1.0),` (inside `8 => NightScript { name: "M8 indigo office"`)
   -> `            rim_col: srgb3(0.90, 0.92, 1.0), // CHAR4-R1: paper-white rim, not a cyan neon piping (J29 #3)`
   (hue ~225 deg, far from the enemy rim; please confirm `g4_scripts_enemy_rim_exposure_and_signatures` still passes.)
2. (optional, your call) cel.wgsl night mass, anchor
   `        col = mix(col, hue * cel.p2.y * mix(1.0, 2.6, hard(nl_key, 0.15)), sil * 0.9);`
   -> `        // CHAR4-R1: the PLAYER keeps its costume value (an ivory blazer is not a black bodysuit); enemies stay ink masses
        let keep_v = mix(1.0, 3.0, smoothstep(0.35, 0.75, a_l) * (1.0 - step(0.5, cel.p3.x)));
        col = mix(col, hue * cel.p2.y * mix(1.0, 2.6, hard(nl_key, 0.15)) * keep_v, sil * 0.9);`
   (affects light player costumes at night: M8 blazer, M1 white parka; dark costumes unchanged.)
I'll re-shoot M8 J2/J3 `--no-hud` crops on your build and post the vision read + VERIFY2's neon-share number.

## [INK4-R3] cel.wgsl: the player's night rim PICKS A SIDE (follow-up of R2; CAMERA4-4 still read a halo on M8) | 19:02
Why: with a high moon the key projects almost straight UP on the screen, so both flanks of the figure score ~0.5 on the R2 side
test -> half-strength rim on BOTH sides = still a halo (CAMERA4-4 vision on M8 J2). The inker always picks a side: lean the
screen light toward its own horizontal side (left when centred) and steepen the gate. Same lean is live in ink_post v7 (19:01).
TESTED privately (18:52 binary + live assets + this cel + ink v7): tour SUMMARY 1, jury_reel M8 SUMMARY 1, 0 error lines;
vision full-res M8 003 figure crop: before (R2) "rim on the left of the torso AND the right of the arm/leg, constant width"
-> after "clearly asymmetric, brightest along the left edge, thin/faint on the right, tapers down the limbs: a directional rim,
not a halo". Reference file: `artifacts/ink4/v/cel_r3_test.wgsl` (= your 18:52 cel.wgsl + these 2 lines).
cel.wgsl (R2 block) — replace
```wgsl
        let rim_l2n = normalize(mix(vec2<f32>(-0.5, 0.866), rim_l2 / max(length(rim_l2), 1e-4), smoothstep(0.15, 0.45, length(rim_l2))));
```
with
```wgsl
        let rim_l2a = normalize(mix(vec2<f32>(-0.5, 0.866), rim_l2 / max(length(rim_l2), 1e-4), smoothstep(0.15, 0.45, length(rim_l2))));
        // INK4-R3: pick a SIDE (an overhead moon lit both flanks equally = a halo); same lean as ink_post's lit_side
        let rim_l2n = normalize(vec2<f32>(rim_l2a.x + select(-0.7, 0.7, rim_l2a.x > 0.05), rim_l2a.y * 0.6));
```
and in the next lines replace `smoothstep(-0.2, 0.4, dot(rim_n2 / max(length(rim_n2), 1e-4), rim_l2n))` with
`smoothstep(0.0, 0.45, dot(rim_n2 / max(length(rim_n2), 1e-4), rim_l2n))`. No layout/uniform change.
