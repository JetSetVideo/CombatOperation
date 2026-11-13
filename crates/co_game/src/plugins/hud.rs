//! FXHUD lane (Artist #2 lettering/panels). Comic HUD in the repo fonts
//! (ComicNeue for text, Bangers for SFX):
//!   * reticle: ticks spaced by `AimState.spread_deg`, offset by sway, colour +
//!     shape by stability (spread x balance x sway), recoil kick, hit markers
//!     per body part (head = burst star);
//!   * weapon card: name, ammo, switch progress (HOLSTER then DRAW) from
//!     `LoadoutView` + `WeaponSwitched`;
//!   * health: ink-splatter vignette by hp + bar with the shrinking regen-cap tick;
//!   * stealth meter (`StealthSignature` visibility + noise, max bot awareness);
//!   * radar top-right, rotating with the player's yaw: bots as arrows coloured by
//!     `Awareness.state`, vision cones for suspicious+ bots, noise rings, objectives
//!     and end zone (`MissionStatus` / `LevelInfo` / `co_world::maps::level`);
//!   * '?' / '!' detection marks over bots' heads, objective list;
//!   * XIII headshot panels: on a Head `BodyHit`, up to 3 inset panels (0.25 s
//!     apart) rendered by temporary cameras into pooled 384x256 images, shown in
//!     thick ink borders with a Bangers onomatopoeia (BLAM! KRAK! TCHAK!).
//! Textures are generated in code once at Startup (no per-frame assets).
use crate::state::*;
use bevy::prelude::*;
use bevy::render::camera::RenderTarget;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use co_core::{BodyPart, GameEvent};
use std::time::Instant;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudState>()
            .add_systems(Startup, spawn_hud)
            .add_systems(PostStartup, warm_panel_camera)
            .add_systems(
                Update,
                (hud_events, reticle, weapon_card, health_stealth, radar, detection_marks, objectives, alarm_banner, panels, hud_telemetry)
                    .chain()
                    .in_set(CoSet::Hud),
            );
    }
}

pub const PANEL_W: u32 = 384;
pub const PANEL_H: u32 = 256;
pub const MAX_PANELS: usize = 3;
pub const PANEL_LIFE: f32 = 1.6;
pub const PANEL_GAP_S: f32 = 0.25;
pub const PANEL_WORDS: [&str; 3] = ["BLAM!", "KRAK!", "TCHAK!"];
/// Radar: inner radius in px and metres shown to the rim.
pub const RADAR_PX: f32 = 110.0;
pub const RADAR_M: f32 = 45.0;
/// Holster share of a switch before the weapon name changes (armory average);
/// only used until the name flips, then the real split is known.
pub const HOLSTER_SHARE: f32 = 0.45;
/// Reticle: minimum tick radius / tick length (logical px) so it reads at any spread.
pub const RETICLE_MIN_R: f32 = 14.0;
pub const RETICLE_MIN_LEN: f32 = 14.0;
/// On-screen headshot panel card (ratio of the 384x256 render target).
pub const PANEL_UI_W: f32 = 260.0;
pub const PANEL_UI_H: f32 = 174.0;
/// Edge margin and gap between HUD blocks (logical px).
pub const EDGE: f32 = 20.0;
pub const GAP: f32 = 16.0;
/// Central keep-out zone half extents (fraction of the screen): the reticle area.
pub const CENTRE_FRAC: f32 = 0.10;
/// ALARM! banner life (s), height (px) and pop overshoot.
pub const ALARM_LIFE: f32 = 2.6;
pub const ALARM_H: f32 = 130.0;
pub const ALARM_POP: f32 = 1.15;
/// Footstep loudness that draws a radar ring (walk 0.15 yes, sneak 0.04 no).
pub const STEP_RING_MIN: f32 = 0.1;

// ---------------------------------------------------------------- pure rules

/// 0 (wild) .. 1 (rock steady) from the reticle inputs.
pub fn stability(spread_deg: f32, balance: f32, sway_deg: f32) -> f32 {
    let s = (1.0 - (spread_deg - 0.6) / 5.0).clamp(0.0, 1.0);
    let b = 0.5 + 0.5 * balance.clamp(0.0, 1.0);
    let w = (1.0 - sway_deg.abs() / 3.0).clamp(0.2, 1.0);
    (s * b * w).clamp(0.0, 1.0)
}

/// Reticle tick radius in px for a spread cone half-angle (deg).
pub fn reticle_radius(spread_deg: f32, fov_rad: f32, view_h: f32, kick_px: f32) -> f32 {
    let px_per_rad = (view_h * 0.5) / (fov_rad * 0.5).tan();
    spread_deg.to_radians().tan() * px_per_rad + 6.0 + kick_px
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPhase {
    Ready,
    Holster,
    Draw,
}

/// Weapon switch phase + overall progress 0..1. The holster phase lasts while the
/// name in hand is still the old weapon (COMBAT swaps it at holster end).
pub fn switch_phase(from_name: &str, cur_name: &str, switching: f32, total: f32) -> (SwitchPhase, f32) {
    if switching <= 0.0 || total <= 0.0 {
        return (SwitchPhase::Ready, 1.0);
    }
    let p = (1.0 - switching / total).clamp(0.0, 1.0);
    if cur_name == from_name {
        (SwitchPhase::Holster, p)
    } else {
        (SwitchPhase::Draw, p)
    }
}

/// Reticle geometry (radius, tick length, tick thickness) in logical px: radius from
/// the spread cone with a floor, ticks longer/thicker as stability `s` drops and as
/// the spread grows, never shorter than `RETICLE_MIN_LEN`.
pub fn reticle_geom(spread_deg: f32, fov_rad: f32, view_h: f32, kick_px: f32, s: f32) -> (f32, f32, f32) {
    let r = reticle_radius(spread_deg, fov_rad, view_h, kick_px).max(RETICLE_MIN_R + kick_px);
    let s = s.clamp(0.0, 1.0);
    let len = (RETICLE_MIN_LEN + (1.0 - s) * 8.0 + ((r - RETICLE_MIN_R) * 0.12).clamp(0.0, 6.0)).max(RETICLE_MIN_LEN);
    let th = 4.0 + (1.0 - s) * 1.5;
    (r, len, th)
}

/// Switch display from COMBAT's `LoadoutView.switch_phase/switch_progress` (+ the
/// `WeaponSwitched.seconds` total): (phase, overall fill 0..1, holster/draw split 0..1).
/// None = COMBAT has not filled the phase yet (caller falls back to the name rule).
pub fn switch_view(phase: u8, phase_p: f32, switching: f32, total: f32) -> Option<(SwitchPhase, f32, Option<f32>)> {
    let p = phase_p.clamp(0.0, 1.0);
    match phase {
        0 if switching <= 0.0 => Some((SwitchPhase::Ready, 1.0, None)),
        0 => None,
        1 => {
            if total <= 0.0 {
                return Some((SwitchPhase::Holster, 0.5 * p, None));
            }
            let elapsed = (total - switching).max(0.0);
            let split = (p > 0.05).then(|| (elapsed / p / total).clamp(0.05, 0.95));
            Some((SwitchPhase::Holster, (elapsed / total).clamp(0.0, 1.0), split))
        }
        _ => {
            if total <= 0.0 {
                return Some((SwitchPhase::Draw, 0.5 + 0.5 * p, None));
            }
            let draw_s = switching / (1.0 - p).max(1e-3);
            let split = (p < 0.95).then(|| (1.0 - draw_s / total).clamp(0.05, 0.95));
            Some((SwitchPhase::Draw, (1.0 - switching / total).clamp(0.0, 1.0), split))
        }
    }
}

/// Screen rect (left, top, w, h) of headshot panel `slot` on a `scr` screen: slot 0
/// under the radar on the right edge, slots 1-2 along the top edge left of the radar.
/// Never in the reticle zone, never over the radar / objective card / weapon card.
pub fn panel_rect(slot: usize, scr: Vec2) -> (f32, f32, f32, f32) {
    let radar = 2.0 * RADAR_PX + 10.0;
    match slot {
        0 => (scr.x - EDGE - PANEL_UI_W, EDGE + radar + GAP, PANEL_UI_W, PANEL_UI_H),
        k => (scr.x - EDGE - radar - k as f32 * (GAP + PANEL_UI_W), EDGE, PANEL_UI_W, PANEL_UI_H),
    }
}

/// ALARM! banner top (px): under the top panel row, but always clear of the
/// reticle zone even at its pop overshoot (on short screens it rides over the panels).
pub fn alarm_top(scr_h: f32) -> f32 {
    let zone_top = scr_h * (0.5 - CENTRE_FRAC);
    let below_panels = EDGE + PANEL_UI_H + GAP - 12.0;
    below_panels.min(zone_top - 8.0 - ALARM_H * 0.5 * (1.0 + ALARM_POP)).max(EDGE)
}

/// Rect overlap (left, top, w, h).
pub fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// The reticle keep-out zone as a rect.
pub fn centre_zone(scr: Vec2) -> (f32, f32, f32, f32) {
    let z = scr * CENTRE_FRAC;
    (scr.x * 0.5 - z.x, scr.y * 0.5 - z.y, 2.0 * z.x, 2.0 * z.y)
}

/// Radar ring for a footstep? Walk and louder; never the player's own sneaking.
pub fn step_ring(loudness: f32, own: bool, sneaking: bool) -> bool {
    loudness >= STEP_RING_MIN && !(own && sneaking)
}

/// Ink-splatter vignette opacity from health fraction and pain.
pub fn vignette_alpha(hp_frac: f32, pain: f32) -> f32 {
    let h = (1.0 - hp_frac.clamp(0.0, 1.0) - 0.15).max(0.0) / 0.85;
    (h.powf(0.8) * 0.95 + pain.clamp(0.0, 1.0) * 0.25).clamp(0.0, 0.95)
}

/// World -> radar px (y down), rotated so the player's view is up.
pub fn radar_xy(rel: Vec3, yaw: f32) -> Vec2 {
    let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
    let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
    Vec2::new(rel.dot(right), -rel.dot(fwd)) * (RADAR_PX / RADAR_M)
}

/// UI rotation (radians about Z, y-down space) that turns an up-pointing sprite
/// toward screen vector `v`.
pub fn ui_angle(v: Vec2) -> f32 {
    v.x.atan2(-v.y)
}

/// Clamp a radar point to the rim (for off-range objectives / end zone).
pub fn clamp_rim(v: Vec2, r: f32) -> (Vec2, bool) {
    let l = v.length();
    if l > r { (v * (r / l), true) } else { (v, false) }
}

/// "UpperLegFrontL" -> "UPPER LEG FRONT L".
pub fn part_caption(p: BodyPart) -> String {
    let raw = p.label();
    let mut out = String::with_capacity(raw.len() + 4);
    for (i, c) in raw.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            out.push(' ');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// Free panel slots for a new headshot burst (max 3 alive incl. queued).
pub fn panels_to_queue(alive: usize, queued: usize) -> usize {
    MAX_PANELS.saturating_sub(alive + queued)
}

// ---------------------------------------------------------------- textures

fn hash2(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374761393) ^ y.wrapping_mul(668265263);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Ink splatter frame: opaque blobs + drips along the edges, clear centre.
pub fn splatter_rgba(w: u32, h: u32, seed: u32) -> Vec<u8> {
    let mut blobs: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..56u32 {
        let a = hash2(i, seed);
        let b = hash2(i + 101, seed);
        let r = 0.03 + 0.09 * hash2(i + 211, seed);
        // Put blobs on the border band.
        let (x, y) = match i % 4 {
            0 => (a, b * 0.12),
            1 => (a, 1.0 - b * 0.12),
            2 => (b * 0.10, a),
            _ => (1.0 - b * 0.10, a),
        };
        blobs.push((x, y, r));
        // Satellite droplets.
        blobs.push((x + (hash2(i + 7, seed) - 0.5) * 0.18, y + (hash2(i + 13, seed) - 0.5) * 0.18, r * 0.22));
    }
    let mut out = vec![0u8; (w * h * 4) as usize];
    let aspect = w as f32 / h as f32;
    for y in 0..h {
        for x in 0..w {
            let u = x as f32 / w as f32;
            let v = y as f32 / h as f32;
            let edge = u.min(1.0 - u).min(v.min(1.0 - v));
            let mut a = if edge < 0.025 + 0.02 * hash2(x / 3, y / 3) { 1.0f32 } else { 0.0 };
            if a < 1.0 {
                for &(bx, by, r) in &blobs {
                    let dx = (u - bx) * aspect;
                    let dy = v - by;
                    if dx * dx + dy * dy < r * r {
                        a = 1.0;
                        break;
                    }
                }
            }
            let i = ((y * w + x) * 4) as usize;
            out[i..i + 4].copy_from_slice(&[255, 255, 255, (a * 255.0) as u8]);
        }
    }
    out
}

/// Burst star (8 spikes): yellow fill, black ink outline, clear outside.
pub fn star_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let c = size as f32 * 0.5;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 + 0.5 - c;
            let dy = y as f32 + 0.5 - c;
            let r = (dx * dx + dy * dy).sqrt() / c;
            let a = dy.atan2(dx);
            let spikes = 0.62 + 0.38 * (0.5 + 0.5 * (a * 8.0).cos()).powf(3.0);
            let i = ((y * size + x) * 4) as usize;
            if r < spikes * 0.78 {
                out[i..i + 4].copy_from_slice(&[255, 226, 60, 255]);
            } else if r < spikes {
                out[i..i + 4].copy_from_slice(&[20, 18, 24, 255]);
            }
        }
    }
    out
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

