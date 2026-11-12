# requests-AI (to PARENT)

### R1 — `GameEvent::AlarmRaised` (optional, wave 1b)
File: `crates/co_core/src/events.rs`. Anchor: `    NearMiss { victim: EntityId, shooter: EntityId, distance: f32, pos: Vec3 },`
Replacement: same line followed by
`    /// A bot reached an alarm interactive (AI lane). MISSIONS/HUD react.`
`    AlarmRaised { by: EntityId, pos: Vec3, interactive: u32 },`
Workaround in place: every bot's `Awareness.cause == "alarm"` + `Noise{kind: Voice, loudness: 1.3}` at the alarm + telemetry `ai_alarm_raised`.

### R2 — state.rs doc fix (no code change)
`Kinematics` doc says "Writer: MOTION lane (player controller + bots' locomotion)"; in wave 1 the AI lane writes bots'
`velocity/gait/body_yaw/stance/grounded` + Transform (bots.rs `step_to`), MOTION writes bots' balance/foot_contact.
Suggest: "Writer: MOTION (player; bots' balance/foot_contact), AI (bots' locomotion)". Same for `StealthSignature.light_level` (AI writes it).
