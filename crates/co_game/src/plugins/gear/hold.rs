//! Wave 6 BODY2, row H1: the small thing in the hand of a man in an idle scene. Models: `co_body::props6::small`. What, when and
//! whose comes from the level's beats (`SceneBeat::prop`), read from `AiWorld::scenes`; nothing here moves an arm.
//!
//! * A hand prop is there for its beat. `LightUp`: cigarette from the pocket to the lips, lighter in the hand, flame only while
//!   `idle::flame` says so. From then to the end of the round he has it lit: in the hand when he draws on it, else between his lips.
//! * A cap in hand is the man's own hat: its rig piece is moved to the hand and put back, so there are never two. Who wears none
//!   (M7's headband) wrings out a cloth.
//! * The first suspicion ends the scene (`Scene::out`), and with it the thing.
//! * `InHand` tells the rig how the hand closes. Telemetry: `gear6_small` (things on show), `gear6_small_us`.
use super::*;
use crate::plugins::bots::{AiWorld, Brain};
use crate::plugins::hats::Hat;
use co_body::hands::{frame, HandPose};
use co_body::props6::small::{Small, SMOKE_DIR, SMOKE_END};
use co_motion::idle::flame;
use co_world::{SceneAct, SceneBeat, SceneProp};

pub fn plugin(app: &mut App) {
    if w6_off("H1") {
        return;
    }
    app.init_resource::<InHand>()
        .init_resource::<Stage>()
        .add_systems(Update, choose.in_set(CoSet::Rig).before(crate::plugins::rig::update_rigs))
        .add_systems(Update, on_bolt.in_set(CoSet::Rig).after(choose).before(crate::plugins::rig::update_rigs))
        .add_systems(Update, place.in_set(CoSet::Rig).after(crate::plugins::rig::update_rigs));
}

/// Men with something in the LEFT hand: how it closes.
#[derive(Resource, Default)]
pub struct InHand(pub HashMap<Entity, HandPose>);

/// What one man shows at second `t` of the round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Show {
    /// The thing, and whether its last piece (ember, flame) burns.
    hand: Option<(Small, bool)>,
    /// A cigarette between the lips; lit or not.
    lips: Option<bool>,
    cap: bool,
}

fn small_of(p: SceneProp) -> Option<Small> {
    Some(match p {
        SceneProp::Cigarette => Small::Cigarette,
        SceneProp::Match => Small::Match,
        SceneProp::Cigar => Small::Cigar,
        SceneProp::Glass => Small::Glass,
        SceneProp::Teapot => Small::Teapot,
        SceneProp::Razor => Small::Razor,
        SceneProp::Magazine => Small::Magazine,
        SceneProp::Notes => Small::Notes,
        SceneProp::Cap => return None,
    })
}

/// Seconds a hand takes to its place and back (`co_motion::idle`): the thing appears and goes at the turning points.
const REACH_S: f32 = 0.3;

fn show(beats: &[SceneBeat], actor: usize, t: f32) -> Show {
    let mine = || beats.iter().filter(move |b| b.actor == actor);
    let mut s = Show::default();
    // The cap is off from the first of its beats to the last.
    let caps = || mine().filter(|b| b.prop == Some(SceneProp::Cap));
    let off = caps().map(|b| b.t).fold(f32::MAX, f32::min) + REACH_S;
    let on = caps().map(|b| b.t + b.dur).fold(f32::MIN, f32::max) - REACH_S;
    s.cap = (off..on).contains(&t);
    // Lit this round?
    let lit = mine().any(|b| b.act == SceneAct::LightUp && t >= b.t + co_motion::idle::FLAME[0] + 0.3);
    if lit {
        s.lips = Some(true);
    }
    for b in mine().filter(|b| (b.t..b.t + b.dur).contains(&t)) {
        let u = t - b.t;
        match b.act {
            SceneAct::LightUp => {
                (s.hand, s.lips) = match u {
                    u if u < 0.5 => (None, None),
                    u if u < 1.6 => (Some((Small::Cigarette, false)), None),
                    u if u < 3.8 => (Some((Small::Lighter, flame(co_motion::idle::Act::LightUp, u))), Some(lit)),
                    _ => (None, Some(true)),
                }
            }
            SceneAct::Smoke => (s.hand, s.lips) = (Some((Small::Cigarette, true)), None),
            _ => {
                if let Some(p) = b.prop.and_then(small_of) {
                    if u >= REACH_S && u < b.dur - REACH_S {
                        s.hand = Some((p, true));
                        if p == Small::Cigarette {
                            s.lips = None;
                        }
                    }
                }
            }
        }
    }
    s
}

struct Now {
    man: Entity,
    show: Show,
}

#[derive(Resource, Default)]
struct Stage(Vec<Now>);

#[derive(Component)]
struct Prop6 {
    man: Entity,
    small: Small,
    /// The one between the lips.
    lips: bool,
    last: Entity,
}