fn image_from(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn render_target_image() -> Image {
    let mut image = Image::new_fill(
        Extent3d { width: PANEL_W, height: PANEL_H, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST | TextureUsages::RENDER_ATTACHMENT;
    image
}

// ---------------------------------------------------------------- state

/// Entity handles of the HUD widgets (built once at Startup).
pub struct HudUi {
    pub ticks: [Entity; 4],
    pub dot: Entity,
    pub ads_ring: Entity,
    pub hit_strokes: [Entity; 4],
    pub hit_star: Entity,
    pub hit_label: Entity,
    pub vignette: Entity,
    pub hp_fill: Entity,
    pub hp_lost: Entity,
    pub hp_cap_tick: Entity,
    pub hp_text: Entity,
    pub seen_fill: Entity,
    pub noise_fill: Entity,
    pub alert_fill: Entity,
    pub posture: Entity,
    pub wpn_name: Entity,
    pub wpn_ammo: Entity,
    pub sw_fill: Entity,
    pub sw_split: Entity,
    pub sw_text: Entity,
    pub radar_north: Entity,
    pub bot_arrows: Vec<Entity>,
    pub cones: Vec<Entity>,
    pub rings: Vec<Entity>,
    pub obj_marks: Vec<Entity>,
    pub end_zone: Entity,
    pub marks: Vec<Entity>,
    pub obj_title: Entity,
    pub obj_text: Entity,
    pub status: Entity,
    pub alarm: Entity,
}

#[derive(Clone, Debug)]
pub struct PanelReq {
    pub delay: f32,
    pub victim: co_core::EntityId,
    pub pos: Vec3,
    pub dir: Vec3,
    pub word: usize,
}

#[derive(Resource, Default)]
pub struct HudState {
    pub ui: Option<HudUi>,
    pub fonts: Option<(Handle<Font>, Handle<Font>)>,
    pub star_img: Handle<Image>,
    pub panel_images: Vec<Handle<Image>>,
    pub panel_busy: [bool; MAX_PANELS],
    pub panel_queue: Vec<PanelReq>,
    pub panels_spawned: u32,
    pub kick: f32,
    pub hit_t: f32,
    pub hit_head: bool,
    pub hit_part: Option<BodyPart>,
    pub hits: u32,
    pub sw_total: f32,
    pub sw_from: String,
    /// Progress at which the draw phase began (0 = not yet seen).
    pub sw_split: f32,
    /// (world pos, max radius m, age, life, footstep?)
    pub noise: Vec<(Vec3, f32, f32, f32, bool)>,
    pub obj_pos: Vec<(u32, Vec3)>,
    pub obj_mission: Option<u32>,
    pub stability: f32,
    pub radar_bots: u32,
    pub marks_shown: u32,
    pub reticle_r: f32,
    /// 1 = switch bar from LoadoutView.switch_phase, 2 = name-flip fallback.
    pub sw_source: u8,
    pub cpu_ms: f32,
    /// `CO_HUD_DEBUG=1`: show the debug status line (hidden in captures otherwise).
    pub debug: bool,
    /// ALARM! banner age (None = hidden) and the last seen `MissionStatus.alarm_raised`.
    pub alarm_age: Option<f32>,
    pub alarm_seen: bool,
    pub alarms: u32,
    pub step_rings: u32,
}

/// Top-level HUD containers (hidden while MISSIONS' briefing/debrief is up).
#[derive(Component)]
pub struct HudRoot;

const N_BOTS: usize = 24;
const N_RINGS: usize = 10;
const N_OBJ: usize = 8;
const N_MARKS: usize = 16;

fn abs_node(left: f32, top: f32, w: f32, h: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), width: Val::Px(w), height: Val::Px(h), ..default() }
}

fn tfont(font: &Handle<Font>, size: f32) -> TextFont {
    TextFont { font: font.clone(), font_size: size, ..default() }
}

/// A bar (outer ink frame + fill) inside `parent`; returns the fill entity.
fn bar(commands: &mut Commands, parent: Entity, w: f32, h: f32, ink: Color, fill: Color) -> (Entity, Entity) {
    let outer = commands
        .spawn((
            Node { width: Val::Px(w), height: Val::Px(h), border: UiRect::all(Val::Px(2.0)), ..default() },
            BorderColor(ink),
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.5)),
            ChildOf(parent),
        ))
        .id();
    let f = commands.spawn((Node { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(fill), ChildOf(outer))).id();
    (outer, f)
}

fn row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() }, ChildOf(parent)))
        .id()
}

