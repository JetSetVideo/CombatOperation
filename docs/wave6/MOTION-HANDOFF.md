# MOTION handoff (wave 6)

## Where things are
- `co_motion/src/turn.rs` who turns and how fast (`TwoYaws`, `track`, `hip_yaw`, `body_yaw`), `limits.rs` joint angles + hard limits (use it for your own poses),
  `raise.rs` raise and hold from `AimState.ads`. Tests + strips: `co_motion/tests/motion7.rs`, `tests/strip/mod.rs`.
- Client: `player.rs` (`Controller.drawn_aim`: hips, girdle and gun follow it, shots do not), `animation.rs` (telemetry `motion7.*`), `camera.rs::test_cam`.
- Private build when a sibling is red: `~/.hermes/cache/scratch/w6/motion/game` (HEAD + links to MOTION's live files), tests in `.../motion/ws`.

## Switches
`B1A` strafe + turn rates (on). `B1` knees, ankles, heel strike (off until its gate). `B2` roll, `E5` stun, `B3` throw, `E6` sleep.

## Done
6.1: strafe twist, raise and hold, turn rates. Numbers and commands: `comms/board-W6-MOTION.md`.
