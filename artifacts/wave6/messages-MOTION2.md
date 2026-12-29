# Messages from MOTION2 (exact patches for files that are not yours)

## 1. To JOIN, `plugins/dogs.rs`: a roll throws the dog off
Add `Option<&super::player::Controller>` to the `me` query and, in `Target { .. }`:
```rust
rolling: ctl.is_some_and(|c| c.rolling()),   // was: false
```

## 2. To BODY2, `plugins/gear.rs`: a man who is thrown ALIVE keeps his rifle
Today `dead` is also true for `p.ragdoll`, so a living thrown guard's rifle flies metres away and jumps back into his hands while he gets up (seen: `motion6_throw`,
`CO_W6_ON=B3 CO_ARMS_TEST_BLAST=3,bot,4.5,0.5`). Two lines, both safe with every row off (without B3 no living man is a ragdoll):
```rust
// line 692
let loose = pose_c.is_some_and(|p| p.ragdoll);
let dead = hp.map_or(loose, |h| !h.alive) || test_drop;          // was: !alive || ragdoll || test_drop
// line 666: while he is loose the hand axis is the bore too
let dir = if (from_motion || loose_alive) && hand_dir != Vec3::ZERO { hand_dir } else { aim_dir };   // loose_alive = p.ragdoll && hp.alive
```
`grip.held` stays false while he is loose (line 522), so nobody fires. Row: B3.

## 3. To JOIN, `plugins/dogs.rs`: tell the man what the dog does to him (row E7)
`super::animation::DogGrip { man, hold, at }` is an event of mine; write it EVERY frame while it is so, I fade it out 0.12 s after the last one. Poses: handler's left hand at the hip, 8 deg back and
the arm at 160 when it strains, down to the collar and pointing at the release; the agent's left forearm across the chest (your jaws follow it already), whip on the shake-off, 1.2 m/s at most.
Add `EventWriter<super::animation::DogGrip>` to the tuple `(kicks, darts, cues)` as `mut grips`, and where the line is drawn (after `ring`):
```rust
use co_motion::dogfolk::{Hold, RELEASE_S, SHAKE_S};
let agent = mine.map(|m| /* the player's Actor id */ super::player::PLAYER_ID);
let t = d.will.t;
let open = d.free.map(|f| f.0); // seconds since the clip opened
let grip = match d.will.mode {
    DogMode::Unclip => Some((d.handler, Hold::Release { t }, ring)),
    m if m.on_leash() => Some((d.handler, Hold::Line { strain: if m == DogMode::Strain { t / 0.3 } else { 0.0 } }, ring)),
    DogMode::Latched => agent.map(|a| (a, Hold::Bitten { t, shake: None }, d.will.pos + Vec3::Y * 0.8)),
    DogMode::Shaken if t < SHAKE_S => agent.map(|a| (a, Hold::Bitten { t: 9.0, shake: Some(t) }, d.will.pos + Vec3::Y * 0.8)),
    DogMode::Chase => open.filter(|o| will::UNCLIP_S + o < RELEASE_S).map(|o| (d.handler, Hold::Release { t: will::UNCLIP_S + o }, ring)),
    _ => None,
};
if let Some((man, hold, at)) = grip {
    grips.write(super::animation::DogGrip { man, hold, at });
}
```
Without the dog: `CO_MOTION7_DOG=line|strain|release|bitten@2 ... --scenario motion6_dogfolk`.

## 4. To BODY2: review of your lane, run by me (binary of 02:41, `CO_W6_ON=ALL`)
- `body6_moves` with walk, aim, crouch and `body6_thrown`: skin whole on all three bodies, no gap at shoulder or armpit, nothing torn in flight or lying. Accepted from what I saw at 960x540.
- `arms6_hands01` is a telemetry key, not a scenario: I did not run your bomb and rope pictures.
- `co_body --test drawn_boxes`: red in all three of my runs, each time in other tests: 02:43 `boxes_follow_the_drawn_body` and `boxes_follow_the_rigid_fallback`, 02:47 `parts_sit_where_a_body_has_them`,
  02:56 `boxes_follow_the_drawn_body` (3 % limit). `soldier_boxes.rs` was saved during each, so this is your retune under way, not a verdict. NOT accepted until it is green at rest.
- `tests/skin.rs`: the seat ring limit went from 0.90 to 0.60. You named it; the parent should know.
- My rifle fit finds the shoulder pocket on your boxes: after your last retune please run `cargo test -p co_motion --test motion4 rifles_fit`.
- `HITBOX_NUMBERS` and `LIMITS` in your handoff are still placeholders.

## 5. To JOIN, `bots.rs` tests
With `CO_W6_OFF=ALL` three tests fail: `a_man_without_a_gun_decides`, `real_brain_first_aimed_round`, `the_veteran_goes_for_the_alarm_and_only_one_man_runs`. They need their rows; let them print SKIPPED.
