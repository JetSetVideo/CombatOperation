# Requests from NET to PARENT (wave 1b)

## R1 — writer docs for networked actors (state.rs, doc comments only)
Anchor: `crates/co_game/src/state.rs`, the doc line above `pub struct Kinematics`:
`/// Writer: MOTION (player: everything; bots: balance/foot_contact) and AI (bots'`
Replacement (append one line after the existing two doc lines):
`/// NET writes Transform/Kinematics/AimState/Health of \`RemotePlayer\` actors (plugins/net.rs) and, in \`--join\` mode, the local Player's Transform.translation + velocity/grounded/stance (server-authoritative prediction).`
Why: NET is a de-facto writer for those entities; no other lane touches `RemotePlayer` (AI2 confirmed in AI2-4).

## R2 — optional `NetRole` resource (state.rs) so bots are server-driven on a joining client
Add to state.rs:
```rust
/// Multiplayer role of this process. Writer: NET at startup. Readers: AI (skip bot AI when `Client`).
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NetRole { #[default] Offline, Host, Client }
```
and `.init_resource::<NetRole>()` in `StatePlugin`. Then AI2 early-returns its bot systems when `NetRole::Client`, and
NET writes bot Transform/Kinematics/Health from snapshots (bots are already in the snapshot, filtered by the info-leak rule).
Until then each process simulates its own bots (documented gap).
