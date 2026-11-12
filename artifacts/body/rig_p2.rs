
// --- frames ------------------------------------------------------------------

/// (origin, rotation) of every `Frame` for a character-local pose.
/// Rotation columns: +X right, +Y up-the-bone, +Z back (Bevy -Z forward).
pub fn compute_frames(pose: &Pose) -> [(Vec3, Quat); FRAMES] {
    let rot = |f: &BodyFrame| Quat::from_mat3(&Mat3::from_cols(f.right, f.up, -f.fwd)).normalize();
    let pf = BodyFrame::pelvis(pose);
    let cf = BodyFrame::chest(pose);
    let hf = BodyFrame::from_axes(cf.right, pose.get(Joint::HeadTop) - pose.get(Joint::Head));
    let hand = |w: Joint, t: Joint| BodyFrame::from_axes(cf.right, pose.get(t) - pose.get(w));
    let foot = |heel: Joint, ball: Joint| {
        let fwd = (pose.get(ball) - pose.get(heel)).normalize_or(pf.fwd);
        let mut right = fwd.cross(pf.up);
        if right.length_squared() < 1e-8 {
            right = pf.right;
        }
        let right = right.normalize();
        BodyFrame { right, up: right.cross(fwd), fwd }
    };
    [
        (pose.get(Joint::Pelvis), rot(&pf)),
        (pose.get(Joint::Chest), rot(&cf)),
        (pose.get(Joint::Head), rot(&hf)),
        (pose.get(Joint::WristL), rot(&hand(Joint::WristL, Joint::FingerTipL))),
        (pose.get(Joint::WristR), rot(&hand(Joint::WristR, Joint::FingerTipR))),
        (pose.get(Joint::AnkleL), rot(&foot(Joint::HeelL, Joint::BallL))),
        (pose.get(Joint::AnkleR), rot(&foot(Joint::HeelR, Joint::BallR))),
    ]
}

fn frame_idx(f: Frame) -> usize {
    f as usize
}

fn seg_tf(a: Vec3, b: Vec3, r: f32, ext: f32) -> Transform {
    let d = b - a;
    let len = d.length();
    let dir = if len > 1e-6 { d / len } else { Vec3::Y };
    let (a, b) = (a - dir * ext, b + dir * ext);
    Transform { translation: (a + b) * 0.5, rotation: Quat::from_rotation_arc(Vec3::Y, dir), scale: Vec3::new(r, (len + 2.0 * ext).max(1e-3), r) }
}

