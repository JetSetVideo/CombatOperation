//! Wave 6, lane PROPS: the timed charge of M8 (rows E1 + G2). One closed case with a clock, two bells and one red plug.
//!
//! * Rule: `co_destruction::bomb`. The 90 s start when the agent enters the party floor. HAND (DEFUSE, 4 s) is run by
//!   ARMS (`knife.rs`): this file submits the candidate, ARMS sets `InteractiveC.on = false` when the plug is out.
//! * Outcome for the mission, on the case's `InteractiveC` (id `BOMB_ID`): `on` = live; off with `hp > 0` = defused; off with
//!   `hp == 0` = it went off. The mission goes on either way.
//! * Drawn tick: `SoundCue::Tick` every frame while it runs, `dur_s` = seconds left (FX owns rhythm and size, LETTER-14).
//!   The guards never hear it. The blast is one `Explosion` + `Noise{Explosion}`, like any other.
//!
//! Telemetry: `bomb_state` (0 waiting 1 running 2 defused 3 blown, -1 none), `bomb_left_s`, `bomb_dist_m`, `bomb_tick_px`,
//! `bomb_tick_period_s`, `bomb_us`.
//! QA: `CO_PROPS6_BOMB=x,y,z[,seconds]` puts one there on any level (starts at once within 40 m);
//! `CO_PROPS6_START=x,y,z,yaw_deg` starts the agent there (any floor).
use crate::state::*;
use bevy::prelude::*;
use co_core::events::NoiseKind;
use co_core::{onoma, Aabb, CueId, EntityId, GameEvent, MaterialId};
use co_destruction::bomb::{Bomb, BombState, BLAST_ENERGY, BLAST_RADIUS, CLOCK_S};
use co_input::context::{Candidate, Hand, Target};

pub struct BombPlugin;

pub const BOMB_ID: u32 = 8990;
/// `source` of the noise and credit of the blast.
pub const BOMB_SOURCE: EntityId = EntityId(u32::MAX - 11);
/// `hold` id of the drawn tick.
const TICK_HOLD: u32 = 1;
const REACH_M: f32 = 1.5;
/// Case: width, height, depth; it stands on a wine crate of this height.
const CASE: Vec3 = Vec3::new(0.44, 0.34, 0.22);
const CRATE_H: f32 = 0.32;
/// M8: east side of the party floor, 19 m from the scripted route, dial toward the stairs.
const M8_AT: Vec3 = Vec3::new(12.0, 14.4, -12.0);

impl Plugin for BombPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, test_start);
        if w6_off("E1") {
            return;
        }
        app.add_systems(Startup, spawn_bomb)
            .add_systems(Update, submit.in_set(ContextSet::Submit).run_if(resource_exists::<BombRt>))
            .add_systems(Update, (run, draw).chain().in_set(CoSet::Destruction).run_if(resource_exists::<BombRt>));
    }
}

#[derive(Component)]
struct BombCase;

/// Moving parts.
#[derive(Component, Clone, Copy, PartialEq)]
enum Part {
    Hand,
    Hammer,
    Plug,
    Still,
}

#[derive(Resource)]
struct BombRt {
    b: Bomb,
    solid: usize,
    /// Where the hands work: middle of the front of the case.
    front: Vec3,
    dir: Vec3,
    phase: f32,
}

fn floats(k: &str) -> Vec<f32> {
    std::env::var(k).unwrap_or_default().split(',').filter_map(|x| x.trim().parse().ok()).collect()
}

fn test_start(mut q: Query<(&mut Transform, &mut Kinematics, &mut AimState), With<Player>>) {
    if let (&[x, y, z, yaw], Ok((mut t, mut k, mut a))) = (&floats("CO_PROPS6_START")[..], q.single_mut()) {
        let yaw = yaw.to_radians();
        (t.translation, t.rotation) = (Vec3::new(x, y, z), Quat::from_rotation_y(yaw));
        (k.body_yaw, a.yaw) = (yaw, yaw);
    }
}

