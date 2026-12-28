# LIGHT handoff (wave 6)

Status words: SEEN = a picture I looked at. LANDED = in the shared tree. UNPROVEN = not run or not seen.

## State 29 Dec 00:50 (no git writes)
Shared tree: builds, 818 tests pass, 1 fails (`motion7 stun_sway`, MOTION's open E5 work). 3 s tours on the shared binary (M0, M0 with every row on, M8, M8 with F2 off): 4 SUMMARY lines, 0 panics.

| Item | Row | State | Evidence (`artifacts/wave6/light/`) |
|---|---|---|---|
| Cones | F2, on | LANDED, SEEN | `f2_beam_sky_fix_*`: the night sky was painted over them; now lamp to pool on M5, M8. Sky colour as before (within 1 of 255, M4 M5 M8) |
| 2 lamp shadow maps | F2 | LANDED, SEEN | `f2_m8_off_left_on_right` |
| Ink shadows | F2 | LANDED, SEEN for the agent on M8, M4 with maps forced off (`CO_LAMP_MAPS=0`) | `ink_shadow_left_map_right`: same place and shape. They draw bodies only, no posts |
| One lamp count | F2 | LANDED, tested on all levels; M8 12 -> 14 of 14 | `the_page_shows_every_lamp_the_guards_count` |
| Eye adaptation and cones | F2 | LANDED, unit test only | `the_eye_adapts_only_inside_a_cone` |
| M11 separation | always on | LANDED, SEEN | `m11_gate60_left_now_right`; luma hills 33/28 -> 64/56, hall roof 25 -> 53, hall wall 32 -> 47, sky 44 -> 47 |
| Render scale | env only | my side LANDED; needs the `main.rs` patch | `scale_*`: 2000 and 2400 px wide targets, HUD native |
| Flash colours | C1, closed | LANDED; light and spill SEEN, stars are FX's | 21 rows, never within 18 deg of an enemy rim (test) |
| Flash shadows | C3, closed | LANDED, SEEN | `c3_flash_shadow_*`: same light, only the shadow switched |
| Gun smoke | C2, closed | LANDED, SEEN on M8 M5 M9 | `c2_smoke_*` |
| Clouds | I1, closed | LANDED, SEEN on M0 M9 | `i1_clouds_*` |
| Wet / metal / ice highlight | F1, closed | LANDED; wet SEEN on M9 | `f1_wet_*`. Metal and ice: UNPROVEN |

Own counters, single samples, M8: `light_casters_us` 5 to 8, `render2_grade_us` 14 (F2 off: 9 to 10), `render2_muzzle_us` 4, `light_smoke_us` 3. **CPU only: GPU cost was never measured.**

## Decisions somebody may want to undo
- Clear-air beam 0.20 and rain 0.22 (council: 0.10 and 0.16): PROPS could not see 0.10.
- 32 body capsules in an ink shadow (council: 16): with 16 the outline fell apart.
- Lamp pools are smaller (50 deg cones), so there is more dark ground between lamps, for guards too. **No mission was replayed for balance.**
- At night the camera clears to black and the page keeps what is drawn before the sky, so other effects without depth may now show there too.

## Next
1. Parent: `main.rs` patch, then judge the scale pair; GPU cost of F2 at the gate.
2. FX: messages-LIGHT 2 (stars from my table; drop his muzzle puff while C2 is on: today both are drawn).
3. F1 on metal and ice; C1 colours per weapon side by side at night; ink shadows of guards; replay M4, M5, M8, M11.

## Where things are
- Private copy (own shaders, own target): `~/.hermes/cache/scratch/w6/light/repo`. `sync.sh` = shared -> copy, except my files.
  `land.sh check | rust | wgsl` = my files -> shared; refuses when somebody else edited one. Rust, shared build, then wgsl.
- Captures: `g.sh` (GPU lock, sleep 20), `s.sh TAG SCENARIO MISSIONS [ENV=V]`, `under.sh TAG` (agent under one lamp on M8 M4 M5 M11 M1),
  `bash pil.sh cmp.py OUT.png 800 TAG1 TAG2 -- m8/0 ...` = side-by-side sheet.
- DO NOT write to or delete `light/py`: it is a symlink to the Python that Hermes runs on (my mistake, harmless as it is).

## Files
| File | What |
|---|---|
| `plugins/world.rs` | `hang_street_lamps`: open-sky street lamps become downward spots at load; fixtures cast no shadow; `CO_LIGHT_SPAWN=x,y,z` |
| `plugins/render/lamps.rs`, `beam.wgsl` | cones, choice of shadow maps (2) and ink shadows (next 4 lamps), `draws_shadow` |
| `grade.wgsl` | ink shadows from hit capsules, muzzle spill at night, cloud decks |
| `plugins/render/muzzle.rs`, `co_combat/flash.rs` | C1 table and light, held glow in bursts, C3 caster |
| `plugins/render/smoke.rs`, `puff.wgsl` | C2 smoke, own 48 puffs |
| `plugins/render/scale.rs` | true render scale; needs the `main.rs` patch in `artifacts/wave6/messages-LIGHT.md` item 1 |
| `cel.wgsl` | F1 breakup of the highlight on wet stone, metal, ice |

## Test hooks
`CO_W6_OFF=F2`, `CO_W6_ON=C1,C2,C3,I1,F1`, `CO_LAMP_MAPS=0|1|2`, `CO_LIGHT_FLASH=<weapon id>`, `CO_RENDER_MUZZLE_S=<s>`, `CO_RENDER_SCALE=1.25|1.5|2`, `CO_LIGHT_BEAM=<factor>`, `CO_LIGHT_CASTER=flat` (flash light without its shadow), `CO_LIGHT_SPAWN=x,y,z[,yaw]`.

## Rules that bite
- Uniform structs grow at the END, Rust first. `GradeSettings` grew by `ink_*` and `clouds`, `CelParams` by `p4`: land Rust, wait for the shared build, then the shaders.
- `artifacts/ink2/wgsl_check.py` cannot resolve `bevy_pbr` mesh imports: it fails `cel`, `beam` and `puff` even when they are right. Only a game run proves them.
- rsync keeps old mtimes and cargo then skips the rebuild: `sync.sh` touches every `.rs` afterwards.

## Reproduce
```
cargo test -p co_game --bin combat_operation render
CO_NO_MENU=1 CO_AI_PASSIVE=1 ./target/debug/combat_operation --scenario light6_beam5 --mission 5 --no-hud --shots <dir> --width 800 --height 450
... --scenario light6_probe --mission 8   with CO_LIGHT_SPAWN=13.2,0,41 [CO_LAMP_MAPS=0 | CO_W6_OFF=F2]
... --scenario light6_wall --mission 8    with CO_LIGHT_SPAWN=-26,0,-40,-90 CO_CHAR2_LINEUP=1 CO_RENDER_MUZZLE_S=0.5 CO_W6_ON=C1,C2,C3 [CO_LIGHT_CASTER=flat]
... --scenario light6_wet9 --mission 9    with CO_W6_ON=F1
... --scenario light6_sky --mission 0     with CO_W6_ON=I1
```