#[allow(clippy::too_many_arguments)]
fn spawn_hud(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    palette: Res<Palette>,
    args: Res<crate::cli::Args>,
    mut st: ResMut<HudState>,
) {
    // Panel render targets + art textures exist even with --no-hud (cheap, pooled).
    st.panel_images = (0..MAX_PANELS).map(|_| images.add(render_target_image())).collect();
    let star = images.add(image_from(64, 64, star_rgba(64)));
    st.star_img = star.clone();
    if args.no_hud {
        return;
    }
    let comic: Handle<Font> = asset_server.load("fonts/ComicNeue-Bold.ttf");
    let bang: Handle<Font> = asset_server.load("fonts/Bangers-Regular.ttf");
    st.fonts = Some((comic.clone(), bang.clone()));
    let splat = images.add(image_from(320, 180, splatter_rgba(320, 180, 3)));
    let arrow = images.add(image_from(32, 32, arrow_rgba(32)));
    let cone = images.add(image_from(64, 64, cone_rgba(64, 32.0)));
    let ink = palette.ink;
    let paper = palette.paper;
    let card_bg = paper.with_alpha(0.93);

    // Vignette first (drawn under everything else).
    let vignette = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            ImageNode { image: splat, color: ink.with_alpha(0.0), ..default() },
            GlobalZIndex(1),
            HudRoot,
        ))
        .id();

    // Reticle.
    // Every reticle stroke = colour fill + ink border + paper halo (reads on any colour).
    let halo = paper.with_alpha(0.92);
    let mut ticks = [Entity::PLACEHOLDER; 4];
    for t in &mut ticks {
        *t = commands
            .spawn((
                Node { border: UiRect::all(Val::Px(1.5)), ..abs_node(0.0, 0.0, 14.0, 4.0) },
                BackgroundColor(ink),
                BorderColor(ink),
                Outline::new(Val::Px(2.5), Val::ZERO, halo),
                GlobalZIndex(10),
            ))
            .id();
    }
    let dot = commands
        .spawn((
            Node { border: UiRect::all(Val::Px(1.5)), ..abs_node(0.0, 0.0, 6.0, 6.0) },
            BackgroundColor(ink),
            BorderColor(ink),
            BorderRadius::MAX,
            Outline::new(Val::Px(2.0), Val::ZERO, halo),
            GlobalZIndex(10),
        ))
        .id();
    let ads_ring = commands
        .spawn((
            Node { border: UiRect::all(Val::Px(3.0)), ..abs_node(0.0, 0.0, 40.0, 40.0) },
            BorderColor(ink),
            BorderRadius::MAX,
            Outline::new(Val::Px(2.0), Val::ZERO, halo),
            GlobalZIndex(10),
            Visibility::Hidden,
        ))
        .id();
    let mut hit_strokes = [Entity::PLACEHOLDER; 4];
    for h in &mut hit_strokes {
        *h = commands.spawn((abs_node(0.0, 0.0, 14.0, 3.5), BackgroundColor(paper), Outline::new(Val::Px(1.5), Val::ZERO, ink), GlobalZIndex(11), Visibility::Hidden)).id();
    }
    let hit_star = commands.spawn((abs_node(0.0, 0.0, 46.0, 46.0), ImageNode::new(star.clone()), GlobalZIndex(11), Visibility::Hidden)).id();
    let hit_label = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(240.0), ..default() },
            Text::new(""),
            tfont(&comic, 15.0),
            TextColor(paper),
            TextShadow { offset: Vec2::splat(1.5), color: ink },
            TextLayout::new_with_justify(JustifyText::Center),
            GlobalZIndex(11),
            Visibility::Hidden,
        ))
        .id();

    // Health + stealth card (bottom-left).
    let card = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(22.0),
                bottom: Val::Px(22.0),
                width: Val::Px(300.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(5.0),
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor(ink),
            Transform::from_rotation(Quat::from_rotation_z(0.012)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let stealth_row = |commands: &mut Commands, label: &str, col: Color| {
        let r = row(commands, card);
        commands.spawn((Text::new(label), tfont(&comic, 14.0), TextColor(ink), Node { width: Val::Px(56.0), ..default() }, ChildOf(r)));
        bar(commands, r, 200.0, 11.0, ink, col).1
    };
    let seen_fill = stealth_row(&mut commands, "SEEN", palette.accents[1]);
    let noise_fill = stealth_row(&mut commands, "NOISE", palette.accents[2]);
    let alert_fill = stealth_row(&mut commands, "ALERT", palette.accents[0]);
    let hp_row = row(&mut commands, card);
    commands.spawn((Text::new("HEALTH"), tfont(&bang, 22.0), TextColor(ink), ChildOf(hp_row)));
    let hp_text = commands.spawn((Text::new("100"), tfont(&bang, 22.0), TextColor(palette.accents[0]), ChildOf(hp_row))).id();
    let hp_outer = commands
        .spawn((
            Node { width: Val::Px(272.0), height: Val::Px(18.0), border: UiRect::all(Val::Px(3.0)), ..default() },
            BorderColor(ink),
            BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.6)),
            ChildOf(card),
        ))
        .id();
    let hp_fill = commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(palette.accents[0]), ChildOf(hp_outer))).id();
    let hp_lost = commands
        .spawn((
            Node { position_type: PositionType::Absolute, right: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() },
            BackgroundColor(Color::srgb(0.35, 0.33, 0.36)),
            ChildOf(hp_outer),
        ))
        .id();
    let hp_cap_tick = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Percent(100.0), top: Val::Px(-7.0), width: Val::Px(4.0), height: Val::Px(26.0), ..default() },
            BackgroundColor(ink),
            Outline::new(Val::Px(1.0), Val::ZERO, paper),
            ChildOf(hp_outer),
        ))
        .id();

    // Weapon card (bottom-right).
    let wcard = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(22.0),
                bottom: Val::Px(22.0),
                width: Val::Px(320.0),
                padding: UiRect::all(Val::Px(10.0)),
                border: UiRect::all(Val::Px(4.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor(ink),
            Transform::from_rotation(Quat::from_rotation_z(-0.015)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let posture = commands.spawn((Text::new(""), tfont(&bang, 20.0), TextColor(palette.accents[2]), ChildOf(wcard))).id();
    let wpn_name = commands.spawn((Text::new(""), tfont(&bang, 28.0), TextColor(ink), ChildOf(wcard))).id();
    let wpn_ammo = commands.spawn((Text::new(""), tfont(&bang, 46.0), TextColor(palette.accents[0]), TextShadow { offset: Vec2::splat(2.0), color: ink }, ChildOf(wcard))).id();
    let sw_outer = commands
        .spawn((Node { width: Val::Px(292.0), height: Val::Px(12.0), border: UiRect::all(Val::Px(2.0)), ..default() }, BorderColor(ink), BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.5)), ChildOf(wcard)))
        .id();
    let sw_fill = commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, BackgroundColor(ink), ChildOf(sw_outer))).id();
    let sw_split = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Percent(45.0), top: Val::Px(-5.0), width: Val::Px(3.0), height: Val::Px(18.0), ..default() },
            BackgroundColor(ink),
            Visibility::Hidden,
            ChildOf(sw_outer),
        ))
        .id();
    let sw_text = commands.spawn((Text::new("READY"), tfont(&comic, 15.0), TextColor(ink), ChildOf(wcard))).id();

    // Radar (top-right): circle 220 px inside a 5 px ink rim, clipped.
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
            BackgroundColor(paper.with_alpha(0.9)),
            BorderColor(ink),
            BorderRadius::MAX,
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let c = RADAR_PX;
    commands.spawn((
        Node { border: UiRect::all(Val::Px(1.5)), ..abs_node(c - 55.0, c - 55.0, 110.0, 110.0) },
        BorderColor(ink.with_alpha(0.35)),
        BorderRadius::MAX,
        ChildOf(radar),
    ));
    commands.spawn((abs_node(c - 0.75, 0.0, 1.5, 2.0 * c), BackgroundColor(ink.with_alpha(0.15)), ChildOf(radar)));
    commands.spawn((abs_node(0.0, c - 0.75, 2.0 * c, 1.5), BackgroundColor(ink.with_alpha(0.15)), ChildOf(radar)));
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
        .map(|_| commands.spawn((abs_node(0.0, 0.0, 16.0, 16.0), ImageNode::new(arrow.clone()), Visibility::Hidden, ChildOf(radar))).id())
        .collect();
    commands.spawn((abs_node(c - 10.0, c - 10.0, 20.0, 20.0), ImageNode { image: arrow.clone(), color: palette.accents[2], ..default() }, ChildOf(radar)));
    let radar_north = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(20.0), ..default() },
            Text::new("N"),
            tfont(&bang, 18.0),
            TextColor(palette.accents[0]),
            TextLayout::new_with_justify(JustifyText::Center),
            ChildOf(radar),
        ))
        .id();

    // Detection marks over bots' heads.
    let marks: Vec<Entity> = (0..N_MARKS)
        .map(|_| {
            commands
                .spawn((
                    Node { position_type: PositionType::Absolute, width: Val::Px(60.0), ..default() },
                    Text::new("?"),
                    tfont(&bang, 40.0),
                    TextColor(palette.accents[1]),
                    TextShadow { offset: Vec2::splat(3.0), color: ink },
                    TextLayout::new_with_justify(JustifyText::Center),
                    GlobalZIndex(6),
                    Visibility::Hidden,
                ))
                .id()
        })
        .collect();

    // Objective list (top-left).
    let ocard = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(20.0),
                top: Val::Px(20.0),
                width: Val::Px(380.0),
                padding: UiRect::all(Val::Px(8.0)),
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(card_bg),
            BorderColor(ink),
            Transform::from_rotation(Quat::from_rotation_z(-0.01)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let obj_title = commands.spawn((Text::new("OBJECTIVES"), tfont(&bang, 24.0), TextColor(ink), ChildOf(ocard))).id();
    // Definite width: wrapped text gets a correct measured height (else the last lines are culled).
    let obj_text = commands.spawn((Text::new(""), tfont(&comic, 16.0), TextColor(ink), Node { width: Val::Px(358.0), ..default() }, ChildOf(ocard))).id();

    st.debug = std::env::var("CO_HUD_DEBUG").is_ok_and(|v| v == "1");
    let status = commands
        .spawn((
            Text::new(""),
            tfont(&comic, 13.0),
            TextColor(ink),
            Node { position_type: PositionType::Absolute, left: Val::Px(360.0), bottom: Val::Px(6.0), ..default() },
            GlobalZIndex(8),
            if st.debug { Visibility::Inherited } else { Visibility::Hidden },
        ))
        .id();

    // ALARM! comic burst (top centre, below the panel row, outside the reticle zone).
    let alarm = commands
        .spawn((
            abs_node(0.0, 0.0, 380.0, ALARM_H),
            ImageNode { image: star.clone(), color: Color::WHITE, ..default() },
            GlobalZIndex(19),
            Visibility::Hidden,
        ))
        .id();
    commands.spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(24.0), width: Val::Px(380.0), ..default() },
            Text::new("ALARM!"),
            tfont(&bang, 68.0),
            TextColor(palette.accents[0]),
            TextShadow { offset: Vec2::splat(5.0), color: ink },
            TextLayout::new_with_justify(JustifyText::Center),
            ChildOf(alarm),
        ));

    st.ui = Some(HudUi {
        ticks, dot, ads_ring, hit_strokes, hit_star, hit_label, vignette, hp_fill, hp_lost, hp_cap_tick, hp_text, seen_fill, noise_fill,
        alert_fill, posture, wpn_name, wpn_ammo, sw_fill, sw_split, sw_text, radar_north, bot_arrows, cones, rings, obj_marks, end_zone,
        marks, obj_title, obj_text, status, alarm,
    });
}

