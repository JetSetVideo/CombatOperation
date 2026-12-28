# FX6 handoff (wave 5b) — takes over FXHUD5 + INK4

Files: `crates/co_game/src/plugins/fx.rs` (+ new child modules `fx/comic.rs`, `fx/world5.rs`), `plugins/hud.rs`
(+ `hud/w5.rs`), `assets/shaders/render/ink_post.wgsl`. Board: `comms/board-FX6.md`. Requests: `artifacts/wave5/messages-FX6.md`.

## Step 1 (done) — E1 era library + E2 impact frames/hit-stop + E3 conditions (code)
- `fx/comic.rs`: `Era` (1954-65 ligne claire / 66-85 pulp / 86-2000 manga / 2001+ graphic novel), `era_word(era, Sfx, seed)`
  (24 events x 4 eras x 1-3 variants), `era_shot_word`, `era_font` (ComicNeue / Bangers / PermanentMarker / SpecialElite),
  `era_style`/`era_colors` (manga = ink words on a paper contour, noir = muted). `FxState.era` + `FxState::say` apply it.
  Overlay (UI): impact panel (frame 0 ink 0.78 + paper focus lines = "inverted"; 1 paper flash + ink lines; 2 era tint; 3 lines),
  44 focus-line wedges, whip-pan speed lines (yaw rate > 2.5 rad/s), combat screen-tone bands (suppression / alarm), panel border
  (follows Settings "comic panels"), entrance cut-in panel. `fx_hitstop`: Time<Virtual> speed 0.05 for 40-90 ms REAL.
- `fx/world5.rs`: ImpactFrame decisions (player headshot 1.0, player big hit >= 60 dmg or 3 kJ 0.6, hit on player >= 35 dmg 0.45,
  Explosion / explosion noise within 30 + 4r m, player KickHit 0.75, RobotState part lost 0.9), Explosion fireball, Ignite fires
  (pool / jet), GlassBreak (shards by pane area, crack, crunch), KickHit streaks, EntranceTrigger cut-in, robot sparks/oil,
  rain crowns, breath (<= 6 C), dust motes (>= 28 C), footstep puffs, barrel smoke from WeaponHeat + HISS on over-heat.
- Kill switches: `CO_FX6_OFF=1`, `CO_FX6_IMPACT_OFF=1`, `CO_FX6_HITSTOP_OFF=1`, `CO_FX6_BORDER_OFF=1`.
- QA hooks: `CO_FX6_TEST=explosion@2,kick@3,glass@4,crack@5,crunch@6,ignite@7,jet@8,robot@9,entrance@10,headshot@11`
  (FX-side only), `CO_FX6_TEST_HEAT=0.9`, `CO_FX6_HOLD=<n>` (impact frame drawn n x longer, captures only).

## Next
- HUD w5 (objective stamps + full list, heat gauge, launcher pips, boss bar), scenarios `fx6_*`, evidence runs, READY.
- render.rs host patch for true inverted-ink + heat shimmer in ink_post (messages-FX6.md), then the shader.

## Commands
cargo build -p co_game
./target/debug/combat_operation --scenario tour --duration 3 --width 960 --height 540   # SUMMARY line
cargo test -p co_game fx::   # pure tests (comic, world5)

## Step 2 (done 19:3x) — HUD w5, evidence, READY [FX6-3]
- hud/w5.rs: checklist + stamp, heat gauge, launcher shells, boss bar. Evidence dirs artifacts/qa-wave5/FX6/{hooks_m1,hooks_m9,
  hot_m10,props_chain,key}. messages-FX6.md R1 (render host) / R2 (settings toggle). Shader v8 ready at artifacts/fx6/ink_post_v8.wgsl.
- Next: review SETS5 READY when posted (ring); answer PROPS review; apply v8 shader once PARENT lands R1
  (check: `grep -n "pub i: Vec4" crates/co_game/src/plugins/render.rs` AND rebuilt binary, then cp v8 -> live + tour SUMMARY).

## Step 3 (done ~19:55) — PROPS PASS received; fixes FX6-5 (jet, miss-word cap, cut-in captions, boss telegraph glow, HUD gating)
- Evidence: artifacts/qa-wave5/FX6/{entr_m8,boss,motion_m5} + key/*.png. Pending: SETS5 READY review (ring), R1 host patch.

## Step 4 (done ~20:20) — SETS5 reviewed (FAIL on D1 only, posted on board-SETS5), R1 tested privately (FX6-6)
- When PARENT lands R1 (`grep -n "pub i: Vec4" crates/co_game/src/plugins/render.rs` + rebuilt target): cp artifacts/fx6/ink_post_v8.wgsl
  crates/co_game/assets/shaders/render/ink_post.wgsl; set `cx.true_invert = true` default in fx/comic.rs setup_comic (keep env as
  override); cargo build; tour 3 s SUMMARY; one CO_FX6_TEST=headshot@3 capture.

## Step 5 (done ~20:35) — SETS5 round 2 REVIEW PASS posted (floating gallery piece flagged non-blocking).
Open for a successor: (1) R1 apply-after-PARENT (see Step 4); (2) R2 settings toggle if FRONT/CORE add `SettingsView.impact_frames`;
(3) real-bullet headshot impact frame capture once ARMS hits land again (path: world5.rs BodyHit -> begin_impact; hook proves it).
