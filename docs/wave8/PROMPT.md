# Wave 8: the improved prompt, "Light, doors and doubt"

Status: draft 1, 29 Dec 2026. Source: `REQUEST.md` (word for word) on top of wave 6 (built) and wave 7 (`docs/wave7`, laws ready, gate 7.1 opening).
Every number is a starting point. Nothing here is in the game until `PLAN.md` says so.

## 1. The prompt, ready to paste

> Combat Operation is a living comic book about secret agents, 1954 to 2014. In this chapter **buildings start to work and guards start to doubt**.
>
> **Shadow is a place you can stand in.** The agent carries his own light: a small moon beside the radar, black when he is hidden, full when he is
> lit. The arrow on the radar inks itself the same way. The moon says what a guard would see, from how far, and it never lies.
>
> **Light is a machine.** Lamps hang on switches, switches on a fuse box, sirens on the same wire. Flip a switch and a room goes dark; pull the
> breaker and the siren dies in the middle of its word. A guard who sees his room go dark comes to the switch, not to you.
>
> **The searchlight is an eye.** It walks a path, hesitates, and comes back. Touch its rim and it slows down. Stay in it and it holds you. Shoot
> it, cut its wire, or walk behind it: it is blind there.
>
> **Doors have a before and an after.** A leaf hangs in a frame, swings on a hinge, and stays as you left it. Push it slowly and nobody hears;
> kick it and everybody does. A guard notices the door he had closed.
>
> **Guards follow a memory, not a player.** What they own is the last place they saw you, drawn as your own paper silhouette, fading. They go
> there, look where you could have gone, share it by voice, and are wrong. Walk away from your own ghost and watch them search it.
>
> **Inside is another page.** Indoors the rain is a sound on the roof, the tone is finer, steps ring, breath disappears, words are boxed in by the
> walls. Outdoors wind, rain and depth come back. The change happens in the doorway, not on a cut.
>
> **Water finds the edge.** Rain runs down a roof, gathers at the eave, hangs, drops, and rings a puddle in the same place each time. Where a wall
> meets a floor there is a skirting, where it meets a ceiling a cornice, where two materials meet a drawn line that a mason would recognise.
>
> **Hands do things.** He reaches for the switch, leans on the door, turns the wheel. He runs with a rifle across his chest in both hands, and with
> a pistol low in one hand while the other arm pumps.
>
> **The camera is a second agent.** It never enters a wall, never loses his head, and moves over the shoulder that shows more. What stands
> between it and him turns into an ink outline.
>
> **The page is painted.** Shadows are laid with a brush that has a width, a dryness and a hand. A blow is a drawing: speed lines run to the point
> of contact, one frame turns to its negative, then the panel breathes. Thirteen places, thirteen climates, sixty years of printing.

## 2. Vocabulary

### Light and stealth
| Term | Definition |
|---|---|
| Light level | 0..1, light falling on a point: sky, sun, every lamp with a clear line. Already in `co_ai/light.rs` |
| Exposure | 0..1, how much of the AGENT is lit: light level at feet, hips, chest and head, weighted by what a guard could see. Not the same as light level |
| Light step | One of five words for exposure: Black, Dim, Half, Lit, Glaring |
| Seen-from | Metres at which an average awake guard, looking straight at him, would start to suspect. The one number that joins light, stance and movement |
| Silhouette | A dark man against a bright wall. High contrast can betray a man who stands in the dark |
| Light moon | The meter: a small disc that fills like the moon |
| Beam / rim / core | A searchlight's cone / its soft edge / its full light |
| Dwell | Seconds the beam must touch the agent before its operator is sure |
| Blind back | The half space behind the lamp, where it cannot see |
| Fuse box | The node all lamps and sirens of a building hang on |