fn spawn_bomb(mut commands: Commands, args: Res<crate::cli::Args>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, mut solids: ResMut<WorldSolids>) {
    let (at, b) = match floats("CO_PROPS6_BOMB")[..] {
        [x, y, z, ref rest @ ..] => {
            let at = Vec3::new(x, y, z);
            (at, Bomb::new(at, Aabb::from_center_half(at, Vec3::splat(40.0)), rest.first().copied().unwrap_or(CLOCK_S)))
        }
        // The party floor without its stairwell.
        _ if args.mission == 8 => (M8_AT, Bomb::new(M8_AT, Aabb::new(Vec3::new(-16.5, 14.2, -44.0), Vec3::new(19.5, 17.6, -5.2)), CLOCK_S)),
        _ => return,
    };
    // Local +Z = the front with the dial; it looks west.
    let rot = Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let dir = rot * Vec3::Z;
    let mid = at + Vec3::Y * (CRATE_H + CASE.y * 0.5);
    let mut mat = |r: f32, g: f32, b: f32, glow: f32| mats.add(StandardMaterial { base_color: Color::srgb(r, g, b), emissive: LinearRgba::rgb(r * glow, g * glow, b * glow), perceptual_roughness: 0.7, ..default() });
    let (wood, steel, edge, paper, ink, brass, red) =
        (mat(0.62, 0.42, 0.22, 0.0), mat(0.26, 0.31, 0.27, 0.0), mat(0.13, 0.15, 0.14, 0.0), mat(0.96, 0.93, 0.82, 0.5), mat(0.05, 0.05, 0.06, 0.0), mat(0.85, 0.62, 0.20, 0.1), mat(0.88, 0.10, 0.08, 0.35));
    let (cube, cyl, ball) = (meshes.add(Cuboid::new(1.0, 1.0, 1.0)), meshes.add(Cylinder::new(0.5, 1.0)), meshes.add(Sphere::new(0.5)));
    let it = InteractiveC { id: BOMB_ID, kind: co_world::InteractiveKind::Safe, on: true, hp: 1.0, links: vec![] };
    let root = commands.spawn((Name::new("Bomb"), BombCase, it, Transform::from_translation(mid + dir * (CASE.z * 0.5 + 0.02)).with_rotation(rot), Visibility::default())).id();
    // Origin = middle of the front, 2 cm off the steel. z < 0 lies in the case.
    let back = -(CASE.z * 0.5 + 0.02);
    let out = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let mut add = |mesh: &Handle<Mesh>, m: &Handle<StandardMaterial>, t: Transform, p: Part| {
        let e = commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(m.clone()), t, p, Name::new("BombPart"))).id();
        commands.entity(root).add_child(e);
    };
    let t = |x: f32, y: f32, z: f32, s: Vec3| Transform::from_xyz(x, y, z).with_scale(s);
    let s = Part::Still;
    add(&cube, &wood, t(0.0, -(CASE.y + CRATE_H) * 0.5, back, Vec3::new(0.56, CRATE_H, 0.36)), s);
    add(&cube, &steel, t(0.0, 0.0, back, CASE), s);
    for y in [-0.5, 0.5] {
        add(&cube, &edge, t(0.0, y * (CASE.y - 0.03), back, Vec3::new(CASE.x + 0.02, 0.03, CASE.z + 0.02)), s);
    }
    // Clock on the left two thirds: ring, face, twelve strokes, the red end mark, one hand.
    let c = Vec3::new(-0.07, 0.01, 0.0);
    add(&cyl, &edge, t(c.x, c.y, -0.012, Vec3::new(0.27, 0.03, 0.27)).with_rotation(out), s);
    add(&cyl, &paper, t(c.x, c.y, -0.004, Vec3::new(0.235, 0.03, 0.235)).with_rotation(out), s);
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.0;
        let big = k % 3 == 0;
        let (len, w) = if big { (0.030, 0.012) } else { (0.018, 0.006) };
        let d = Vec3::new(a.sin(), a.cos(), 0.0);
        add(&cube, if k == 0 { &red } else { &ink }, Transform::from_translation(c + d * (0.108 - len * 0.5) + Vec3::Z * 0.012).with_rotation(Quat::from_rotation_z(-a)).with_scale(Vec3::new(w, len, 0.004)), s);
    }
    add(&cube, &red, Transform::from_translation(c), Part::Hand);
    add(&cyl, &ink, t(c.x, c.y, 0.018, Vec3::new(0.024, 0.012, 0.024)).with_rotation(out), s);
    // Two bells and the hammer between them.
    for x in [-0.06, 0.06] {
        add(&ball, &brass, t(c.x + x, CASE.y * 0.5 + 0.035, back, Vec3::new(0.095, 0.08, 0.095)), s);
    }
    add(&cube, &ink, Transform::from_xyz(c.x, CASE.y * 0.5 + 0.05, back), Part::Hammer);
    // The one plug, on the right, with its socket and lead.
    add(&cyl, &edge, t(0.15, -0.05, -0.012, Vec3::new(0.085, 0.03, 0.085)).with_rotation(out), s);
    add(&cyl, &red, t(0.15, -0.05, 0.02, Vec3::new(0.055, 0.075, 0.055)).with_rotation(out), Part::Plug);
    add(&cube, &ink, t(0.15, 0.08, -0.004, Vec3::new(0.012, 0.20, 0.012)), s);

    let half = Vec3::new(0.18, (CASE.y + CRATE_H) * 0.5, 0.28);
    let solid = solids.solids.len();
    solids.solids.push(Solid { aabb: Aabb::from_center_half(at + Vec3::Y * half.y, half), material: MaterialId::SheetMetal, chunk: u32::MAX, alive: true, entity: None, surface: co_core::Surface::Metal });
    info!("bomb: at {at}, {:.0} s", b.total_s);
    commands.insert_resource(BombRt { b, solid, front: mid + dir * (CASE.z * 0.5 + 0.02), dir, phase: 0.0 });
}

