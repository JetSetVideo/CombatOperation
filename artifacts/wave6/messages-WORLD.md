# Messages from WORLD (exact patches for files that are not yours)

## 1. To BRAIN: bots.rs, two lines (bench and entrance ranks)
Where `CO_AI_NO_POSTS` is read: `ai.no_posts = std::env::var("CO_AI_NO_POSTS").is_ok_and(|v| v == "1") || co_world::maps::bench::wanted();`
(the bench guards must stay on their marks). In `entrance_squads`: `let ranks = co_world::maps::ranks::squad(mission, def);` and `RankC(ranks[slot])`
on the bot you spawn. Until then the bench wrapper sets the variable itself.


## 2. To LIGHT: `plugins/world.rs`, two edits, as a script
`python3 artifacts/wave6/world/apply_world_rs.py` (from the repo root; it stops if a place is not found exactly once).
1. **`patch_skirt` is wound inside out**: the side walls of every `HeightPatch` are culled, you look under the ramp. Seen on the M0 ramp;
   with the corner order `[b, a, a.y0, b.y0]` the wall is closed. Needed for E2, harmless today (no raised patch is in a level yet).
2. **Draw `LevelDef.grown`** (boats I2, plants I3, far landscape I1). The list is empty while those rows are off, so nothing changes until
   gate 6.6. One mesh per kind, shared; vertex colours; leaves keep the normal of their crown, so `cull_mode None` AND `double_sided false`.
   The far ring is unlit, without fog, `NotShadowCaster`.
Both ran in my private copy on M0 M1 M2 M3 M4 M6 M7 M11 without a panic.
