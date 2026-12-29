//! Gun smoke that leaves, drifts and wears away (wave 6, C2). Own pool of 48 puffs, never FX's 640 particles. Each loud shot
//! leaves one outlined puff four frames after the flash; the one wind (`Environment`) carries it; long automatic fire leaves
//! long ribbons instead of more puffs. FX stops drawing its own muzzle puff while C2 is on.
use super::muzzle::air_of;
use super::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster, NotShadowReceiver};
use bevy::render::mesh::MeshVertexBufferLayoutRef;
use co_combat::flash::{flash_of, FlashAir};

const PUFF_SHADER: &str = "shaders/render/puff.wgsl";
pub const MAX_PUFFS: usize = 48;
/// Alpha a puff writes: a lit surface for the ink pass (no hatching), and its own sign for the grade before the night sky.
const PUFF_ALPHA: f32 = 0.97;
/// Seconds a puff lives in dry air.
pub const LIFE_S: f32 = 1.4;
const BIRTH_FRAMES: u8 = 4;
/// Share of its life after which the ink starts to wear.
const WEAR_FROM: f32 = 0.55;
/// How fast smoke takes up the wind's speed, 1/s.
const DRAG: f32 = 2.0;

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, Default)]
pub struct PuffMaterial {
    #[uniform(0)]
    fill: Vec4,
    #[uniform(0)]
    ink: Vec4,
    #[uniform(0)]
    p: Vec4,
}

impl Material for PuffMaterial {
    fn fragment_shader() -> ShaderRef {
        PUFF_SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    /// Sorted with the transparent things, but it REPLACES the pixel: colour and the cel marker in alpha.
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(Some(t)) = d.fragment.as_mut().and_then(|f| f.targets.first_mut()) {
            t.blend = None;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Puff {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    /// Radius multiplier (weapon).
    pub size: f32,
    /// Length over width, 1 = round.
    pub stretch: f32,
    pub seed: f32,
    /// Frames until it is born.
    wait: u8,
    player: bool,
}

impl Puff {
    pub fn live(&self) -> bool {
        self.age < self.life
    }
    pub fn step(&mut self, dt: f32, wind: Vec3) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        self.age += dt;
        let k = 1.0 - (-DRAG * dt).exp();
        self.vel += (wind + Vec3::Y * 0.35 - self.vel) * k;
        self.pos += self.vel * dt;
    }
    /// 0..1 of its life.
    fn t(&self) -> f32 {
        (self.age / self.life.max(1e-3)).clamp(0.0, 1.0)
    }
    /// Radius in metres: 0.09 grows to 0.45.
    pub fn radius(&self) -> f32 {
        let e = 1.0 - (1.0 - self.t()).powi(2);
        (0.09 + 0.36 * e) * self.size
    }
    /// 0 whole .. 1 gone.
    pub fn wear(&self) -> f32 {
        ((self.t() - WEAR_FROM) / (1.0 - WEAR_FROM)).clamp(0.0, 1.0).powf(0.8)
    }
    /// Roughly the inked area, m2.
    #[cfg(test)]
    fn area(&self) -> f32 {
        self.radius().powi(2) * std::f32::consts::PI * (1.0 - self.wear())
    }
}

#[derive(Component)]
struct PuffView(usize);

#[derive(Resource, Default)]
struct Smoke {
    puffs: Vec<Puff>,
    born: u32,
    /// (shooter, times of his shots in the last second, all his shots)
    fire: Vec<(co_core::EntityId, Vec<f32>, u32)>,
}

pub struct SmokePlugin;

impl Plugin for SmokePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<PuffMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() }).init_resource::<Smoke>();
        if !w6_off("C2") {
            app.add_systems(PostStartup, spawn_views).add_systems(PostUpdate, (emit, drift).chain().before(bevy::transform::TransformSystem::TransformPropagate));
        }
    }
}

