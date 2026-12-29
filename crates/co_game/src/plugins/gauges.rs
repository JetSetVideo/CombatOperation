//! Wave 8, lane GAUGE. U1 U2: light moon, seen-from circle, ghost, beam wedge. Joins the wave 7 radar at the merge.
//!
//! Shapes: `co_core::gauge` (pure, tested). One shader quad inks moon, arrow, dotted circle, wedges, floor plan and the ghost's mark over today's
//! radar (`gauge8.wgsl`). In the world: a torn-paper cut-out at the guards' last known position, and a thread from the tagged switch to its lamps.
//! Reads Exposure, Beams, Ghost, Enclosure, ContextAction; writes only telemetry `gauge8.*`. `CO_W8_OFF=U1` / `U2` = wave 6.
//! QA: `CO_GAUGE8_TEST=lit:0,0.25,1;beam:0,1;sure:1,0.4;ghost:3,-8;seen:20;lamp:0,-30;indoor:0;thread:1;every:1`: lists step on every `every` seconds.
use crate::state::*;
use bevy::pbr::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderRef, ShaderType, TextureDimension, TextureFormat};
use bevy::render::view::NoFrustumCulling;
use co_core::gauge::{self, GaugeLaw, Ring};
use std::time::Instant;

pub struct GaugesPlugin;

impl Plugin for GaugesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<GaugeInk>::default())
            .init_resource::<GaugeRt>()
            .insert_resource(TestHook::from_env())
            .add_systems(Startup, spawn_gauges)
            // After the HUD: it reads this frame's radar scale from the telemetry.
            .add_systems(Update, (feel, draw_disc, draw_ghost, draw_thread).chain().after(CoSet::Hud).before(CoSet::Harness));
    }
}

const N_BEAM: usize = 6;
const N_WALL: usize = 32;
const N_DASH: usize = 48;
const N_BULB: usize = 8;

#[derive(Clone, Copy, Debug, Default, ShaderType, PartialEq)]
struct GaugeU {
    quad: Vec4,
    disc: Vec4,
    moon: Vec4,
    rag: Vec4,
    tick: Vec4,
    arrow: Vec4,
    shape: Vec4,
    seen: Vec4,
    ghost: Vec4,
    misc: Vec4,
    paper: Vec4,
    ink: Vec4,
    light: Vec4,
    beam_a: [Vec4; N_BEAM],
    beam_b: [Vec4; N_BEAM],
    wall: [Vec4; N_WALL],
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct GaugeInk {
    #[uniform(0)]
    u: GaugeU,
}

impl UiMaterial for GaugeInk {
    fn fragment_shader() -> ShaderRef {
        "shaders/gauge8.wgsl".into()
    }
}

/// What the instrument shows this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shown {
    lit: f32,
    step: u8,
    seen_m: f32,
    beam: f32,
    ghost: Ghost,
    inside: f32,
}

#[derive(Resource, Default)]
struct GaugeRt {
    law: GaugeLaw,
    now: Shown,
    beams: Vec<Beam>,
    /// Searchlights he has seen burning. Only these are drawn.
    known: Vec<bool>,
    /// LIGHT has written at least once; before that the meter reads `StealthSignature.light_level`.
    measured: bool,
    clock: f32,
    look_t: f32,
    look_i: usize,
    wall_t: f32,
    walls: Vec<Vec4>,
    us: f32,
    /// The paper figure, whole first, then with more and more of it gone.
    sheets: Vec<Handle<Image>>,
    sheet: usize,
}

#[derive(Component)]
struct DiscUi;
#[derive(Component)]
struct GhostFig;
/// Stitch of the thread, or a bulb at its end.
#[derive(Component)]
struct Stitch(usize);

// ---------------------------------------------------------------- test hook

#[derive(Resource, Default, Clone, Debug)]
struct TestHook {
    on: bool,
    lists: std::collections::HashMap<String, Vec<f32>>,
}

