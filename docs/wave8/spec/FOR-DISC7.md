# FOR DISC7: how the light moon sits on your ring

From lane GAUGE (wave 8) to wave 7's `hud/disc.rs`. Law: `co_core/src/gauge.rs` (10 tests). Ink: `assets/shaders/gauge8.wgsl`. System: `plugins/gauges.rs`.
Your ring stays yours. Same conventions as your `radar.rs`: degrees clockwise from the top, y down, yaw 0 looks along -Z, `ui_scale(h) = clamp(h / 900, 0.85, 1.6)`.
The numbers for your ring below come from a port of `Disc::new`, `arcs` and `centre` in my tests with your default law. They have never met your real code.

## 1. The one thing you must do at the merge
Publish the ring you have just drawn, every frame, and let `gauges.rs` read it instead of `Ring::wave6(..)` (one line in `draw_disc`):
```rust
let ring = co_core::gauge::Ring {
    c: arcs.centre(screen, EDGE),        // middle of the disc on the screen, logical px
    r_disc: disc.r_px,                   // the map
    r_out: arcs.half_px - 1.0,           // outside of the arcs (= arcs.alert.r_out)
    range_m: disc.range_m,
};
```
Take the size AFTER `follow`, so that the moon glides with the ring. Plugins do not import each other: PARENT has to add a resource for it in `state/wave8.rs`
(DONE by PARENT: `RadarRing(pub Option<co_core::gauge::Ring>)`; write `Some(ring)` every frame, `gauges.rs` already reads it). Order: your system, then mine; today mine runs `.after(CoSet::Hud).before(CoSet::Harness)`.

## 2. Calls
| Call | Gives |
|---|---|
| `dock(&ring, ui, &GaugeLaw::default()) -> Dock` | `c` middle of the moon on the screen, `r`, `r_rag` (rags and paper edge), `reach` (ticks too), `tick_w` |
| `Dock::tick(i, step) -> (from, to)` | five ticks, 31 deg apart, on the side away from the ring; `i <= step` is long, the rest are stubs |
| `moon_k(lit)` | where the shadow line crosses: -1 new, +1 full. Lit area = `lit`, exactly |
| `rim(deg, beam, turn, &law)`, `rag_height` | torn rim, 11 rags |
| `arrow(stance)`, `arrow_line(stance, lit)` | outline of the arrow (tall, low, flat); ink above the line, paper below |
| `seen_ring(m, speed, low, &ring, ui, &law)` | dotted circle or None |
| `beam_wedge(pos, dir, outer, range, floor_y)` | half angle, near and far metres of the real footprint |
| `torn(sure, &law)`, `keep_on(&ring, v, air)`, `ghost_drawn(m_from_agent, m_from_lens)` | ghost: paper lost; place kept on the map; nothing within 3 m of him |
| `blush(i, n, heat)`, `ear(loudness)` | for your weapon row and the door tag. Law only, NOBODY draws them yet |

## 3. Angles and sizes
| Part | Yours | Mine |
|---|---|---|
| Alert arc | 262 to 98 deg (over the top) | - |
| Health arc and number | 98 to 262 deg | - |
| Moon | nothing outside the ring between 180 and 240 deg | hangs at **196 deg**, middle at `r_out + 0.7 ui + r_rag` from yours |

`r = 27 ui` (45.9 px across at 1280x720, 86.4 at 2560x1440), `r_rag = 1.28 r + 1.6`, `reach = r_rag + 5 ui + 1.6`. The moon does not shrink with the disc.
209 and not 225: at 225 it reaches under the headshot strip (`strip_layout_for`, right edge at w - 266) in large windows.
**Your own ring already crosses that line from 1080 rows upward**, moon or not: `hud.rs::strip_layout_for` needs your new width. `co_ai/view.rs::HUD_BOXES` too.

## 4. Order of drawing, back to front
paper, floor plan, **searchlight wedges**, guards' cones, **seen-from dots**, your noise circles, marks of men, **ghost**, **arrow**, N, arcs, **moon**.
Bold = mine. Your marks and your printed disc must share ONE middle: wave 6 draws men and arrow 5 px up and left of its disc, and `Ring::wave6` follows the men. Today all of mine lies over wave 6's disc, so the wedge is only 55 % opaque and the floor plan has no clean paper. If you want the right order, take the
blocks of `gauge8.wgsl` into yours; they use nothing but the uniform.

## 5. What has to go from your side
1. Your own arrow. Then set `g.arrow.z = 0` in `gauges.rs` (it papers over wave 6's arrow).
2. Wave 6's dashed half-range circle in `radar_rgba`: beside the dotted seen-from circle it reads as a second one.
3. If you keep the dashed "heard through walls" circle: it lives 1 s and is blue. Seen-from is black dots and stands. Never draw noise in dots.
4. SEEN on the status card. The moon and the seen-from circle replace it.

## 6. Signs that belong to one meaning
Paper = light, ink = dark: moon, arrow, lamp on the map, bulb at the end of a thread. Dots = could see me. Closed circles = could hear me. Yellow hatching = searchlight.
Hatched figure without a point = memory of ME. Arrowhead = a man. Please use none of them for something else.

## 7. Indoors
`Enclosure.agent > 0.02`: I ink the 32 nearest solids that cut the band 0.9 to 1.2 m over his feet. Your `is_wall` + `sketch` should replace that; then skip my block (`g.misc.x = 0`).
