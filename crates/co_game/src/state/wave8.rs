//! Wave 8 contracts (gate 8.0). One writer each, readers named; every value has a default that means "wave 6".
//! Table: `docs/wave8/CONTRACT.md`. Owner: PARENT.
#![allow(dead_code)] // contracts land before their writers
use super::*;

/// Is this row of wave 8 switched off? `CO_W8_OFF=L3,S1` or `ALL`. Read once.
pub fn w8_off(row: &str) -> bool {
    static OFF: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    let off = OFF.get_or_init(|| std::env::var("CO_W8_OFF").unwrap_or_default().split(',').map(|s| s.trim().to_uppercase()).collect());
    off.iter().any(|r| r == "ALL" || r == &row.to_uppercase())
}

/// L1 L2: how the agent is lit. Writer: LIGHT (`beams.rs`), each frame before `CoSet::Hud`. Readers: GAUGE, MIND, CAM.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Exposure {
    /// 0..1, weighted over feet, hips, chest, head.
    pub lit: f32,
    /// 0..1, how much he stands out against what is behind him.
    pub silhouette: f32,
    /// 0 Black, 1 Dim, 2 Half, 3 Lit, 4 Glaring (with hysteresis).
    pub step: u8,
    /// Metres at which an average awake guard facing him starts to suspect within 2 s.
    pub seen_from_m: f32,
    /// 0..1, the strongest searchlight on him now.
    pub beam: f32,
}

/// L3: one searchlight as it is this frame. Writer: LIGHT. Readers: MIND, PAINT (wedge), GAUGE (radar wedge), SWITCH (`on` follows `powered_by`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beam {
    pub pos: Vec3,
    pub dir: Vec3,
    /// Half angles, radians.
    pub inner: f32,
    pub outer: f32,
    pub range: f32,
    pub on: bool,
    /// 0..1, how sure its operator is.
    pub dwell: f32,
    /// Interactive on the power graph.
    pub powered_by: Option<u32>,
    /// Actor who turns it; None = a motor.
    pub operator: Option<EntityId>,
}

#[derive(Resource, Clone, Debug, Default)]
pub struct Beams(pub Vec<Beam>);

/// L3: a searchlight became sure. `pos` = where the light touched him. Writer: LIGHT. Reader: MIND (a sighting for its operator and for men who see the spot).
#[derive(Event, Clone, Copy, Debug)]
pub struct BeamCaught {
    pub beam: usize,
    pub pos: Vec3,
}

/// S1: a hand worked a switch, a fuse box or a siren cut-off. Writer: SWITCH. Readers: MIND (who comes to look), PAINT (thread), GAUGE.
#[derive(Event, Clone, Copy, Debug)]
pub struct Switched {
    pub id: u32,
    pub kind: co_world::InteractiveKind,
    pub on: bool,
    pub by: EntityId,
    pub pos: Vec3,
}

/// S2: a door leaf. Component on the door's `InteractiveC` entity. Writer: SWITCH (`doors.rs`). Readers: CAM and sight (solid when shut), MIND, PAINT.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct DoorC {
    /// 0 shut .. 1 fully open.
    pub open01: f32,
    /// Per second, + = opening.
    pub speed: f32,
    pub locked: bool,
    /// +1 or -1: which way it swings.
    pub swing: f32,
    /// Hinge line on the floor, and the direction from the hinge along the shut leaf.
    pub hinge: Vec3,
    pub along: Vec3,
    /// As the guards left it. Differs from now = something to notice.
    pub guards_left01: f32,
}

/// S2: please move this door. Writers: SWITCH (player's hand), MIND (guards), MOTION (kick). Reader: SWITCH only.
#[derive(Event, Clone, Copy, Debug)]
pub struct DoorPush {
    pub id: u32,
    pub by: EntityId,
    pub from: Vec3,
    /// 0 = quiet hand, 1 = kick.
    pub force: f32,
}

/// R1: how much inside. 0 outside .. 1 inside, eased. Writer: RAIN (`water.rs`). Readers: everybody who draws or hears.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Enclosure {
    pub agent: f32,
    pub camera: f32,
    /// Height of the roof above the agent, m (0 = open sky).
    pub roof_m: f32,
}

/// N1: what the guards believe. Writer: MIND. Readers: GAUGE (ghost in the world and on the radar), PAINT.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Ghost {
    /// Feet of the shared last known position.
    pub pos: Vec3,
    pub yaw: f32,
    /// 0 = nothing to draw.
    pub sure: f32,
    pub age_s: f32,
    /// Guards who search on it.
    pub hunters: u8,
}

/// U2: the ring wave 7's radar has just drawn. Writer: DISC7, after its size has eased. Reader: GAUGE, which hangs the light moon on it.
/// None = nobody draws it yet: the wave 6 disc.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct RadarRing(pub Option<co_core::gauge::Ring>);

/// A1: what the agent's hands do now. Writer: SWITCH (doors, switches). Reader: GAIT (`animation.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HandAct {
    #[default]
    None,
    Flip,
    Push,
    Pull,
    Crank,
    Take,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct HandWork {
    pub act: HandAct,
    /// World point the hand must touch.
    pub at: Vec3,
    /// 0..1 through the action; contact is at 0.5.
    pub t01: f32,
}

pub(super) fn register(app: &mut App) {
    app.init_resource::<Exposure>()
        .init_resource::<Beams>()
        .init_resource::<Enclosure>()
        .init_resource::<Ghost>()
        .init_resource::<HandWork>()
        .init_resource::<RadarRing>()
        .add_event::<BeamCaught>()
        .add_event::<Switched>()
        .add_event::<DoorPush>();
}