### Guards
| Term | Definition |
|---|---|
| Last known position (LKP) | Place, direction, time and certainty of the last evidence, one per guard. Never the true position |
| Ghost | The LKP drawn in the world as a fading paper silhouette of the agent |
| Certainty | 0..1, decays with time; sight gives 1, sound 0.6, a friend's word 0.5, a dark room 0.3 |
| Suspicion map | A coarse grid: how probable is it that he is HERE. Spreads at his running speed through walkable cells only, is wiped where a guard looks |
| Sweep | Choosing the next place to look: probability divided by walking time |
| Lead / follow / anchor | Who searches, who covers his back, who stays at the door |
| Flank | One holds, one arrives from at least 60 degrees aside |
| Doubt | Leaving a search with something kept: he looks back more often for a while |

### Buildings and water
| Term | Definition |
|---|---|
| Leaf / frame / jamb / head / threshold | The part that swings / the ring around it / its sides / its top / its bottom |
| Reveal | The depth of wall you see beside a window or door |
| Mullion / transom | Vertical / horizontal bar that divides a window |
| Skirting, cornice, quoin, coping | The piece that closes wall-floor, wall-ceiling, wall-wall corner, wall top |
| Junction | Where two surfaces meet. Every junction is covered, inked or shadowed, never bare |
| Eave / gutter / drip line | Roof edge / the channel under it / the line on the ground where drops land |
| Enclosure | 0..1, how much a place is inside: roof overhead and walls around, smooth through a doorway |

### Drawing
| Term | Definition |
|---|---|
| Brush | Width, taper, dryness, wobble, opacity, spacing. A stroke is a brush along a path |
| Aplat | A flat area of one colour |
| Spotted black | A large area of solid ink that carries the picture |
| Value plan | Three greys decided before any colour: foreground, middle, far |
| Colour script | One temperature and one accent per level, and how they move from calm to alarm |
| Layer order | Paper, wash, form shadow, cast shadow, tone, line, light, effect, letter. Fixed |
| Blend operators | OR AND NOT XOR NOR for shapes; multiply, screen, overlay for colour |
| Normalised | Mapped to 0..1 by its own legal range, so that two different things may be compared |
| Action line / focus lines | One curve through a body / lines that run to the point of contact |
| Impact frame | One or two drawn frames at contact: flat, two colours, inverted |
| Smear / after-image | A limb drawn along its path / fading copies behind a fast body |
| Anticipation, contact, follow-through | The three beats of every blow, door push and landing |

## 3. The instrument: one circle, four senses

Rule: **no bar, no percentage, no label**. A new player must read each sense from its picture. Every colour has a second sign.

| Game value | Drawn as | Where | Read in one glance |
|---|---|---|---|
| Alert of the scene | Arc over the top: absent, grey, yellow, orange, red, with 0 0 3 6 11 ink teeth | Radar, top (wave 7) | How bad is it |
| Health | Red arc in five segments, number set inside | Radar, bottom (wave 7) | How long can I last |
| Own noise | Circles leaving the arrow, exactly as far as a guard hears | On the map (wave 7) | Who heard me |
| **Own light** | **Light moon: new moon = hidden, full moon = lit, five steps with a tick each; its rim turns ragged in a searchlight** | Lower left, touching the ring | Am I in the dark |
| **Own light, again** | The arrow is solid ink in the dark, paper white in the light | Centre | Same, without looking away |
| **Seen-from** | A thin dotted circle, only while standing still or crouched | On the map | Who could see me |
| **Last known position** | Small torn-paper figure that fades with certainty | On the map and in the world | Where they think I am |
| **Searchlight** | Its real cone, sweeping, as a hatched wedge | On the map, once seen | When may I cross |
| **Indoors** | Paper of the disc changes from open tone to floor-plan lines | Whole disc | Which plan am I on |
| Rounds | One drawn cartridge each (wave 7) | Weapon | Reload now? |
| Barrel heat | Cartridge row blushes from the muzzle side | Weapon | Let it cool |
| Lamp under a switch | A thread from the switch to its lamps while the tag is shown | World | What will go dark |
| Door | Tag word changes: OPEN, PUSH, LOCKED, plus an ear that opens with the noise it will make | World | Will it be heard |
| Stance | The arrow's outline: tall, low, flat | Centre | How do I stand |

