//! The radar disc: its pictures, its nodes and the system that turns it. Moved out of `hud.rs` unchanged at gate 7.1. Owner: DISC7.
use super::*;

/// Systems this file adds beside `radar`, which keeps its place in the chain of `HudPlugin`. DISC7 registers here.
pub fn build(_app: &mut App) {}

/// Radar: inner radius in px and metres shown to the rim.
pub const RADAR_PX: f32 = 110.0;
pub const RADAR_M: f32 = 45.0;
/// Footstep loudness that draws a radar ring (walk 0.15 yes, sneak 0.04 no).
pub const STEP_RING_MIN: f32 = 0.1;
const N_BOTS: usize = 24;
pub const N_RINGS: usize = 10;
const N_OBJ: usize = 8;

/// Nodes of the disc.
pub struct DiscUi {
    pub radar_root: Entity,
    pub radar_north: Entity,
    pub bot_arrows: Vec<Entity>,
    pub cones: Vec<Entity>,
    pub rings: Vec<Entity>,
    pub obj_marks: Vec<Entity>,
    pub end_zone: Entity,
}

/// Radar engaged-shrink (scale, disc alpha) for `k` 0 (full) .. 1 (aiming / firing).
pub fn radar_shrink(k: f32) -> (f32, f32) {
    let k = k.clamp(0.0, 1.0);
    // SETS4 measured M7: at 0.6 / 0.55 the disc still hid ~40 % of the rope-bridge stair and read opaque.
    (1.0 - 0.5 * k, 1.0 - 0.62 * k)
}

/// Radar ring for a footstep? Walk and louder; never the player's own sneaking.
pub fn step_ring(loudness: f32, own: bool, sneaking: bool) -> bool {
    loudness >= STEP_RING_MIN && !(own && sneaking)
}

/// World -> radar px (y down), rotated so the player's view is up.
pub fn radar_xy(rel: Vec3, yaw: f32) -> Vec2 {
    let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    Vec2::new(rel.dot(right), -rel.dot(fwd)) * (RADAR_PX / RADAR_M)
}

/// Clamp a radar point to the rim (for off-range objectives / end zone).
pub fn clamp_rim(v: Vec2, r: f32) -> (Vec2, bool) {
    let l = v.length();
    if l > r { (v * (r / l), true) } else { (v, false) }
}

/// Arrow pointing up: white fill (tinted by `ImageNode.color`), ink outline.
pub fn arrow_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let tri = |px: f32, py: f32, shrink: f32| -> bool {
        // Triangle tip (0.5, 0.06), base (0.12, 0.92)-(0.88, 0.92) with a notch.
        let x = px / s;
        let y = py / s;
        let top = 0.06 + shrink;
        let bot = 0.92 - shrink * 0.6;
        if y < top || y > bot {
            return false;
        }
        let half = (y - top) / (0.86) * 0.38 - shrink * 0.6;
        let notch = (bot - y) < 0.22 && (x - 0.5).abs() < (0.22 - (bot - y)) * 0.9;
        (x - 0.5).abs() < half && !notch
    };
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * size + x) * 4) as usize;
            if tri(px, py, 0.09) {
                out[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            } else if tri(px, py, 0.0) {
                out[i..i + 4].copy_from_slice(&[18, 16, 22, 255]);
            }
        }
    }
    out
}

/// Vision cone wedge: apex at the image centre, pointing up, `half_deg` wide,
/// alpha fading toward the range.
pub fn cone_rgba(size: u32, half_deg: f32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    let half = half_deg.to_radians();
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = c - (y as f32 + 0.5);
            let r = (dx * dx + dy * dy).sqrt() / c;
            let ang = dx.atan2(dy).abs();
            let i = ((y * size + x) * 4) as usize;
            if r <= 1.0 && ang <= half {
                let a = (1.0 - r * 0.7) * 255.0;
                out[i..i + 4].copy_from_slice(&[255, 255, 255, a as u8]);
            }
        }
    }
    out
}

