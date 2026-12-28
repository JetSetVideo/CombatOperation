//! LEAN, STOCKY and BIG on rigid pieces (wave 6, row A2). Meshes come from `co_mesh` through `co_body::bodies`, the same
//! table that lays the hit boxes; this file only turns them into Bevy meshes once at startup and casts the guards.
use super::*;
use co_body::bodies::{self, Bone};
use co_body::co_mesh::{self, figure, Baked, PMesh};
use co_mesh::figure::Piece;

pub fn to_mesh(b: Baked) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, b.pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, b.nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, b.uv)
        .with_inserted_indices(Indices::U32(b.idx))
}

/// Clothes cut from the same table, in the frame of their bone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cut {
    Vest,
    /// Jacket hem, coat skirt, parka skirt, ribbed waistband, robe.
    Hem,
    Coat,
    Parka,
    Rib,
    Robe,
    /// Camouflage band number 0..3 from the ribs up; 3 lies on the belly.
    Stripe(u8),
}

const CUTS: [Cut; 10] = [Cut::Vest, Cut::Hem, Cut::Coat, Cut::Parka, Cut::Rib, Cut::Robe, Cut::Stripe(0), Cut::Stripe(1), Cut::Stripe(2), Cut::Stripe(3)];

pub struct SoldierMeshes {
    /// Bone, piece, face tag (`figure::JACKET`..), mesh.
    pub pieces: Vec<(Bone, Piece, u8, Handle<Mesh>)>,
    pub cuts: HashMap<Cut, (Bone, Handle<Mesh>)>,
}

pub fn build(meshes: &mut Assets<Mesh>) -> Vec<SoldierMeshes> {
    (0..bodies::shapes().len()).map(|i| {
        let mut pieces = vec![];
        for (bone, piece, m) in bodies::drawn_pieces(i) {
            pieces.extend(m.bake_by_tag().into_iter().map(|(tag, b)| (bone, piece, tag, meshes.add(to_mesh(b)))));
        }
        let (s, p) = (&bodies::shapes()[i], bodies::props_of(i));
        let (d, frames) = (BodyDims::from(&p), bodies::bones(&bodies::bind_pose(&p)));
        let up = |t: f32| d.pelvis_y + (d.neck_y - d.pelvis_y) * t;
        let k = p.height / 1.8;
        let cuts = CUTS.into_iter().map(|c| {
            // From, to, ease, flare.
            let (bone, y0, y1, ease, flare) = match c {
                Cut::Vest => (Bone::Chest, up(0.42), up(0.93), 0.022, 0.0),
                Cut::Hem => (Bone::Pelvis, up(-0.19), up(0.03), 0.006, 0.004),
                Cut::Coat => (Bone::Pelvis, up(-0.60), up(0.05), 0.012, 0.045),
                Cut::Parka => (Bone::Pelvis, up(-0.38), up(0.05), 0.020, 0.020),
                Cut::Rib => (Bone::Pelvis, up(-0.06), up(0.05), 0.010, 0.0),
                Cut::Robe => (Bone::Pelvis, up(-0.62), up(0.12), 0.012, 0.025),
                Cut::Stripe(3) => (Bone::Belly, up(0.30), up(0.345), 0.005, 0.0),
                Cut::Stripe(n) => (Bone::Ribs, up(0.50 + 0.13 * n as f32), up(0.545 + 0.13 * n as f32), 0.005, 0.0),
            };
            let bone = if c == Cut::Stripe(2) { Bone::Chest } else { bone };
            // The thighs of BIG stand wider than his hips: whatever hangs over them has to clear them.
            let thigh = d.hip_half + s.leg_out * 0.01 + s.leg[0].1 * 0.01;
            let clear = if matches!(c, Cut::Hem | Cut::Coat | Cut::Parka | Cut::Robe) { (thigh - bodies::trunk_at(s, 1.0, y0.max(s.torso[1].0 * 0.01)).0).max(0.0) } else { 0.0 };
            let mut m: PMesh = figure::garment(s, y0, y1, ease * k + clear, flare * k);
            if let Cut::Stripe(n) = c {
                // Tiger stripes lie askew.
                let mid = Vec3::Y * (y0 + y1) * 0.5;
                let roll = Quat::from_rotation_z([0.14, -0.12, 0.13, -0.13][n as usize]);
                m.transform((Transform::from_translation(mid) * Transform::from_rotation(roll) * Transform::from_translation(-mid)).compute_affine());
            }
            let (o, q) = frames[bone as usize];
            m.transform((Transform::from_rotation(q.inverse()) * Transform::from_translation(-o)).compute_affine());
            (c, (bone, meshes.add(to_mesh(m.bake()))))
        }).collect();
        SoldierMeshes { pieces, cuts }
    }).collect()
}

/// Who gets which body: the written word is `ProportionsC`, before MOTION, GEAR and the rig read it. Agents, civilians and
/// the robot keep theirs. `CO_BODY6_ALL=lean|stocky|big` = one body for every guard (pictures).
pub fn cast_soldiers(
    mut commands: Commands,
    q: Query<(Entity, &NeedsRig, &Actor), (Added<NeedsRig>, With<Bot>, Without<ProportionsC>)>,
    level: Option<Res<LevelInfo>>,
    mut tele: ResMut<Telemetry>,
) {
    if q.is_empty() || w6_off("A2") {
        return;
    }
    let (mission, year) = level.map(|l| (l.mission_id, l.era_year)).unwrap_or((0, 1965));
    for (e, spec, actor) in &q {
        let (arch, sex, _) = Archetype::derive_cast(spec.height, spec.build, spec.archetype, actor.id.0, false);
        let Some(mut m) = bodies::cast(mission, arch, actor.id.0) else { continue };
        match std::env::var("CO_BODY6_ALL").as_deref() {
            Ok("lean") => m = bodies::Morph::Lean,
            Ok("stocky") => m = bodies::Morph::Stocky,
            Ok("big") => m = bodies::Morph::Big,
            _ => {}
        }
        commands.entity(e).insert(ProportionsC(bodies::soldier(m, sex, bodies::period_height(year))));
        tele.add(["body6_lean", "body6_stocky", "body6_big"][m as usize], 1.0);
    }
}

/// `CO_BODY6_LINEUP=1`: LEAN, STOCKY and BIG as guards of the mission, 4 m on +X of the player spawn, facing him: three with
/// hanging arms (z -1.1 to 1.1), behind them the same three holding a rifle that is not there. No `Actor`, so nothing else
/// touches them.
pub fn lineup(mut commands: Commands, spawns: Option<Res<SpawnPoints>>, level: Option<Res<LevelInfo>>) {
    let Some(sp) = spawns.filter(|_| std::env::var("CO_BODY6_LINEUP").is_ok_and(|v| v == "1")) else { return };
    let year = level.map_or(1965, |l| l.era_year);
    for row in 0..2 {
        for (i, m) in [bodies::Morph::Lean, bodies::Morph::Stocky, bodies::Morph::Big].into_iter().enumerate() {
            let p = bodies::soldier(m, Sex::Male, bodies::period_height(year));
            let pos = sp.player + Vec3::new(4.0 + row as f32 * 2.0, 0.0, -1.1 + 1.1 * i as f32);
            let mut e = commands.spawn((
                Name::new("Body6Mannequin"),
                Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
                Visibility::default(),
                NeedsRig { height: p.height, build: p.build, archetype: Some((Archetype::Guard, Sex::Male)), ..default() },
                ProportionsC(p),
            ));
            if row == 0 {
                e.insert(PoseC { pose: co_body::relaxed_pose(&p), ragdoll: false });
            }
        }
    }
}