use sys::*;

#[derive(Component)]
#[allow(dead_code)]
pub struct PanelCam {
    pub slot: usize,
    pub victim: co_core::EntityId,
    pub view: usize,
    pub dir: Vec3,
    pub head: Vec3,
}

#[derive(Component)]
pub struct PanelUi {
    pub slot: usize,
    pub age: f32,
    pub cam: Entity,
}

/// A panel-identical camera rendered for the first frames so the render
/// pipelines a panel needs are compiled during loading, not on the first headshot.
#[derive(Component)]
pub struct PanelWarm(pub u32);

fn warm_panel_camera(mut commands: Commands, st: Res<HudState>, palette: Res<Palette>, spawns: Res<SpawnPoints>) {
    let Some(img) = st.panel_images.first().cloned() else { return };
    let head = spawns.bots.first().map(|b| b.0 + Vec3::Y * 1.7).unwrap_or(Vec3::Y * 1.7);
    commands.spawn((
        Name::new("PanelWarm"),
        Camera3d::default(),
        Camera { target: RenderTarget::Image(img.into()), order: -10, clear_color: ClearColorConfig::Custom(palette.paper), ..default() },
        Projection::Perspective(PerspectiveProjection { fov: 30f32.to_radians(), near: 0.05, far: 120.0, ..default() }),
        Transform::from_translation(head + Vec3::new(0.0, 0.05, 0.9)).looking_at(head, Vec3::Y),
        PanelWarm(45),
    ));
}

mod sys {
    use super::*;
    use bevy::ecs::query::QueryFilter;
    use std::fmt::Write as _;

