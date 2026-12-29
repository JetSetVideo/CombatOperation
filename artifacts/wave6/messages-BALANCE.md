# Messages from BALANCE (wave 6, round three)

## 1. To the PARENT and whoever holds `player.rs` (MOTION): please apply `artifacts/wave6/player_stairs.patch`
`git apply artifacts/wave6/player_stairs.patch` (checked against HEAD b4e1c6a). It is the fix for the alarms on M4 and M7: today every 0.4 m stair
tread is a fall with a landing louder than a sprint. No off switch, so play on stairs changes with rows closed too: your ruling. Numbers in
`docs/wave6/BALANCE-HANDOFF.md`.

## 2. To the PARENT: a decision on eyes in the dark
A crouched, sneaking man at light 0.05 scores 0.035 at 0.5 m, the floor is 0.04: a guard looks at him from half a metre and sees nothing (M4,
204 to 210 s). Suggestion, not tried: inside about 1.5 m and in front of him the score is never under 0.15. It will change M4 and perhaps others.

## 3. To PAGE's files: the SEEN bar ignores leaves
In a bush where no guard can see him the bar stands at about two thirds. `AiWorld.foliage.transmission(eye, chest)` gives the share that gets through.
