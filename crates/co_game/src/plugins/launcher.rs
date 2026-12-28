//! ARMS lane (wave 5b). B1 grenade launcher + blast damage for every `Explosion`.
//!
//! * The `gl40` (catalogue, caliber None) goes through COMBAT's fire(): it consumes the round and the cycle, emits
//!   nothing. `detect_and_launch` (after CoSet::Combat) sees the shot as a magazine drop in `LoadoutView` while the
//!   launcher is in hand and launches a `co_ballistics::GrenadeRound` from the muzzle along the aim (no ShotFired: the
//!   round is not a bullet). It adds the launcher's kick (recovered over ~0.5 s) and a `Noise{Gunshot}`.
//! * `fly`: rounds step with gravity + drag against `WorldSolids` + the latest hit boxes (same integrator as the pure
//!   tests). Armed impact / time fuse -> `state::Explosion { source: Grenade }` + `Noise{Explosion}` + `Flash`
//!   (FX6/PROPS/TACTICS4/CAMERA5 react); an unarmed round that hits an actor deals a blunt `BodyHit`.
//! * `blasts`: EVERY `Explosion` (grenade, barrel, tank, crate, robot) -> blast `BodyHit`s with `co_ballistics::blast`
//!   falloff (Kinney-Graham overpressure, cover x0.25, 0 at `radius`), dir = away from the blast, `energy_j` = the
//!   knockback impulse as kinetic energy on an 80 kg body (MOTION/TACTICS read dir + energy for the push).
//!   ballistics.rs throws the steel fragments for the same event.
//! * `preview`: while the launcher is in hand (or `CO_ARMS_TEST_GL`), the arc a round would fly now is drawn with
//!   gizmos (own group, 4 px, drawn over the scenery: pale-yellow dashes + impact rings at 0.6 m and the half lethal
//!   radius; red rings = would land unarmed) and published in telemetry.
//! * QA hooks: `CO_ARMS_TEST_GL=<period s>[,<pitch deg>]` fires a launcher round from the player every period (any
//!   loadout; optional fixed aim pitch). `CO_ARMS_TEST_BLAST=<t s>,<x>,<z>` (or `<t>,bot,<d m>` = d metres from the
//!   nearest live bot, toward the player) emits one Grenade `Explosion` at harness time t.
//! * Telemetry `arms_gl_*`, `arms_blast_*`, `arms_launcher_us`.
//! Kill switch: `CO_ARMS_OFF=1`.
use crate::state::*;
use bevy::prelude::*;
use co_ballistics::blast;
use co_ballistics::history::HitboxFrame;
use co_ballistics::{preview, step_grenade, BallisticWorld, BodyCandidate, DetonateCause, GrenadeEvent, GrenadeParams, GrenadeRound, SolidRef};
use co_combat::LauncherSpec;
use co_core::events::NoiseKind;
use co_core::{BodyPart, EntityId, GameEvent, Ray, RayHit};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn build(&self, app: &mut App) {
        if std::env::var("CO_ARMS_OFF").is_ok_and(|v| v == "1") {
            return;
        }
        let test_gl = std::env::var("CO_ARMS_TEST_GL").ok().and_then(|v| {
            let mut it = v.split(',').map(|s| s.trim().parse::<f32>().ok());
            let period = it.next().flatten()?;
            Some((period.max(0.3), it.next().flatten()))
        });
        // `t,x,z` = blast at (x, ground, z); `t,bot,d` = blast d metres from the nearest live bot (toward the player).
        let test_blast = std::env::var("CO_ARMS_TEST_BLAST").ok().and_then(|v| {
            let parts: Vec<&str> = v.split(',').map(|s| s.trim()).collect();
            let f = |i: usize| parts.get(i).and_then(|s| s.parse::<f32>().ok());
            match (f(0), parts.get(1).copied(), f(2)) {
                (Some(t), Some("bot"), Some(d)) => Some((t, f32::NAN, d)),
                (Some(t), _, Some(z)) => f(1).map(|x| (t, x, z)),
                _ => None,
            }
        });
        app.init_gizmo_group::<ArmsPreviewGizmos>()
            .add_systems(Startup, |mut store: ResMut<GizmoConfigStore>| {
                let (cfg, _) = store.config_mut::<ArmsPreviewGizmos>();
                cfg.line.width = 4.0;
                // Draw over the scenery (the arc often dips behind cover; the player must still read it).
                cfg.depth_bias = -1.0;
            })
            .insert_resource(Launcher { test_gl, test_blast, test_kg: std::env::var("CO_ARMS_TEST_BLAST").ok().and_then(|v| v.split(',').nth(3)?.trim().parse().ok()), ..default() })
            .add_systems(Update, (detect_and_launch, fly, blasts, draw_preview).chain().after(CoSet::Combat).before(CoSet::Ballistics));
    }
}

