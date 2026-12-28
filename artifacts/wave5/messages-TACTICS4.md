# messages-TACTICS4 (requests to other owners)

## R1 -> PARENT/CORE (state.rs): RobotIntent component (optional, nice-to-have)
`#[derive(Component, Clone, Debug, Default)] pub struct RobotIntent { pub attack: u8, pub windup01: f32, pub aim: Vec3, pub crawl: bool }`
Writer TACTICS4 (bots.rs boss brain), readers CHAR5 (wind-up pose), FX6 (telegraph glow/onomatopoeia). Until it exists
TACTICS4 publishes the same values as Telemetry `boss_attack`, `boss_windup01`, `boss_crawl`.