    pub type UiQ<'w, 's> = Query<'w, 's, (&'static mut Node, &'static mut Visibility, &'static mut Transform), Without<PanelCam>>;

    pub fn show<F: QueryFilter>(q: &mut Query<(&mut Node, &mut Visibility, &mut Transform), F>, e: Entity, on: bool) {
        if let Ok((_, mut v, _)) = q.get_mut(e) {
            let want = if on { Visibility::Inherited } else { Visibility::Hidden };
            if *v != want {
                *v = want;
            }
        }
    }

    pub fn place<F: QueryFilter>(q: &mut Query<(&mut Node, &mut Visibility, &mut Transform), F>, e: Entity, l: f32, t: f32) {
        if let Ok((mut n, _, _)) = q.get_mut(e) {
            if n.left != Val::Px(l) {
                n.left = Val::Px(l);
            }
            if n.top != Val::Px(t) {
                n.top = Val::Px(t);
            }
        }
    }

    pub fn size<F: QueryFilter>(q: &mut Query<(&mut Node, &mut Visibility, &mut Transform), F>, e: Entity, w: Val, h: Val) {
        if let Ok((mut n, _, _)) = q.get_mut(e) {
            if n.width != w {
                n.width = w;
            }
            if n.height != h {
                n.height = h;
            }
        }
    }

    pub fn turn<F: QueryFilter>(q: &mut Query<(&mut Node, &mut Visibility, &mut Transform), F>, e: Entity, angle: f32, scale: f32) {
        if let Ok((_, _, mut tf)) = q.get_mut(e) {
            let r = Quat::from_rotation_z(angle);
            if tf.rotation != r {
                tf.rotation = r;
            }
            let sc = Vec3::splat(scale);
            if tf.scale != sc {
                tf.scale = sc;
            }
        }
    }

    pub fn set_text(q: &mut Query<&mut Text>, e: Entity, s: &str) {
        if let Ok(mut t) = q.get_mut(e) {
            if t.0 != s {
                t.0.clear();
                t.0.push_str(s);
            }
        }
    }

    pub fn set_bg(q: &mut Query<&mut BackgroundColor>, e: Entity, c: Color) {
        if let Ok(mut b) = q.get_mut(e) {
            if b.0 != c {
                b.0 = c;
            }
        }
    }

    pub fn set_img(q: &mut Query<&mut ImageNode>, e: Entity, c: Color) {
        if let Ok(mut i) = q.get_mut(e) {
            if i.color != c {
                i.color = c;
            }
        }
    }

    pub fn state_color(s: AlertState, pal: &Palette) -> Color {
        match s {
            AlertState::Unaware => Color::srgb(0.45, 0.62, 0.42),
            AlertState::Suspicious => pal.accents[1],
            AlertState::Searching => Color::srgb(0.95, 0.55, 0.15),
            AlertState::Alerted | AlertState::Combat => pal.accents[0],
        }
    }

    pub fn hud_events(
        time: Res<Time>,
        mut ev: EventReader<SimEvent>,
        mut st: ResMut<HudState>,
        player: Query<(&Actor, &LoadoutView, &GlobalTransform), With<Player>>,
        bots: Query<(&Actor, &GlobalTransform, &Health), With<Bot>>,
        gait: Query<&Kinematics, With<Player>>,
        args: Res<crate::cli::Args>,
        mut force: Local<Option<Option<f32>>>,
        mut alarm_at: Local<Option<Option<f32>>>,
    ) {
        let t0 = Instant::now();
        let dt = time.delta_secs().min(0.05);
        let st = &mut *st;
        st.cpu_ms = 0.0;
        let pl = player.single().ok();
        let pid = pl.map(|(a, _, _)| a.id);
        // QA hook (like RENDER's test flash): `CO_FXHUD_TEST_PANELS=<seconds>` opens the
        // headshot panels on the nearest live bot at that time without touching the sim.
        let when = *force.get_or_insert_with(|| std::env::var("CO_FXHUD_TEST_PANELS").ok().and_then(|v| v.parse::<f32>().ok()));
        if let (Some(at), Some((_, _, pgt))) = (when, pl) {
            if time.elapsed_secs() >= at && !args.no_hud {
                *force = Some(None);
                let me = pgt.translation();
                if let Some((a, bgt, _)) = bots.iter().filter(|b| b.2.alive).min_by(|x, y| x.1.translation().distance(me).total_cmp(&y.1.translation().distance(me))) {
                    let pos = bgt.translation() + Vec3::Y * 1.7;
                    for k in 0..panels_to_queue(st.panel_busy.iter().filter(|b| **b).count(), st.panel_queue.len()) {
                        st.panel_queue.push(PanelReq { delay: k as f32 * PANEL_GAP_S, victim: a.id, pos, dir: (pos - me).normalize_or(Vec3::NEG_Z), word: k });
                    }
                }
            }
        }
        // QA hook: `CO_FXHUD_TEST_ALARM=<seconds>` pops the ALARM! banner (no sim change).
        let alarm_when = *alarm_at.get_or_insert_with(|| std::env::var("CO_FXHUD_TEST_ALARM").ok().and_then(|v| v.parse::<f32>().ok()));
        if alarm_when.is_some_and(|at| time.elapsed_secs() >= at) {
            *alarm_at = Some(None);
            st.alarm_age = Some(0.0);
            st.alarms += 1;
        }
        let sneaking = gait.single().is_ok_and(|k| k.gait == Gait::Sneak);
        for e in ev.read() {
            match &e.0 {
                GameEvent::AlarmRaised { .. } => {
                    if st.alarm_age.is_none_or(|a| a > 1.0) {
                        st.alarm_age = Some(0.0);
                        st.alarms += 1;
                    }
                }
                GameEvent::ShotFired { shooter, .. } if Some(*shooter) == pid => {
                    st.kick = (st.kick + 9.0).min(28.0);
                }
                GameEvent::BodyHit { victim, shooter, part, pos, dir, .. } if pid.is_none_or(|p| p == *shooter) => {
                    st.hit_t = 0.35;
                    st.hit_head = part.is_headshot();
                    st.hit_part = Some(*part);
                    st.hits += 1;
                    if part.is_headshot() && !args.no_hud {
                        let alive = st.panel_busy.iter().filter(|b| **b).count();
                        let n = panels_to_queue(alive, st.panel_queue.len());
                        for k in 0..n {
                            st.panel_queue.push(PanelReq { delay: k as f32 * PANEL_GAP_S, victim: *victim, pos: *pos, dir: *dir, word: k });
                        }
                    }
                }
                GameEvent::Noise { pos, loudness, kind, source } if *loudness > 0.05 => {
                    let step = *kind == co_core::events::NoiseKind::Footstep;
                    if step && !step_ring(*loudness, Some(*source) == pid, sneaking) {
                        continue;
                    }
                    if !st.noise.iter().any(|n| n.2 < 0.2 && n.0.distance(*pos) < 1.0) {
                        if step {
                            st.step_rings += 1;
                        }
                        let ring = if step { (*pos, (loudness * 25.0).clamp(2.0, 12.0), 0.0, 0.6, true) } else { (*pos, (loudness * 25.0).clamp(3.0, 30.0), 0.0, 0.9, false) };
                        if st.noise.len() < N_RINGS {
                            st.noise.push(ring);
                        } else if let Some(old) = st.noise.iter_mut().max_by(|a, b| a.2.total_cmp(&b.2)) {
                            *old = ring;
                        }
                    }
                }
                GameEvent::WeaponSwitched { who, seconds, .. } if Some(*who) == pid => {
                    st.sw_total = *seconds;
                    st.sw_split = 0.0;
                    if let Some((_, lo, _)) = pl {
                        st.sw_from.clear();
                        st.sw_from.push_str(&lo.weapon_name);
                    }
                }
                _ => {}
            }
        }
        st.kick *= (-10.0 * dt).exp();
        st.hit_t = (st.hit_t - dt).max(0.0);
        for n in st.noise.iter_mut() {
            n.2 += dt;
        }
        st.noise.retain(|n| n.2 < n.3);
        if let Some(a) = st.alarm_age.as_mut() {
            // Unclamped: the banner lasts ALARM_LIFE seconds even when frames are slow.
            *a += time.delta_secs();
        }
        if st.alarm_age.is_some_and(|a| a >= ALARM_LIFE) {
            st.alarm_age = None;
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reticle(
        mut st: ResMut<HudState>,
        windows: Query<&Window>,
        player: Query<(&AimState, &Kinematics), With<Player>>,
        cam: Query<&Projection, With<MainCamera>>,
        palette: Res<Palette>,
        mut ui: UiQ,
        mut bg: Query<&mut BackgroundColor>,
        mut txt: Query<&mut Text>,
        mut borders: Query<&mut BorderColor>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        let Some(u) = &st.ui else { return };
        let (Ok(win), Ok((aim, k))) = (windows.single(), player.single()) else { return };
        let fov = match cam.single() {
            Ok(Projection::Perspective(p)) => p.fov,
            _ => 1.2,
        };
        let (w, h) = (win.width(), win.height());
        let px_per_deg = (h * 0.5) / (fov * 0.5).tan() * std::f32::consts::PI / 180.0;
        let c = Vec2::new(w * 0.5, h * 0.5) + Vec2::new(aim.sway_deg.x, -aim.sway_deg.y) * px_per_deg - Vec2::Y * st.kick * 0.25;
        let s = stability(aim.spread_deg, k.balance, aim.sway_deg.length());
        st.stability = s;
        let (r, len, th) = reticle_geom(aim.spread_deg, fov, h, st.kick, s);
        st.reticle_r = r;
        let col = if s > 0.66 { palette.ink } else if s > 0.33 { palette.accents[1] } else { palette.accents[0] };
        let dirs = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y];
        for (i, d) in dirs.iter().enumerate() {
            let e = u.ticks[i];
            let (tw, tt) = if d.x != 0.0 { (len, th) } else { (th, len) };
            let p = c + *d * (r + len * 0.5);
            size(&mut ui, e, Val::Px(tw), Val::Px(tt));
            place(&mut ui, e, p.x - tw * 0.5, p.y - tt * 0.5);
            set_bg(&mut bg, e, col);
        }
        show(&mut ui, u.dot, s > 0.55);
        place(&mut ui, u.dot, c.x - 3.0, c.y - 3.0);
        set_bg(&mut bg, u.dot, col);
        let ads = aim.ads > 0.5;
        show(&mut ui, u.ads_ring, ads);
        if ads {
            let d = 2.0 * r + 12.0;
            size(&mut ui, u.ads_ring, Val::Px(d), Val::Px(d));
            place(&mut ui, u.ads_ring, c.x - d * 0.5, c.y - d * 0.5);
            if let Ok(mut b) = borders.get_mut(u.ads_ring) {
                if b.0 != col {
                    b.0 = col;
                }
            }
        }
        // Hit markers: head = burst star, other parts = ink X + part caption.
        let hit = st.hit_t > 0.0;
        let a = st.hit_t / 0.35;
        show(&mut ui, u.hit_star, hit && st.hit_head);
        if hit && st.hit_head {
            let z = 46.0 * (1.0 + 0.4 * (1.0 - a));
            size(&mut ui, u.hit_star, Val::Px(z), Val::Px(z));
            place(&mut ui, u.hit_star, c.x - z * 0.5, c.y - z * 0.5);
        }
        for (i, d) in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, -1.0)].iter().enumerate() {
            let e = u.hit_strokes[i];
            let on = hit && !st.hit_head;
            show(&mut ui, e, on);
            if on {
                let dn = d.normalize();
                let p = c + dn * (15.0 + (1.0 - a) * 7.0);
                place(&mut ui, e, p.x - 7.0, p.y - 1.75);
                turn(&mut ui, e, dn.y.atan2(dn.x), 1.0);
            }
        }
        show(&mut ui, u.hit_label, hit);
        if hit {
            place(&mut ui, u.hit_label, c.x - 120.0, c.y + 30.0);
            if let Some(part) = st.hit_part {
                let cap = if part.is_headshot() { "HEADSHOT!".to_string() } else { part_caption(part) };
                set_text(&mut txt, u.hit_label, &cap);
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn weapon_card(
        mut st: ResMut<HudState>,
        player: Query<(&LoadoutView, &AimState, &Kinematics), With<Player>>,
        palette: Res<Palette>,
        mut ui: UiQ,
        mut bg: Query<&mut BackgroundColor>,
        mut txt: Query<&mut Text>,
        mut buf: Local<String>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        let Some(u) = &st.ui else { return };
        let Ok((lo, aim, k)) = player.single() else { return };
        buf.clear();
        if aim.ads > 0.5 {
            buf.push_str("ADS  ");
        }
        buf.push_str(match k.gait {
            Gait::Sprint => "SPRINT  ",
            Gait::Sneak => "SNEAK  ",
            Gait::Run => "RUN  ",
            Gait::Walk => "WALK  ",
            Gait::Airborne => "AIRBORNE  ",
            Gait::Landing => "LANDING  ",
            Gait::Idle => "",
        });
        buf.push_str(match k.stance {
            Stance::Crouch => "CROUCH",
            Stance::Prone => "PRONE",
            Stance::Stand => "",
        });
        if buf.trim().is_empty() {
            buf.clear();
            buf.push_str("STEADY");
        }
        set_text(&mut txt, u.posture, buf.trim_end());
        set_text(&mut txt, u.wpn_name, &lo.weapon_name);
        buf.clear();
        let _ = write!(buf, "{} / {}", lo.ammo_in_mag, lo.ammo_reserve);
        set_text(&mut txt, u.wpn_ammo, &buf);
        // COMBAT's phase fields first; the old name-flip rule only while they are unfilled.
        let (phase, p, split) = match switch_view(lo.switch_phase, lo.switch_progress, lo.switching, st.sw_total) {
            Some((ph, p, sp)) => {
                st.sw_source = 1;
                (ph, p, sp.unwrap_or(HOLSTER_SHARE))
            }
            None => {
                st.sw_source = 2;
                let (phase, p) = switch_phase(&st.sw_from, &lo.weapon_name, lo.switching, st.sw_total);
                if phase == SwitchPhase::Draw && st.sw_split <= 0.0 {
                    st.sw_split = p.max(0.01);
                }
                (phase, p, if st.sw_split > 0.0 { st.sw_split } else { HOLSTER_SHARE })
            }
        };
        size(&mut ui, u.sw_fill, Val::Percent(p * 100.0), Val::Percent(100.0));
        show(&mut ui, u.sw_split, phase != SwitchPhase::Ready);
        if let Ok((mut n, _, _)) = ui.get_mut(u.sw_split) {
            if n.left != Val::Percent(split * 100.0) {
                n.left = Val::Percent(split * 100.0);
            }
        }
        let (col, label) = match phase {
            SwitchPhase::Ready => (palette.ink, "READY"),
            SwitchPhase::Holster => (palette.accents[0], "HOLSTER"),
            SwitchPhase::Draw => (palette.accents[1], "DRAW"),
        };
        set_bg(&mut bg, u.sw_fill, col);
        buf.clear();
        if phase == SwitchPhase::Ready {
            let _ = write!(buf, "READY  -  slot {}", lo.active_slot + 1);
        } else {
            let _ = write!(buf, "{label}  {:.2} s left of {:.2} s", lo.switching, st.sw_total);
        }
        set_text(&mut txt, u.sw_text, &buf);
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn health_stealth(
        mut st: ResMut<HudState>,
        player: Query<(&Health, &Stress, Option<&StealthSignature>), With<Player>>,
        bots: Query<&Awareness, With<Bot>>,
        palette: Res<Palette>,
        mut ui: UiQ,
        mut img: Query<&mut ImageNode>,
        mut txt: Query<&mut Text>,
        mut buf: Local<String>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        let Some(u) = &st.ui else { return };
        let Ok((hp, stress, sig)) = player.single() else { return };
        let max = hp.max.max(1.0);
        let frac = (hp.hp / max).clamp(0.0, 1.0);
        let cap = (hp.regen_cap / max).clamp(0.0, 1.0);
        size(&mut ui, u.hp_fill, Val::Percent(frac * 100.0), Val::Percent(100.0));
        size(&mut ui, u.hp_lost, Val::Percent((1.0 - cap) * 100.0), Val::Percent(100.0));
        if let Ok((mut n, _, _)) = ui.get_mut(u.hp_cap_tick) {
            let l = Val::Percent(cap * 100.0);
            if n.left != l {
                n.left = l;
            }
        }
        buf.clear();
        let _ = write!(buf, "{:.0}  (cap {:.0}, {} regen)", hp.hp.max(0.0), hp.regen_cap, hp.regen_cycles);
        set_text(&mut txt, u.hp_text, &buf);
        set_img(&mut img, u.vignette, palette.ink.with_alpha(vignette_alpha(frac, stress.pain)));
        let (vis, noise) = sig.map(|s| (s.visibility, s.noise)).unwrap_or((0.0, 0.0));
        let alert = bots.iter().map(|a| a.level).fold(0.0f32, f32::max);
        size(&mut ui, u.seen_fill, Val::Percent(vis.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
        size(&mut ui, u.noise_fill, Val::Percent(noise.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
        size(&mut ui, u.alert_fill, Val::Percent(alert.clamp(0.0, 1.0) * 100.0), Val::Percent(100.0));
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn radar(
        mut st: ResMut<HudState>,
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
        let me = pgt.translation();
        let yaw = aim.yaw;
        let c = Vec2::splat(RADAR_PX);
        let scale = RADAR_PX / RADAR_M;
        let north = radar_xy(Vec3::NEG_Z, yaw).normalize_or(Vec2::NEG_Y);
        let north_angle = ui_angle(north);
        let np = c + north * (RADAR_PX - 13.0);
        place(&mut ui, u.radar_north, np.x - 10.0, np.y - 11.0);
        let mut n_bots = 0;
        for (i, (gt, aw, hp)) in bots.iter().enumerate() {
            if i >= u.bot_arrows.len() {
                break;
            }
            let v = radar_xy(gt.translation() - me, yaw);
            let on = hp.alive && v.length() < RADAR_PX - 6.0;
            show(&mut ui, u.bot_arrows[i], on);
            let cone_on = on && !matches!(aw.state, AlertState::Unaware);
            show(&mut ui, u.cones[i], cone_on);
            if !on {
                continue;
            }
            n_bots += 1;
            let heading = ui_angle(radar_xy(gt.forward().as_vec3(), yaw));
            let col = state_color(aw.state, &palette);
            place(&mut ui, u.bot_arrows[i], c.x + v.x - 8.0, c.y + v.y - 8.0);
            turn(&mut ui, u.bot_arrows[i], heading, 1.0);
            set_img(&mut img, u.bot_arrows[i], col);
            if cone_on {
                let d = 2.0 * 12.0 * scale;
                size(&mut ui, u.cones[i], Val::Px(d), Val::Px(d));
                place(&mut ui, u.cones[i], c.x + v.x - d * 0.5, c.y + v.y - d * 0.5);
                turn(&mut ui, u.cones[i], heading, 1.0);
                set_img(&mut img, u.cones[i], col.with_alpha(0.5));
            }
        }
        for i in bots.iter().count().min(u.bot_arrows.len())..u.bot_arrows.len() {
            show(&mut ui, u.bot_arrows[i], false);
            show(&mut ui, u.cones[i], false);
        }
        st.radar_bots = n_bots;
        for (i, &e) in u.rings.iter().enumerate() {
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
        show(&mut ui, u.end_zone, has_zone);
        if has_zone {
            let v = radar_xy((ez.min + ez.max) * 0.5 - me, yaw);
            let (w, d) = ((ext.x * scale).max(8.0), (ext.z * scale).max(8.0));
            let (vc, clamped) = clamp_rim(v, RADAR_PX - 10.0);
            let (w, d) = if clamped { (12.0, 12.0) } else { (w, d) };
            size(&mut ui, u.end_zone, Val::Px(w), Val::Px(d));
            place(&mut ui, u.end_zone, c.x + vc.x - w * 0.5, c.y + vc.y - d * 0.5);
            turn(&mut ui, u.end_zone, north_angle, 1.0);
        }
        for (i, &e) in u.obj_marks.iter().enumerate() {
            let todo = st.obj_pos.get(i).filter(|(id, _)| !mission.objectives.iter().any(|o| o.0 == *id && o.2));
            show(&mut ui, e, todo.is_some());
            if let Some(&(_, pos)) = todo {
                let (v, _) = clamp_rim(radar_xy(pos - me, yaw), RADAR_PX - 9.0);
                place(&mut ui, e, c.x + v.x - 6.0, c.y + v.y - 6.0);
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn detection_marks(
        mut st: ResMut<HudState>,
        cam: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
        bots: Query<(&GlobalTransform, &Awareness, &Health, Option<&HitboxSet>), With<Bot>>,
        palette: Res<Palette>,
        mut ui: UiQ,
        mut txt: Query<&mut Text>,
        mut col: Query<(&mut TextColor, &mut TextFont)>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        let Some(u) = &st.ui else { return };
        let Ok((camera, cgt)) = cam.single() else { return };
        let mut k = 0;
        for (gt, aw, hp, hb) in &bots {
            if k >= u.marks.len() {
                break;
            }
            if !hp.alive || matches!(aw.state, AlertState::Unaware) {
                continue;
            }
            let head = hb
                .and_then(|h| h.parts.iter().find(|(p, _)| *p == BodyPart::Head).map(|(_, c)| (c.a + c.b) * 0.5))
                .unwrap_or(gt.translation() + Vec3::Y * 1.75);
            let p = head + Vec3::Y * 0.45;
            let rel = p - cgt.translation();
            if rel.dot(cgt.forward().as_vec3()) < 0.3 || rel.length() > 90.0 {
                continue;
            }
            let Ok(sp) = camera.world_to_viewport(cgt, p) else { continue };
            let e = u.marks[k];
            k += 1;
            let bang = matches!(aw.state, AlertState::Alerted | AlertState::Combat);
            set_text(&mut txt, e, if bang { "!" } else { "?" });
            let fs = (28.0 + aw.level.clamp(0.0, 1.0) * 24.0 / 4.0).round() * 4.0;
            let fs = fs.clamp(28.0, 56.0);
            let scr = camera.logical_viewport_size().unwrap_or(Vec2::new(1600.0, 900.0));
            let zone = centre_zone(scr);
            // Inside the reticle zone the mark is ghosted so it never hides the target.
            let ghost = rects_overlap((sp.x - 15.0, sp.y - fs, 30.0, fs), zone);
            if let Ok((mut c, mut f)) = col.get_mut(e) {
                let want = if bang { palette.accents[0] } else { palette.accents[1] };
                let want = if ghost { want.with_alpha(0.35) } else { want };
                if c.0 != want {
                    c.0 = want;
                }
                if f.font_size != fs {
                    f.font_size = fs;
                }
            }
            place(&mut ui, e, sp.x - 30.0, sp.y - fs);
            show(&mut ui, e, true);
        }
        st.marks_shown = k as u32;
        for &e in &u.marks[k..] {
            show(&mut ui, e, false);
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    pub fn objectives(
        mut st: ResMut<HudState>,
        mission: Res<MissionStatus>,
        level: Res<LevelInfo>,
        mut txt: Query<&mut Text>,
        mut buf: Local<String>,
        mut roots: Query<&mut Visibility, With<HudRoot>>,
        virt: Res<Time<Virtual>>,
        tel: Res<Telemetry>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        let Some(u) = &st.ui else { return };
        // Hidden under the briefing/debrief and while CAMPAIGN's pause menu stops Time<Virtual>.
        // ... and during CAMERA's cinematic shots (camera_mode 2 = intro fly-over, 3 = death orbit) until
        // the shared `CameraFx.cinematic` flag lands (requests-CAMERA R1).
        let cine = tel.counters.get("camera_mode").is_some_and(|m| *m == 2.0 || *m == 3.0);
        let want = if mission.briefing_open || mission.finished || virt.is_paused() || cine { Visibility::Hidden } else { Visibility::Inherited };
        for mut v in &mut roots {
            if *v != want {
                *v = want;
            }
        }
        buf.clear();
        if mission.alarm_raised {
            buf.push_str("OBJECTIVES  -  ALARM!");
        } else {
            buf.push_str("OBJECTIVES");
        }
        set_text(&mut txt, u.obj_title, &buf);
        buf.clear();
        if !level.name.is_empty() {
            let _ = writeln!(buf, "{} ({})", level.name, level.era_year);
        }
        for (_, label, done, optional) in &mission.objectives {
            let _ = writeln!(buf, "{} {}{}", if *done { "[X]" } else { "[  ]" }, label, if *optional { "  (optional)" } else { "" });
        }
        let _ = write!(buf, "{} Reach the end zone", if mission.in_end_zone { "[X]" } else { "[  ]" });
        set_text(&mut txt, u.obj_text, &buf);
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    /// ALARM! comic burst: on `GameEvent::AlarmRaised` (hud_events) or the rising edge
    /// of `MissionStatus.alarm_raised`; pops, shakes, holds, shrinks away.
    pub fn alarm_banner(mut st: ResMut<HudState>, mission: Res<MissionStatus>, windows: Query<&Window>, mut ui: UiQ) {
        let t0 = Instant::now();
        let st = &mut *st;
        if mission.alarm_raised && !st.alarm_seen && st.alarm_age.is_none() {
            st.alarm_age = Some(0.0);
            st.alarms += 1;
        }
        st.alarm_seen = mission.alarm_raised;
        let Some(u) = &st.ui else { return };
        let Ok(win) = windows.single() else { return };
        match st.alarm_age {
            None => show(&mut ui, u.alarm, false),
            Some(a) => {
                show(&mut ui, u.alarm, true);
                let shake = if a < 0.5 { (a * 60.0).sin() * 6.0 * (1.0 - a / 0.5) } else { 0.0 };
                // Below the top panel row, above the reticle zone.
                place(&mut ui, u.alarm, win.width() * 0.5 - 190.0 + shake, alarm_top(win.height()));
                let sc = if a < 0.12 {
                    0.4 + (ALARM_POP - 0.4) * a / 0.12
                } else if a < 0.25 {
                    ALARM_POP - (ALARM_POP - 1.0) * (a - 0.12) / 0.13
                } else if a > ALARM_LIFE - 0.3 {
                    ((ALARM_LIFE - a) / 0.3).max(0.05)
                } else {
                    1.0
                };
                turn(&mut ui, u.alarm, -0.05, sc);
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    fn head_of(victim: co_core::EntityId, actors: &Query<(&Actor, Option<&HitboxSet>, &GlobalTransform)>) -> Option<Vec3> {
        actors.iter().find(|(a, _, _)| a.id == victim).map(|(_, hb, gt)| {
            hb.and_then(|h| h.parts.iter().find(|(p, _)| *p == BodyPart::Head).map(|(_, c)| (c.a + c.b) * 0.5))
                .unwrap_or(gt.translation() + Vec3::Y * 1.7)
        })
    }

    /// Camera pose (eye, look-at, fov deg) for panel view `view` on a head hit from
    /// `dir`; the eye never drops below `ground + 0.35` (a falling victim's head
    /// ends near the floor) and looks slightly down at it.
    pub fn panel_view(view: usize, head: Vec3, dir: Vec3, ground: f32) -> (Vec3, Vec3, f32) {
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let (eye, look, fov) = match view {
            0 => (head - d * 1.05 + Vec3::Y * 0.08, head, 34.0),
            1 => (head + side * 1.1 + Vec3::Y * 0.15, head, 36.0),
            _ => (head - d * 2.2 + side * 1.0 + Vec3::Y * 0.9, head - Vec3::Y * 0.35, 44.0),
        };
        let floor = ground + 0.35;
        (Vec3::new(eye.x, eye.y.max(floor).max(look.y + 0.05), eye.z), Vec3::new(look.x, look.y.max(ground + 0.1), look.z), fov)
    }

    /// `panel_view` + camera collision: if a solid sits between the head and the
    /// eye (fence, wall), pull the eye in front of it (min 0.45 m from the target).
    pub fn panel_view_clear(view: usize, head: Vec3, dir: Vec3, solids: &WorldSolids) -> (Vec3, Vec3, f32) {
        let ground = solids.ground_height(head.x, head.z, head.y + 0.3);
        let (eye, look, fov) = panel_view(view, head, dir, ground);
        let dist = eye.distance(look);
        let ray = co_core::Ray::new(look, eye - look);
        match solids.raycast(&ray, dist) {
            Some((_, h)) if h.t_enter < dist => (look + ray.dir * (h.t_enter - 0.12).max(0.45), look, fov),
            _ => (eye, look, fov),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn panels(
        mut commands: Commands,
        time: Res<Time>,
        mut st: ResMut<HudState>,
        palette: Res<Palette>,
        actors: Query<(&Actor, Option<&HitboxSet>, &GlobalTransform)>,
        mut cams: Query<(&mut Transform, &mut PanelCam)>,
        mut pui: Query<(Entity, &mut PanelUi, &mut Node, &mut Transform), Without<PanelCam>>,
        mut warm: Query<(Entity, &mut PanelWarm)>,
        solids: Res<WorldSolids>,
        windows: Query<&Window>,
    ) {
        for (e, mut w) in &mut warm {
            w.0 = w.0.saturating_sub(1);
            if w.0 == 0 {
                commands.entity(e).despawn();
            }
        }
        let t0 = Instant::now();
        let dt = time.delta_secs().min(0.05);
        let st = &mut *st;
        let Some((_, bang)) = st.fonts.clone() else { return };
        let scr = windows.single().map(|w| Vec2::new(w.width(), w.height())).unwrap_or(Vec2::new(1600.0, 900.0));
        // Launch due requests.
        let mut i = 0;
        while i < st.panel_queue.len() {
            st.panel_queue[i].delay -= dt;
            if st.panel_queue[i].delay > 0.0 {
                i += 1;
                continue;
            }
            let req = st.panel_queue.remove(i);
            let Some(slot) = st.panel_busy.iter().position(|b| !*b) else { continue };
            let head = head_of(req.victim, &actors).unwrap_or(req.pos);
            let view = req.word.min(2);
            let (eye, look, fov) = panel_view_clear(view, head, req.dir, &solids);
            let img = st.panel_images[slot].clone();
            let cam = commands
                .spawn((
                    Name::new("PanelCam"),
                    Camera3d::default(),
                    Camera { target: RenderTarget::Image(img.clone().into()), order: -10 - slot as isize, clear_color: ClearColorConfig::Custom(palette.paper), ..default() },
                    Projection::Perspective(PerspectiveProjection { fov: fov.to_radians(), near: 0.05, far: 120.0, ..default() }),
                    Transform::from_translation(eye).looking_at(look, Vec3::Y),
                    PanelCam { slot, victim: req.victim, view, dir: req.dir, head },
                ))
                .id();
            let tilt = [-0.035, 0.028, -0.02][slot];
            let (pl, pt, pw, ph) = panel_rect(slot, scr);
            let root = commands
                .spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(pl),
                        top: Val::Px(pt),
                        width: Val::Px(pw),
                        height: Val::Px(ph),
                        border: UiRect::all(Val::Px(5.0)),
                        ..default()
                    },
                    BorderColor(palette.ink),
                    BackgroundColor(palette.paper),
                    Outline::new(Val::Px(4.0), Val::ZERO, palette.paper),
                    Transform::from_rotation(Quat::from_rotation_z(tilt)).with_scale(Vec3::splat(0.6)),
                    GlobalZIndex(20),
                    PanelUi { slot, age: 0.0, cam },
                ))
                .id();
            commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, ImageNode::new(img), ChildOf(root)));
            let (l, b, rot) = [(8.0, 2.0, -0.12), (128.0, 88.0, 0.10), (10.0, 96.0, -0.06)][view];
            commands.spawn((
                Node { position_type: PositionType::Absolute, left: Val::Px(l), top: Val::Px(b), ..default() },
                Text::new(PANEL_WORDS[req.word % PANEL_WORDS.len()]),
                TextFont { font: bang.clone(), font_size: 46.0, ..default() },
                TextColor(palette.accents[1]),
                TextShadow { offset: Vec2::splat(4.0), color: palette.ink },
                Transform::from_rotation(Quat::from_rotation_z(rot)),
                ChildOf(root),
            ));
            st.panel_busy[slot] = true;
            st.panels_spawned += 1;
        }
        // Cameras track the victim's head (it falls with the ragdoll).
        for (mut tf, mut pc) in &mut cams {
            if let Some(h) = head_of(pc.victim, &actors) {
                pc.head = h;
            }
            let (eye, look, _) = panel_view_clear(pc.view, pc.head, pc.dir, &solids);
            *tf = Transform::from_translation(eye).looking_at(look, Vec3::Y);
        }
        // Age, pop in, slide out, clean up.
        for (e, mut p, mut node, mut tf) in &mut pui {
            p.age += dt;
            let a = p.age;
            let sc = if a < 0.12 { 0.6 + 0.45 * a / 0.12 } else if a < 0.2 { 1.05 - 0.05 * (a - 0.12) / 0.08 } else if a > PANEL_LIFE - 0.25 { 1.0 - 0.3 * (a - (PANEL_LIFE - 0.25)) / 0.25 } else { 1.0 };
            tf.scale = Vec3::splat(sc.max(0.1));
            if a > PANEL_LIFE - 0.25 {
                // Slide out toward the nearest edge: right column -> right, top row -> up.
                let (pl, pt, _, _) = panel_rect(p.slot, scr);
                let k = (a - (PANEL_LIFE - 0.25)) * 1100.0;
                if p.slot == 0 {
                    node.left = Val::Px(pl + k);
                } else {
                    node.top = Val::Px(pt - k);
                }
            }
            if a >= PANEL_LIFE {
                commands.entity(e).despawn();
                commands.entity(p.cam).despawn();
                if let Some(b) = st.panel_busy.get_mut(p.slot) {
                    *b = false;
                }
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hud_telemetry(
        st: Res<HudState>,
        time: Res<Time>,
        level: Res<LevelInfo>,
        player: Query<(&Kinematics, &AimState, &Stress), With<Player>>,
        cams: Query<(), With<PanelCam>>,
        mut tel: ResMut<Telemetry>,
        mut txt: Query<&mut Text>,
        mut buf: Local<String>,
    ) {
        let t0 = Instant::now();
        if let (true, Some(u), Ok((k, aim, sx))) = (st.debug, &st.ui, player.single()) {
            buf.clear();
            let fps = 1.0 / time.delta_secs().max(1e-4);
            let _ = write!(
                buf,
                "{} {}  |  {:?} {:?}  |  spread {:.2}°  stab {:.2}  supp {:.2}  fatigue {:.2}  |  {:.0} fps",
                level.name, level.era_year, k.stance, k.gait, aim.spread_deg, st.stability, sx.suppression, sx.fatigue, fps
            );
            set_text(&mut txt, u.status, &buf);
        }
        let alive = st.panel_busy.iter().filter(|b| **b).count();
        tel.set("hud_cpu_ms", (st.cpu_ms + t0.elapsed().as_secs_f32() * 1000.0) as f64);
        tel.set("hud_stability", st.stability as f64);
        tel.set("hud_panels_alive", alive as f64);
        tel.set("hud_panel_cams", cams.iter().count() as f64);
        tel.set("hud_panels_spawned", st.panels_spawned as f64);
        tel.set("hud_radar_bots", st.radar_bots as f64);
        tel.set("hud_marks", st.marks_shown as f64);
        tel.set("hud_hits", st.hits as f64);
        tel.set("hud_noise_rings", st.noise.len() as f64);
        tel.set("hud_step_rings", st.step_rings as f64);
        tel.set("hud_reticle_r", st.reticle_r as f64);
        tel.set("hud_switch_source", st.sw_source as f64);
        tel.set("hud_alarms", st.alarms as f64);
        tel.set("hud_alarm_shown", st.alarm_age.is_some() as u8 as f64);
        tel.set("hud_alarm_age", st.alarm_age.unwrap_or(-1.0) as f64);
        tel.set("hud_debug_line", st.debug as u8 as f64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stability_orders_inputs() {
        let calm = stability(0.8, 1.0, 0.1);
        let shaky = stability(4.5, 0.4, 1.5);
        assert!(calm > 0.85, "{calm}");
        assert!(shaky < 0.33, "{shaky}");
        assert!(stability(2.0, 1.0, 0.0) > stability(3.0, 1.0, 0.0));
    }

    #[test]
    fn reticle_widens_with_spread() {
        let fov = 68f32.to_radians();
        let a = reticle_radius(1.0, fov, 900.0, 0.0);
        let b = reticle_radius(3.0, fov, 900.0, 0.0);
        // tan(1 deg) * 450 / tan(34 deg) = 11.64 px + 6 gap.
        assert!((a - 17.64).abs() < 0.1, "{a}");
        assert!(b > a * 1.9 && reticle_radius(1.0, fov, 900.0, 10.0) == a + 10.0);
    }

    #[test]
    fn switch_phases_follow_name_swap() {
        assert_eq!(switch_phase("9mm SMG", "9mm SMG", 0.0, 1.5).0, SwitchPhase::Ready);
        let (ph, p) = switch_phase("9mm SMG", "9mm SMG", 1.2, 1.5);
        assert_eq!(ph, SwitchPhase::Holster);
        assert!((p - 0.2).abs() < 1e-5);
        assert_eq!(switch_phase("9mm SMG", "7.62 battle rifle", 0.5, 1.5).0, SwitchPhase::Draw);
    }

    #[test]
    fn vignette_grows_as_health_drops() {
        assert_eq!(vignette_alpha(1.0, 0.0), 0.0);
        assert!(vignette_alpha(0.85, 0.0) < 0.01);
        assert!(vignette_alpha(0.3, 0.0) > vignette_alpha(0.6, 0.0));
        assert!(vignette_alpha(0.0, 1.0) <= 0.95);
    }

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
    fn panel_cameras_stay_above_ground() {
        // Victim's head on the floor (y = 0.15): every view's eye is >= 0.35 m up.
        for v in 0..3 {
            let (eye, look, fov) = sys::panel_view(v, Vec3::new(0.0, 0.15, -12.0), Vec3::NEG_Z, 0.0);
            assert!(eye.y >= 0.35 - 1e-5 && eye.y > look.y, "view {v}: {eye} {look}");
            assert!(eye.distance(look) > 0.8 && fov <= 44.0);
        }
    }

    #[test]
    fn panel_camera_pulls_in_front_of_a_fence() {
        // Plywood fence 1 m in front of the victim, between it and the shooter.
        let fence = Solid { aabb: co_core::Aabb::from_center_half(Vec3::new(0.0, 1.0, -11.0), Vec3::new(3.0, 1.0, 0.02)), material: co_core::MaterialId::Plywood, chunk: 0, alive: true, entity: None };
        let solids = WorldSolids { solids: vec![fence] };
        let head = Vec3::new(0.0, 1.7, -12.0);
        let (eye, look, _) = sys::panel_view_clear(0, head, Vec3::NEG_Z, &solids);
        assert!(eye.z < -11.02 && eye.distance(look) >= 0.45 - 1e-4, "{eye}");
    }

    #[test]
    fn panels_cap_at_three() {
        assert_eq!(panels_to_queue(0, 0), 3);
        assert_eq!(panels_to_queue(2, 0), 1);
        assert_eq!(panels_to_queue(1, 2), 0);
        assert!(PANEL_W <= 384 && PANEL_H <= 256);
        assert_eq!(part_caption(BodyPart::Head), "HEAD");
    }

    #[test]
    fn reticle_has_a_minimum_and_grows_with_spread() {
        let fov = 68f32.to_radians();
        // ADS rifle (0.3 deg): the cone is ~3.5 px, the reticle keeps its 14 px floor.
        let (r, len, th) = reticle_geom(0.3, fov, 900.0, 0.0, 1.0);
        assert_eq!(r, RETICLE_MIN_R);
        assert!(len >= RETICLE_MIN_LEN && th >= 4.0);
        let (r2, len2, _) = reticle_geom(4.0, fov, 900.0, 0.0, 0.3);
        assert!(r2 > 3.0 * r && len2 > len, "{r2} {len2}");
        // Kick pushes the ticks out from the floor too.
        assert_eq!(reticle_geom(0.3, fov, 900.0, 9.0, 1.0).0, RETICLE_MIN_R + 9.0);
    }

    #[test]
    fn switch_bar_reads_combat_phase_fields() {
        // 0.6 s holster + 0.9 s draw = 1.5 s.
        assert_eq!(switch_view(0, 0.0, 0.0, 1.5), Some((SwitchPhase::Ready, 1.0, None)));
        assert_eq!(switch_view(0, 0.0, 0.7, 1.5), None, "unfilled -> name fallback");
        let (ph, p, split) = switch_view(1, 0.5, 1.2, 1.5).unwrap();
        assert_eq!(ph, SwitchPhase::Holster);
        assert!((p - 0.2).abs() < 1e-5 && (split.unwrap() - 0.4).abs() < 1e-4, "{p} {split:?}");
        let (ph, p, split) = switch_view(2, 1.0 / 3.0, 0.6, 1.5).unwrap();
        assert_eq!(ph, SwitchPhase::Draw);
        assert!((p - 0.6).abs() < 1e-5 && (split.unwrap() - 0.4).abs() < 1e-3, "{p} {split:?}");
        // No WeaponSwitched seen: halves.
        assert_eq!(switch_view(2, 0.5, 0.3, 0.0).unwrap().1, 0.75);
    }

    #[test]
    fn panels_sit_on_the_top_right_edges_away_from_the_reticle() {
        for scr in [Vec2::new(1280.0, 720.0), Vec2::new(1600.0, 900.0), Vec2::new(1920.0, 1080.0)] {
            let zone = centre_zone(scr);
            let radar = (scr.x - EDGE - 2.0 * RADAR_PX - 10.0, EDGE, 2.0 * RADAR_PX + 10.0, 2.0 * RADAR_PX + 10.0);
            let objectives = (EDGE, EDGE, 380.0, 200.0);
            let weapon_card = (scr.x - 22.0 - 320.0, scr.y - 22.0 - 160.0, 320.0, 160.0);
            let rects: Vec<_> = (0..MAX_PANELS).map(|k| panel_rect(k, scr)).collect();
            for (i, r) in rects.iter().enumerate() {
                // 5 % pop-in overshoot still clear of the reticle zone.
                let grown = (r.0 - r.2 * 0.03, r.1 - r.3 * 0.03, r.2 * 1.06, r.3 * 1.06);
                assert!(!rects_overlap(grown, zone), "{scr} panel {i} in the centre");
                assert!(!rects_overlap(*r, radar) && !rects_overlap(*r, objectives) && !rects_overlap(*r, weapon_card), "{scr} panel {i}");
                assert!(r.0 >= 0.0 && r.1 >= 0.0 && r.0 + r.2 <= scr.x && r.1 + r.3 <= scr.y);
                for (j, o) in rects.iter().enumerate() {
                    assert!(i == j || !rects_overlap(*r, *o));
                }
            }
            // The ALARM! banner (scaled about its centre) stays above the reticle zone.
            let top = alarm_top(scr.y);
            assert!(top + ALARM_H * 0.5 * (1.0 + ALARM_POP) < zone.1, "{scr} {top}");
            assert!(top >= EDGE);
        }
    }

    #[test]
    fn footstep_rings_skip_own_sneaking() {
        assert!(step_ring(0.15, false, false));
        assert!(!step_ring(0.04, false, false));
        assert!(!step_ring(0.3, true, true));
        assert!(step_ring(0.3, true, false));
    }

    #[test]
    fn textures_have_expected_coverage() {
        let s = splatter_rgba(160, 90, 3);
        let alpha = |x: u32, y: u32| s[((y * 160 + x) * 4 + 3) as usize];
        assert_eq!(alpha(80, 45), 0, "centre stays clear");
        assert_eq!(alpha(0, 0), 255, "corner is inked");
        let st = star_rgba(64);
        assert_eq!(&st[((32 * 64 + 32) * 4) as usize..((32 * 64 + 32) * 4 + 4) as usize], &[255, 226, 60, 255]);
        assert_eq!(st[3], 0);
        let a = arrow_rgba(32);
        assert_eq!(a[((4 * 32 + 16) * 4 + 3) as usize], 255, "tip row inked");
        let c = cone_rgba(64, 30.0);
        assert!(c[((10 * 64 + 32) * 4 + 3) as usize] > 0, "ahead is lit");
        assert_eq!(c[((54 * 64 + 32) * 4 + 3) as usize], 0, "behind is clear");
    }
}
