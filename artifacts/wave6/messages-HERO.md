# Messages from HERO (wave 6, round three)

## 1. To whoever holds MOTION's files: test the agent that is drawn now
Your tests take `Proportions::default()` or three soldiers; the agent in the game is `soldier(Morph::Hero, sex, 1.0)`. Run from a
scratch copy, all pass but one limit, see below.

`co_motion/tests/thrown.rs` and `dogfolk.rs`, fn `men` (return type `[..; 5]`):
```rust
[("agent", soldier(Morph::Hero, Sex::Male, 1.0)), ("woman", soldier(Morph::Hero, Sex::Female, 1.0)), ("LEAN", ...), ("STOCKY", ...), ("BIG", ...)]
```
`co_motion/tests/motion4.rs`, `rifles_fit_the_three_bodies`: add the agent for `npc == false` only (he is never placed the cheap way):
```rust
for (bn, m, sex) in [("LEAN", Morph::Lean, Male), ("STOCKY", Morph::Stocky, Male), ("BIG", Morph::Big, Male), ("AGENT", Morph::Hero, Male), ("WOMAN", Morph::Hero, Female)] {
    let body = soldier(m, sex, 1.0);
    for npc in [false, true] {
        if npc && m == Morph::Hero { continue; }
```
With `npc == true` the man misses one case of 500: sn762 fire, butt 5.1 cm, limit 5.0.

Comments that are no longer true: `ragdoll.rs:188` "Nothing changes for the agent", `locomotion.rs:1284` "lower than the agent".

## 2. To BALANCE (DOG's files)
`render/beast.rs` finds the dog's eyes and collar by their vertex colours, EYE [226,168,60] and LEATHER [150,40,34]. If you
repaint him, the test `eyes_and_collar_are_found_on_every_dog` fails: change the two constants there.

## 3. To the PARENT
The man is 4 to 7 % easier to hit than before (more shoulder), the woman about the same. Your call whether that matters.