impl TestHook {
    fn from_env() -> Self {
        std::env::var("CO_GAUGE8_TEST").map(|s| Self::parse(&s)).unwrap_or_default()
    }
    fn parse(s: &str) -> Self {
        let lists = s
            .split(';')
            .filter_map(|part| {
                let (k, v) = part.split_once(':')?;
                let v: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                (!v.is_empty()).then(|| (k.trim().to_string(), v))
            })
            .collect::<std::collections::HashMap<_, _>>();
        Self { on: !lists.is_empty(), lists }
    }
    fn at(&self, key: &str, clock: f32) -> Option<f32> {
        let every = self.lists.get("every").map_or(1.0, |v| v[0].max(0.05));
        self.lists.get(key).map(|v| v[(clock / every) as usize % v.len()])
    }
    fn pair(&self, key: &str) -> Option<Vec2> {
        self.lists.get(key).filter(|v| v.len() >= 2).map(|v| Vec2::new(v[0], v[1]))
    }
}

// ---------------------------------------------------------------- spawn

fn spawn_gauges(
    mut commands: Commands,
    mut inks: ResMut<Assets<GaugeInk>>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut rt: ResMut<GaugeRt>,
    palette: Res<Palette>,
    args: Res<crate::cli::Args>,
) {
    if !args.no_hud {
        commands.spawn((
            Name::new("Gauge8"),
            DiscUi,
            Node { position_type: PositionType::Absolute, width: Val::Px(10.0), height: Val::Px(10.0), ..default() },
            MaterialNode(inks.add(GaugeInk { u: GaugeU::default() })),
            GlobalZIndex(9),
            Visibility::Hidden,
        ));
        for i in 0..N_DASH + N_BULB {
            commands.spawn((
                Stitch(i),
                Node { position_type: PositionType::Absolute, border: UiRect::all(Val::Px(if i < N_DASH { 0.0 } else { 3.0 })), ..default() },
                BackgroundColor(palette.ink),
                BorderColor(palette.ink),
                BorderRadius::MAX,
                Outline::new(Val::Px(1.6), Val::ZERO, palette.paper),
                GlobalZIndex(3),
                Visibility::Hidden,
            ));
        }
    }
    let p = palette.paper.to_srgba();
    let k = palette.ink.to_srgba();
    let whole = figure_rgba([p.red, p.green, p.blue], [k.red, k.green, k.blue]);
    rt.sheets = (0..SHEETS)
        .map(|i| {
            let size = Extent3d { width: FIG_W as u32, height: FIG_H as u32, depth_or_array_layers: 1 };
            images.add(Image::new(size, TextureDimension::D2, tear(&whole, i as f32 * 0.1), TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD))
        })
        .collect();
    let mat = StandardMaterial { base_color_texture: Some(rt.sheets[0].clone()), unlit: true, cull_mode: None, fog_enabled: false, alpha_mode: AlphaMode::Mask(0.5), ..default() };
    // Drawn far under the map from the first frame on, so that its shader is built while the level boots and not in the first chase.
    commands.spawn((Name::new("Ghost8"), GhostFig, Mesh3d(meshes.add(Rectangle::new(FIG_M * FIG_W as f32 / FIG_H as f32, FIG_M))), MeshMaterial3d(mats.add(mat)), PARKED, NoFrustumCulling, NotShadowCaster));
}

const PARKED: Transform = Transform { translation: Vec3::new(0.0, -480.0, 0.0), rotation: Quat::IDENTITY, scale: Vec3::splat(1e-3) };

// ---------------------------------------------------------------- the paper figure

const FIG_W: usize = 144;
const FIG_H: usize = 224;
/// Height of the sheet, metres: the man on it is 1.75 m tall.
const FIG_M: f32 = 2.05;

