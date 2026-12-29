//! Wave 8, lane PAINT (P3): after-images of a fast leg, and the wind-up that gathers lines at the rim of the page.
//! Law: `co_core::brush::{echo, gather}`. `CO_W8_OFF=P3` = nothing is spawned.
use crate::plugins::fx::comic::{fx6_off, ComicFx};
use crate::state::*;
use bevy::prelude::*;
use co_core::{brush, BodyPart, Capsule};

/// Copies behind the leg. Each is one shape from knee to toe: a lower leg and a foot that meet in the ankle.
pub const ECHOES: usize = 3;
/// Age between two copies, s of simulation time: in the hit pause they stand still with the leg.
/// The leg eases into the contact, so three copies must reach back over the whole strike (79 ms), or they lie on the leg.
const GAP_S: f32 = 0.034;
const TRAIL: usize = 24;

/// (copy, part)
#[derive(Component)]
pub struct LegEcho(usize, usize);

/// Where shin and foot were: (sim time, capsules), newest last.
#[derive(Default)]
pub struct Trail {
    at: std::collections::VecDeque<(f32, [Capsule; 2])>,
}

impl Trail {
    pub fn push(&mut self, t: f32, c: [Capsule; 2]) {
        // a jump in time starts anew
        if self.at.back().is_some_and(|b| t < b.0 || t - b.0 > 0.25) {
            self.at.clear();
        }
        if self.at.back().is_some_and(|b| t - b.0 < 1e-5) {
            return;
        }
        if self.at.len() == TRAIL {
            self.at.pop_front();
        }
        self.at.push_back((t, c));
    }
    /// Place `age` s ago, straight between two samples. None = older than what is known.
    pub fn ago(&self, age: f32) -> Option<[Capsule; 2]> {
        let want = self.at.back()?.0 - age;
        let i = self.at.iter().rposition(|s| s.0 <= want)?;
        let (a, b) = (&self.at[i], self.at.get(i + 1).unwrap_or(&self.at[i]));
        let k = if b.0 > a.0 { (want - a.0) / (b.0 - a.0) } else { 0.0 };
        Some(std::array::from_fn(|p| Capsule { a: a.1[p].a.lerp(b.1[p].a, k), b: a.1[p].b.lerp(b.1[p].b, k), radius: a.1[p].radius }))
    }
    /// Best speed of the toes over the last 100 ms, m/s: the swing counts, not the stop at its end.
    pub fn speed(&self) -> f32 {
        let toe = |k: usize| self.ago(0.02 * k as f32).map(|c| c[1].b);
        (0..5).filter_map(|k| Some(toe(k)?.distance(toe(k + 1)?) / 0.02)).fold(0.0, f32::max)
    }
}

pub fn setup_echo(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>, palette: Res<Palette>) {
    if w8_off("P3") || fx6_off() {
        return;
    }
    let ball = meshes.add(Sphere::new(1.0).mesh().uv(14, 9));
    for k in 0..ECHOES {
        // the older, the nearer to the paper
        let c = palette.ink.mix(&palette.paper, 0.35 + 0.25 * k as f32);
        let mat = mats.add(StandardMaterial { base_color: c, unlit: true, fog_enabled: false, ..default() });
        for p in 0..2 {
            commands.spawn((Mesh3d(ball.clone()), MeshMaterial3d(mat.clone()), Transform::default(), Visibility::Hidden, bevy::pbr::NotShadowCaster, LegEcho(k, p), Name::new("LegEcho")));
        }
    }
}

/// The negative reaches the ink pass in the frame that draws its lines (telemetry would bring it one frame late).
pub fn blow_to_ink(cx: Res<ComicFx>, mut ink: Query<&mut super::InkPostSettings>) {
    if w8_off("P3") {
        return;
    }
    for mut s in &mut ink {
        s.i.x = cx.post_invert;
        (s.i.z, s.i.w) = (cx.post_c.x, cx.post_c.y);
        s.l.w = (cx.post_invert > 0.0) as u8 as f32;
    }
}