Sizes at 1280x720: moon at least 26 px across, tick 2 px, dotted circle 1.5 px. Nothing of it may cover the agent, the reticle or a sound word.

## 4. Laws

Notation: `s(x)` = smoothstep on 0..1, `k_...` = coefficient, ships at 1.0. Every law: finite and in range for every legal parameter.

| Law | Formula | Range |
|---|---|---|
| Exposure | `E = sum(w_i * L_i) / sum(w_i)`, points feet hips chest head, `w = 0.10 0.25 0.40 0.25` times stance visibility | 0..1 |
| Silhouette | `C = abs(L_wall_behind - E)`; `E' = max(E, k_sil * 0.6 * s(C) * open_line)` | 0..1 |
| Light step | thresholds 0.08 0.25 0.50 0.80, hysteresis 0.02 | 5 words |
| Seen-from | the distance where the SHIPPED senses reach the suspicion threshold in 2 s, found by bisection, never a second formula | 0..90 m |
| Beam dwell | `d' = +touch / dwell_s` in the beam, `-d / forget_s` outside; `touch` = cone factor x exposure of the body points inside it x clear line | 0..1 |
| Beam motion | target angle from path; second-order follow, critically damped, limited speed and acceleration; slows by `1 - 0.7 d` | bounded |
| Certainty | `c(t) = c0 * exp(-t / tau)`, tau 12 s for sight, 6 s for sound | 0..1 |
| Spread | probability moves one cell per `cell / speed`; total stays 1 until wiped, then renormalised | sum = 1 |
| Next look | `argmax p(cell) * view_gain / (1 + walk_s / 4)`; two men never pick cells within 4 m | - |
| Door | `a'' = (torque - k_c a') / I`, stops at 0 and 100 deg with a small bounce; noise `= 0.04 + 0.5 * (speed / kick speed)^2` | 0..100 deg |
| Enclosure | `s((roof share * 0.6 + wall share * 0.4 - 0.25) / 0.5)` from 1 up ray fan and 8 side rays, eased over 0.35 s | 0..1 |
| Drip | volume per second = rain x roof strip width; drop when the bead passes a critical size; next drop from the SAME bead place | period 0.15..4 s |
| Puddle ring | wave speed 0.35 m/s, amplitude `a0 * exp(-t / 0.5) / sqrt(1 + r)` | bounded |
| Camera | spring arm, wall distance by swept sphere 0.18 m, in fast (0.06 s), out slow (0.45 s) | never inside |
| Focus lines | density `= clamp(impulse / ref, 0, 1)^0.7`, hole around the contact at least 12 % of the frame height | bounded |

Pathfinding stays on the shipped grid (`NavGrid`, A*, string pulling). A triangulated mesh is only worth it if the grid costs more than 1 ms: measure first.

## 5. Inside and outside

| Thing | Outside | Inside |
|---|---|---|
| Rain | Streaks, splashes, drip line | None; a low printed hush on the roof, louder under tin |
| Light | Sun or moon, long cast shadows | Lamps, hard pools, darker corners, bounced fill |
| Tone | Coarse, tied to the sky | Finer, tied to walls |
| Fog and depth | Three steps of depth | None, except dust in a light shaft |
| Own noise | True radius | Same radius, but the drawn circle is cut by walls (already the hearing law) |
| Sound words | Free, bent by wind | Smaller, square to the walls, may echo once in a hall |
| Smoke | Blown | Rises, spreads under the ceiling, stays |
| Breath | When cold | Only if the building is unheated |
| Camera | 3.6 m, wide | 2.6 m, over the shoulder with more room |
| Radar | Terrain, rim fades | Floor plan of THIS floor only |

## 6. Places, climates, years