/// Radar as printed matter: cream paper disc with a halftone screen that darkens toward
/// the rim, a faint hand-drawn half-range ring, 8 compass nicks and a brushed, wobbling
/// ink ring (thick/thin like a brush stroke). `paper` = sRGB bytes.
pub fn radar_rgba(size: u32, paper: [u8; 3]) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    let ink = [22u8, 18, 26];
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let r = (dx * dx + dy * dy).sqrt() / c;
            let a = dy.atan2(dx);
            // Brush ring: radius and width wobble with angle (low-frequency, hand-made).
            let wob = 0.008 * (3.0 * a + 0.7).sin() + 0.005 * (7.0 * a + 2.1).sin();
            let width = 0.045 + 0.018 * (0.5 + 0.5 * (2.0 * a - 0.4).sin()) + 0.006 * (11.0 * a).sin();
            let outer = 0.985 + wob;
            let i = ((y * size + x) * 4) as usize;
            if r > outer {
                continue;
            }
            let mut px = [paper[0], paper[1], paper[2], 240u8];
            if r > outer - width {
                px = [ink[0], ink[1], ink[2], 255];
            } else {
                // Halftone screen at 45 deg, 5 px cells, dot radius grows toward the rim.
                let (u, v) = ((x as f32 + y as f32) / 5.0, (x as f32 - y as f32 + 1000.0) / 5.0);
                let (fu, fv) = (u.fract() - 0.5, v.fract() - 0.5);
                let tone = 0.08 + 0.22 * r * r;
                let dot = (fu * fu + fv * fv).sqrt() < tone.sqrt() * 0.55;
                if dot {
                    px = [(paper[0] as f32 * 0.72) as u8, (paper[1] as f32 * 0.70) as u8, (paper[2] as f32 * 0.68) as u8, 240];
                }
                // Half-range ring, dashed like a pen line.
                if (r - 0.5).abs() < 0.008 && (a * 18.0).sin() > -0.3 {
                    px = [ink[0], ink[1], ink[2], 150];
                }
                // Compass nicks at the rim.
                let k = (a / std::f32::consts::FRAC_PI_4).round() * std::f32::consts::FRAC_PI_4;
                if (a - k).abs() * r < 0.012 && r > outer - width - 0.07 {
                    px = [ink[0], ink[1], ink[2], 255];
                }
            }
            out[i..i + 4].copy_from_slice(&px);
        }
    }
    out
}

/// Enemy blip seen from above: an inked head (circle) with a pointed front wedge (the
/// facing), white fill (tinted by `ImageNode.color`), 2 px ink outline.
pub fn blip_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let shape = |x: f32, y: f32, grow: f32| -> bool {
        let (cx, cy, r) = (0.5, 0.6, 0.27 + grow);
        let head = (x - cx).powi(2) + (y - cy).powi(2) < r * r;
        let top = 0.06 - grow * 1.2;
        let wedge = y > top && y < cy && (x - 0.5).abs() < (y - top) / (cy - top) * (0.2 + grow);
        head || wedge
    };
    for y in 0..size {
        for x in 0..size {
            let (u, v) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let i = ((y * size + x) * 4) as usize;
            if shape(u, v, -0.07) {
                out[i..i + 4].copy_from_slice(&[255, 255, 255, 255]);
            } else if shape(u, v, 0.0) {
                out[i..i + 4].copy_from_slice(&[18, 16, 22, 255]);
            }
        }
    }
    out
}

