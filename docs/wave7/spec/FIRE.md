# FIRE: oil, flames, smoke, breath, fireball (F1-F6, D6)

Law: `lab/co_law/src/fire.rs`. Sheet: `cargo run --offline --example fire_sheet` -> `artifacts/wave7/fire/fire_sheet.svg`.
Marks: **[read]** seen in the code on 28-29 Dec 2026 (wave 6 was still changing it), **[ran]** measured in `co_law`, **[guess]** neither.
Nothing here has run in the game.

## 1. What the player sees
| Row | Picture |
|---|---|
| F1 | A holed drum pours an arc of oil. The arc shortens as the drum empties, the thread breaks into drops from below, the drops get rarer, then stop |
| F2 | Oil lies as one lobed shape. Two pools that meet grow a web between them and become one shape. More oil = more ground, always |
| F3 | Each drop sends a ring outward; it comes back from the rim, weaker |
| F4 | Flames stand on the oil and nowhere else. Low at the rim, tall at the heart. They snake, lean to the heart and bend with the wind. Fires that merge or stand near each other grow taller |
| F5 | Smoke leaves the tips, nearly black, then widens and thins out |
| F6 | In snow, smoke and breath climb fast and straight. In heat they are slow and wander. Wind bends both. No breath in summer |
| D6 | The fireball opens in 0.35 s, holds its size, climbs a little, cools from orange to black. BOOM stands on it |

## 2. Definitions
- **Spill**: oil that came down at one place: position, litres lying there now, age, seed.
- **Pool**: one outline made from one or more spills. 7 hidden circles per spill.
- **Smooth union**: `f(p) = -k ln sum(exp(-(|p - c_i| - r_i) / k))`, `k = fill_m`. Negative inside. The gap between circles fills.
- **Level**: a number subtracted from `f` so that the area inside equals `litres / thick_mm`. This is why oil is never won or lost when pools merge.
- **Depth**: metres inside the rim. **Burning depth** = the smaller of depth in the oil and depth behind the fire front.
- **Feed**: burning m2 near a point, counted less with distance (`reach_m`).

## 3. Laws
| Law | Formula | Range |
|---|---|---|
| Leak | `Q = k_leak * hurry * discharge * hole area * sqrt(2 g h)`. `h` falls with the oil, so `Q` falls in a straight line to 0 at `dry_s = 2 V / Q0` | 0..Q0 |
| Spilled | `V (1 - (1 - t/dry)^2)` | 0..V |
| Thread | `thread_m_per_lps * Q`; longer than the fall = unbroken | 0..3 m |
| Drops | `drop_hz_max` while the flow is strong, then one per `drop_ml`. `drop_time(n)` is exact, so frame rate cannot change them | |
| Ripple | short wave packet at `ring_mps`, plus its mirror image behind the rim, fading with `ring_fade_s` | -1..1 |
| Flame height | `top * x / (1 + x)`, `x = d / (d + rim) * size^1.35`, `size = sqrt(feed / pi) / half_m`, `rim = edge_m * size / (1 + size)` | 0..top_m * k_height |
| Tongue | root fixed on the ground on a jittered grid; middle line snakes more toward the tip; lean = to the heart + wind | lean <= 0.85 |
| Burning away | oil left = `1 - (t / burn_s)^3`; the outline shrinks with it | 1..0 |
| Rise | `sqrt(g * size * (T_source - T_air) / T_air) * (1 + cold_push * cold)`, slowing with age | 0..15 m/s |
| Breath seen | 0 from 9 C up (11 C in rain or fog), 1 below -5 C, smooth between | 0..1 |
| Fireball | `ball_share * blast radius * (1 - (1 - t / ball_grow_s)^3)` | 0..blast radius |

`cold_push` is a drawing choice, not physics: temperature alone gives only about 10 % between -9 C and 27 C [ran: 2.6 against 2.3 m/s], which nobody would see.

## 4. Numbers that ran [ran]
| Case | Result |
|---|---|
| 9 mm bullet hole near the foot of a 200 L drum | 0.78 L/s at first, 22.5 L = 2.2 m2 after 30 s, dry after 358 s |
| Pool area against its oil, all bounds, counted on a second grid | within 4 % |
| Rim jump when two spills become one pool / when a first drop lands at a rim | under 2 cm |
| Tallest flame: 5 L, 50 L, 200 L | 0.36, 1.58, 3.20 m |
| Two 200 L pools: 4 m apart (one outline) / 8 m apart (two) | 3.82 / 3.53 m |
| Three 200 L in a row | 4.42 m |
| Tongues at 200 L, at 3 x 200 L | 60, 62 |
| CPU, opt-level 1 like the game: outline for 1, 3, 9, 18 spills | 0.38, 1.2, 3.8, 7.9 ms |
| Farthest rim of one 200 L pool from its centre, 200 seeds | 3.26 m (mean radius 2.50) |
| CPU: all tongues of 18 spills | 0.25 ms |

