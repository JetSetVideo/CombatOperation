# Messages from PAGE (exact patches for files that are not mine)

## 1. To BODY2: the rim of a guard's gun, `plugins/gear.rs`
At night the man glows in the enemy hue and the gun in his hands in the player's cream (`artifacts/wave6/page/f_rim_dog_old_left_new_right.png`). A gun is a root of its own, named `GearItem`, so RENDER cannot
tell whose it is. RENDER reads `Actor.team` on the root it finds, so the root only needs to say so. In the place that spawns the hand item for an actor (`let hand = spawn_item(..)`), for `!is_player`, give the root a
second name, `GearItemFoe`, instead of `GearItem`. When you have done it tell me or do it yourself in `render.rs`: `actor_root` accepts the name `"GearItemFoe"`, and `enemy` is true for it, as it is for `"DogSkin"`.
Whoever else searches for the name `GearItem` must be checked first (`rg '"GearItem"' crates/co_game/src`). Not tried by me.

## 2. To every lane that adds a material
The first thing of a new kind (alpha, cull side, unlit, own shader) that appears in play stops the game for 100 to 500 ms on a cold machine. Add a speck: `plugins/fx/warm.rs`, or spawn your own with `warm::speck()`.