fn spawn_views(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<PuffMaterial>>, mut smoke: ResMut<Smoke>) {
    let quad = meshes.add(Rectangle::new(2.0, 2.0));
    for i in 0..MAX_PUFFS {
        smoke.puffs.push(Puff::default());
        commands.spawn((Mesh3d(quad.clone()), MeshMaterial3d(mats.add(PuffMaterial::default())), Transform::default(), Visibility::Hidden, NotShadowCaster, NotShadowReceiver, PuffView(i), Name::new("GunSmoke")));
    }
    if crate::plugins::fx::warm::warm_on() {
        commands.spawn((Mesh3d(quad), MeshMaterial3d(mats.add(PuffMaterial::default())), crate::plugins::fx::warm::speck()));
    }
}

/// Shots of the last second -> (leave a puff now?, its stretch). Up to 6 a second each shot leaves one, then every fourth
/// leaves a long ribbon.
pub fn puff_for(shots_last_s: usize, nth_shot: u32) -> Option<f32> {
    match (shots_last_s, nth_shot % 4) {
        (0..=6, _) => Some(1.0),
        (_, 0) => Some(2.6),
        _ => None,
    }
}

fn emit(time: Res<Time>, env: Res<Environment>, mut ev: EventReader<SimEvent>, shooters: Query<(&Actor, &WeaponGrip, Has<Player>)>, mut s: ResMut<Smoke>) {
    let now = time.elapsed_secs();
    let life = FlashAir::of(air_of(env.weather), env.temp_c).smoke_life * LIFE_S;
    for e in ev.read() {
        let co_core::GameEvent::ShotFired { shooter, origin, dir, suppressed, .. } = &e.0 else { continue };
        let who = shooters.iter().find(|w| w.0.id == *shooter);
        let spec = flash_of(who.and_then(|w| co_combat::weapons::by_name(&w.1.name)).map_or("p9", |d| d.id));
        let i = s.fire.iter().position(|f| f.0 == *shooter).unwrap_or_else(|| {
            s.fire.push((*shooter, vec![], 0));
            s.fire.len() - 1
        });
        s.fire[i].1.retain(|t| now - t < 1.0);
        s.fire[i].1.push(now);
        s.fire[i].2 += 1;
        let Some(stretch) = puff_for(s.fire[i].1.len(), s.fire[i].2) else { continue };
        if spec.smoke <= 0.0 {
            continue;
        }
        s.born += 1;
        let at = who.map(|w| w.1.muzzle_world).filter(|m| *m != Vec3::ZERO).unwrap_or(*origin);
        let d = dir.normalize_or(Vec3::NEG_Z);
        let seed = (s.born as f32 * 7.31) % 61.0;
        // a free seat, else the oldest puff
        let slot = (0..s.puffs.len()).max_by(|a, b| s.puffs[*a].t().total_cmp(&s.puffs[*b].t()));
        if let Some(k) = slot {
            let size = spec.smoke.sqrt() * if *suppressed { 0.6 } else { 1.0 };
            s.puffs[k] = Puff { pos: at + d * 0.12, vel: d * 1.2, age: 0.0, life, size, stretch, seed, wait: BIRTH_FRAMES, player: who.is_some_and(|w| w.2) };
        }
    }
}

/// The agent's own smoke may not sit on the reticle: near the line of sight it wears early.
pub fn reticle_wear(eye: Vec3, look: Vec3, at: Vec3, radius: f32) -> f32 {
    let to = at - eye;
    let along = to.dot(look).max(0.1);
    let off = ((to - look * along).length() - radius).max(0.0) / along;
    0.7 * (1.0 - (off / 0.05).clamp(0.0, 1.0))
}