const SPEC: LauncherSpec = co_combat::GL40;
const BODY_KG: f32 = 80.0;

/// Own gizmo group: a readable 3.5 px preview arc without touching anyone else's gizmo width.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct ArmsPreviewGizmos;
const ROUND_DMG_BLUNT: f32 = 35.0;

fn params(s: &LauncherSpec) -> GrenadeParams {
    GrenadeParams { muzzle_velocity: s.muzzle_velocity, mass_kg: s.round_mass_kg, drag_k: s.drag_k, arm_m: s.arm_m, fuse_s: s.fuse_s }
}

struct Flying {
    round: GrenadeRound,
    mesh: Option<Entity>,
}

#[derive(Resource, Default)]
struct Launcher {
    rounds: Vec<Flying>,
    next_id: u32,
    last_slot: u8,
    last_ammo: u32,
    last_name: String,
    test_gl: Option<(f32, Option<f32>)>,
    test_t: f32,
    test_blast: Option<(f32, f32, f32)>,
    /// 4th number of the hook: charge in kg TNT (default: the 40 mm round).
    test_kg: Option<f32>,
    kick_left: f32,
    shots: u32,
    detonations: u32,
    duds: u32,
    blast_hits: u32,
    mesh: Option<(Handle<Mesh>, Handle<StandardMaterial>)>,
    us: f64,
}

/// `BallisticWorld` over `WorldSolids` + the latest hit-box frame (+ implicit ground y = 0), launcher-local copy.
struct World<'a> {
    solids: &'a WorldSolids,
    frame: Option<&'a HitboxFrame>,
}

impl BallisticWorld for World<'_> {
    fn raycast_solids(&self, ray: &Ray, max_t: f32) -> Option<(SolidRef, RayHit)> {
        let mut best = self.solids.raycast(ray, max_t).map(|(i, h)| (SolidRef { index: i as u32, material: self.solids.solids[i].material, chunk: self.solids.solids[i].chunk }, h));
        if let Some((material, hit)) = self.solids.ground_ray(ray, max_t) {
            if best.is_none_or(|(_, h)| hit.t_enter <= h.t_enter) {
                best = Some((SolidRef { index: u32::MAX - 1, material, chunk: u32::MAX }, hit));
            }
        }
        best
    }
    fn raycast_bodies(&self, ray: &Ray, max_t: f32, exclude: EntityId) -> Vec<BodyCandidate> {
        let mut out = Vec::new();
        self.raycast_bodies_into(ray, max_t, exclude, &mut out);
        out
    }
    fn raycast_bodies_into(&self, ray: &Ray, max_t: f32, exclude: EntityId, out: &mut Vec<BodyCandidate>) {
        if let Some(f) = self.frame {
            f.raycast_into(ray, max_t, exclude, out);
        }
    }
}

fn aim_dir(aim: &AimState) -> Vec3 {
    let (sy, cy) = aim.yaw.sin_cos();
    let (sp, cp) = aim.pitch.sin_cos();
    Vec3::new(-sy * cp, sp, -cy * cp)
}

