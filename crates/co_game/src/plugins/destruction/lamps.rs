//! F2: lamps can be shot (wave 6, PROPS). Every `WorldLight` and every lamp-like glow prop of the level is one `Lamp`.
//!
//! * Collider: a glass box in `WorldSolids` (`chunk == u32::MAX`) that is alive ONLY from the reticle ray to the last
//!   bullet of the frame (`arm` before `CoSet::Combat`, `disarm` after `CoSet::Ballistics`). So a round and the reticle
//!   meet the lamp, while sight, navigation, the camera and the light rays of the guards see what they saw before.
//! * A round (20 J or more) or a blast breaks it: `WorldLight.broken = true`, `on = false`, the power node is cut, the
//!   Bevy light goes to 0 and stops casting, the glowing bulb is replaced by a stub, glass falls, `GlassBreak` and
//!   `Noise{Glass}` go out. Page and guards read the same flags (`WorldLight::src`), so both lose the light together.
//! * Switches, cables, alarms, radios and generators get the same collider where the level gave them no solid: before, a
//!   round aimed at them met nothing, and the sight line of the camera put it on the wall behind.
//! * No power: the same lamp shows a dark, whole bulb and comes back with the power.
//!
//! Telemetry: `lamps_total`, `lamps_broken`, `lamps_dark`, `lamps_us`, and for the last lamp shot `lamp_shot_*`: the living
//! guard nearest to it, his `StealthSignature.light_level` before and 0.5 s after, what it WOULD be where he stands then with
//! that lamp still burning (`_if_lit`: takes his own steps out of the comparison), and the player's.
use super::*;
use co_destruction::explosion_intensity;

/// A round with less energy than this only pings (J).
const BREAK_J: f32 = 20.0;
/// Blast intensity (J/m^2) that breaks a bulb without a power node; a node dies at the same value (60 hp / 0.012).
const BREAK_BLAST: f32 = 5000.0;
/// A glow prop this near to a light belongs to that lamp (M1 hangs its lanterns 0.9 m from the light).
const OWN_GLOW_M: f32 = 1.0;
const GLASS_LOUD: f32 = 0.5;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Look {
    Lit,
    Dark,
    Broken,
}

struct Lamp {
    pos: Vec3,
    /// Index in `WorldLights.lights` (None = a drawn lantern without a light).
    wl: Option<usize>,
    node: Option<u32>,
    /// Glass boxes: (index in `WorldSolids`, box, glowing mesh).
    glass: Vec<(usize, Aabb, Entity)>,
    look: Look,
    /// Dark bulbs, spawned when first needed.
    dark: Vec<Entity>,
}

/// Before/after record of the last lamp shot.
struct Shot {
    lamp: Option<usize>,
    guard: Entity,
    at: Vec3,
    age: f32,
}

#[derive(Resource, Default)]
pub(super) struct Lamps {
    list: Vec<Lamp>,
    /// Switches, cables, alarms... without a solid of their own: (index in `WorldSolids`, node). Same collider window.
    wires: Vec<(usize, u32)>,
    seen_wl: usize,
    props_done: bool,
    broken: u32,
    cut: u32,
    shot: Option<Shot>,
    shell: Option<LampShell>,
    us: f32,
}

#[derive(Clone)]
struct LampShell {
    cube: Handle<Mesh>,
    cone: Handle<Mesh>,
    dark: Handle<StandardMaterial>,
    cap: Handle<StandardMaterial>,
}

pub(super) fn plugin(app: &mut App) {
    if w6_off("F2") {
        return;
    }
    app.init_resource::<Lamps>()
        .add_systems(Startup, setup)
        .add_systems(Update, arm.after(CoSet::Ai).before(CoSet::Combat))
        .add_systems(Update, disarm.after(CoSet::Ballistics).before(CoSet::Damage))
        .add_systems(Update, (register, hit, show, report).chain().in_set(CoSet::Destruction).after(super::simulate).before(super::sync_power));
}