#[allow(clippy::too_many_arguments)]
fn drift(
    time: Res<Time>,
    env: Res<Environment>,
    script: Res<NightScript>,
    palette: Res<Palette>,
    mut s: ResMut<Smoke>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    mut views: Query<(&PuffView, &mut Transform, &mut Visibility, &MeshMaterial3d<PuffMaterial>)>,
    mut mats: ResMut<Assets<PuffMaterial>>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let Ok(cam) = cam.single() else { return };
    let (eye, rot) = (cam.translation(), cam.rotation());
    let dt = time.delta_secs().min(0.1);
    let mut live = 0;
    // printed value: light grey by day, slate at night. The grade multiplies night pages by `gain`
    let v = if script.night { Vec3::new(0.40, 0.41, 0.45) / script.gain.max(0.5) } else { Vec3::new(0.62, 0.60, 0.56) };
    let ink = lin3(palette.ink) * script.ink_value / if script.night { script.gain.max(0.5) } else { 1.0 };
    for (view, mut tf, mut vis, mat) in &mut views {
        let Some(p) = s.puffs.get_mut(view.0) else { continue };
        if !p.live() {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let wind = env.wind_at(p.pos);
        p.step(dt, wind);
        if p.wait > 0 {
            continue;
        }
        live += 1;
        let r = p.radius();
        let mut wear = p.wear();
        if p.player {
            wear = wear.max(reticle_wear(eye, cam.forward().as_vec3(), p.pos, r));
        }
        let (right, up) = (rot * Vec3::X, rot * Vec3::Y);
        let roll = if p.stretch > 1.1 { p.vel.dot(up).atan2(p.vel.dot(right)) } else { p.seed + p.age * 0.35 };
        *tf = Transform { translation: p.pos, rotation: rot * Quat::from_rotation_z(roll), scale: Vec3::new(r * p.stretch, r, 1.0) };
        vis.set_if_neq(Visibility::Inherited);
        if let Some(m) = mats.get_mut(&mat.0) {
            *m = PuffMaterial { fill: v.extend(wear), ink: ink.extend(p.seed), p: Vec4::new(0.09, PUFF_ALPHA, 0.0, 0.0) };
        }
    }
    tel.set("smoke_live", live as f64);
    tel.set("smoke_born", s.born as f64);
    tel.set("light_smoke_us", t0.elapsed().as_secs_f64() * 1e6);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fly(wind: Vec3, secs: f32) -> Puff {
        let mut p = Puff { vel: Vec3::NEG_Z * 1.2, life: LIFE_S, size: 1.0, stretch: 1.0, ..default() };
        for _ in 0..(secs * 60.0).round() as usize {
            p.step(1.0 / 60.0, wind);
        }
        p
    }

    #[test]
    fn the_wind_takes_it_and_it_rises() {
        let p = fly(Vec3::X * 3.0, 1.4);
        assert!((2.5..=4.0).contains(&p.pos.x) && p.pos.y > 0.2 && p.pos.z < -0.3, "{:?}", p.pos);
        assert!(fly(Vec3::ZERO, 1.4).pos.x.abs() < 1e-4);
    }

    #[test]
    fn it_grows_then_wears_away() {
        let a = [0.1, 0.6, 1.2].map(|t| fly(Vec3::ZERO, t).area());
        assert!(a[0] < a[1] && a[2] < a[1], "{a:?}");
        assert!(!fly(Vec3::ZERO, 1.45).live());
    }

    #[test]
    fn long_fire_leaves_ribbons_and_never_more_than_the_pool() {
        // 800 rpm without a pause for 6 s: smoke keeps coming to the last second, and four such guns fit the pool in
        // dry air (in snow a puff lives 1.8 x longer and the oldest ones give up their seat)
        let (mut times, mut born) = (vec![], vec![]);
        for n in 1..=80u32 {
            let t = n as f32 * 0.075;
            times.retain(|x: &f32| t - x < 1.0);
            times.push(t);
            if puff_for(times.len(), n).is_some() {
                born.push(t);
            }
        }
        assert!(*born.last().unwrap() > 5.6, "smoke stopped at {:?}", born.last());
        let live = (0..60).map(|i| i as f32 * 0.1).map(|t| born.iter().filter(|b| (0.0..LIFE_S).contains(&(t - **b))).count()).max().unwrap();
        assert!(live * 4 <= MAX_PUFFS, "{live} live per gun");
    }

    #[test]
    fn own_smoke_clears_the_reticle() {
        let at = |x: f32| reticle_wear(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(x, 0.0, -5.0), 0.3);
        assert!(at(0.0) > 0.6 && at(1.0) == 0.0);
    }
}