/// Same muzzle point as COMBAT's fire().
fn muzzle(tf: &Transform, aim: &AimState) -> Vec3 {
    let (sy, cy) = aim.yaw.sin_cos();
    let right = Vec3::new(cy, 0.0, -sy);
    tf.translation + Vec3::Y * 1.42 + right * 0.22 * aim.shoulder + Vec3::new(-sy, 0.0, -cy) * 0.55
}

fn launch_dir(aim: &AimState, fixed_pitch: Option<f32>) -> Vec3 {
    match fixed_pitch {
        Some(p) => {
            let (sy, cy) = aim.yaw.sin_cos();
            let (sp, cp) = p.to_radians().sin_cos();
            Vec3::new(-sy * cp, sp, -cy * cp)
        }
        None => aim_dir(aim),
    }
}

fn is_launcher_name(name: &str) -> bool {
    co_combat::weapons::by_name(name).is_some_and(|d| d.is_launcher())
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn detect_and_launch(
    time: Res<Time>,
    mut st: ResMut<Launcher>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut q: Query<(&Actor, &Transform, &LoadoutView, &mut AimState, &Health), With<Player>>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.25);
    let Ok((actor, tf, lo, mut aim, hp)) = q.single_mut() else { return };
    let in_hand = is_launcher_name(&lo.weapon_name);
    let mut fire = in_hand && lo.active_slot == st.last_slot && st.last_name == lo.weapon_name && lo.ammo_in_mag < st.last_ammo && lo.switching <= 0.0;
    let mut fixed_pitch = None;
    if let Some((period, pitch)) = st.test_gl {
        st.test_t += dt;
        if st.test_t >= period {
            st.test_t -= period;
            fire = true;
            fixed_pitch = pitch;
        }
    }
    st.last_slot = lo.active_slot;
    st.last_ammo = lo.ammo_in_mag;
    if st.last_name != lo.weapon_name {
        st.last_name = lo.weapon_name.clone();
    }
    // Launcher kick recovery (COMBAT's RecoilState never saw this kick).
    if st.kick_left > 1e-4 {
        let back = st.kick_left * (1.0 - (-6.0 * dt).exp());
        st.kick_left -= back;
        aim.pitch -= (back * 0.8).to_radians();
    }
    if !fire || !hp.alive {
        st.us = t0.elapsed().as_secs_f64() * 1e6;
        return;
    }
    let origin = muzzle(tf, &aim);
    let dir = launch_dir(&aim, fixed_pitch);
    let id = st.next_id;
    st.next_id = st.next_id.wrapping_add(1);
    let round = GrenadeRound::new(id, actor.id, origin, dir, params(&SPEC));
    let (mesh, mat) = st
        .mesh
        .get_or_insert_with(|| (meshes.add(Sphere::new(0.06)), mats.add(StandardMaterial { base_color: Color::srgb(0.32, 0.34, 0.2), perceptual_roughness: 0.7, ..default() })))
        .clone();
    let e = commands.spawn((Name::new("GL40Round"), Mesh3d(mesh), MeshMaterial3d(mat), Transform::from_translation(origin), Visibility::default())).id();
    st.rounds.push(Flying { round, mesh: Some(e) });
    aim.pitch += SPEC.recoil_deg.to_radians();
    st.kick_left += SPEC.recoil_deg;
    out.write(SimEvent(GameEvent::Noise { pos: origin, loudness: 0.55, kind: NoiseKind::Gunshot, source: actor.id }));
    st.shots += 1;
    tel.set("arms_gl_shots", st.shots as f64);
    tel.set("arms_gl_last_pitch_deg", dir.y.asin().to_degrees() as f64);
    st.us = t0.elapsed().as_secs_f64() * 1e6;
}