fn shade(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn rgb(c: Color) -> [f32; 3] {
    let s = c.to_srgba();
    [s.red, s.green, s.blue]
}

// --- building ------------------------------------------------------------------

fn build_rigs(
    mut commands: Commands,
    q: Query<(Entity, &NeedsRig, Option<&ProportionsC>, Option<&Player>, Option<&Actor>), Added<NeedsRig>>,
    assets: Option<ResMut<RigAssets>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    level: Option<Res<LevelInfo>>,
    mut seq: Local<u32>,
) {
    let Some(mut assets) = assets else { return };
    let year = level.map(|l| l.era_year).unwrap_or(1965);
    for (e, spec, pc, player, actor) in &q {
        let seed = actor.map(|a| a.id.0).unwrap_or(*seq);
        *seq += 1;
        let (arch, sex, derived) = Archetype::derive(spec.height, spec.build, seed, player.is_some());
        let props = pc.map(|p| p.0).unwrap_or(derived);
        let mut outfit = arch.outfit(sex, year, seed);
        outfit.jacket_rgb = rgb(spec.outfit);
        let rest = rest_pose(&props);
        let d = BodyDims::from(&props);
        let g = Girth::from(&props);
        let s = g.s;
        let hs = props.head_scale;
        let fr = compute_frames(&rest);
        let local_in = |f: Frame, p: Vec3| {
            let (o, r) = fr[frame_idx(f)];
            r.inverse() * (p - o)
        };

        let m_jacket = assets.mat(&mut mats, outfit.jacket_rgb, false);
        let m_jacket_dk = assets.mat(&mut mats, shade(outfit.jacket_rgb, 0.72), false);
        let m_trousers = assets.mat(&mut mats, outfit.trousers_rgb, false);
        let m_boots = assets.mat(&mut mats, outfit.boots_rgb, false);
        let m_skin = assets.mat(&mut mats, rgb(spec.skin), false);
        let m_hair = assets.mat(&mut mats, outfit.hair_rgb, true);
        let m_hat = assets.mat(&mut mats, outfit.headgear_rgb, true);
        let m_accent = assets.mat(&mut mats, outfit.accent_rgb, false);
        let m_ink = assets.mat(&mut mats, [0.05, 0.045, 0.06], false);
        let m_shirt = assets.mat(&mut mats, [0.92, 0.90, 0.84], false);
        let m_vest = assets.mat(&mut mats, shade(outfit.trousers_rgb, 0.8), false);
        let m_hand = if outfit.gloves { assets.mat(&mut mats, [0.11, 0.10, 0.09], false) } else { m_skin.clone() };

        let fr_t = |t: f32| assets.frustum[taper_index(t)].clone();
        let flip = Quat::from_rotation_z(std::f32::consts::PI);
        let mut pieces: Vec<(Attach, Handle<Mesh>, Handle<StandardMaterial>)> = Vec::with_capacity(48);
        let framed = |f: Frame, c: Vec3, rot: Quat, sc: Vec3| Attach::Framed { f, t: Transform { translation: c, rotation: rot, scale: sc } };

        // Torso: chest (wide at the shoulders), abdomen, trousers seat, belt.
        let chest_w = d.shoulder_half * 0.9;
        let depth = 0.122 * s * g.torso;
        let c_bot = local_in(Frame::Chest, rest.get(Joint::SpineMid)).y;
        let c_top = local_in(Frame::Chest, rest.get(Joint::Neck)).y - 0.012 * s;
        pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5, 0.008 * s), flip, Vec3::new(chest_w, c_top - c_bot, depth)), fr_t(0.74), m_jacket.clone()));
        let a_top = local_in(Frame::Pelvis, rest.get(Joint::SpineMid)).y + 0.02 * s;
        let a_bot = -0.03 * s;
        let waist_r = chest_w * 0.86;
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, (a_top + a_bot) * 0.5, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r, a_top - a_bot, depth * 0.95)), fr_t(0.86), m_jacket.clone()));
        let hip_rx = d.hip_half + 0.072 * s * g.torso;
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.05 * s, 0.01 * s), Quat::IDENTITY, Vec3::new(hip_rx, 0.1 * s, 0.112 * s * g.torso)), assets.sphere.clone(), m_trousers.clone()));
        pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.005 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(waist_r * 1.0, 0.032 * s, depth * 0.97)), fr_t(1.0), m_boots.clone()));

        // Jacket variations.
        match outfit.jacket {
            Jacket::Trenchcoat => {
                let r = hip_rx + 0.03 * s;
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.15 * s, 0.01 * s), flip, Vec3::new(r * 1.1, 0.30 * s, 0.13 * s * g.torso * 1.1)), fr_t(0.74), m_jacket.clone()));
            }
            Jacket::Suit | Jacket::Leather | Jacket::FieldJacket => {
                pieces.push((framed(Frame::Pelvis, Vec3::new(0.0, -0.07 * s, 0.01 * s), flip, Vec3::new(hip_rx * 1.06, 0.13 * s, 0.12 * s * g.torso)), fr_t(0.86), m_jacket.clone()));
            }
            _ => {}
        }
        if matches!(outfit.jacket, Jacket::Suit) || outfit.tie {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, c_top - 0.065 * s, -depth * 0.93), Quat::from_rotation_x(0.25), Vec3::new(0.075 * s, 0.11 * s, 0.03 * s)), assets.cube.clone(), m_shirt.clone()));
        }
        if matches!(outfit.jacket, Jacket::FieldJacket) {
            for sx in [-1.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.42, c_top - 0.11 * s, -depth * 0.96), Quat::IDENTITY, Vec3::new(0.07 * s, 0.075 * s, 0.025 * s)), assets.cube.clone(), m_jacket_dk.clone()));
            }
        }
        if outfit.vest || matches!(outfit.jacket, Jacket::TacticalVest) {
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, (c_bot + c_top) * 0.5 - 0.02 * s, 0.008 * s), Quat::IDENTITY, Vec3::new(chest_w * 1.75, (c_top - c_bot) * 0.78, depth * 2.25)), assets.cube.clone(), m_vest.clone()));
            for sx in [-1.0, 0.0, 1.0] {
                pieces.push((framed(Frame::Chest, Vec3::new(sx * chest_w * 0.5, c_bot + 0.03 * s, -depth * 1.2), Quat::IDENTITY, Vec3::new(0.065 * s, 0.085 * s, 0.04 * s)), assets.cube.clone(), m_vest.clone()));
            }
        }
        let collar_m = if outfit.scarf { m_accent.clone() } else { m_jacket.clone() };
        if outfit.scarf || matches!(outfit.jacket, Jacket::Trenchcoat | Jacket::Sweater | Jacket::Leather | Jacket::Suit) {
            let ny = local_in(Frame::Chest, rest.get(Joint::Neck)).y;
            pieces.push((framed(Frame::Chest, Vec3::new(0.0, ny + 0.01 * s, 0.006 * s), Quat::IDENTITY, Vec3::new(0.075 * s * g.torso, 0.055 * s, 0.075 * s * g.torso)), fr_t(0.86), collar_m));
        }

        // Neck + head + face + hair + headgear.
        pieces.push((Attach::Seg { a: Joint::Neck, b: Joint::Head, r: 0.05 * s * g.torso, ext: 0.025 * s }, fr_t(0.86), m_skin.clone()));
        let head_sc = Vec3::splat(s * hs);
        pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), assets.head.clone(), m_skin.clone()));
        pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), assets.face.clone(), m_ink.clone()));
        if let Some(h) = assets.hair.get(&outfit.hair).cloned() {
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m_hair.clone()));
        }
        if let Some(h) = assets.headgear.get(&outfit.headgear).cloned() {
            let m = if outfit.headgear == Headgear::Beret { m_accent.clone() } else { m_hat.clone() };
            pieces.push((framed(Frame::Head, Vec3::ZERO, Quat::IDENTITY, head_sc), h, m));
        }

        // Arms: deltoid, sleeve upper/lower (tapered), elbow, wrist, hands.
        for (sh, el, wr) in [(Joint::ShoulderL, Joint::ElbowL, Joint::WristL), (Joint::ShoulderR, Joint::ElbowR, Joint::WristR)] {
            pieces.push((Attach::Ball { j: sh, r: 0.07 * s * g.limb }, assets.sphere.clone(), m_jacket.clone()));
            pieces.push((Attach::Seg { a: sh, b: el, r: 0.06 * s * g.limb, ext: 0.0 }, fr_t(0.86), m_jacket.clone()));
            pieces.push((Attach::Ball { j: el, r: 0.051 * s * g.limb }, assets.sphere.clone(), m_jacket.clone()));
            pieces.push((Attach::Seg { a: el, b: wr, r: 0.052 * s * g.limb, ext: 0.0 }, fr_t(0.74), m_jacket.clone()));
            pieces.push((Attach::Ball { j: wr, r: 0.03 * s }, assets.sphere.clone(), m_hand.clone()));
        }
        pieces.push((framed(Frame::HandL, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.hand_l.clone(), m_hand.clone()));
        pieces.push((framed(Frame::HandR, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.hand_r.clone(), m_hand.clone()));

        // Legs: tapered thigh/shin, knee, boots with toe caps.
        for (hp, kn, an) in [(Joint::HipL, Joint::KneeL, Joint::AnkleL), (Joint::HipR, Joint::KneeR, Joint::AnkleR)] {
            pieces.push((Attach::Seg { a: hp, b: kn, r: 0.088 * s * g.limb, ext: 0.03 * s }, fr_t(0.74), m_trousers.clone()));
            pieces.push((Attach::Ball { j: kn, r: 0.062 * s * g.limb }, assets.sphere.clone(), m_trousers.clone()));
            pieces.push((Attach::Seg { a: kn, b: an, r: 0.064 * s * g.limb, ext: 0.0 }, fr_t(0.74), m_trousers.clone()));
        }
        pieces.push((framed(Frame::FootL, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.boot.clone(), m_boots.clone()));
        pieces.push((framed(Frame::FootR, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(s)), assets.boot.clone(), m_boots.clone()));

        // Cloth + hair chains (anchors in frame-local space).
        let mut chains: Vec<(ClothChain, f32, Handle<StandardMaterial>)> = Vec::new();
        let mk = |frame: Frame, anchor: Vec3, rest_dir: Vec3, nodes: usize, seg: f32, p: ChainParams| ClothChain {
            chain: Chain::new(Vec3::ZERO, Vec3::NEG_Y, nodes, seg, p),
            frame,
            anchor,
            rest_dir: rest_dir.normalize(),
        };
        if outfit.tie {
            chains.push((mk(Frame::Chest, Vec3::new(0.0, c_top - 0.03 * s, -depth - 0.012 * s), Vec3::new(0.0, -1.0, -0.12), 5, 0.06 * s, ChainParams::TIE), 0.02 * s, m_accent.clone()));
        }
        if outfit.scarf {
            chains.push((mk(Frame::Chest, Vec3::new(0.05 * s, c_top - 0.005 * s, depth * 0.75), Vec3::new(0.15, -1.0, 0.45), 6, 0.055 * s, ChainParams::SCARF), 0.03 * s, m_accent.clone()));
        }
        if outfit.coat_tails {
            let r = hip_rx * 1.1 + 0.03 * s;
            let dz = 0.13 * s * g.torso * 1.1;
            for (x, z) in [(-0.4, 0.92), (0.4, 0.92), (-0.95, 0.2), (0.95, 0.2)] {
                chains.push((mk(Frame::Pelvis, Vec3::new(x * r, -0.29 * s, z * dz), Vec3::new(x * 0.2, -1.0, z * 0.25), 4, 0.095 * s, ChainParams::COAT), 0.055 * s, m_jacket.clone()));
            }
        }
        let hk = s * hs;
        match outfit.hair {
            HairStyle::Ponytail => chains.push((mk(Frame::Head, Vec3::new(0.0, 0.15, 0.1) * hk, Vec3::new(0.0, -0.7, 1.0), 6, 0.042 * s, ChainParams::PONYTAIL), 0.026 * s, m_hair.clone())),
            HairStyle::Long => {
                for (x, y, z) in [(-0.07, 0.112, 0.055), (0.0, 0.12, 0.09), (0.07, 0.112, 0.055)] {
                    chains.push((mk(Frame::Head, Vec3::new(x, y, z) * hk, Vec3::new(x * 3.0, -1.0, 0.35), 5, 0.045 * s, ChainParams::HAIR), 0.03 * s, m_hair.clone()));
                }
            }
            _ => {}
        }
        for (ci, (c, r, m)) in chains.iter().enumerate() {
            let n = c.chain.len();
            for node in 0..n - 1 {
                let rr = r * (1.0 - 0.3 * node as f32 / n as f32);
                pieces.push((Attach::Cloth { chain: ci as u8, node: node as u8, r: rr }, fr_t(0.86), m.clone()));
            }
        }
        let cloth = RigCloth { chains: chains.into_iter().map(|c| c.0).collect(), initialized: false };

        commands
            .entity(e)
            .insert((
                RigState { props, rest: rest.clone(), archetype: arch, sex, outfit, local: rest, from_motion: false },
                cloth,
                HitboxSet { parts: Vec::with_capacity(BodyPart::COUNT) },
            ))
            .with_children(|p| {
                for (att, mesh, mat) in pieces {
                    p.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::default(), RigPiece(att)));
                }
            });
    }
}