fn setup(mut lamps: ResMut<Lamps>, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<StandardMaterial>>) {
    lamps.shell = Some(LampShell {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        cone: meshes.add(Cone::new(0.5, 1.0)),
        dark: mats.add(StandardMaterial { base_color: Color::srgb(0.30, 0.31, 0.30), perceptual_roughness: 0.6, ..default() }),
        cap: mats.add(StandardMaterial { base_color: Color::srgb(0.10, 0.10, 0.11), perceptual_roughness: 0.9, ..default() }),
    });
}

/// Is this drawn glow the glass of a lamp? (`Prop <shape> <tag>`; strings of fairy lights and neon letters are not.)
fn lamp_glow(name: &str) -> bool {
    let Some(tag) = name.strip_prefix("Prop ").and_then(|n| n.split_once(' ')).map(|x| x.1) else { return false };
    matches!(tag, "lantern" | "lantern room" | "sodium lamp" | "lamp head" | "signal lamp")
}

/// Box of a scaled, turned unit mesh, a little larger so that a grazing round still counts.
fn glass_box(t: &Transform) -> Aabb {
    let m = Mat3::from_quat(t.rotation);
    let h = t.scale * 0.5;
    let half = m.x_axis.abs() * h.x + m.y_axis.abs() * h.y + m.z_axis.abs() * h.z;
    Aabb::from_center_half(t.translation, half.max(Vec3::splat(0.12)))
}

fn near_box(b: &Aabb, p: Vec3) -> f32 {
    p.distance(p.clamp(b.min, b.max))
}

/// New lights and, once, the glow props. Runs every frame because RENDER appends its `LampFx` lights later.
fn register(
    mut lamps: ResMut<Lamps>,
    mut solids: ResMut<WorldSolids>,
    wl: Res<WorldLights>,
    dw: Res<DWorld>,
    ics: Query<(Entity, &InteractiveC, &Transform)>,
    props: Query<(Entity, &Name, &Transform), Without<InteractiveC>>,
) {
    let lamps = &mut *lamps;
    if lamps.props_done && lamps.seen_wl >= wl.lights.len() {
        return;
    }
    let mut add = |entity: Entity, aabb: Aabb, material: MaterialId| {
        let i = solids.solids.len();
        solids.solids.push(Solid { aabb, material, chunk: u32::MAX, alive: false, entity: Some(entity), surface: co_core::Surface::of(material, "") });
        (i, aabb, entity)
    };
    if lamps.wires.is_empty() {
        for (e, ic, t) in &ics {
            let Some((size, m)) = dw.body.get(&ic.id).filter(|_| ic.kind != InteractiveKind::Lamp && dw.w.power.get(ic.id).is_some() && !dw.node_solid.contains_key(&ic.id)) else { continue };
            let (i, ..) = add(e, Aabb::from_center_half(t.translation, (*size * 0.5).max(Vec3::splat(0.04))), *m);
            lamps.wires.push((i, ic.id));
        }
    }
    while lamps.seen_wl < wl.lights.len() {
        let (i, l) = (lamps.seen_wl, &wl.lights[lamps.seen_wl]);
        lamps.seen_wl += 1;
        // A light that was hung under a lantern already on the list (M5 `LampFx`).
        if let Some(have) = lamps.list.iter_mut().find(|x| x.wl.is_none() && x.look == Look::Lit && x.glass.iter().any(|g| near_box(&g.1, l.pos) < 0.45)) {
            have.wl = Some(i);
            have.pos = l.pos;
            continue;
        }
        let body = l.powered_by.and_then(|id| ics.iter().find(|(_, ic, _)| ic.id == id && ic.kind == InteractiveKind::Lamp));
        let glass = body.map(|(e, _, t)| add(e, Aabb::from_center_half(t.translation, Vec3::splat(0.175)), MaterialId::Glass)).into_iter().collect();
        lamps.list.push(Lamp { pos: l.pos, wl: Some(i), node: body.map(|b| b.1.id), glass, look: Look::Lit, dark: vec![] });
    }
    if !lamps.props_done && !props.is_empty() {
        lamps.props_done = true;
        for (e, name, t) in &props {
            if !lamp_glow(name.as_str()) {
                continue;
            }
            let g = add(e, glass_box(t), MaterialId::Glass);
            let near = lamps.list.iter_mut().filter(|l| l.wl.is_some() && l.pos.distance(t.translation) < OWN_GLOW_M).min_by(|a, b| a.pos.distance(t.translation).total_cmp(&b.pos.distance(t.translation)));
            match near {
                Some(l) => l.glass.push(g),
                None => lamps.list.push(Lamp { pos: t.translation, wl: None, node: None, glass: vec![g], look: Look::Lit, dark: vec![] }),
            }
        }
        info!("lamps: {} ({} with a light)", lamps.list.len(), lamps.list.iter().filter(|l| l.wl.is_some()).count());
    }
}