#[allow(clippy::too_many_arguments)]
fn fly(
    time: Res<Time>,
    mut st: ResMut<Launcher>,
    solids: Res<WorldSolids>,
    hist: Res<HitboxHistoryRes>,
    harness: Option<Res<crate::harness::HarnessState>>,
    mut commands: Commands,
    mut tfs: Query<&mut Transform>,
    bots: Query<(&GlobalTransform, &Health), (With<Bot>, Without<Player>)>,
    player: Query<&GlobalTransform, With<Player>>,
    mut boom: EventWriter<Explosion>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let dt = time.delta_secs().min(0.05);
    // QA: one scripted blast at harness time t.
    if let Some((t, x, z)) = st.test_blast {
        let now = harness.as_ref().map_or(time.elapsed_secs(), |h| h.t);
        if now >= t {
            st.test_blast = None;
            let (x, z) = if x.is_nan() {
                let me = player.single().map(|g| g.translation()).unwrap_or(Vec3::ZERO);
                let bot = bots.iter().filter(|(_, h)| h.alive).map(|(g, _)| g.translation()).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me))).unwrap_or(me);
                let toward = Vec3::new(me.x - bot.x, 0.0, me.z - bot.z).normalize_or(Vec3::Z);
                (bot.x + toward.x * z, bot.z + toward.z * z)
            } else {
                (x, z)
            };
            let g = solids.ground_height(x, z, 50.0);
            let pos = Vec3::new(x, g + 0.05, z);
            tel.set("arms_test_blast_x", x as f64);
            tel.set("arms_test_blast_z", z as f64);
            let kg = st.test_kg.unwrap_or(SPEC.tnt_kg);
            boom.write(Explosion { pos, radius: SPEC.radius_m * (kg / SPEC.tnt_kg).cbrt(), energy_j: kg * blast::TNT_J_PER_KG, source: ExplosionSource::Grenade, by: EntityId(9100) });
            out.write(SimEvent(GameEvent::Noise { pos, loudness: 1.5, kind: NoiseKind::Explosion, source: EntityId(9100) }));
            out.write(SimEvent(GameEvent::Flash { pos, intensity: 0.7 }));
            tel.add("arms_test_blasts", 1.0);
        }
    }
    if st.rounds.is_empty() {
        tel.set("arms_gl_live", 0.0);
        return;
    }
    let world = World { solids: &solids, frame: hist.history.latest() };
    let mut evs = Vec::new();
    let st = &mut *st;
    for f in st.rounds.iter_mut() {
        evs.clear();
        step_grenade(&mut f.round, dt, &world, &mut evs);
        if let Some(e) = f.mesh {
            if let Ok(mut tf) = tfs.get_mut(e) {
                tf.translation = f.round.pos;
            }
        }
        for ev in &evs {
            match *ev {
                GrenadeEvent::Bounce { pos, speed, body, .. } => {
                    out.write(SimEvent(GameEvent::Noise { pos, loudness: 0.2, kind: NoiseKind::Impact, source: f.round.shooter }));
                    if let Some(victim) = body {
                        let dir = f.round.vel.normalize_or_zero();
                        out.write(SimEvent(GameEvent::BodyHit { victim, shooter: f.round.shooter, part: BodyPart::Chest, pos, dir, damage: ROUND_DMG_BLUNT, energy_j: 0.5 * SPEC.round_mass_kg * speed * speed, projectile: None }));
                    }
                    st.duds += 1;
                    tel.set("arms_gl_duds", st.duds as f64);
                }
                GrenadeEvent::Detonate { pos, cause, .. } => {
                    let energy = SPEC.tnt_kg * blast::TNT_J_PER_KG;
                    boom.write(Explosion { pos, radius: SPEC.radius_m, energy_j: energy, source: ExplosionSource::Grenade, by: f.round.shooter });
                    out.write(SimEvent(GameEvent::Noise { pos, loudness: 1.5, kind: NoiseKind::Explosion, source: f.round.shooter }));
                    out.write(SimEvent(GameEvent::Flash { pos, intensity: 0.7 }));
                    st.detonations += 1;
                    tel.set("arms_gl_detonations", st.detonations as f64);
                    tel.set("arms_gl_last_cause", if cause == DetonateCause::Impact { 1.0 } else { 2.0 });
                    tel.set("arms_gl_last_x", pos.x as f64);
                    tel.set("arms_gl_last_y", pos.y as f64);
                    tel.set("arms_gl_last_z", pos.z as f64);
                    tel.set("arms_gl_last_flight_s", f.round.age as f64);
                    tel.set("arms_gl_last_range_m", f.round.travelled as f64);
                }
            }
        }
        if !f.round.alive {
            if let Some(e) = f.mesh.take() {
                commands.entity(e).despawn();
            }
        }
    }
    st.rounds.retain(|f| f.round.alive);
    tel.set("arms_gl_live", st.rounds.len() as f64);
    st.us += t0.elapsed().as_secs_f64() * 1e6;
}