// --- per-frame -------------------------------------------------------------------

/// Parts the cloth collides with (shrunk a little so cloth sits on the mesh).
const CLOTH_COLLIDERS: [BodyPart; 15] = [
    BodyPart::Head,
    BodyPart::Neck,
    BodyPart::Chest,
    BodyPart::Abdomen,
    BodyPart::UpperBack,
    BodyPart::MiddleBack,
    BodyPart::LowerBack,
    BodyPart::Hips,
    BodyPart::Buttocks,
    BodyPart::ShoulderL,
    BodyPart::ShoulderR,
    BodyPart::UpperLegFrontL,
    BodyPart::UpperLegFrontR,
    BodyPart::UpperLegBackL,
    BodyPart::UpperLegBackR,
];

#[allow(clippy::type_complexity)]
fn update_rigs(
    time: Res<Time>,
    mut actors: Query<(&Transform, &mut RigState, &mut HitboxSet, Option<&PoseC>, &mut RigCloth, &Children)>,
    mut pieces: Query<(&RigPiece, &mut Transform), Without<RigState>>,
    mut tele: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs();
    let (mut n_actors, mut n_motion, mut n_nodes) = (0u32, 0u32, 0u32);
    for (tf, mut rs, mut hb, pose_c, mut cloth, children) in &mut actors {
        n_actors += 1;
        let m = tf.compute_matrix();
        let inv = m.inverse();
        let props = rs.props;
        // 1. Pose: MOTION's PoseC when valid, else the rest pose.
        let mut ragdoll = false;
        let local = match pose_c {
            Some(pc) if pose_is_valid(&pc.pose) => {
                n_motion += 1;
                if pc.ragdoll {
                    ragdoll = true;
                    let mut l = pc.pose.clone();
                    for j in l.joints.iter_mut() {
                        *j = inv.transform_point3(*j);
                    }
                    l
                } else {
                    pc.pose.clone()
                }
            }
            _ => rs.rest.clone(),
        };
        rs.from_motion = pose_c.is_some_and(|pc| pose_is_valid(&pc.pose));
        // 2. Hit boxes (world).
        match pose_c {
            Some(pc) if ragdoll => hitboxes_into(&pc.pose, &props, &mut hb.parts),
            _ => {
                hitboxes_into(&local, &props, &mut hb.parts);
                to_world(&mut hb.parts, m);
            }
        }
        let frames = compute_frames(&local);
        // 3. Cloth (world space), colliding with the world hit boxes.
        let mut cols = [Capsule::new(Vec3::ZERO, Vec3::ZERO, 0.0); CLOTH_COLLIDERS.len()];
        let shrink = 0.022 * props.height / 1.8;
        for (i, bp) in CLOTH_COLLIDERS.iter().enumerate() {
            if let Some((_, c)) = hb.parts.get(bp.index()) {
                cols[i] = Capsule::new(c.a, c.b, (c.radius - shrink).max(0.01));
            }
        }
        let init = !cloth.initialized;
        for cc in cloth.chains.iter_mut() {
            let (o, r) = frames[frame_idx(cc.frame)];
            let anchor = m.transform_point3(o + r * cc.anchor);
            let rest_dir = m.transform_vector3(r * cc.rest_dir).normalize_or(Vec3::NEG_Y);
            if init {
                cc.chain.reset(anchor, rest_dir);
            }
            cc.chain.step(dt, anchor, rest_dir, &cols);
            n_nodes += cc.chain.len() as u32;
        }
        cloth.initialized = true;
        // 4. Visible pieces (actor-local transforms).
        for child in children.iter() {
            let Ok((piece, mut t)) = pieces.get_mut(child) else { continue };
            *t = match piece.0 {
                Attach::Seg { a, b, r, ext } => seg_tf(local.get(a), local.get(b), r, ext),
                Attach::Ball { j, r } => Transform { translation: local.get(j), scale: Vec3::splat(r), ..default() },
                Attach::Framed { f, t: lt } => {
                    let (o, r) = frames[frame_idx(f)];
                    Transform { translation: o + r * lt.translation, rotation: r * lt.rotation, scale: lt.scale }
                }
                Attach::Cloth { chain, node, r } => {
                    let Some(cc) = cloth.chains.get(chain as usize) else { continue };
                    let (i, j) = (node as usize, node as usize + 1);
                    if j >= cc.chain.len() {
                        continue;
                    }
                    seg_tf(inv.transform_point3(cc.chain.pos[i]), inv.transform_point3(cc.chain.pos[j]), r, r * 0.4)
                }
            };
        }
        rs.local = local;
    }
    tele.set("rig_actors", n_actors as f64);
    tele.set("rig_pose_from_motion", n_motion as f64);
    tele.set("rig_cloth_nodes", n_nodes as f64);
    tele.set("rig_update_us", t0.elapsed().as_secs_f64() * 1e6);
}

