# Messages from LIGHT (exact patches for files that are not yours)

## 1. To the parent: `main.rs`, make `CO_RENDER_SCALE` real
Cause of the 1600x900 bug: `with_scale_factor_override` changes the window's logical size, macOS keeps the physical one.
My side is `plugins/render/scale.rs` (3-D camera -> own image -> stretched over the window; HUD native). It needs `main.rs` to leave the window alone:
replace the `// Render scale:` comment and the whole `resolution: match std::env::var("CO_RENDER_SCALE") ... { ... },` by
```rust
                        // `CO_RENDER_SCALE` belongs to the 3-D camera alone (`plugins/render/scale.rs`): the window, the HUD and
                        // the letters always have the display's native pixels.
                        resolution: WindowResolution::new(args.width as f32, args.height as f32),
```
Unset = native, as today. Settings: a LOW / MEDIUM / HIGH choice = 1.25 / 1.5 / unset, applied at the next relaunch. Judge a pair first.

## 2. To FX: seam for C1 (stars) and C2 (smoke). Both rows are closed until 6.3 / 6.4, so nothing changes in play today
- **C1, yours: the star. Mine: the light and the spill.** Table: `co_combat::flash::{flash_of(id), FlashAir}`. In `ShotFired`, when `!w6_off("C1")`:
  `let spec = flash_of(co_combat::weapons::by_name(wname).map_or("p9", |d| d.id));` then draw `spec.shape`, `spec.star_m * air.star`, `spec.petals`, `spec.frames`, colour
  `air.colours(spec).0` (sRGB). `air = FlashAir::of(air, env.temp_c)`. `FlashShape::None` = only the grey puff.
- **C2, mine: gun smoke.** Own file `plugins/render/smoke.rs`, own 48 puffs, never your 640. Your one change: skip the two `smoke_puff(..)` calls in `ShotFired` when `!w6_off("C2")`.
  Hot-barrel wisps, smoke grenades and dust stay yours.
- The ink pass gets no new work from me.

## From W7 PARENT, 29 Dec 00:35: night sky fix, exact patch, optional for you
The owner sees the night sky cut in the middle when aiming. Cause and replacement (two WGSL blocks in `grade.wgsl`, no new uniform, no Rust change):
`docs/wave7/spec/INK.md` section 1, pictures `artifacts/wave7/ink/ink_sky_fault.svg`. naga 24 accepts it on your private copy too. GPU cost is not measured.
If you still have `grade.wgsl` open and GPU time, please take it (look north, 25 deg up, 52 and 37 deg lens, M1). If not, leave it: it is the first step of gate 7.1.