| Level | Air C | Fire smoke m/s | Gun smoke | Breath | Breath seen |
|---|---|---|---|---|---|
| M1 | -9 | 5.0 | 1.30 | 0.50 | 1.00 |
| M11 (rain) | 2 | 4.0 | 1.03 | 0.35 | 0.59 |
| M5 (fog) | 4 | 3.8 | 0.96 | 0.32 | 0.34 |
| M6, M8 | 13 | 2.7 | 0.69 | 0.20 | 0 |
| M12, M0 | 18, 20 | 2.4 | 0.60 | 0.15 | 0 |
| M2 M3 M4 M7 M9 M10 | 24..38 | 2.3 | 0.55 | under 0.12 | 0 |

## 5. Parameters
All are in the three `tunable!` tables of `fire.rs`, each with unit, bounds and "what the player notices". The ones worth turning first:

| Id | Ships at | Bounds | Why |
|---|---|---|---|
| `oil.hurry` | 6 | 1..30 | a real drum takes over half an hour to empty through 9 mm. The litres stay right, only the clock runs faster |
| `oil.thick_mm` | 10.2 | 2..40 | keeps wave 6's pool: 200 L = radius 2.5 m |
| `oil.fill_m` | 0.30 | 0.02..0.6 | width of the webs. At 0.15 the joints looked pinched on the sheet |
| `flame.top_m`, `half_m` | 8, 2.8 | | a 200 L pool stands 3.2 m high |
| `flame.reach_m` | 5 | 0.5..10 | how clearly merged fires grow |
| `air.cold_push` | 0.9 | 0..3 | the whole winter look |

## 6. What wave 6 has, and what changes
Extend these. Do not build a second oil or a second smoke.

| Today [read] | Change | Gate row |
|---|---|---|
| `co_destruction/drums.rs`, `Puddle { r, r_max, age }`: a circle growing over `SPREAD_S` | Give it `litres` and `seed`. A burst drum pours 200 L over the same 6 s. `r` stays as the coarse test | F2 |
| `Pile::shoot_drum`: a hole makes one puddle of half radius, once | Keep a `Leak` per hole; its `spilled(t)` feeds the puddle once the drum rests. Height of the hole = height of the bullet on the drum; a hole above the oil leaks nothing | F1 |
| `Puddle::flame_at`: circle and front circle. Used for damage and for lighting drums | `Blaze::depth(p) > 0`, so that what burns is what is drawn. **This must land together with the drawing** | F4 |
| `Pile::oil` sends `DrumEvent::Fire` on fixed rings, then `Ignite`, then `fx/world5.rs::flame` throws triangles at random places in a disc | Oil fires are drawn from `Blaze::tongues`. `Ignite` still lights props but carries a flag so FX does not draw oil twice | F4 |
| `plugins/props/drums.rs::draw`: one flat cylinder per puddle, black, darker when burnt | One quad per pool on the ground; the shader gets the circles, `join` and `level`, and uses the formula of section 2. On a slope: quad on the ground plane, as today | F2 F3 |
| `fx/world5.rs::fx_conditions`: 3 dark puffs a second at `radius + 0.8` m, no wind, no temperature | Puffs start at `Tongue::spine(1.0)` of the taller tongues, speed from `rise_speed`, darkness from `smoke_dark` | F5 F6 |
| `plugins/render/smoke.rs` (LIGHT, C2, still in a private copy): `Puff::step` goes to `wind + 0.35 up` | Replace the constant 0.35 by `rise_speed(Plume::Gun, env.temp_c, age)`. One line | F6 |
| `fx/world5.rs::breath`: only at 6 C or less, constant 0.12 m/s up, no wind | Opacity and count from `breath_visible` and `amount`, speed from `rise_speed`, wind from `Environment::wind_at` | F6 |
| `fx/world5.rs::fireball`: 12 discs thrown outward, own size rule | Outer size from `fireball_radius(age, Explosion.radius)`; WORDS already reads the same function | D6 |

Writers and readers: `Pile` is the only writer of litres. Damage, drum heating, drawing and AI read `Pool` and `Blaze`. `Environment` (`plugins/world.rs`) is the only
writer of wind and temperature. In gusts, step each puff toward `wind + up * rise_speed` with time constant `take_s`; `plume_at` is exact only in steady wind.