/// `bypass_change_detection`: the flag is back to false before anyone who watches `WorldSolids` for changes runs.
fn set_alive(lamps: &Lamps, dw: &DWorld, solids: &mut ResMut<WorldSolids>, alive: bool) {
    let s = solids.bypass_change_detection();
    for (i, ..) in lamps.list.iter().filter(|l| l.look != Look::Broken).flat_map(|l| &l.glass) {
        if let Some(x) = s.solids.get_mut(*i) {
            x.alive = alive;
        }
    }
    for (i, node) in &lamps.wires {
        if let Some(x) = s.solids.get_mut(*i) {
            x.alive = alive && dw.w.power.get(*node).is_some_and(|n| n.alive);
        }
    }
}

fn arm(lamps: Res<Lamps>, dw: Res<DWorld>, mut solids: ResMut<WorldSolids>) {
    set_alive(&lamps, &dw, &mut solids, true);
}

fn disarm(lamps: Res<Lamps>, dw: Res<DWorld>, mut solids: ResMut<WorldSolids>) {
    set_alive(&lamps, &dw, &mut solids, false);
}

/// Rounds, blasts and dead power nodes -> broken lamps.
#[allow(clippy::too_many_arguments)]
fn hit(
    mut lamps: ResMut<Lamps>,
    mut dw: ResMut<DWorld>,
    mut wl: ResMut<WorldLights>,
    mut pools: ResMut<Pools>,
    mut bus: SimBus,
    mut glass_w: EventWriter<GlassBreak>,
    solids: Res<WorldSolids>,
    pv: Res<ProjectileView>,
    guards: Query<(Entity, &GlobalTransform, &Health, &StealthSignature), With<Bot>>,
    player: Query<&StealthSignature, With<Player>>,
    mut tel: ResMut<Telemetry>,
) {
    let t0 = std::time::Instant::now();
    let lamps = &mut *lamps;
    // (lamp, direction of the blow)
    let mut struck: Vec<(usize, Vec3)> = Vec::new();
    let mut rounds: Vec<Vec3> = Vec::new();
    for ev in bus.read_new() {
        let (pos, dir, e) = match ev {
            GameEvent::Impact { projectile, pos, normal, energy_j, .. } => (pos, pv.list.iter().find(|p| p.id == projectile).map_or(-normal, |p| p.vel.normalize_or(-normal)), energy_j),
            GameEvent::Penetration { entry, exit, .. } => (entry, (exit - entry).normalize_or_zero(), BREAK_J),
            GameEvent::Noise { pos, loudness, kind: NoiseKind::Explosion, .. } if loudness >= 1.4 => {
                for (i, l) in lamps.list.iter().enumerate().filter(|(_, l)| l.look != Look::Broken && l.node.is_none()) {
                    let to = l.pos - pos;
                    let d = to.length();
                    if explosion_intensity(6.0e5 * loudness, d, dw.w.cfg.explosion_r0) >= BREAK_BLAST && solids.raycast(&Ray::new(pos + Vec3::Y * 0.2, to.normalize_or(Vec3::Y)), (d - 0.3).max(0.0)).is_none() {
                        struck.push((i, to.normalize_or(Vec3::Y)));
                    }
                }
                continue;
            }
            _ => continue,
        };
        if e >= BREAK_J {
            rounds.push(pos);
            if let Some(i) = lamps.list.iter().position(|l| l.look != Look::Broken && l.glass.iter().any(|g| near_box(&g.1, pos) < 0.02)) {
                struck.push((i, dir));
            }
        }
    }
    // One round is the end of a switch, a cable, an alarm or a radio; a generator is a machine and keeps its hit points.
    for pos in rounds {
        for (i, node) in &lamps.wires {
            let small = dw.w.power.get(*node).is_some_and(|n| n.alive && n.kind != co_destruction::PowerKind::Generator);
            if small && solids.solids.get(*i).is_some_and(|s| near_box(&s.aabb, pos) < 0.02) {
                dw.w.cut_power_node(*node);
                dw.interactive_dirty = true;
                lamps.cut += 1;
            }
        }
    }
    // Lamps whose node died inside the simulation (blast, short).
    for (i, l) in lamps.list.iter().enumerate() {
        if l.look != Look::Broken && l.node.and_then(|n| dw.w.power.get(n)).is_some_and(|n| !n.alive) {
            struck.push((i, Vec3::NEG_Y));
        }
    }
    for (i, dir) in struck {
        let l = &mut lamps.list[i];
        if l.look == Look::Broken {
            continue;
        }
        // Guard nearest to the lamp, measured BEFORE the flags change.
        let guard = guards.iter().filter(|g| g.2.alive).min_by(|a, b| a.1.translation().distance(l.pos).total_cmp(&b.1.translation().distance(l.pos)));
        lamps.shot = guard.map(|g| Shot { lamp: l.wl, guard: g.0, at: g.1.translation(), age: 0.0 });
        tel.set("lamp_shot_guard_dist", guard.map_or(-1.0, |g| g.1.translation().distance(l.pos) as f64));
        tel.set("lamp_shot_guard_light_before", guard.map_or(-1.0, |g| g.3.light_level as f64));
        tel.set("lamp_shot_player_light_before", player.single().map_or(-1.0, |s| s.light_level as f64));
        for (k, v) in [("x", l.pos.x), ("y", l.pos.y), ("z", l.pos.z)] {
            tel.set(&format!("lamp_shot_{k}"), v as f64);
        }
        for k in ["lamp_shot_guard_light_after", "lamp_shot_player_light_after", "lamp_shot_guard_moved"] {
            tel.set(k, -1.0);
        }
        l.look = Look::Broken;
        lamps.broken += 1;
        if let Some(n) = l.node {
            dw.w.cut_power_node(n);
        }
        if let Some(w) = l.wl.and_then(|w| wl.lights.get_mut(w)) {
            (w.on, w.broken) = (false, true);
            pools.light_changes.push((w.pos, false, true));
        }
        dw.interactive_dirty = true;
        let at = l.glass.iter().map(|g| g.1.center()).min_by(|a, b| a.distance(l.pos).total_cmp(&b.distance(l.pos))).unwrap_or(l.pos);
        glass_w.write(GlassBreak { pos: at, normal: -dir, size: Vec2::splat(0.35), crack_only: false, crunch: false });
        bus.emit(GameEvent::Noise { pos: at, loudness: GLASS_LOUD, kind: NoiseKind::Glass, source: SELF_SOURCE });
        pools.scatter.push((at, dir, MaterialId::Glass, 7, 0.05));
    }
    lamps.us = t0.elapsed().as_secs_f32() * 1.0e6;
}

