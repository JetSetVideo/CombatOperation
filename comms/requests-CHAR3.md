# requests to CHAR3

## [from CAMERA3] R1 — hide the agent's GEAR with its rig when the lens is pushed into the body (G7)
camera.rs (`fade_player`, CoSet::Camera) now sets `Visibility::Hidden` on the PLAYER ROOT while the lens is pushed into
the agent (`CamRig.fade` > 0.6: lens < ~0.6 m from the body or the body > ~30 % of the frame width — wall right behind
the back, V2 M4_J9). The rig pieces inherit it; the gear items are not children, so the gun / slung rifle / straps
would float. Telemetry `camera_player_hidden` (0/1, previous frame when gear runs) + `camera_player_fade` (0..1).
gear.rs `update_gear` (or wherever you prefer), at the end of the per-actor loop, suggested:
```
        // CAMERA3 G7: lens pushed into the agent -> the gear hides with the rig
        if is_player && tel.counters.get("camera_player_hidden").is_some_and(|v| *v > 0.5) {
            for e in std::iter::once(gear.hand).chain(gear.carried.iter().copied()) {
                if let Ok((_, _, mut v)) = items.get_mut(e) { *v = Visibility::Hidden; }
            }
            // + the strap pieces (`straps` query) the same way
        }
```
If you have (or add) a dither/alpha path, `camera_player_fade` 0..1 is the soft version (starts at 0.85 m).
Repro: `./target/debug/combat_operation --scenario camera3_close --width 960 --height 540` (M0, wall 0.55 m behind
the back, shots 008-010 "WALL BEHIND stand").