/// DEFUSE on the tag while it lives. ARMS runs the work, the pose and the kept progress.
fn submit(rt: Res<BombRt>, player: Query<&Transform, With<Player>>, solids: Res<WorldSolids>, mut out: ResMut<ContextCandidates>) {
    let Ok(me) = player.single() else { return };
    if matches!(rt.b.state, BombState::Defused | BombState::Blown) || (me.translation.y - rt.b.pos.y).abs() > 1.0 {
        return;
    }
    let dist = (rt.front - me.translation).with_y(0.0).length();
    // From the front only: the hands need the dial.
    if dist > REACH_M || (me.translation - rt.front).dot(rt.dir) < 0.0 {
        return;
    }
    let eye = me.translation + Vec3::Y * 1.62;
    let d = rt.front - eye;
    let clear = !solids.raycast(&co_core::Ray::new(eye, d.normalize_or(Vec3::NEG_Y)), (d.length() - 0.15).max(0.0)).is_some_and(|(i, _)| i != rt.solid && solids.solids[i].material.props().transparency < 0.5);
    out.0.push(Candidate { hand: Hand::Defuse, target: Target::Interactive(BOMB_ID), pos: rt.front, range: REACH_M, dist, clear, any_angle: false, word: Hand::Defuse.word() });
}