/// The drawn bulb follows the state of its light: lit glow, dark whole bulb, broken stub.
fn show(mut commands: Commands, mut lamps: ResMut<Lamps>, wl: Res<WorldLights>, mut vis: Query<&mut Visibility>) {
    let lamps = &mut *lamps;
    let Some(shell) = lamps.shell.clone() else { return };
    for l in &mut lamps.list {
        let lit = l.wl.and_then(|w| wl.lights.get(w)).is_none_or(|w| w.on);
        let want = if l.look == Look::Broken { Look::Broken } else if lit { Look::Lit } else { Look::Dark };
        // `hit` sets Broken itself: a broken lamp is redrawn once, while its glow is still visible.
        let glow_on = l.glass.iter().any(|g| vis.get(g.2).is_ok_and(|v| *v != Visibility::Hidden));
        if want == l.look && (want == Look::Lit) == glow_on || l.glass.is_empty() {
            continue;
        }
        for (_, _, e) in &l.glass {
            if let Ok(mut v) = vis.get_mut(*e) {
                *v = if want == Look::Lit { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        l.look = want;
        for e in l.dark.drain(..) {
            commands.entity(e).despawn();
        }
        if want == Look::Lit {
            continue;
        }
        for (_, b, _) in &l.glass {
            let (c, s) = (b.center(), b.max - b.min);
            let mut part = |mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform| l.dark.push(commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t, Name::new("LampDark"))).id());
            if want == Look::Dark {
                part(&shell.cube, &shell.dark, Transform::from_translation(c).with_scale(s * 0.94));
                continue;
            }
            // Broken: the socket, and three teeth of glass left in it.
            part(&shell.cube, &shell.cap, Transform::from_translation(c + Vec3::Y * s.y * 0.42).with_scale(Vec3::new(s.x * 0.7, (s.y * 0.16).max(0.03), s.z * 0.7)));
            for (k, h) in [(0.0f32, 0.55f32), (2.2, 0.35), (4.1, 0.45)] {
                let len = (s.y * h).max(0.06);
                let at = c + Vec3::new(k.cos() * s.x * 0.3, s.y * 0.36 - len * 0.5, k.sin() * s.z * 0.3);
                part(&shell.cone, &shell.dark, Transform::from_translation(at).with_rotation(Quat::from_rotation_x(std::f32::consts::PI)).with_scale(Vec3::new(0.09, len, 0.05)));
            }
        }
    }
}

struct Sight<'a>(&'a WorldSolids);