fn choose(time: Res<Time>, ai: Option<Res<AiWorld>>, mut stage: ResMut<Stage>, mut hands: ResMut<InHand>, men: Query<(Entity, &Actor, &Brain, Option<&Hat>)>, mut clocks: Local<Vec<f32>>) {
    let Some(ai) = ai else { return };
    stage.0.clear();
    hands.0.clear();
    clocks.resize(ai.scenes.len(), 0.0);
    for (sc, clock) in ai.scenes.iter().zip(clocks.iter_mut()) {
        // The scene's own clock is private to BRAIN; it runs exactly while the men stand on their spots.
        if !sc.role(0).is_some_and(|r| !r.walk) {
            *clock = 0.0;
            continue;
        }
        *clock += time.delta_secs();
        for (i, a) in sc.def.actors.iter().enumerate() {
            if sc.out[i] || !sc.ready[i] {
                continue;
            }
            let mut show = show(&sc.def.beats, i, *clock);
            let Some((man, _, brain, hat)) = (show != Show::default()).then(|| men.iter().find(|m| m.1.id.0 == 100 + a.bot as u32)).flatten() else { continue };
            // Called away (an errand, a noise): the hand is on the gun again. What is between his lips stays there.
            if brain.w6.acts[1].is_none() {
                show.hand = None;
            }
            // No cap on his head to take off (M7's men wear a band): he wrings out a cloth.
            if show.cap && hat.is_none() {
                show.cap = false;
                show.hand = brain.w6.acts[1].is_some().then_some((Small::Cloth, true));
            }
            if show == Show::default() {
                continue;
            }
            if let Some((s, _)) = show.hand {
                hands.0.insert(man, s.grip().0);
            } else if show.cap {
                hands.0.insert(man, HandPose::Pinch);
            }
            stage.0.push(Now { man, show });
        }
    }
}

/// Gate 8.2: the support hand closes over the knob of a turn-bolt.
fn on_bolt(men: Query<(Entity, &crate::plugins::animation::MotionC)>, mut hands: ResMut<InHand>, mut mine: Local<Vec<Entity>>) {
    for e in mine.drain(..) {
        hands.0.remove(&e);
    }
    for (e, m) in men.iter().filter(|m| m.1.state.cycle.reach() > 0.4) {
        hands.0.insert(e, HandPose::Handguard);
        mine.push(e);
    }
}

/// Where the filter goes in: the mouth of the drawn head.
const LIPS: Vec3 = Vec3::new(-0.018, 0.045, -0.118);

/// (place, turn) in the hand or between the lips, in the space of the pose.
fn seat(pose: &Pose, look: Option<Vec3>, s: Small, lips: bool, k: f32) -> (Vec3, Quat) {
    if lips {
        let (o, q) = crate::plugins::rig::compute_frames(pose)[crate::plugins::rig::Frame::Head as usize];
        let q = look.map_or(q, |l| crate::plugins::rig::head_look(q, l));
        // Out of the left corner of the mouth, a little down.
        let dir = Vec3::new(-0.35, -0.22, -0.91).normalize();
        return (o + q * (LIPS + dir * (SMOKE_END - 0.006)) * k, q * Quat::from_rotation_arc(SMOKE_DIR, dir));
    }
    let (o, q) = frame(pose, true);
    let at = o + q * (s.grip().1 * Vec3::new(-1.0, 1.0, 1.0)) * k;
    if s == Small::Teapot {
        // He pours from high up: the arm rises, the spout goes down.
        let ahead = (q * Vec3::Y).with_y(0.0).normalize_or(Vec3::NEG_Z);
        let level = Quat::from_mat3(&Mat3::from_cols(ahead.cross(Vec3::Y), ahead, Vec3::Y));
        return (at, level * Quat::from_rotation_x(-POUR));
    }
    (at, q)
}