/// Wind-up of the kick -> lines gather; the leg's own path -> echoes. Runs before `comic_overlay` reads them.
pub fn leg_echo(
    time: Res<Time>,
    mut cx: ResMut<ComicFx>,
    mut trail: Local<Trail>,
    player: Query<(&HitboxSet, &AimState, &Transform), (With<Player>, Without<LegEcho>)>,
    mut q: Query<(&LegEcho, &mut Transform, &mut Visibility)>,
    mut tel: ResMut<Telemetry>,
) {
    if w8_off("P3") || cx.off {
        return;
    }
    let t0 = std::time::Instant::now();
    let kick = tel.counters.get("motion6.kick_t").copied().unwrap_or(-1.0) as f32;
    let Ok((hb, aim, tf)) = player.single() else { return };
    let part = |p| hb.parts.iter().find(|x| x.0 == p).map(|x| x.1);
    if let (Some(knee), Some(ankle), Some(shin), Some(foot)) = (part(BodyPart::KneeR), part(BodyPart::AnkleR), part(BodyPart::LowerLegFrontR), part(BodyPart::FootR)) {
        // the toe is the end of the foot farther from the ankle
        let at = ankle.a.midpoint(ankle.b);
        let toe = if foot.a.distance(at) > foot.b.distance(at) { foot.a } else { foot.b };
        trail.push(time.elapsed_secs(), [Capsule { a: knee.a.midpoint(knee.b), b: at, radius: shin.radius }, Capsule { a: at, b: toe, radius: foot.radius }]);
    }
    let contact = co_motion::action::KICK_CONTACT;
    let wind = (0.0..contact).contains(&kick);
    cx.gather = if wind { brush::gather(kick / contact) } else { 0.0 };
    if wind {
        let to = (aim.target_point - tf.translation).with_y(0.0).normalize_or(Vec3::NEG_Z);
        cx.gather_at = Some(tf.translation + to * (co_motion::action::KICK_REACH + 0.25) + Vec3::Y * co_motion::action::KICK_HEIGHT * 1.4);
    }
    // only while the leg flies out and just after it landed
    let on = kick >= 0.0 && kick < contact + 0.10;
    let speed = if on { trail.speed() } else { 0.0 };
    let held = if on && kick >= contact { cx.breath * 9.0 } else { 0.0 };
    let mut shown = 0;
    for (e, mut tf, mut v) in &mut q {
        let size = brush::echo(e.0, ECHOES, speed.max(held));
        let c = trail.ago(GAP_S * (e.0 + 1) as f32).map(|c| c[e.1]).filter(|_| on && size > 0.05);
        let want = if c.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
        let Some(c) = c else { continue };
        let r = c.radius * size;
        *tf = Transform {
            translation: (c.a + c.b) * 0.5,
            rotation: Quat::from_rotation_arc(Vec3::Y, (c.b - c.a).normalize_or(Vec3::Y)),
            scale: Vec3::new(r, c.a.distance(c.b) * 0.5 + r, r),
        };
        shown += 1;
    }
    if shown > 0 {
        tel.add("paint8_echo_frames", 1.0);
        let top = tel.counters.get("paint8_echo_speed_max").copied().unwrap_or(0.0).max(speed as f64);
        tel.set("paint8_echo_speed_max", top);
    }
    tel.set("paint8_echo_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paint8_echoes_lie_where_the_leg_was() {
        let cap = |x: f32| Capsule { a: Vec3::new(x, 1.0, 0.0), b: Vec3::new(x + 0.3, 1.0, 0.0), radius: 0.06 };
        let mut t = Trail::default();
        assert!(t.ago(0.02).is_none() && t.speed() == 0.0);
        for i in 0..60 {
            let s = i as f32 / 120.0;
            t.push(s, [cap(8.0 * s); 2]);
        }
        assert!((t.speed() - 8.0).abs() < 0.05, "{}", t.speed());
        let now = t.at.back().unwrap().1[0].a.x;
        assert!((now - t.ago(0.044).unwrap()[0].a.x - 0.352).abs() < 1e-3);
        // the pause: time stands, nothing is added, the copies stay
        let n = t.at.len();
        t.push(59.0 / 120.0, [cap(9.0); 2]);
        assert_eq!(t.at.len(), n);
        t.push(9.0, [cap(0.0); 2]);
        assert_eq!(t.at.len(), 1, "a jump in time leaves no copy across the room");
    }
}