// --- debug overlay -----------------------------------------------------------------

fn toggle_debug(keys: Option<Res<ButtonInput<KeyCode>>>, mut dbg: ResMut<RigDebug>, mut tele: ResMut<Telemetry>, mut store: ResMut<GizmoConfigStore>, mut configured: Local<bool>) {
    if !*configured {
        let (cfg, _) = store.config_mut::<HitboxGizmos>();
        cfg.depth_bias = -1.0;
        cfg.line.width = 2.0;
        *configured = true;
    }
    if keys.is_some_and(|k| k.just_pressed(KeyCode::F3)) {
        dbg.hitboxes = !dbg.hitboxes;
    }
    tele.set("rig_debug_hitboxes", dbg.hitboxes as u8 as f64);
}

/// Overlay colour per region; back/rear halves darker so the front/back split reads.
pub fn part_color(bp: BodyPart) -> Color {
    use BodyPart::*;
    match bp {
        Heart => Color::srgb(1.0, 0.0, 0.55),
        Head | Neck => Color::srgb(1.0, 0.15, 0.12),
        Chest | Abdomen => Color::srgb(1.0, 0.6, 0.1),
        UpperBack | MiddleBack | LowerBack => Color::srgb(0.95, 0.95, 0.2),
        Groin => Color::srgb(0.9, 0.2, 0.9),
        Hips | Buttocks => Color::srgb(0.6, 0.35, 1.0),
        UpperLegBackL | UpperLegBackR | LowerLegBackL | LowerLegBackR => Color::srgb(0.1, 0.55, 0.45),
        _ => match bp.region() {
            BodyRegion::Arm => Color::srgb(0.2, 0.85, 1.0),
            _ => Color::srgb(0.25, 1.0, 0.3),
        },
    }
}

fn draw_hitboxes(dbg: Res<RigDebug>, q: Query<&HitboxSet>, mut gizmos: Gizmos<HitboxGizmos>) {
    if !dbg.hitboxes {
        return;
    }
    for hb in &q {
        for (bp, c) in &hb.parts {
            let col = part_color(*bp);
            let ax = c.b - c.a;
            let len = ax.length();
            gizmos.sphere(Isometry3d::from_translation(c.a), c.radius, col).resolution(10);
            if len > 1e-4 {
                gizmos.sphere(Isometry3d::from_translation(c.b), c.radius, col).resolution(10);
                let (u, v) = (ax / len).any_orthonormal_pair();
                for o in [u, -u, v, -v] {
                    gizmos.line(c.a + o * c.radius, c.b + o * c.radius, col);
                }
            }
        }
    }
}