impl co_ai::Occluder for Sight<'_> {
    fn first_hit(&self, ray: &Ray, max_t: f32) -> Option<(MaterialId, co_core::RayHit)> {
        self.0.raycast(ray, max_t).map(|(i, h)| (self.0.solids[i].material, h))
    }
}

#[allow(clippy::too_many_arguments)]
fn report(
    time: Res<Time>,
    mut lamps: ResMut<Lamps>,
    wl: Res<WorldLights>,
    solids: Res<WorldSolids>,
    guards: Query<(&GlobalTransform, &StealthSignature), With<Bot>>,
    player: Query<&StealthSignature, With<Player>>,
    mut tel: ResMut<Telemetry>,
) {
    if let Some(s) = &mut lamps.shot {
        s.age += time.delta_secs();
        // Guards refresh their light level every 8th frame: half a second is far longer than that.
        if s.age >= 0.5 {
            if let Ok((t, sig)) = guards.get(s.guard) {
                tel.set("lamp_shot_guard_light_after", sig.light_level as f64);
                let lit: Vec<_> = wl.lights.iter().enumerate().map(|(i, l)| co_ai::LightSrc { on: l.src().on || Some(i) == s.lamp, ..l.src() }).collect();
                tel.set("lamp_shot_guard_light_if_lit", co_ai::light_level_at(t.translation() + Vec3::Y * 1.1, &lit, wl.sky, -wl.sun_dir, &Sight(&solids)) as f64);
                tel.set("lamp_shot_guard_moved", t.translation().distance(s.at) as f64);
            }
            tel.set("lamp_shot_player_light_after", player.single().map_or(-1.0, |p| p.light_level as f64));
            lamps.shot = None;
        }
    }
    tel.set("lamps_total", lamps.list.len() as f64);
    tel.set("lamps_broken", lamps.broken as f64);
    tel.set("lamps_dark", lamps.list.iter().filter(|l| l.look == Look::Dark).count() as f64);
    tel.set("lamps_wires_cut", lamps.cut as f64);
    tel.set("lamps_us", lamps.us as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_lamp_glass_counts_as_a_lamp() {
        for n in ["Prop Box lantern", "Prop Box sodium lamp", "Prop Sphere lamp head", "Prop Box signal lamp"] {
            assert!(lamp_glow(n), "{n}");
        }
        for n in ["Prop Sphere bulb", "Prop Cylinder lamp post", "Prop Box neon:BAR", "lantern", "Glass window"] {
            assert!(!lamp_glow(n), "{n}");
        }
    }

    #[test]
    fn a_turned_lens_keeps_a_box_round_it() {
        let t = Transform::from_xyz(1.0, 5.0, 2.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)).with_scale(Vec3::new(0.36, 0.06, 0.55));
        let b = glass_box(&t);
        let s = b.max - b.min;
        assert!((s.x - 0.55).abs() < 1e-4 && (s.z - 0.36).abs() < 1e-4 && (s.y - 0.24).abs() < 1e-4, "{s:?}");
    }
}
