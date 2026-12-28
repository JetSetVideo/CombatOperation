//! Wave 6 GEAR, row E1: the agent's knife, drawn. In the right palm while ARMS says so (`arms6_knife01` = 1, same hand rule
//! as a gun: palm + hand axis = blade), else in its sheath behind the left hip. Models: `co_body::props6::knife`.
//! Evening dress and catsuit (`CarryPolicy::Concealed`: M2, M4) show no sheath, only the knife in the hand.
//! QA: `CO_GEAR6_KNIFE=hand` forces it into the hand, `rack` hangs the three models 1.2 m in front (+X) of the spawn.
//! Telemetry: `gear6_knife` (0 hidden, 1 belt, 2 hand).
use super::*;
use co_body::props6::knife::{belt_local, handle_shows, knife, KnifeModel, Piece, KNIFE_K};

pub fn plugin(app: &mut App) {
    if w6_off("E1") {
        return;
    }
    app.add_systems(PostStartup, spawn_knife).add_systems(Update, place_knife.in_set(CoSet::Rig).after(super::place_gear));
}

#[derive(Component)]
struct Knife {
    model: KnifeModel,
    sheath: Entity,
    force_hand: bool,
}

#[derive(Component)]
struct Sheath;

/// ARMS' flag, readable by `place_gear`: the gun leaves the hand while the knife is in it.
pub fn in_hand(tel: &Telemetry) -> bool {
    !w6_off("E1") && (tel.counters.get("arms6_knife01").is_some_and(|v| *v > 0.5) || forced_hand())
}

/// Knife, rope and bomb acts, the beats between them included: no gun in the hands (request of ARMS).
pub fn hands_busy(tel: &Telemetry) -> bool {
    in_hand(tel) || (!w6_off("E1") && tel.counters.get("arms6_hands01").is_some_and(|v| *v > 0.5))
}

fn forced_hand() -> bool {
    static F: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *F.get_or_init(|| std::env::var("CO_GEAR6_KNIFE").is_ok_and(|v| v == "hand"))
}