/// A running man in profile (toward +x), cut out of a sheet with a white margin, hatched and never filled. Alpha = how long a scrap stays,
/// for `tear`.
fn figure_rgba(paper: [f32; 3], ink: [f32; 3]) -> Vec<u8> {
    // metres, x forward, y up from the soles
    let bones: [(Vec2, Vec2, f32); 10] = [
        (Vec2::new(0.13, 1.60), Vec2::new(0.15, 1.65), 0.115),
        (Vec2::new(0.10, 1.38), Vec2::new(0.0, 1.0), 0.135),
        (Vec2::new(0.08, 1.38), Vec2::new(0.28, 1.12), 0.055),
        (Vec2::new(0.28, 1.12), Vec2::new(0.46, 1.32), 0.045),
        (Vec2::new(0.06, 1.38), Vec2::new(-0.22, 1.20), 0.055),
        (Vec2::new(-0.22, 1.20), Vec2::new(-0.30, 0.95), 0.045),
        (Vec2::new(0.0, 0.95), Vec2::new(0.28, 0.66), 0.09),
        (Vec2::new(0.28, 0.66), Vec2::new(0.20, 0.18), 0.065),
        (Vec2::new(-0.02, 0.95), Vec2::new(-0.20, 0.52), 0.09),
        (Vec2::new(-0.20, 0.52), Vec2::new(-0.52, 0.42), 0.06),
    ];
    let hash = |x: i32, y: i32| {
        let h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
        let h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    // value noise, `s` pixels per cell
    let noise = |x: f32, y: f32, s: f32| {
        let (u, v) = (x / s, y / s);
        let (i, j) = (u.floor() as i32, v.floor() as i32);
        let (a, b) = (u.fract(), v.fract());
        let row = |j: i32| hash(i, j) * (1.0 - a) + hash(i + 1, j) * a;
        row(j) * (1.0 - b) + row(j + 1) * b
    };
    let m = FIG_M / FIG_H as f32;
    let mut out = vec![0u8; FIG_W * FIG_H * 4];
    for y in 0..FIG_H {
        for x in 0..FIG_W {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let p = Vec2::new((px - FIG_W as f32 * 0.5) * m, FIG_M - 0.12 - py * m);
            let d = bones
                .iter()
                .map(|&(a, b, r)| {
                    let ab = b - a;
                    (p - a - ab * ((p - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0)).length() - r
                })
                .fold(f32::MAX, f32::min);
            let edge = 0.075 + 0.05 * (noise(px, py, 5.0) - 0.5);
            let o = (y * FIG_W + x) * 4;
            let line = d.abs() < 0.013 || (d < 0.0 && ((px + py) / 15.0).fract() < 0.17);
            let rim = d > edge - 0.014;
            let c = if line || rim { ink } else { paper };
            for k in 0..3 {
                out[o + k] = (c[k] * 255.0) as u8;
            }
            let n = 0.75 * noise(px, py, 22.0) + 0.25 * noise(px, py, 7.0);
            let last = 0.1 + 0.85 * n.clamp(0.0, 1.0);
            out[o + 3] = if d < edge { (last * 255.0) as u8 } else { 0 };
        }
    }
    out
}

const SHEETS: usize = 9;

/// The sheet with the share `torn` 0..0.8 gone. Alpha is 0 or 255 and nothing between: the ink pass and the depth pass read other values
/// in their own ways, and the first version showed the sky through a whole figure.
fn tear(whole: &[u8], torn: f32) -> Vec<u8> {
    // The scraps that hold longest stay, and exactly the share `1 - torn` of the paper is left.
    let mut hold: Vec<u8> = whole.chunks_exact(4).map(|p| p[3]).filter(|a| *a > 0).collect();
    hold.sort_unstable();
    let gone = (torn.clamp(0.0, 0.8) * hold.len() as f32) as usize;
    let cut = hold.get(gone).copied().unwrap_or(1).max(1);
    let mut out = whole.to_vec();
    for p in out.chunks_exact_mut(4) {
        p[3] = if p[3] >= cut { 255 } else { 0 };
    }
    out
}

// ---------------------------------------------------------------- systems

/// Collects what the instrument shows: from the lanes, or from the test hook.
#[allow(clippy::too_many_arguments)]
fn feel(
    mut rt: ResMut<GaugeRt>,
    hook: Res<TestHook>,
    time: Res<Time>,
    expo: Res<Exposure>,
    beams: Res<Beams>,
    ghost: Res<Ghost>,
    inside: Res<Enclosure>,
    solids: Res<WorldSolids>,
    player: Query<(&GlobalTransform, &StealthSignature), With<Player>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
) {
    let t0 = Instant::now();
    let rt = &mut *rt;
    let dt = time.delta_secs();
    rt.clock += dt;
    rt.measured |= *expo != Exposure::default();
    let Ok((gt, sig)) = player.single() else { return };
    let me = gt.translation();
    let mut now = Shown { lit: expo.lit, step: expo.step.min(4), seen_m: expo.seen_from_m, beam: expo.beam, ghost: *ghost, inside: inside.agent };
    if !rt.measured {
        now.lit = sig.light_level;
        now.step = gauge::step_of(now.lit, rt.now.step);
    }
    rt.beams.clear();
    rt.beams.extend_from_slice(&beams.0);
    if hook.on {
        let c = rt.clock;
        if let Some(l) = hook.at("lit", c) {
            now.lit = l;
            now.step = gauge::step_of(l, rt.now.step);
        }
        now.beam = hook.at("beam", c).unwrap_or(now.beam);
        now.seen_m = hook.at("seen", c).unwrap_or(now.seen_m);
        now.inside = hook.at("indoor", c).unwrap_or(now.inside);
        if let Some(s) = hook.at("sure", c) {
            let at = hook.pair("ghost").unwrap_or(Vec2::new(0.0, -8.0));
            let pos = Vec3::new(at.x, 0.0, at.y);
            now.ghost = Ghost { pos: pos.with_y(solids.ground_height(pos.x, pos.z, me.y + 0.5)), yaw: 1.2, sure: s, age_s: c, hunters: 1 };
        }
        if let Some(l) = hook.pair("lamp") {
            let a = 0.5 * (c * 0.6).sin();
            let to = (me - Vec3::new(l.x, me.y, l.y)).normalize_or(Vec3::Z);
            let dir = Quat::from_rotation_y(a) * to - Vec3::Y * 0.28;
            rt.beams.push(Beam { pos: Vec3::new(l.x, me.y + 8.0, l.y), dir: dir.normalize(), inner: 0.08, outer: 0.13, range: 60.0, on: hook.at("lampon", c).unwrap_or(1.0) > 0.5, dwell: now.beam, powered_by: None, operator: None });
        }
    }
    // The drawing eases, the step does not: it is the word the guards go by.
    let ease = 1.0 - (-dt.min(0.25) / 0.09).exp();
    if !hook.on {
        now.lit = rt.now.lit + (now.lit - rt.now.lit) * ease;
        now.inside = rt.now.inside + (now.inside - rt.now.inside) * ease;
    }
    rt.now = now;

    // Which searchlights does he know? One question every 0.15 s: is the burning lamp in the picture, with nothing in between?
    let n = rt.beams.len();
    rt.known.resize(n, false);
    if hook.on {
        rt.known.fill(true);
    }
    rt.look_t -= dt;
    if n > 0 && rt.look_t <= 0.0 {
        rt.look_t = 0.15;
        rt.look_i = (rt.look_i + 1) % n;
        let (i, b) = (rt.look_i, rt.beams[rt.look_i]);
        if let (false, true, Ok(eye)) = (rt.known[i], b.on, cam.single()) {
            let d = b.pos - eye.translation();
            let far = d.length();
            let in_view = d.dot(eye.forward().as_vec3()) > 0.6 * far && far < 200.0;
            rt.known[i] = in_view && solids.raycast(&co_core::Ray::new(eye.translation(), d / far.max(0.01)), (far - 0.8).max(0.0)).is_none();
        }
    }
    // Floor plan: walls of this floor, near him, twice a second.
    rt.wall_t -= dt;
    if rt.now.inside > 0.02 && rt.wall_t <= 0.0 {
        rt.wall_t = 0.5;
        let mut near: Vec<(f32, Vec4)> = solids
            .solids
            .iter()
            .filter(|s| s.alive && s.aabb.min.y < me.y + 1.2 && s.aabb.max.y > me.y + 0.9)
            .map(|s| {
                let (a, b) = (s.aabb.min, s.aabb.max);
                let q = Vec2::new((a.x - me.x).max(me.x - b.x).max(0.0), (a.z - me.z).max(me.z - b.z).max(0.0));
                (q.length_squared(), Vec4::new(a.x, a.z, b.x, b.z))
            })
            .filter(|w| w.0 < 45.0 * 45.0)
            .collect();
        if near.len() > N_WALL {
            near.select_nth_unstable_by(N_WALL, |a, b| a.0.total_cmp(&b.0));
            near.truncate(N_WALL);
        }
        rt.walls.clear();
        rt.walls.extend(near.iter().map(|w| w.1));
    }
    rt.us = t0.elapsed().as_secs_f32() * 1e6;
}

/// The HUD hides for the briefing, the debrief, the pause and the film shots; this instrument goes with it.
fn hud_up(m: &MissionStatus, fx: &CameraFx, virt: &Time<Virtual>, tel: &Telemetry) -> bool {
    let mode = tel.counters.get("camera_mode").copied().unwrap_or(0.0);
    let film = mode == 2.0 || mode == 3.0 || (fx.cinematic > 0.5 && mode != 4.0);
    !(m.briefing_open || m.finished || virt.is_paused() || film)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_disc(
    mut rt: ResMut<GaugeRt>,
    mut tel: ResMut<Telemetry>,
    mission: Res<MissionStatus>,
    (fx, drawn): (Res<CameraFx>, Res<RadarRing>),
    virt: Res<Time<Virtual>>,
    palette: Res<Palette>,
    windows: Query<&Window>,
    player: Query<(&GlobalTransform, &AimState, &Kinematics), With<Player>>,
    mut inks: ResMut<Assets<GaugeInk>>,
    mut ui: Query<(&mut Node, &mut Visibility, &MaterialNode<GaugeInk>), With<DiscUi>>,
) {
    let t0 = Instant::now();
    let rt = &mut *rt;
    let Ok((mut node, mut vis, mat)) = ui.single_mut() else { return };
    let (Ok(win), Ok((gt, aim, kin))) = (windows.single(), player.single()) else { return };
    let (u1, u2) = (!w8_off("U1"), !w8_off("U2"));
    let up = u2 && hud_up(&mission, &fx, &virt, &tel);
    vis.set_if_neq(if up { Visibility::Visible } else { Visibility::Hidden });
    if !up {
        return;
    }
    let law = rt.law;
    let now = rt.now;
    let screen = Vec2::new(win.width(), win.height());
    let ui01 = gauge::ui_scale(screen.y);
    let ring = drawn.0.unwrap_or_else(|| Ring::wave6(screen, tel.counters.get("hud_radar_scale").copied().unwrap_or(1.0) as f32));
    let dock = gauge::dock(&ring, ui01, &law);
    let me = gt.translation();
    let yaw = aim.yaw;
    let stance = match kin.stance {
        Stance::Stand => 0,
        Stance::Crouch => 1,
        Stance::Prone => 2,
    };
    let lo = (ring.c - ring.r_disc).min(dock.c - dock.reach - 2.0).floor();
    let hi = (ring.c + ring.r_disc).max(dock.c + dock.reach + 2.0).ceil();
    let v4 = |c: Color| c.to_linear().to_vec4();
    let col = |x: Vec2, y: Vec2| Vec4::new(x.x, x.y, y.x, y.y);
    let mut g = GaugeU {
        quad: col(lo - ring.c, hi - lo),
        disc: Vec4::new(ring.r_disc, 1.0 / win.scale_factor().max(0.5), ring.px_per_m(), yaw),
        moon: (dock.c - ring.c).extend(dock.r).extend(gauge::moon_k(now.lit)),
        // The rags jump 6 times a second by a third of a tooth: a drawing that boils, no smooth wheel.
        rag: Vec4::new(gauge::rag_height(now.beam, &law), ((rt.clock * 6.0) as u32 % 3) as f32 / 3.0, gauge::RAGS, now.step as f32),
        tick: Vec4::new(dock.r_rag, dock.reach - gauge::HALO_PX, dock.tick_w, dock.out_deg.to_radians()),
        arrow: Vec4::new(ui01, gauge::arrow_line(stance, now.lit), ring.r_disc / 110.0, gauge::HALO_PX),
        misc: Vec4::new(now.inside.clamp(0.0, 1.0), 0.0, 0.0, 3.0),
        ghost: Vec4::new(0.0, 0.0, -1.0, 0.0),
        paper: v4(palette.paper),
        ink: v4(palette.ink),
        light: v4(Color::srgb(1.0, 0.86, 0.32)),
        ..default()
    };
    let a = gauge::arrow(stance);
    g.shape = Vec4::new(a[0].y, a[1].x, a[1].y, a[2].y);
    let low = kin.stance != Stance::Stand;
    let seen = if u1 { gauge::seen_ring(now.seen_m, kin.velocity.with_y(0.0).length(), low, &ring, ui01, &law) } else { None };
    if let Some(s) = seen {
        g.seen = Vec4::new(s.r_px, s.dots as f32, s.dot_px, s.beyond as u8 as f32);
    }
    if let Some(t) = gauge::torn(now.ghost.sure, &law).filter(|_| u1 && gauge::ghost_drawn(me.distance(now.ghost.pos), 99.0).0) {
        let (p, beyond) = gauge::keep_on(&ring, ring.place(now.ghost.pos - me, yaw), 12.0 * ui01);
        g.ghost = Vec4::new(p.x, p.y, t, beyond as u8 as f32);
    }
    let mut n = 0;
    for (b, _) in rt.beams.iter().zip(&rt.known).filter(|(_, k)| **k && u1) {
        let p = ring.place(b.pos - me, yaw);
        let d = ring.place(b.dir.with_y(0.0), yaw).normalize_or(Vec2::NEG_Y);
        let w = gauge::beam_wedge(b.pos, b.dir, b.outer, b.range, me.y).filter(|_| b.on);
        // A wedge that ends far outside the map costs a slot and shows nothing.
        let k = ring.px_per_m();
        if n == N_BEAM || p.length() - w.map_or(0.0, |w| w.far_m * k) > ring.r_disc {
            continue;
        }
        g.beam_a[n] = p.extend(d.x.atan2(-d.y)).extend(w.map_or(-1.0, |w| w.half));
        g.beam_b[n] = w.map_or(Vec4::ZERO, |w| Vec4::new(w.near_m * k, w.far_m * k, b.dwell.clamp(0.0, 1.0), 0.0));
        n += 1;
    }
    g.misc.z = n as f32;
    if now.inside > 0.02 {
        for (slot, w) in g.wall.iter_mut().zip(&rt.walls) {
            *slot = *w - Vec4::new(me.x, me.z, me.x, me.z);
        }
        g.misc.y = rt.walls.len().min(N_WALL) as f32;
    }
    let want = [lo.x, lo.y, hi.x - lo.x, hi.y - lo.y].map(Val::Px);
    if [node.left, node.top, node.width, node.height] != want {
        [node.left, node.top, node.width, node.height] = want;
    }
    if inks.get(&mat.0).is_some_and(|m| m.u != g) {
        if let Some(m) = inks.get_mut(&mat.0) {
            m.u = g;
        }
    }
    rt.us += t0.elapsed().as_secs_f32() * 1e6;
    for (k, v) in [
        ("gauge8.lit", now.lit),
        ("gauge8.step", now.step as f32),
        ("gauge8.beam", now.beam),
        ("gauge8.seen_m", now.seen_m),
        ("gauge8.seen_px", seen.map_or(0.0, |s| s.r_px)),
        ("gauge8.ghost_sure", now.ghost.sure),
        ("gauge8.inside", now.inside),
        ("gauge8.beams_drawn", n as f32),
        ("gauge8.stance", stance as f32),
        ("gauge8.moon_x", dock.c.x),
        ("gauge8.moon_y", dock.c.y),
        ("gauge8.moon_r", dock.r),
        ("gauge8.measured", rt.measured as u8 as f32),
    ] {
        tel.set(k, v as f64);
    }
}

/// The paper figure at the last known position. It turns to the camera like a stage flat and is gone while he stands beside it.
fn draw_ghost(
    mut rt: ResMut<GaugeRt>,
    mission: Res<MissionStatus>,
    mut fig: Query<(&mut Transform, &MeshMaterial3d<StandardMaterial>), With<GhostFig>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    cam: Query<&GlobalTransform, With<MainCamera>>,
    player: Query<&GlobalTransform, With<Player>>,
) {
    let t0 = Instant::now();
    let (Ok((mut tf, mat)), Ok(cam), Ok(me)) = (fig.single_mut(), cam.single(), player.single()) else { return };
    let g = rt.now.ghost;
    let off = g.pos - cam.translation();
    let near = off.with_y(0.0).length();
    let torn = gauge::torn(g.sure, &rt.law).filter(|_| !w8_off("U1") && !mission.briefing_open && gauge::ghost_drawn(me.translation().distance(g.pos), near).1);
    let want = match torn {
        None => PARKED,
        Some(_) => {
            // Which way he ran, as seen from here: the drawing is mirrored, never turned edge on.
            let right = cam.right().as_vec3();
            let run = Vec3::new(-g.yaw.sin(), 0.0, -g.yaw.cos());
            let flip = if run.dot(right) < 0.0 { -1.0 } else { 1.0 };
            let face = Quat::from_rotation_y((-off.x).atan2(-off.z));
            Transform { translation: g.pos + Vec3::Y * (FIG_M * 0.5 - 0.10), rotation: face, scale: Vec3::new(flip, 1.0, 1.0) }
        }
    };
    if *tf != want {
        *tf = want;
    }
    if let Some(t) = torn {
        // In steps: a scrap falls off, it does not melt.
        let i = ((t * 10.0).round() as usize).min(SHEETS - 1);
        if i != rt.sheet && i < rt.sheets.len() {
            if let Some(m) = mats.get_mut(&mat.0) {
                m.base_color_texture = Some(rt.sheets[i].clone());
                rt.sheet = i;
            }
        }
    }
    rt.us += t0.elapsed().as_secs_f32() * 1e6;
}

/// Lamps on the wire of one interactive: everything reached over `links`, in both directions, that a `WorldLight` hangs on.
fn lamps_of(id: u32, wires: &[(u32, Vec<u32>)], lights: &[WorldLight]) -> Vec<(Vec3, bool)> {
    let mut net = vec![id];
    let mut i = 0;
    while i < net.len() && net.len() < 64 {
        let me = net[i];
        // From the switch outward: what it commands, and what hangs on that.
        for l in wires.iter().filter(|w| w.0 == me).flat_map(|w| w.1.iter()) {
            if !net.contains(l) {
                net.push(*l);
            }
        }
        i += 1;
    }
    lights.iter().filter(|l| l.powered_by.is_some_and(|p| net.contains(&p)) && !l.broken).map(|l| (l.pos, l.on)).collect()
}

/// Which lamps will answer: stitches from the tagged switch to each of them, a paper bulb = burning, an ink bulb = dark.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn draw_thread(
    mut rt: ResMut<GaugeRt>,
    mut tel: ResMut<Telemetry>,
    ctx: Res<ContextAction>,
    hook: Res<TestHook>,
    lights: Res<WorldLights>,
    mission: Res<MissionStatus>,
    palette: Res<Palette>,
    wires: Query<&InteractiveC>,
    cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    player: Query<&GlobalTransform, With<Player>>,
    mut ui: Query<(&Stitch, &mut Node, &mut Transform, &mut Visibility, &mut BackgroundColor)>,
    mut was: Local<bool>,
) {
    use co_input::context::{Hand, Target};
    let t0 = Instant::now();
    let tag = ctx.tag.filter(|t| t.hand == Hand::Switch && !w8_off("U1") && !mission.briefing_open).and_then(|t| match t.target {
        Target::Interactive(id) => Some((id, t.pos)),
        _ => None,
    });
    let test = hook.at("thread", 0.0).is_some();
    let on = tag.is_some() || test;
    if on || *was {
        *was = on;
        // (from, to, burning), nearest lamps first
        let mut ends: Vec<(Vec3, Vec3, bool)> = vec![];
        if let Some((id, from)) = tag {
            let net: Vec<_> = wires.iter().map(|w| (w.id, w.links.clone())).collect();
            ends.extend(lamps_of(id, &net, &lights.lights).into_iter().map(|(p, on)| (from, p, on)));
        } else if let (true, Ok(me)) = (test, player.single()) {
            let from = me.translation() + Vec3::Y * 1.2;
            ends.extend(lights.lights.iter().map(|l| (from, l.pos, l.on && !l.broken)));
        }
        ends.sort_by(|a, b| a.0.distance_squared(a.1).total_cmp(&b.0.distance_squared(b.1)));
        ends.truncate(N_BULB);
        let mut dash: [Option<(Vec2, Vec2)>; N_DASH] = [None; N_DASH];
        let mut bulb: [Option<(Vec2, bool)>; N_BULB] = [None; N_BULB];
        if let Ok((camera, cgt)) = cam.single() {
            let each = N_DASH / ends.len().max(1);
            for (i, (a, b, lit)) in ends.iter().enumerate() {
                let see = |u: f32| camera.world_to_viewport(cgt, gauge::thread(*a, *b, u)).ok();
                bulb[i] = see(1.0).map(|p| (p, *lit));
                for k in 0..each {
                    let u = |x: f32| (k as f32 + x) / each as f32;
                    dash[i * each + k] = see(u(0.15)).zip(see(u(0.75)));
                }
            }
        }
        for (s, mut node, mut tf, mut vis, mut bg) in &mut ui {
            let (rect, turn, fill) = if s.0 < N_DASH {
                match dash[s.0] {
                    Some((a, b)) if a.distance(b) < 400.0 => {
                        let (d, m) = (b - a, 0.5 * (a + b));
                        let l = d.length().max(3.0);
                        (Some((m - Vec2::new(0.5 * l, 1.25), Vec2::new(l, 2.5))), d.y.atan2(d.x), palette.ink)
                    }
                    _ => (None, 0.0, palette.ink),
                }
            } else {
                match bulb[s.0 - N_DASH] {
                    Some((p, lit)) => (Some((p - 8.0, Vec2::splat(16.0))), 0.0, if lit { palette.paper } else { palette.ink }),
                    None => (None, 0.0, palette.ink),
                }
            };
            vis.set_if_neq(if rect.is_some() { Visibility::Visible } else { Visibility::Hidden });
            if let Some((at, size)) = rect {
                (node.left, node.top, node.width, node.height) = (Val::Px(at.x), Val::Px(at.y), Val::Px(size.x), Val::Px(size.y));
                tf.rotation = Quat::from_rotation_z(turn);
                bg.0 = fill;
            }
        }
        tel.set("gauge8.thread_lamps", ends.len() as f64);
    }
    rt.us += t0.elapsed().as_secs_f32() * 1e6;
    tel.set("gauge8_us", rt.us as f64);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B0001 / B0002 conflicts, without a window.
    #[test]
    fn gauge_systems_have_no_conflicts() {
        fn ok<M>(s: impl IntoSystem<(), (), M>) {
            IntoSystem::into_system(s).initialize(&mut World::new());
        }
        ok(spawn_gauges);
        ok(feel);
        ok(draw_disc);
        ok(draw_ghost);
        ok(draw_thread);
    }

    #[test]
    fn gauge_test_hook_steps_through_its_lists() {
        let h = TestHook::parse("lit:0.0,0.25,1.0;every:2;ghost:3,-8;nonsense;x:");
        assert_eq!([0.0, 1.9, 2.1, 4.5, 6.1].map(|t| h.at("lit", t).unwrap()), [0.0, 0.0, 0.25, 1.0, 0.0]);
        assert_eq!((h.pair("ghost"), h.at("beam", 0.0)), (Some(Vec2::new(3.0, -8.0)), None));
        assert!(!TestHook::parse("").on);
    }

    #[test]
    fn gauge_thread_finds_only_the_lamps_on_that_wire() {
        let light = |x: f32, id| WorldLight::new(Vec3::X * x, 1.0, 5.0, id);
        let wires = [(1, vec![2, 3]), (3, vec![4]), (9, vec![5])];
        let mut dead = light(9.0, Some(2));
        dead.broken = true;
        let got = lamps_of(1, &wires, &[light(1.0, Some(2)), light(2.0, Some(4)), light(3.0, Some(5)), light(4.0, None), dead]);
        assert_eq!(got.iter().map(|l| l.0.x).collect::<Vec<_>>(), [1.0, 2.0]);
    }

    #[test]
    fn gauge_paper_figure_loses_paper_with_doubt() {
        let px = figure_rgba([0.95, 0.92, 0.84], [0.08, 0.07, 0.1]);
        let left = |t: f32| tear(&px, t).chunks(4).filter(|p| p[3] == 255).count();
        let whole = left(0.0);
        assert!(whole > FIG_W * FIG_H / 6, "a figure of {whole} px");
        let mut last = whole + 1;
        for i in 0..=8 {
            let n = left(i as f32 * 0.1);
            assert!(n < last, "{i}: {n} after {last}");
            let share = n as f32 / whole as f32;
            assert!((share - (1.0 - i as f32 * 0.1)).abs() < 0.04, "torn {i}/10: {share:.2} of the paper is left");
            last = n;
        }
        assert!(last > 0 && last < whole / 2, "the last shreds: {last} of {whole}");
    }
}
