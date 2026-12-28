# Messages from GEAR (exact patches for files that are not yours)

## 1. PARENT, `crates/co_game/src/state/wave6.rs`, `Environment::of_level`: wind per level (row H2)
Today M6 has mean 3 / peak 7 m/s (weather Overcast), so no hat (lift 11 and 17 m/s) can ever fly. WORLD's H2 table (council/WORLD.md) as data. Before `let a = def.mission_id ..`:
```rust
        // WORLD H2: mean and 2 s gust peak of each place, m/s; the weather decides only where the table is silent.
        let (mean, peak) = match def.mission_id {
            1 => (4.0, 8.0), 2 => (3.0, 6.0), 3 => (6.0, 10.0), 4 => (2.0, 4.0), 5 => (1.0, 2.0), 6 => (9.0, 19.0),
            7 => (3.0, 9.0), 8 => (7.0, 14.0), 9 => (4.0, 8.0), 10 => (8.0, 15.0), 11 => (10.0, 20.0),
            _ => (mean, peak),
        };
```
Only H2 needs it; snow, plants and smoke read the same resource, so LIGHT and WORLD should see it first.

## 2. BRAIN: hats (row H2), no patch, a contract
`super::hats::LooseHat { owner: Entity, at_rest }` stands where the hat lies (`Transform`). Fetch: walk there, insert `super::hats::WearHat` on the hat entity, and it is back on his head.
Never through a wall, never more than 12 m from him. Cancel = do nothing, he stays bareheaded.