/// One bang, one blast. `destruction.rs` answers a foreign `Noise{Explosion}` with its own explosion at the very same point,
/// which comes back on the bus one frame later with another energy. Its bricks may fall twice, a body may not.
#[derive(Default)]
pub struct Echo(Vec<(Vec3, f32)>);

const ECHO_S: f32 = 0.25;

impl Echo {
    pub fn is_new(&mut self, pos: Vec3, now: f32) -> bool {
        self.0.retain(|x| now - x.1 < ECHO_S);
        let new = !self.0.iter().any(|x| x.0.distance(pos) < 0.02);
        if new {
            self.0.push((pos, now));
        }
        new
    }
}

/// Every Explosion -> blast BodyHits (falloff, cover, knockback as kinetic energy along `dir`).
fn blasts(
    mut st: ResMut<Launcher>,
    time: Res<Time>,
    mut echo: Local<Echo>,
    mut ev: EventReader<Explosion>,
    solids: Res<WorldSolids>,
    actors: Query<(&Actor, &GlobalTransform, &Health, Option<&HitboxSet>, Has<Player>)>,
    mut thrown: EventWriter<Launched>,
    mut cond: EventWriter<ConditionRequest>,
    mut out: EventWriter<SimEvent>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let throws = !w6_off("B3");
    for e in ev.read() {
        if throws && !echo.is_new(e.pos, time.elapsed_secs()) {
            tel.add("arms6_echoes", 1.0);
            continue;
        }
        let mut hits = 0;
        let mut max_dmg: f32 = 0.0;
        for (a, gt, hp, hb, is_player) in &actors {
            if !hp.alive && !throws {
                continue;
            }
            // A corpse is where its ragdoll lies, not where the man stood.
            let lying = hb.filter(|_| !hp.alive).and_then(|h| h.parts.iter().find(|p| p.0 == BodyPart::Chest)).map(|p| (p.1.a + p.1.b) * 0.5);
            let chest = lying.unwrap_or(gt.translation() + Vec3::Y * 1.2);
            let d = chest.distance(e.pos);
            if d >= e.radius {
                continue;
            }
            let dir = (chest - e.pos).normalize_or(Vec3::Y);
            let from = e.pos + Vec3::Y * 0.1;
            let to = chest - from;
            let covered = solids.raycast(&Ray::new(from, to.normalize_or(Vec3::Y)), to.length() - 0.2).is_some();
            let dmg = blast::blast_damage(d, e.energy_j, e.radius, covered);
            if dmg < 0.5 {
                continue;
            }
            let impulse = blast::knockback_ns(d, e.energy_j, e.radius, covered);
            let low = e.pos.y < gt.translation().y + 0.6;
            // B3: the push travels as a velocity, never as an energy that comes back smaller (ARCH-7).
            let launch = if throws { blast::launch(impulse, BODY_KG, chest - e.pos, low, 0.0) } else { None };
            if let Some((v, spin)) = launch {
                let lethal = !hp.alive || dmg >= hp.hp;
                let velocity = if is_player && !lethal { v * blast::PLAYER_THROW } else { v };
                thrown.write(Launched { victim: a.id, velocity, spin, lethal });
                if !lethal {
                    cond.write(ConditionRequest { victim: a.id, kind: CondKind::Thrown, seconds: 0.0, by: Some(e.by) });
                }
                tel.add("arms6_launched", 1.0);
                tel.set("arms6_launch_mps", velocity.length() as f64);
            }
            if !hp.alive {
                continue;
            }
            let part = if low { BodyPart::Abdomen } else { BodyPart::Chest };
            let energy_j = if launch.is_some() { 0.0 } else { impulse * impulse / (2.0 * BODY_KG) };
            out.write(SimEvent(GameEvent::BodyHit { victim: a.id, shooter: e.by, part, pos: chest, dir, damage: dmg, energy_j, projectile: None }));
            hits += 1;
            max_dmg = max_dmg.max(dmg);
            tel.set("arms_blast_last_knock_ns", impulse as f64);
        }
        st.blast_hits += hits;
        tel.set("arms_blast_hits", st.blast_hits as f64);
        tel.set("arms_blast_last_max_dmg", max_dmg as f64);
        tel.add("arms_explosions_seen", 1.0);
    }
    st.us += t0.elapsed().as_secs_f64() * 1e6;
}