| Level | Biome | Light machine | Water | Door | Secret (idea, wave 7 `STAKES` wins) |
|---|---|---|---|---|---|
| 0 Proving Ground 1965 | Temperate field | Test tower lamp on a hand wheel | Rain butt | Plywood test door | Target with your own face |
| 1 Werfen 1954 | Alpine winter | Carbon arc light on the wall-walk, hand turned | Icicles, meltwater | Oak planks, iron straps | Chapel behind the wine cellar |
| 2 Cap Ferrat 1959 | Mediterranean dusk | Garden festoon, one switch | Pool, fountain | French window, louvred shutters | Painting with a safe behind it |
| 3 Kingfisher Cay 1963 | Tropical island | Base floods on a generator | Dock water | Steel hatch with a wheel | Tunnel behind the map table |
| 4 Port Hercule 1968 | Harbour night | Harbour police light on a launch | Sea, bilge | Mahogany sliding door | Second set of books |
| 5 East Berlin 1972 | Continental fog | Border tower beam, the reference for all beams | Fog drip from the wires | Sheet steel, sliding wagon door | Dead drop in a signal box |
| 6 La Joliette 1977 | Mistral coast | Crane flood | Puddles with oil | Roller shutter | Money in the net loft |
| 7 Costa Sombra 1985 | Rain forest | Tower lamp on a truck battery | Heaviest rain, thatch drips all round | Bamboo and cloth | Lost patrol's kit |
| 8 Halcyon Tower 1988 | Dry winter city | Police helicopter light through glass | Sprinklers | Glass, office fire door | Server room behind a mirror |
| 9 Golden Harbour 1997 | Typhoon city | Neon that dies street by street | Awnings pour, drains drink | Shop grille, swing door | Floor that is not in the lift |
| 10 Tangier 2010 | Dry heat | Mirror flash, no beam by day | One dripping cistern | Studded cedar | Rooftop garden of the forger |
| 11 Terminus 2014 | Subantarctic storm | LED beams on rails, two of them, never both blind | Sleet, pump room | Blast door on hydraulics | Voss's first stolen secret |
| 12 Range 1965 | Indoor lane | Lane lamps on a board | None | Counter flap | Perfect score wall |

## 7. What we take from the works you named, and what we do not

| Work | We take | We do not take |
|---|---|---|
| XIII | Panels that pop up for a far event, steps written as sound | Its characters, its frames |
| Metal Gear Solid | Guards with habits, a radar that is taken away by danger, evidence that raises questions | The exclamation mark, the jingle |
| Splinter Cell | Light as the main resource, the meter, shootable lamps, the last-known silhouette | The three-dot goggles |
| Batman: Arkham | Readable counters, a camera that opens for a fight, fear spreading in a group | Detective vision through walls |
| League of Legends ("LoL", FLAG: my reading) | Danger shown on the ground before it lands, one shape per threat | Top view, health bars over heads |
| City Hunter | Warm city night, clean faces, humour between two shots | - |
| Dragon Ball Z | Anticipation, contact, impact frame, focus lines, after-image | Energy beams |

"Combat game 2D tag style" (FLAG): read as the grammar of drawn 2D fighting games: strong key poses, hit pause of 50 to 110 ms, one frame inverted, and
two attackers taking turns ("tag"). It shapes the kick, the knife, the grab and the hits. It does not turn the game into a 2D fighter.

## 8. Loops of play

- **5 seconds:** look at the moon, wait for the beam, cross.
- **30 seconds:** choose the switch, the door or the man. Each leaves a trace that somebody may find.
- **5 minutes:** be seen, leave a ghost, circle it, take the objective behind their backs.
- **One mission:** the building changes: dark rooms, open doors, dead sirens. The debrief draws it: your route, your ghosts, the lights you put out.
- **Eleven missions:** the same tools in another decade: a lever, a rotary switch, a rocker, a breaker panel, a keypad.

## 9. Limits

Frame limit and flash limit of wave 6. All meaning has a shape beside its colour. Guards never read the agent's true position after losing him. No danger
without a sign he could have seen. Every row has a switch `CO_W8_OFF=<row>`. No row is done from a test alone when the player should SEE it.