pub fn spawn_disc(commands: &mut Commands, images: &mut Assets<Image>, palette: &Palette, bang: &Handle<Font>) -> DiscUi {
    let (ink, paper) = (palette.ink, palette.paper);
    let arrow = images.add(image_from(32, 32, arrow_rgba(32)));
    let blip = images.add(image_from(32, 32, blip_rgba(32)));
    let cone = images.add(image_from(64, 64, cone_rgba(64, 32.0)));
    let p8 = paper.to_srgba();
    let radar_img = images.add(image_from(232, 232, radar_rgba(232, [(p8.red * 255.0) as u8, (p8.green * 255.0) as u8, (p8.blue * 255.0) as u8])));
    // Radar (top-right): printed paper disc with a brushed ink ring (one texture).
    let radar = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(20.0),
                top: Val::Px(20.0),
                width: Val::Px(2.0 * RADAR_PX + 10.0),
                height: Val::Px(2.0 * RADAR_PX + 10.0),
                border: UiRect::all(Val::Px(5.0)),
                overflow: Overflow::clip(),
                ..default()
            },
            ImageNode::new(radar_img),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let c = RADAR_PX;
    let cones: Vec<Entity> = (0..N_BOTS)
        .map(|_| commands.spawn((abs_node(0.0, 0.0, 60.0, 60.0), ImageNode { image: cone.clone(), color: Color::NONE, ..default() }, Visibility::Hidden, ChildOf(radar))).id())
        .collect();
    let rings: Vec<Entity> = (0..N_RINGS)
        .map(|_| {
            commands
                .spawn((Node { border: UiRect::all(Val::Px(2.0)), ..abs_node(0.0, 0.0, 10.0, 10.0) }, BorderColor(ink), BorderRadius::MAX, Visibility::Hidden, ChildOf(radar)))
                .id()
        })
        .collect();
    let end_zone = commands
        .spawn((
            Node { border: UiRect::all(Val::Px(2.0)), ..abs_node(0.0, 0.0, 10.0, 10.0) },
            BorderColor(ink),
            BackgroundColor(Color::srgba(0.25, 0.75, 0.35, 0.55)),
            Visibility::Hidden,
            ChildOf(radar),
        ))
        .id();
    let obj_marks: Vec<Entity> = (0..N_OBJ)
        .map(|_| {
            commands
                .spawn((
                    Node { border: UiRect::all(Val::Px(2.0)), ..abs_node(0.0, 0.0, 12.0, 12.0) },
                    BorderColor(ink),
                    BackgroundColor(palette.accents[1]),
                    Transform::from_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                    Visibility::Hidden,
                    ChildOf(radar),
                ))
                .id()
        })
        .collect();
    let bot_arrows: Vec<Entity> = (0..N_BOTS)
        .map(|_| commands.spawn((abs_node(0.0, 0.0, 18.0, 18.0), ImageNode::new(blip.clone()), Visibility::Hidden, ChildOf(radar))).id())
        .collect();
    commands.spawn((abs_node(c - 10.0, c - 10.0, 20.0, 20.0), ImageNode { image: arrow.clone(), color: palette.accents[2], ..default() }, ChildOf(radar)));
    let radar_north = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(20.0), ..default() },
            Text::new("N"),
            tfont(bang, 19.0),
            TextColor(palette.accents[0]),
            TextShadow { offset: Vec2::splat(1.0), color: ink },
            TextLayout::new_with_justify(JustifyText::Center),
            ChildOf(radar),
        ))
        .id();
    DiscUi { radar_root: radar, radar_north, bot_arrows, cones, rings, obj_marks, end_zone }
}

pub fn state_color(s: AlertState, pal: &Palette) -> Color {
    match s {
        AlertState::Unaware => Color::srgb(0.45, 0.62, 0.42),
        AlertState::Suspicious => pal.accents[1],
        AlertState::Searching => Color::srgb(0.95, 0.55, 0.15),
        AlertState::Alerted | AlertState::Combat => pal.accents[0],
    }
}