fn draw_preview(
    mut st: ResMut<Launcher>,
    solids: Res<WorldSolids>,
    q: Query<(&Transform, &LoadoutView, &AimState), With<Player>>,
    mut gizmos: Gizmos<ArmsPreviewGizmos>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let Ok((tf, lo, aim)) = q.single() else { return };
    let show = is_launcher_name(&lo.weapon_name) || st.test_gl.is_some();
    tel.set("arms_gl_in_hand", if show { 1.0 } else { 0.0 });
    if !show {
        st.us += t0.elapsed().as_secs_f64() * 1e6;
        tel.set("arms_launcher_us", st.us);
        st.us = 0.0;
        return;
    }
    let world = World { solids: &solids, frame: None };
    let origin = muzzle(tf, aim);
    let dir = launch_dir(aim, st.test_gl.and_then(|t| t.1));
    let pv = preview(&params(&SPEC), origin, dir, &world, SPEC.fuse_s.min(6.0), 0.1, 1.0 / 30.0);
    // Dashed ink arc: every other segment.
    for (i, w) in pv.points.windows(2).enumerate() {
        if i % 2 == 0 {
            gizmos.line(w[0], w[1], Color::srgb(1.0, 0.5, 0.08));
        }
    }
    if let Some((p, n)) = pv.impact {
        let col = if pv.armed_at_impact { Color::srgb(1.0, 0.78, 0.15) } else { Color::srgb(0.9, 0.15, 0.1) };
        let rot = Quat::from_rotation_arc(Vec3::Z, n.normalize_or(Vec3::Y));
        gizmos.circle(Isometry3d::new(p + n * 0.03, rot), 0.6, col);
        gizmos.circle(Isometry3d::new(p + n * 0.03, rot), 0.66, col);
        gizmos.circle(Isometry3d::new(p + n * 0.03, rot), SPEC.radius_m * 0.5, col);
        tel.set("arms_gl_preview_x", p.x as f64);
        tel.set("arms_gl_preview_y", p.y as f64);
        tel.set("arms_gl_preview_z", p.z as f64);
    }
    tel.set("arms_gl_preview_range_m", pv.range_m as f64);
    tel.set("arms_gl_preview_flight_s", pv.flight_s as f64);
    tel.set("arms_gl_preview_armed", if pv.armed_at_impact { 1.0 } else { 0.0 });
    st.us += t0.elapsed().as_secs_f64() * 1e6;
    tel.set("arms_launcher_us", st.us);
    st.us = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_echo_is_not_a_second_blast() {
        let mut e = Echo::default();
        let p = Vec3::new(35.0, 0.05, 8.2);
        assert!(e.is_new(p, 3.0) && !e.is_new(p, 3.02), "the same point one frame later");
        assert!(e.is_new(p + Vec3::X * 0.5, 3.02), "a barrel beside it is its own blast");
        assert!(e.is_new(p, 3.5), "and so is the next grenade");
    }

    #[test]
    fn systems_have_no_conflicts() {
        let mut w = bevy::prelude::World::new();
        macro_rules! ok { ($($s:expr),*) => { $( IntoSystem::into_system($s).initialize(&mut w); )* } }
        ok!(detect_and_launch, fly, blasts);
    }
}
