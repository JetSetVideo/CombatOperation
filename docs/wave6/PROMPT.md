# Wave 6: the improved prompt

Source: the owner's request (`DRAFT.md`), 28 decoded rows (`DECODE.md`), nine experts, two debate rounds, a vote
(`council/TALLY.md`). Nothing below is built until its gate says so. Numbers are starting points and play outranks them.

## 1. The prompt, ready to paste

> Combat Operation is a living comic book about secret agents, 1954 to 2014. Make its people, light and sounds physical, and
> make every danger readable on the page before it hurts.
>
> **Guards think in the open.** A guard who sees your moving shadow comes to look. A guard who half sees you shouts HALT,
> raises his weapon, follows you with it and hesitates before he fires. Recruits freeze and follow others, regulars search,
> veterans go straight to the alarm. One man runs for the alarm at a time.
>
> **Hands and a knife.** With no new key: grab a man as a shield, defuse, cut, take (F); strike with the knife from behind,
> kick from the front (G); roll by crouching while sprint is held. Shoot the gun or the hand and the weapon leaves it; the
> disarmed man surrenders, draws a backup, goes for the nearest gun, runs, or charges. Three darts put men to sleep after a
> few seconds, and a sleeper can be found and woken. A stunned man wears three trailing stars that go out one by one.
>
> **Dogs.** A shepherd on a real leash, a handler who lets it go, a gallop, a readable gather, a leap, a bite you can shake
> off. The dog is never killed.
>
> **Chains of consequence.** Cut the rope, the drums roll, burst and spill; a flame, never a bullet, lights the oil. Blasts
> throw bodies that spin, land, settle and, if alive, get up.
>
> **Bodies and movement.** Lean, stocky and big soldiers, modelled with real mesh operators: extrude, inset, bevel, loft,
> join, bend, twist, taper, displace, blend. Heads, chests, knees and ankles turn within human limits on slopes and stairs,
> while strafing, aiming, jumping and landing.
>
> **Light tells the truth.** Every weapon has its own flash colour and shape, changed by weather. Flashes and lamps throw
> the shadows of bodies. Smoke drifts and wears away. Street lamps have visible cones; shoot one and its light, cone and
> shadow go, for you and for the guards.
>
> **Drawn sound.** Words grow with the sound: SHHHH, WOOOO, GLOOO, TING, BLAAAM. They stretch, last, then leave quickly.
> Their size follows what you could hear, so slow steps in silent snow are large and the same steps in a firefight vanish.
> A bomb's TICK swells as you come closer and as time runs out.
>
> **Worlds with weather and hands.** Gusts bend plants, take hats and carry smoke. Larger skies with drifting clouds, eroded
> banks, grown plants, a period yacht and coaster, a real submarine in its pen, one small directed scene per level. The ink
> stays human: strokes overshoot, hatching breaks its pattern, some moments earn a lavish page.

## 2. Vocabulary

| Term | Meaning here |
|---|---|
| Inset / extrude / loft | Shrink a face inside itself / pull a face out / skin a surface through a row of rings |
| Challenge | Weapon raised and tracking, one shout, one hold, before any shot; a stage of Searching, not a new alert level |
| Rank | Recruit, Regular, Veteran: 0, 1 or 2 colour blocks on the upper arm in every mission, plus posture |
| Condition | Dead > Thrown > Asleep > Held > Surrendered > Down > Stunned > Fine. Disarmed is a missing weapon, not a condition |
| Cast shadow | The body projected from the sun or a lamp on floor or wall; the guard and the page use the same geometry |
| Ink shadow / shadow map | A drawn silhouette from that geometry / a rendered shadow. Each lamp has one or the other |
| Gather | The dog's two short strides before a leap: the player's warning |
| Onomatopoeia | A drawn sound word: attack + stretch + tail |
| Voice | Danger, Action or Mood: which words win when the page is full |
| Gust | A short rise of the global wind with a front that crosses the level ("rafale") |
| Lavish page | 2.0 s of richer hatching at five fixed moments, never while a danger is live |
| Gate | The point where a group of rows is switched on, played and judged |

## 3. What changed from the request, and why

- **Ambient occlusion:** engine AO costs +2.6 ms and disappears under the ink. Replaced by ink pools under feet, wheels and crates.
- **Motion blur:** engine blur turns limbs to mush inside a crisp outline. Replaced by drawn speed lines and a 33 ms limb ghost.
- **Volumetric light:** ray-marched fog costs +7.5 ms and reads as grey veil. Lamp cones are open meshes, at almost no cost.
- **HDRI sky:** the procedural sky feeds six ambient colours to the shader; a full environment map changed 0.4 % of the page.
- **Roughness:** only where light moves on it: wet stone, metal, ice.
- **Dart gun:** fiction, and the codex says so. 3 per mission (2 on M10), never in 1954.
- **Bomb:** one, on M8, with a mechanical clock and one plug to pull. No wire choice.
- **Drums:** M0 bench, M7, M6. **Dogs:** M5, M1, M7. **Submarine:** Type 206A in the M11 pen.

## 4. Global limits

- Frame: p50 <= 11 ms, p95 <= 16.6 ms on every level. First row switched off if missed: shadow-casting flashes.
- Page: at most 7 sound words (2 danger, 3 action, 2 mood), 96 letters, 8 % of the frame.
- Flashes: one limiter owns every full-screen or muzzle flash, at most 3 strong ones per second.
- Fairness: one courtesy per contact; player stun 1.2 s once, then 8 s immune; no disarming the player; body type never
  changes health; anything a guard can sense is drawn, or he cannot sense it.
- Every row has an off switch: `CO_W6_OFF=<row,row>`.

## 5. Build order (gates)

| Gate | Switched on | Passes when |
|---|---|---|
| 6.0 Repair | data errors, one light truth, night shading, faster ink pass, prompt + pad, shared contracts | all missions still complete; clean frame baseline |
| 6.1 Eyes | D2 D3 D1 F2, G1 core, A2 on today's pieces | a player can say why a guard came; M1, M5, M8 played with a fight-back script |
| 6.2 Hands | E1 B2 E5 H1, hands of A1 | one press does one thing; each knife action proven by mouse and pad |
| 6.3 Chain | E2 B3 G2 H2 C2 | rope to fire on M7 without a script; no thrown body in a wall |
| 6.4 Precision | E3 E4 E6 C1 C3 | a dart leaves the alarm silent; flash hue differs by weapon at night |
| 6.5 Dogs, joints | E7, rest of B1 and A1 | leap readable 1.0 s ahead; knee keeps its volume at 140 deg |
| 6.6 Page | F1 I1 I2 I3 I4 | role jury: readability, craft and gameplay-feel >= 4 |

## 6. Where the numbers live

The final text of each expert is part B or C of `council/<ROLE>-replies.md`. It wins over `council/<ROLE>.md`. Tie-breaks
are in `council/CRITIC-replies.md` part C. Contracts and file ownership are in `council/ARCH-replies.md` part B.

## 7. Questions for the owner

1. M5 street lamps: history says blue-white mercury in 1972; the level is known for its orange fog. Orange stays until you say.
2. "Letters during longer, fading faster" is read as: words last longer, then leave quickly.