**Cost rule.** The outline is the only dear part. Rebuild a pool only when its litres changed by 1 % or 0.1 s passed, at most one pool per frame, and only pools within
60 m. Wave 6 allows 18 puddles (`MAX_PUDDLES`): if all touched, one rebuild would take 7.9 ms. Above 9 spills merge the two closest into one (add the litres).
GPU cost of 21 circles in the pool shader: not measured.

## 7. Switches
`CO_W7_OFF=F1,F2,F3,F4,F5,F6` in the manner of wave 6's `CO_W6_OFF`. With F2 off the wave 6 circle is drawn AND used for damage. F3 needs F2. D6 belongs to WORDS' switch.

## 8. Proof in the game
| Row | Scenario | Passes when |
|---|---|---|
| F1 | bench drum, one round low, camera at 4 m, shots at 1, 60, 200, 340 s of leak | thread, then drops, then nothing; telemetry `oil_flow_lps` only falls |
| F2 | `props6_drums` with the cut at 4 s, camera from above, shots every second | `oil_area_m2` = litres / 10.2 within 5 %; a stranger counts the same number of pools as `oil_outlines` |
| F3 | camera at 2 m, 3 shots 0.15 s apart | the ring is further out in each |
| F4 | `props6_drums_m7` with a flame | no damage where no flame is drawn: walk the rim, log `flame_depth_m` at each burn, never 0; tallest tongue within 1 m of the heart |
| F5 F6 | same fire on M1 and M10, same camera; three men breathing on M1, M5, M10 | puff height after 1 s is at least 1.8 times larger on M1; breath on M1, faint on M5, none on M10 |
| D6 | `CO_FX6_TEST=explosion@3`, frames at 0.05, 0.15, 0.35, 1.0 s | near edge of BOOM touches the drawn ball in each |

Blind question for a reader who knows nothing: "Where is it safe to stand?" on a frame of a half-lit pool.

## 9. Tests, and what they catch [ran]
4 tests, each over every bound: oil is conserved and drops are on time; pools have the right area, fill the gap and do not jump; flames stand on burning oil, low at the
rim, highest at the heart, taller together, and even 5 L are seen; cold is faster and straighter, wind bends, summer hides breath.
Ten deliberate breaks, one at a time, all caught: flow that never falls, 20 % too little area, no swelling-in of a new spill, height without depth, height without
neighbours, cold that slows, breath in summer, no wind, ripple too high, search box that does not grow. Three passed at first and made the tests stricter.
Found by others or by looking, and fixed: INK's case of two leaks in one spot (9.7 % too much ground at `fill_m` 0.02, now 0.4 % at most); a 5 L fire that burnt without a flame.

## 10. Risks
1. **Two truths.** Drawing by outline and hurting by circle would burn a player on clean ground. F2 and F4 go in together or not at all.
2. The 9 mm leak takes 6 minutes to run dry. Most players will see the thread and the first drops, rarely the last ones. [guess]
3. Smoke from 60 tongues can hide the fight. Budget: one puff in 0.7 s from every third tongue, as on the sheet, and LIGHT's rule that own smoke clears the reticle.
4. A 4.4 m fire indoors goes through a ceiling. Clamp the tongue to the room height at its root. Not in the law.
5. Outlines ignore walls: a pool beside a wall reaches through it. Wave 6's circle does the same. The quad must be cut by depth against the ground. [guess: enough]
6. Two sine waves drive the flicker; 60 tongues have different seeds, so the sum is no strobe. To be checked against wave 6's flash limit.

## 11. What I would refuse or cut, and why
- **Refuse:** real fluid on the GPU. The owner asked for hidden circles, and they give one shape at a known cost.
- **Refuse:** heat haze over the oil fire. It would smear ink lines; wave 6 already found that blur does not survive the ink pass.
- **Cut first:** F3 ripples beyond 6 m from the camera, then F1's thread beyond 15 m. Nobody can see them there.
- **Cut:** a leak trail from a rolling drum. It would make dozens of spills in three seconds and break the cost rule. The leak starts when the drum rests.
- **Not mine, but wanted:** slipping and dark footprints in oil (on PROPS' own "not done" list). `Pool::depth` is ready for it.

## 12. Vote
| Row | Worth 1-5 | Risk 1-5 | Gate |
|---|---|---|---|
| F1 | 3 | 2 | 7.5 |
| F2 | 4 | 3 | 7.5, first |
| F3 | 2 | 2 | 7.5, last |
| F4 | 5 | 3 | 7.5, with F2 |
| F5 | 4 | 2 | 7.5 |
| F6 | 4 | 1 | 7.5; the gun smoke line could go in as soon as LIGHT's C2 lands |
| D6 | 4 | 2 | 7.5, with WORDS |