#[allow(clippy::too_many_arguments)]
fn run(
    time: Res<Time>,
    mut rt: ResMut<BombRt>,
    mut case: Query<&mut InteractiveC, With<BombCase>>,
    player: Query<(&Transform, &Health), With<Player>>,
    mut solids: ResMut<WorldSolids>,
    mut bus: SimBus,
    mut blast: EventWriter<Explosion>,
    mut cue: EventWriter<SoundCue>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let rt = &mut *rt;
    let Ok(mut it) = case.single_mut() else { return };
    let me = player.single().ok().map(|(t, _)| t.translation);
    let changed = rt.b.step(time.delta_secs().min(0.25), me, !it.on);
    match changed {
        Some(BombState::Running) => info!("bomb: clock started, {:.0} s", rt.b.left_s),
        Some(BombState::Defused) => {
            info!("bomb: defused with {:.1} s left", rt.b.left_s);
            tel.set("bomb_defused_left_s", rt.b.left_s as f64);
        }
        Some(BombState::Blown) => {
            info!("bomb: went off");
            (it.on, it.hp) = (false, 0.0);
            if let Some(s) = solids.solids.get_mut(rt.solid) {
                s.alive = false;
            }
            let pos = rt.b.pos + Vec3::Y * 0.5;
            blast.write(Explosion { pos, radius: BLAST_RADIUS, energy_j: BLAST_ENERGY, source: ExplosionSource::Grenade, by: BOMB_SOURCE });
            bus.emit(GameEvent::Noise { pos, loudness: 2.8, kind: NoiseKind::Explosion, source: BOMB_SOURCE });
            bus.emit(GameEvent::Flash { pos, intensity: 1.0 });
        }
        _ => {}
    }
    let r = me.map_or(999.0, |p| (p + Vec3::Y).distance(rt.front));
    let left = rt.b.left_s;
    if rt.b.state == BombState::Running {
        rt.phase += time.delta_secs() / onoma::tick_period(left);
        cue.write(SoundCue { cue: CueId::Tick, pos: rt.front, normal: Some(rt.dir), vel: Vec3::ZERO, loud: 0.0, dur_s: left, surface: co_core::Surface::Metal, source: BOMB_SOURCE, hold: Some(TICK_HOLD) });
        tel.set("bomb_tick_px", onoma::tick_px(r, left) as f64);
        tel.set("bomb_tick_period_s", onoma::tick_period(left) as f64);
    }
    tel.set("bomb_state", match rt.b.state { BombState::Waiting => 0.0, BombState::Running => 1.0, BombState::Defused => 2.0, BombState::Blown => 3.0 });
    tel.set("bomb_left_s", left as f64);
    tel.set("bomb_dist_m", r as f64);
    tel.set("bomb_us", t0.elapsed().as_secs_f64() * 1.0e6);
}

fn draw(rt: Res<BombRt>, mut case: Query<&mut Visibility, With<BombCase>>, mut parts: Query<(&Part, &mut Transform)>) {
    if rt.b.state == BombState::Blown {
        if let Ok(mut v) = case.single_mut() {
            v.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let c = Vec3::new(-0.07, 0.01, 0.014);
    for (p, mut t) in &mut parts {
        let want = match p {
            // Runs clockwise into the red mark at twelve; one small step per tick.
            Part::Hand => {
                let a = -rt.b.hand_turn() * std::f32::consts::TAU;
                let d = Vec3::new(a.sin(), a.cos(), 0.0);
                Transform::from_translation(c + d * 0.04).with_rotation(Quat::from_rotation_z(-a)).with_scale(Vec3::new(0.013, 0.105, 0.006))
            }
            Part::Hammer => {
                let side = if (rt.phase as i32) % 2 == 0 { 0.32 } else { -0.32 };
                let a = if rt.b.state == BombState::Running { side } else { 0.0 };
                Transform::from_xyz(c.x + a * 0.05, CASE.y * 0.5 + 0.05, -(CASE.z * 0.5 + 0.02)).with_rotation(Quat::from_rotation_z(-a)).with_scale(Vec3::new(0.014, 0.10, 0.014))
            }
            // Pulled: it hangs below the case on its lead.
            Part::Plug if rt.b.state == BombState::Defused => Transform::from_xyz(0.17, -0.27, 0.05).with_scale(Vec3::new(0.055, 0.075, 0.055)),
            _ => continue,
        };
        t.set_if_neq(want);
    }
}