/// A `co_mesh` piece as a Bevy mesh (one colour per piece, so no vertex colours).
pub fn to_mesh(p: &Piece) -> Mesh {
    use bevy::render::mesh::{Indices, PrimitiveTopology};
    let b = p.mesh.bake();
    Mesh::new(PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
        .with_inserted_indices(Indices::U32(b.idx))
}

pub fn spawn_pieces(commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, pieces: &[Piece]) -> Entity {
    // "GearItem" = the name RENDER reads as "belongs to an actor" (night shading, heat).
    let root = commands.spawn((Name::new("GearItem"), Transform::default(), Visibility::Hidden)).id();
    for p in pieces {
        let mat = if p.printed {
            // Bare steel keeps its value at night, when every lit thing on an actor turns into one dark mass.
            mats.add(StandardMaterial { base_color: Color::srgb(p.rgb[0], p.rgb[1], p.rgb[2]), unlit: true, ..default() })
        } else {
            flat(mats, p.rgb, 0.6)
        };
        commands.spawn((Mesh3d(meshes.add(to_mesh(p))), MeshMaterial3d(mat), Transform::default(), ChildOf(root)));
    }
    root
}

fn spawn_knife(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, level: Option<Res<LevelInfo>>, spawns: Option<Res<SpawnPoints>>) {
    let mission = level.map_or(0, |l| l.mission_id);
    let model = knife(mission);
    let sheath = spawn_pieces(&mut commands, &mut meshes, &mut mats, &model.sheath);
    commands.entity(sheath).insert(Sheath);
    let e = spawn_pieces(&mut commands, &mut meshes, &mut mats, &model.knife);
    commands.entity(e).insert(Knife { model, sheath, force_hand: forced_hand() });
    if std::env::var("CO_GEAR6_KNIFE").is_ok_and(|v| v == "rack") {
        let Some(sp) = spawns else { return };
        for (i, m) in [1u32, 5, 6, 8].into_iter().enumerate() {
            let k = knife(m);
            for (j, part) in [&k.knife, &k.sheath].into_iter().enumerate() {
                let r = spawn_pieces(&mut commands, &mut meshes, &mut mats, part);
                let at = sp.player + Vec3::new(1.2, 1.78 - 0.13 * i as f32, 0.02 - 0.36 * j as f32);
                // Seen from the spawn: tip to the right, spine up.
                commands.entity(r).insert((Transform::from_translation(at).with_rotation(Quat::from_rotation_y(std::f32::consts::PI)).with_scale(Vec3::splat(KNIFE_K)), Visibility::Visible));
            }
        }
    }
}

#[allow(clippy::type_complexity)]
fn place_knife(
    player: Query<(&Transform, &Gear, Option<&PoseC>), (With<Player>, Without<Knife>, Without<Sheath>)>,
    mut knives: Query<(&Knife, &mut Transform, &mut Visibility), Without<Sheath>>,
    mut sheaths: Query<(&mut Transform, &mut Visibility), With<Sheath>>,
    mut tel: ResMut<Telemetry>,
) {
    let (Ok((tf, gear, pose)), Ok((k, mut kt, mut kv))) = (player.single(), knives.single_mut()) else { return };
    let Ok((mut st, mut sv)) = sheaths.get_mut(k.sheath) else { return };
    let (src, world) = match pose {
        Some(pc) if pose_is_valid(&pc.pose) => (&pc.pose, pc.ragdoll),
        _ => (&gear.rest, false),
    };
    let mut wp = Pose { joints: src.joints, root_offset: Vec3::ZERO };
    if !world {
        wp.joints.iter_mut().for_each(|j| *j = tf.transform_point(*j));
    }
    let hidden = tel.counters.get("camera_player_hidden").is_some_and(|v| *v > 0.5);
    let hand = !world && (k.force_hand || in_hand(&tel));
    let pf = BodyFrame::pelvis(&wp);
    let frame = (wp.get(Joint::Pelvis), frame_rot(&pf));
    // The coat hem stands 12 to 18 % outside the hips. The sheath hangs BEHIND the hip: the back's depth, not the belly's (BODY).
    let m = co_body::bodies::measures(&gear.props);
    let (hw, back) = (gear.hip_half * 1.14, m.hip_back.max(m.belly_back) * 1.14);
    let (bp, br) = to_world(frame, belt_local(&k.model, gear.s, hw, back));
    let scale = Vec3::splat(KNIFE_K * gear.s);
    let belt = gear.policy != CarryPolicy::Concealed && !hidden;
    *st = Transform { translation: bp, rotation: br, scale };
    sv.set_if_neq(if belt { Visibility::Visible } else { Visibility::Hidden });
    let shown = if hand && !hidden {
        let (w, t) = (wp.get(Joint::WristR), wp.get(Joint::FingerTipR));
        let palm = w + (t - w) * 0.42;
        *kt = Transform { translation: palm, rotation: cg::look_rot((t - w).normalize_or(Vec3::NEG_Z), Vec3::Y), scale };
        2
    } else {
        *kt = *st;
        (belt && handle_shows(k.model.kind)) as u8
    };
    kv.set_if_neq(if shown > 0 { Visibility::Visible } else { Visibility::Hidden });
    tel.set("gear6_knife", shown as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Real systems, no window: belt -> hand -> bomb beat without a knife -> belt.
    #[test]
    fn knife_and_gun_share_the_right_hand() {
        let mut w = World::new();
        w.init_resource::<Assets<Mesh>>();
        w.init_resource::<Assets<StandardMaterial>>();
        w.init_resource::<Telemetry>();
        w.init_resource::<WorldSolids>();
        w.init_resource::<Time>();
        w.init_resource::<GearCost>();
        let me = w
            .spawn((
                Actor { id: co_core::EntityId(1), team: 0 },
                Player,
                Transform::from_xyz(3.0, 0.0, 5.0).with_rotation(Quat::from_rotation_y(1.0)),
                Health::default(),
                ProportionsC(Proportions::default()),
                WeaponGrip { held: true, name: cc::by_id("smg9c").unwrap().name.to_string(), ..default() },
            ))
            .id();
        let mut start = Schedule::default();
        start.add_systems((init_gear_assets, spawn_knife).chain());
        start.run(&mut w);
        let mut s = Schedule::default();
        s.add_systems((attach_gear, write_grips, place_gear, place_knife).chain());
        let mut look = |w: &mut World, knife: f64, hands: f64| {
            w.resource_mut::<Telemetry>().set("arms6_knife01", knife);
            w.resource_mut::<Telemetry>().set("arms6_hands01", hands);
            for _ in 0..3 {
                w.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
                s.run(w);
            }
            let gun = w.get::<Gear>(me).unwrap().hand;
            let gun_seen = *w.get::<Visibility>(gun).unwrap() != Visibility::Hidden;
            let kt = w.query::<(&Knife, &Transform)>().single(w).map(|(_, t)| *t).unwrap();
            let tf = *w.get::<Transform>(me).unwrap();
            let rest = rest_pose(&Proportions::default());
            let (a, b) = (tf.transform_point(rest.get(Joint::WristR)), tf.transform_point(rest.get(Joint::FingerTipR)));
            (gun_seen, kt.translation.distance(a + (b - a) * 0.42), w.resource::<Telemetry>().counters["gear6_knife"])
        };
        let belt = look(&mut w, 0.0, 0.0);
        assert!(belt.0 && belt.1 > 0.3 && belt.2 == 1.0, "{belt:?}");
        let hand = look(&mut w, 1.0, 1.0);
        if w6_off("E1") {
            // Row closed: today's game, the gun stays. `CO_W6_ON=E1 cargo test` checks the open row.
            assert!(hand.0 && hand.2 == 1.0, "{hand:?}");
            return;
        }
        assert!(!hand.0 && hand.1 < 0.005 && hand.2 == 2.0, "{hand:?}");
        let beat = look(&mut w, 0.0, 1.0);
        assert!(!beat.0 && beat.2 == 1.0, "no gun between the beats {beat:?}");
        assert!(look(&mut w, 0.0, 0.0).0, "the gun comes back");
    }
}