#[allow(clippy::too_many_arguments)]
pub fn radar(
    mut st: ResMut<HudState>,
    real: Res<Time<Real>>,
    player: Query<(&GlobalTransform, &AimState), With<Player>>,
    bots: Query<(&GlobalTransform, &Awareness, &Health), With<Bot>>,
    level: Res<LevelInfo>,
    mission: Res<MissionStatus>,
    palette: Res<Palette>,
    mut ui: UiQ,
    mut img: Query<&mut ImageNode>,
    mut borders: Query<&mut BorderColor>,
) {
    let t0 = Instant::now();
    let st = &mut *st;
    if st.obj_mission != Some(level.mission_id) {
        st.obj_mission = Some(level.mission_id);
        st.obj_pos = co_world::maps::level(level.mission_id).map(|l| l.objectives.iter().map(|o| (o.id, o.pos)).collect()).unwrap_or_default();
    }
    let Some(u) = &st.ui else { return };
    let Ok((pgt, aim)) = player.single() else { return };
    // SETS4 request (J30 #6: the radar hid M7's watchtower in the fight): while aiming or within
    // 1.5 s of a shot the disc shrinks to 0.6 toward its corner and fades; back in 0.5 s.
    let engaged = aim.ads > 0.5 || (st.shot_cal.is_some() && st.clock - st.shot_t < 1.5);
    let rdt = real.delta_secs().min(0.1);
    st.radar_k = if engaged { (st.radar_k + rdt / 0.25).min(1.0) } else { (st.radar_k - rdt / 0.5).max(0.0) };
    let (sc, fade) = radar_shrink(st.radar_k);
    let side = 2.0 * RADAR_PX + 10.0;
    if let Ok((mut n, _, mut tf)) = ui.get_mut(u.disc.radar_root) {
        // Scaled about its centre: shift the box so the top-right corner stays put.
        let off = Val::Px(20.0 - side * (1.0 - sc) * 0.5);
        if n.right != off {
            n.right = off;
        }
        if n.top != off {
            n.top = off;
        }
        let s3 = Vec3::splat(sc);
        if tf.scale != s3 {
            tf.scale = s3;
        }
    }
    set_img(&mut img, u.disc.radar_root, Color::WHITE.with_alpha(fade));
    let me = pgt.translation();
    let yaw = aim.yaw;
    let c = Vec2::splat(RADAR_PX);
    let scale = RADAR_PX / RADAR_M;
    let north = radar_xy(Vec3::NEG_Z, yaw).normalize_or(Vec2::NEG_Y);
    let north_angle = ui_angle(north);
    let np = c + north * (RADAR_PX - 13.0);
    place(&mut ui, u.disc.radar_north, np.x - 10.0, np.y - 11.0);
    let mut n_bots = 0;
    let mut smoked_n = 0;
    let eye = me + Vec3::Y * 1.6;
    for (i, (gt, aw, hp)) in bots.iter().enumerate() {
        if i >= u.disc.bot_arrows.len() {
            break;
        }
        let v = radar_xy(gt.translation() - me, yaw);
        // Smoke denies the radar too: a bot inside a cloud or behind one is not drawn.
        let in_smoke = hp.alive && smoked(&st.smokes, eye, gt.translation() + Vec3::Y * 1.2);
        smoked_n += in_smoke as u32;
        let on = hp.alive && !in_smoke && v.length() < RADAR_PX - 6.0;
        show(&mut ui, u.disc.bot_arrows[i], on);
        let cone_on = on && !matches!(aw.state, AlertState::Unaware);
        show(&mut ui, u.disc.cones[i], cone_on);
        if !on {
            continue;
        }
        n_bots += 1;
        let heading = ui_angle(radar_xy(gt.forward().as_vec3(), yaw));
        let col = state_color(aw.state, &palette);
        place(&mut ui, u.disc.bot_arrows[i], c.x + v.x - 9.0, c.y + v.y - 9.0);
        turn(&mut ui, u.disc.bot_arrows[i], heading, 1.0);
        set_img(&mut img, u.disc.bot_arrows[i], col.with_alpha(fade.max(0.75)));
        if cone_on {
            let d = 2.0 * 12.0 * scale;
            size(&mut ui, u.disc.cones[i], Val::Px(d), Val::Px(d));
            place(&mut ui, u.disc.cones[i], c.x + v.x - d * 0.5, c.y + v.y - d * 0.5);
            turn(&mut ui, u.disc.cones[i], heading, 1.0);
            set_img(&mut img, u.disc.cones[i], col.with_alpha(0.5));
        }
    }
    for i in bots.iter().count().min(u.disc.bot_arrows.len())..u.disc.bot_arrows.len() {
        show(&mut ui, u.disc.bot_arrows[i], false);
        show(&mut ui, u.disc.cones[i], false);
    }
    st.radar_bots = n_bots;
    st.radar_smoked = smoked_n;
    for (i, &e) in u.disc.rings.iter().enumerate() {
        match st.noise.get(i) {
            Some(&(pos, maxr, age, life, step)) => {
                let rr = (maxr * (age / life).sqrt() * scale).max(2.0);
                let v = radar_xy(pos - me, yaw);
                let on = v.length() - rr < RADAR_PX;
                show(&mut ui, e, on);
                size(&mut ui, e, Val::Px(2.0 * rr), Val::Px(2.0 * rr));
                place(&mut ui, e, c.x + v.x - rr, c.y + v.y - rr);
                if let Ok(mut b) = borders.get_mut(e) {
                    // Footsteps in blue, everything else in ink.
                    let base = if step { palette.accents[2] } else { palette.ink };
                    b.0 = base.with_alpha(1.0 - age / life);
                }
            }
            None => show(&mut ui, e, false),
        }
    }
    // End zone: world-aligned rectangle rotated with the map, or a rim marker when far.
    let ez = level.end_zone;
    let ext = ez.max - ez.min;
    let has_zone = ext.x > 0.01 || ext.z > 0.01;
    show(&mut ui, u.disc.end_zone, has_zone);
    if has_zone {
        let v = radar_xy((ez.min + ez.max) * 0.5 - me, yaw);
        let (w, d) = ((ext.x * scale).max(8.0), (ext.z * scale).max(8.0));
        let (vc, clamped) = clamp_rim(v, RADAR_PX - 10.0);
        let (w, d) = if clamped { (12.0, 12.0) } else { (w, d) };
        size(&mut ui, u.disc.end_zone, Val::Px(w), Val::Px(d));
        place(&mut ui, u.disc.end_zone, c.x + vc.x - w * 0.5, c.y + vc.y - d * 0.5);
        turn(&mut ui, u.disc.end_zone, north_angle, 1.0);
    }
    for (i, &e) in u.disc.obj_marks.iter().enumerate() {
        let todo = st.obj_pos.get(i).filter(|(id, _)| !mission.objectives.iter().any(|o| o.0 == *id && o.2));
        show(&mut ui, e, todo.is_some());
        if let Some(&(_, pos)) = todo {
            let (v, _) = clamp_rim(radar_xy(pos - me, yaw), RADAR_PX - 9.0);
            place(&mut ui, e, c.x + v.x - 6.0, c.y + v.y - 6.0);
        }
    }
    st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radar_rotates_with_yaw() {
        // Yaw 0 looks down -Z: a point 10 m ahead is straight up on the radar.
        let v = radar_xy(Vec3::new(0.0, 0.0, -10.0), 0.0);
        assert!(v.x.abs() < 1e-4 && v.y < 0.0);
        // Turned 90 deg left (yaw +pi/2 looks down -X): the same point is now to the right.
        let v = radar_xy(Vec3::new(0.0, 0.0, -10.0), std::f32::consts::FRAC_PI_2);
        assert!(v.x > 0.0 && v.y.abs() < 1e-3, "{v}");
        // A point to the player's left (-X at yaw 0) is left on screen.
        assert!(radar_xy(Vec3::new(-5.0, 0.0, 0.0), 0.0).x < 0.0);
        assert!((ui_angle(Vec2::new(0.0, -1.0))).abs() < 1e-6);
        assert!((ui_angle(Vec2::new(1.0, 0.0)) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        let (c, cl) = clamp_rim(Vec2::new(300.0, 0.0), 100.0);
        assert!(cl && (c.x - 100.0).abs() < 1e-4);
    }

    #[test]
    fn footstep_rings_skip_own_sneaking() {
        assert!(step_ring(0.15, false, false));
        assert!(!step_ring(0.04, false, false));
        assert!(!step_ring(0.3, true, true));
        assert!(step_ring(0.3, true, false));
    }
}