/// Tilt of the pot, radians: the spout (37 deg up) points 25 deg down.
const POUR: f32 = 1.08;

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn place(
    mut commands: Commands,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    men: Query<(&Transform, &PoseC, Option<&AimState>, Option<&ProportionsC>, Option<&Hat>), Without<Prop6>>,
    mut props: Query<(&Prop6, &mut Transform, &mut Visibility)>,
    mut parts: Query<&mut Visibility, Without<Prop6>>,
    mut hats: Query<&mut Transform, (With<Mesh3d>, Without<Prop6>, Without<PoseC>)>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let mut have = vec![[false; 2]; stage.0.len()];
    let mut n = 0;
    let look = |tf: &Transform, a: Option<&AimState>| a.map(|a| tf.rotation.inverse() * (Quat::from_euler(EulerRot::YXZ, a.yaw, a.pitch, 0.0) * Vec3::NEG_Z));
    for (p, mut t, mut v) in &mut props {
        let now = stage.0.iter().position(|w| w.man == p.man).filter(|i| {
            let s = stage.0[*i].show;
            if p.lips { s.lips.is_some() } else { s.hand.is_some_and(|h| h.0 == p.small) }
        });
        let Some((i, Ok((tf, pose, aim, pr, _)))) = now.map(|i| (i, men.get(p.man))) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        have[i][p.lips as usize] = true;
        let k = pr.map_or(1.0, |p| p.0.height / 1.8);
        let (o, q) = seat(&pose.pose, look(tf, aim), p.small, p.lips, k);
        *t = *tf * Transform { translation: o, rotation: q, scale: Vec3::splat(k) };
        v.set_if_neq(Visibility::Inherited);
        n += 1;
        // Ember and flame are the last piece of the things that have one.
        if matches!(p.small, Small::Cigarette | Small::Lighter) {
            let s = stage.0[i].show;
            let burns = if p.lips { s.lips == Some(true) } else { s.hand.is_some_and(|h| h.1) };
            if let Ok(mut v) = parts.get_mut(p.last) {
                v.set_if_neq(if burns { Visibility::Inherited } else { Visibility::Hidden });
            }
        }
    }
    for (w, have) in stage.0.iter().zip(have) {
        for (lips, small) in [(false, w.show.hand.map(|h| h.0)), (true, w.show.lips.map(|_| Small::Cigarette))] {
            let (Some(small), false) = (small, have[lips as usize]) else { continue };
            let root = commands.spawn((Name::new(super::root_name(true)), Transform::default(), Visibility::Hidden)).id();
            let mut last = root;
            for p in small.pieces() {
                let mat = mats.add(StandardMaterial { base_color: Color::srgb(p.rgb[0], p.rgb[1], p.rgb[2]), unlit: p.printed, perceptual_roughness: 0.6, ..default() });
                last = commands.spawn((Mesh3d(meshes.add(super::knife::to_mesh(&p))), MeshMaterial3d(mat), Transform::default(), Visibility::Inherited, ChildOf(root))).id();
            }
            commands.entity(root).insert((Prop6 { man: w.man, small, lips, last }, super::keep::WornBy(w.man)));
        }
        // His own hat, crown to the thumb side, held by the brim. The rig sets it back on his head by itself.
        if let (true, Ok((_, pose, _, pr, Some(hat)))) = (w.show.cap, men.get(w.man)) {
            if hat.on {
                let k = pr.map_or(1.0, |p| p.0.height / 1.8);
                let (o, q) = frame(&pose.pose, true);
                let rot = q * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
                let (y, _) = co_body::props6::hat::opening(hat.kind);
                for e in &hat.pieces {
                    if let Ok(mut t) = hats.get_mut(*e) {
                        // Hand on the brim: the middle of the hat lies 10 cm ahead of the fingers' grip.
                        t.translation = o + q * (Small::Match.grip().1 * Vec3::new(-1.0, 1.0, 1.0) + Vec3::Y * 0.10) * k - rot * (Vec3::Y * y * t.scale.y);
                        t.rotation = rot;
                    }
                }
                n += 1;
            }
        }
    }
    tel.set("gear6_small", n as f64);
    tel.set("gear6_small_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The twelve scenes as they are written: every hand prop is seen, nobody holds two things, a cigarette is in one place.
    #[test]
    fn every_prop_of_every_scene_is_shown_in_its_beat() {
        let (mut asked, mut seen) = (0, 0);
        for m in 0..12 {
            for sc in co_world::maps::level(m).unwrap().scenes {
                for b in sc.beats.iter().filter(|b| b.prop.is_some()) {
                    asked += 1;
                    let s = show(&sc.beats, b.actor, b.t + b.dur * 0.5);
                    let ok = if b.prop == Some(SceneProp::Cap) { s.cap && s.hand.is_none() } else { s.hand.map(|h| h.0) == b.prop.and_then(small_of) };
                    assert!(ok, "M{m} {:?}: {s:?}", b.prop);
                    seen += 1;
                }
                for i in 0..sc.actors.len() {
                    for k in 0..(sc.loop_s * 30.0) as u32 {
                        let s = show(&sc.beats, i, k as f32 / 30.0);
                        assert!(!(s.lips.is_some() && s.hand.is_some_and(|h| h.0 == Small::Cigarette)), "M{m}: two cigarettes at {}", k as f32 / 30.0);
                    }
                }
            }
        }
        println!("{seen} of {asked} props");
        assert!(asked >= 9);
    }

    #[test]
    fn a_cigarette_is_lit_by_the_flame_and_not_before() {
        let sc = co_world::maps::level(11).unwrap().scenes.remove(0);
        let at = |t| show(&sc.beats, 0, t);
        assert_eq!(at(0.2), Show::default());
        assert_eq!(at(1.0).hand, Some((Small::Cigarette, false)));
        assert_eq!((at(2.0).hand, at(2.0).lips), (Some((Small::Lighter, false)), Some(false)));
        assert_eq!((at(3.0).hand, at(3.0).lips), (Some((Small::Lighter, true)), Some(true)));
        assert_eq!((at(5.5).hand, at(5.5).lips), (None, Some(true)), "between his lips, both hands on the gun");
        assert_eq!((at(6.8).hand, at(6.8).lips), (Some((Small::Cigarette, true)), None));
    }
}
