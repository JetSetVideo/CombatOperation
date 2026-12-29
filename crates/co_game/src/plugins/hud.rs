//! FXHUD lane (Letterer + panels). Comic HUD lettered in ONE hand-lettered family,
//! Shantell Sans Informal (OFL, Google Fonts; Bold for text, ExtraBold for headers):
//!   * reticle: ticks spaced by `AimState.spread_deg`, offset by sway, colour +
//!     shape by stability (spread x balance x sway), recoil kick, comic hit tick + a
//!     short lettered word (HEADSHOT! / HIT! / WINGED! / DOWN!);
//!   * weapon card: name, ammo, slot pips, switch bar (HOLSTERING / DRAWING) from
//!     `LoadoutView`;
//!   * health: ink-splatter vignette by hp + bar with the regen ceiling tick (no numbers but hp);
//!   * stealth meter (`StealthSignature` visibility + noise, max bot awareness);
//!   * radar as printed matter (halftone paper disc, brushed ink ring, lettered N, inked
//!     head blips coloured by `Awareness.state`, cones, noise rings, objectives, end zone);
//!   * '?' / '!' detection marks over bots' heads (hidden behind / inside smoke);
//!   * objective box as a BD récitatif (yellow caption, ink border, ticks);
//!   * ALARM as a red caption banner (not an SFX burst);
//!   * XIII strip: ONLY on a confirmed Head `BodyHit` by the player, 3 inked panels
//!     (head close-up -> impact + SFX -> fall) rendered by temporary cameras with the ink
//!     pass into pooled 384x256 images, laid in one tight strip with even gutters;
//!   * sprint speed lines (CAMERA2's `camera_sprint`), HUD hidden on `CameraFx.cinematic`;
//!   * `ui_dev_strings`: audit of every visible `Text` against the F7 developer-string rule.
//! Textures are generated in code once at Startup (no per-frame assets).
use crate::state::*;
use super::render::InkPostSettings;
use bevy::core_pipeline::prepass::{DepthPrepass, NormalPrepass};
use bevy::prelude::*;
use bevy::render::camera::{Exposure, RenderTarget};
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use co_core::{BodyPart, GameEvent};
use std::time::Instant;

/// Gate 7.1: one file per lane. `hud.rs` keeps the reticle, the strip, the damage marks, the captions and the order of all systems.
pub mod cards;
pub mod disc;
#[cfg(test)]
mod golden;
pub mod know;
pub mod sheet;
pub mod w5;

use cards::{health_stealth, weapon_card, CardsUi};
use disc::{radar, radar_shrink, radar_xy, step_ring, DiscUi, N_RINGS, RADAR_PX};
use know::{detection_marks, smoked, KnowUi};
pub use know::{seg_hits_sphere, smoke_sphere};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HudState>()
            .init_resource::<w5::HudW5>()
            .add_systems(Startup, (spawn_hud, w5::spawn_w5))
            .add_systems(Update, w5::hud_w5.after(sys::objectives).in_set(CoSet::Hud))
            .add_systems(PostStartup, warm_panel_camera)
            .add_systems(
                Update,
                (hud_events, reticle, weapon_card, health_stealth, damage_fx, radar, detection_marks, objectives, alarm_banner, speed_lines, panels, ui_audit, hud_telemetry)
                    .chain()
                    .in_set(CoSet::Hud),
            );
        disc::build(app);
        know::build(app);
        cards::build(app);
        sheet::build(app);
    }
}

pub const MAX_PANELS: usize = 4;
/// Warm-up render-target sizes (G3 tall face / wide impact / fall / eye letterbox). H3: the real
/// targets are re-made at each cell's PHYSICAL size when a strip opens (no soft panels).
pub const PANEL_SIZES: [(u32, u32); MAX_PANELS] = [(240, 352), (480, 256), (336, 256), (480, 200)];
/// Largest panel render target side (px).
pub const PANEL_MAX_PX: u32 = 1024;
/// Strip timing in REAL seconds (kill-cam slow motion must not stretch or cut it):
/// slide-in, hold after the last cell (or the last re-arming headshot), slide-out.
pub const STRIP_IN_S: f32 = 0.22;
pub const STRIP_HOLD_S: f32 = 1.9;
pub const STRIP_OUT_S: f32 = 0.3;
/// A headshot counts as served when the strip is on screen within this many seconds.
pub const STRIP_SERVE_S: f32 = 0.5;
pub const PANEL_GAP_S: f32 = 0.2;
/// The one lettering family (Shantell Sans Informal, OFL): text weight / header weight.
pub const FONT_TEXT: &str = "fonts/ShantellSans-InformalBold.ttf";
pub const FONT_HEAD: &str = "fonts/ShantellSans-InformalExtraBold.ttf";
/// BD caption (récitatif) yellow.
pub const CAPTION_YELLOW: Color = Color::srgb(0.98, 0.89, 0.45);
/// ALARM caption red (fixed, not the level palette: it must read as an alarm everywhere).
pub const ALARM_RED: Color = Color::srgb(0.80, 0.10, 0.08);
/// Number of sprint speed lines.
pub const N_SPEED: usize = 18;
/// Reticle: minimum tick radius / tick length (logical px) so it reads at any spread.
pub const RETICLE_MIN_R: f32 = 14.0;
pub const RETICLE_MIN_LEN: f32 = 14.0;
/// Edge margin and gap between HUD blocks (logical px).
pub const EDGE: f32 = 20.0;
pub const GAP: f32 = 16.0;
/// Central keep-out zone half extents (fraction of the screen): the reticle area.
pub const CENTRE_FRAC: f32 = 0.10;
/// ALARM caption banner life (s), size (px).
pub const ALARM_LIFE: f32 = 3.2;
pub const ALARM_H: f32 = 84.0;
pub const ALARM_W: f32 = 440.0;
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

/// Reticle geometry (radius, tick length, tick thickness) in logical px: radius from
/// the spread cone with a floor, ticks longer/thicker as stability `s` drops and as
/// the spread grows, never shorter than `RETICLE_MIN_LEN`.
pub fn reticle_geom(spread_deg: f32, fov_rad: f32, view_h: f32, kick_px: f32, s: f32) -> (f32, f32, f32) {
    let r = reticle_draw_r(reticle_radius(spread_deg, fov_rad, view_h, kick_px), view_h).max(RETICLE_MIN_R + kick_px);
    let s = s.clamp(0.0, 1.0);
    let len = (RETICLE_MIN_LEN + (1.0 - s) * 8.0 + ((r - RETICLE_MIN_R) * 0.12).clamp(0.0, 6.0)).max(RETICLE_MIN_LEN);
    let th = 4.0 + (1.0 - s) * 1.5;
    (r, len, th)
}

/// H2: the drawn reticle radius keeps the true cone size up to this radius (logical px)...
pub const RETICLE_KNEE: f32 = 48.0;
/// ...then grows at this rate (a 10-20 deg hip cone would put the ticks 170-350 px out, i.e. one stray
/// dash on screen and the others off it: V3 M0_J2/J3, M1_J4)...
pub const RETICLE_COMPRESS: f32 = 0.4;
/// ...and never beyond this fraction of the view height (the ring stays a reticle, on screen).
pub const RETICLE_MAX_FRAC: f32 = 0.2;

/// H2: drawn reticle radius (logical px) from the true spread-cone radius: monotonic, true size
/// for tight cones, compressed for wide hip / sprint cones, capped on screen.
pub fn reticle_draw_r(r_true: f32, view_h: f32) -> f32 {
    let r = if r_true <= RETICLE_KNEE { r_true } else { RETICLE_KNEE + (r_true - RETICLE_KNEE) * RETICLE_COMPRESS };
    r.min(view_h * RETICLE_MAX_FRAC)
}

/// H2 reticle mode: 0 = hip (ring + ticks + dot), 1 = ADS (heavy ring + ticks + dot),
/// 2 = sprinting (greyed thin ring at the spread radius, no ticks: never nothing).
pub fn reticle_mode(ads: f32, sprinting: bool) -> u8 {
    if ads > 0.5 {
        1
    } else if sprinting {
        2
    } else {
        0
    }
}

/// ALARM caption rect (left, top, w, h): a red récitatif at the bottom centre, between
/// the health card and the weapon card (clear of the XIII strip on top and of the reticle
/// zone wherever CAMERA2 puts the reticle row `ry`).
pub fn alarm_rect(scr: Vec2, ry: f32) -> (f32, f32, f32, f32) {
    let free = scr.x - 2.0 * 22.0 - 300.0 - 320.0 - 2.0 * GAP;
    let w = free.clamp(260.0, ALARM_W);
    let zone = centre_zone_at(scr, ry);
    let top = (scr.y - 22.0 - ALARM_H).max(zone.1 + zone.3 + 8.0);
    (scr.x * 0.5 - w * 0.5, top, w, ALARM_H)
}

/// ALARM banner scale over its life `a` (s): pop in with a small overshoot, hold, shrink out.
pub fn alarm_scale(a: f32) -> f32 {
    if a < 0.12 {
        0.6 + 0.46 * (a / 0.12)
    } else if a < 0.22 {
        1.06 - 0.06 * ((a - 0.12) / 0.1)
    } else if a > ALARM_LIFE - 0.25 {
        (1.0 - (a - (ALARM_LIFE - 0.25)) / 0.25).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// Pixels of the banner (rect scaled `sc` about its centre, rotated `rot`, plus a hard shadow
/// offset `shadow` down-right) that fall outside the screen (0 = fully on screen).
pub fn alarm_offscreen(r: (f32, f32, f32, f32), sc: f32, rot: f32, shadow: f32, scr: Vec2) -> f32 {
    let c = Vec2::new(r.0 + r.2 * 0.5, r.1 + r.3 * 0.5);
    let (hw, hh) = (r.2 * 0.5 * sc, r.3 * 0.5 * sc);
    let (sn, cs) = rot.sin_cos();
    let ex = hw * cs.abs() + hh * sn.abs();
    let ey = hw * sn.abs() + hh * cs.abs();
    let (x0, y0, x1, y1) = (c.x - ex, c.y - ey, c.x + ex + shadow, c.y + ey + shadow);
    (-x0).max(-y0).max(x1 - scr.x).max(y1 - scr.y).max(0.0)
}

/// Rect overlap (left, top, w, h).
pub fn rects_overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// The reticle keep-out zone as a rect.
#[cfg_attr(not(test), allow(dead_code))]
pub fn centre_zone(scr: Vec2) -> (f32, f32, f32, f32) {
    centre_zone_at(scr, 0.5)
}

/// The reticle keep-out zone around a reticle at `ry` (fraction from the top; CAMERA2's
/// `camera_reticle_y`, 0.5 = screen centre).
pub fn centre_zone_at(scr: Vec2, ry: f32) -> (f32, f32, f32, f32) {
    let z = scr * CENTRE_FRAC;
    (scr.x * 0.5 - z.x, scr.y * ry.clamp(0.2, 0.8) - z.y, 2.0 * z.x, 2.0 * z.y)
}

/// CAMERA2's reticle row (fraction from the top), 0.5 when not published.
pub fn reticle_y(tel: &Telemetry) -> f32 {
    tel.counters.get("camera_reticle_y").copied().unwrap_or(0.5).clamp(0.2, 0.8) as f32
}

/// UI rotation (radians about Z, y-down space) that turns an up-pointing sprite
/// toward screen vector `v`.
pub fn ui_angle(v: Vec2) -> f32 {
    v.x.atan2(-v.y)
}

/// "UpperLegFrontL" -> "UPPER LEG FRONT L" (the enum spelled out: used only by the
/// developer-string audit, never rendered).
pub fn part_enum_caption(p: BodyPart) -> String {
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

/// XIII strip gate: panels ONLY on a confirmed `Head` BodyHit by the player, when the
/// player allows comic panels and no strip is already running. Returns the panels to queue.
pub fn headshot_panels(part: BodyPart, by_player: bool, panels_on: bool, strip_busy: bool) -> usize {
    if part == BodyPart::Head && by_player && panels_on && !strip_busy { MAX_PANELS } else { 0 }
}

/// The comic word under the hit tick: short, lettered, never a body-part name.
pub fn hit_word(part: BodyPart, killed: bool) -> &'static str {
    use BodyPart::*;
    match part {
        Head => "HEADSHOT!",
        _ if killed => "DOWN!",
        Neck | Chest | Heart | Abdomen | UpperBack | MiddleBack | LowerBack | Hips | Groin | Buttocks => "HIT!",
        _ => "WINGED!",
    }
}

/// Récitatif title: `PLACE — YEAR` (one line).
pub fn recit_title(name: &str, year: u32) -> String {
    if name.is_empty() { "MISSION".to_string() } else { format!("{} \u{2014} {}", name.to_uppercase(), year) }
}

/// Max characters of a récitatif body line (16 px Shantell in a 350 px column).
pub const RECIT_CHARS: usize = 34;

/// Shorten `s` to at most `n` characters on a word boundary, with an ellipsis.
pub fn ellipsize(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let cut: String = s.chars().take(n.saturating_sub(1)).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > n / 2 => cut[..i].to_string(),
        _ => cut,
    };
    format!("{}\u{2026}", cut.trim_end_matches([' ', ',', '-']))
}

/// The récitatif body (G6: with the title, never more than 3 lines): the current objective
/// (first required one not done, else the extraction) and a progress line with the bonus count.
/// `objs` = (label, done, optional).
pub fn recit_lines(objs: &[(String, bool, bool)], in_end_zone: bool) -> Vec<String> {
    let req: Vec<_> = objs.iter().filter(|o| !o.2).collect();
    let done = req.iter().filter(|o| o.1).count();
    let bonus_left = objs.iter().filter(|o| o.2 && !o.1).count();
    let bonus_done = objs.iter().filter(|o| o.2 && o.1).count();
    let cur = match req.iter().find(|o| !o.1) {
        Some(o) => format!("\u{25a1} {}", ellipsize(&o.0.to_uppercase(), RECIT_CHARS)),
        None => format!("{} REACH THE EXTRACTION POINT", if in_end_zone { "\u{2714}" } else { "\u{25a1}" }),
    };
    let mut prog = format!("\u{2714} {done}/{} DONE", req.len());
    if bonus_left + bonus_done > 0 {
        prog.push_str(&format!("   +{} BONUS", bonus_left + bonus_done));
        if bonus_done > 0 {
            prog.push_str(&format!(" ({bonus_done} \u{2714})"));
        }
    }
    vec![cur, prog]
}

/// Strip gutter / outer frame (px): one shared ink frame, even cream gutters.
pub const STRIP_GUTTER: f32 = 14.0;
pub const STRIP_FRAME: f32 = 5.0;
/// Objective récitatif width (px).
pub const OBJ_W: f32 = 380.0;

/// Width of a strip holding `n` cells of width `w` (frame + gutters).
#[cfg_attr(not(test), allow(dead_code))]
pub fn strip_width(n: usize, w: f32) -> f32 {
    2.0 * STRIP_FRAME + STRIP_GUTTER + n as f32 * (w + STRIP_GUTTER)
}

pub fn strip_height(h: f32) -> f32 {
    2.0 * STRIP_FRAME + 2.0 * STRIP_GUTTER + h
}

/// Aspect (w / h) of the warm-up render target `k`.
#[cfg_attr(not(test), allow(dead_code))]
pub fn panel_aspect(k: usize) -> f32 {
    let (w, h) = PANEL_SIZES[k.min(MAX_PANELS - 1)];
    w as f32 / h as f32
}

// ---------------------------------------------------------------- H3 strip variety

/// Strip panel views: the victim's FACE close-up, the impact from the side, the fall, the XIII
/// eye letterbox (extreme close-up of the eyes).
pub const VIEW_FACE: usize = 0;
pub const VIEW_IMPACT: usize = 1;
pub const VIEW_FALL: usize = 2;
pub const VIEW_EYES: usize = 3;

/// Strip SFX (index = `hud_strip_word`): the shot word per weapon class, then the fall words.
pub const STRIP_WORDS: [&str; 15] =
    ["PAN!", "BANG!", "BLAM!", "TAC-TAC!", "TAC-TAC-TAC!", "KRAK!", "KRAK-KRAK!", "KA-BLAM!", "KA-BOOM!", "THWIP!", "PFFT...", "THUD", "FLUMP", "WHUMP", "KRUMP"];
pub const FALL_WORD0: usize = 11;

/// Weapon class of the shooter for the strip (0 pistol, 1 revolver, 2 SMG, 3 rifle, 4 sniper,
/// 5 shotgun, 6 crossbow, 7 suppressed) from the weapon's display name, its caliber as fallback.
pub fn strip_class(name: &str, cal: Option<co_core::Caliber>, suppressed: bool) -> u32 {
    use co_core::Caliber::*;
    let n = name.to_lowercase();
    if suppressed || n.contains("silenc") || n.contains("suppress") {
        7
    } else if n.contains("revolver") {
        1
    } else if n.contains("crossbow") || n.contains("xbow") {
        6
    } else if n.contains("shotgun") {
        5
    } else if n.contains("sniper") || n.contains("anti-materiel") || n.contains("long-range") {
        4
    } else if n.contains("smg") || n.contains("submachine") {
        2
    } else if n.contains("rifle") || n.contains("carbine") {
        3
    } else if n.contains("pistol") {
        0
    } else {
        match cal {
            Some(Magnum357) => 1,
            Some(Nato556 | Soviet762x39 | Nato762) => 3,
            Some(Lapua338 | Bmg50) => 4,
            Some(Gauge12) => 5,
            Some(Bolt) => 6,
            _ => 0,
        }
    }
}

/// The strip's shot word (index into `STRIP_WORDS`) for a class; `burst` = the player fired
/// again < 0.35 s before the headshot.
pub fn strip_shot_word(class: u32, burst: bool, seed: u32) -> usize {
    match (class, burst) {
        (0, false) => (seed % 2) as usize,
        (0, true) => 1,
        (1, _) => 2,
        (2, false) => 3,
        (2, true) => 4,
        (3, false) => 5,
        (3, true) => 6,
        (4, _) => 7,
        (5, _) => 8,
        (6, _) => 9,
        _ => 10,
    }
}

pub fn strip_fall_word(seed: u32) -> usize {
    FALL_WORD0 + ((seed >> 3) % 4) as usize
}

/// One strip "page": panel views, cell aspects (w/h; cell 0 relative to its own height), how
/// much taller the face panel is than the row, the whole strip's tilt and each cell's tilt (rad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripPlan {
    pub id: u32,
    pub n: usize,
    pub views: [usize; MAX_PANELS],
    pub aspect: [f32; MAX_PANELS],
    pub tall: f32,
    pub tilt: f32,
    pub cell_tilt: [f32; MAX_PANELS],
}

pub const N_PLANS: u32 = 5;

/// H3: strip plan `id` (0..N_PLANS) with a seeded tilt: 2, 3 or 4 panels, panel 1 is always the
/// victim's face, widths differ inside every plan, |tilt| 1..4 deg with a seeded sign.
pub fn strip_plan(id: u32, seed: u32) -> StripPlan {
    let (n, views, aspect, tall, cell_tilt) = match id % N_PLANS {
        // Classic: tall portrait face, wide impact, the fall.
        0 => (3, [VIEW_FACE, VIEW_IMPACT, VIEW_FALL, 0], [0.68, 1.875, 1.31, 1.0], 1.45, [0.012, -0.052, 0.016, 0.0]),
        // Two beats: face, then one very wide fall panel.
        1 => (2, [VIEW_FACE, VIEW_FALL, 0, 0], [0.8, 2.5, 1.0, 1.0], 1.3, [-0.02, 0.035, 0.0, 0.0]),
        // Four beats: face, the XIII eye letterbox, impact, fall.
        2 => (4, [VIEW_FACE, VIEW_EYES, VIEW_IMPACT, VIEW_FALL], [0.72, 2.3, 1.1, 1.45], 1.0, [0.01, -0.015, 0.04, -0.02]),
        // Stair-step: square-ish face, narrow impact, wide fall.
        3 => (3, [VIEW_FACE, VIEW_IMPACT, VIEW_FALL, 0], [0.95, 1.2, 2.2, 1.0], 1.2, [-0.015, 0.03, -0.03, 0.0]),
        // Tall narrow face, the eye letterbox, the fall.
        _ => (3, [VIEW_FACE, VIEW_EYES, VIEW_FALL, 0], [0.62, 2.6, 1.05, 1.0], 1.6, [0.01, -0.02, 0.05, 0.0]),
    };
    let u = ((seed >> 8) & 1023) as f32 / 1023.0;
    let sign = if seed & 1 == 0 { 1.0 } else { -1.0 };
    StripPlan { id: id % N_PLANS, n, views, aspect, tall, tilt: sign * (1.0 + 3.0 * u).to_radians(), cell_tilt }
}

/// Next plan id after `prev`: never the same page twice in a row.
pub fn next_plan_id(prev: u32, seed: u32) -> u32 {
    (prev + 1 + seed % (N_PLANS - 1)) % N_PLANS
}

/// Cheap integer hash for seeding strip variety.
pub fn mix32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// XIII strip layout: top-left over the récitatif (which steps aside meanwhile), one shared ink
/// frame, even gutters, 2-4 cells of different widths; the face panel may be taller than the row
/// (an L-shaped frame "tail" under it). The whole strip is tilted by `tilt` about its frame centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripLayout {
    pub left: f32,
    pub top: f32,
    /// Row height (px); panel 1 is `tall` x taller.
    pub h: f32,
    pub n: usize,
    pub w: [f32; MAX_PANELS],
    pub tall: f32,
    pub tilt: f32,
}

impl StripLayout {
    pub fn cell_h(&self, k: usize) -> f32 {
        if k == 0 { (self.h * self.tall.max(1.0)).floor() } else { self.h }
    }
    /// Cell `k` (left, top, w, h) inside the frame's padding box.
    pub fn cell(&self, k: usize) -> (f32, f32, f32, f32) {
        let k = k.min(self.n.max(1) - 1);
        let x = STRIP_GUTTER + self.w[..k].iter().map(|w| w + STRIP_GUTTER).sum::<f32>();
        (x, STRIP_GUTTER, self.w[k], self.cell_h(k))
    }
    /// Row frame (border box) size.
    pub fn frame_w(&self) -> f32 {
        2.0 * STRIP_FRAME + STRIP_GUTTER + self.w[..self.n].iter().map(|w| w + STRIP_GUTTER).sum::<f32>()
    }
    pub fn frame_h(&self) -> f32 {
        strip_height(self.h)
    }
    pub fn has_tail(&self) -> bool {
        self.cell_h(0) > self.h
    }
    /// The frame tail under the tall panel (left, top, w, h) in the frame's padding box: paper
    /// with ink sides + bottom, overlapping the row's bottom border so the outline is one L.
    pub fn tail(&self) -> (f32, f32, f32, f32) {
        if !self.has_tail() {
            return (0.0, 0.0, 0.0, 0.0);
        }
        let (x, _, w, ch) = self.cell(0);
        let inner_h = self.frame_h() - 2.0 * STRIP_FRAME;
        (-STRIP_FRAME, inner_h - 1.0, x + w + STRIP_GUTTER + 2.0 * STRIP_FRAME, ch - self.h + STRIP_FRAME + 1.0)
    }
    /// Screen rects covered by the (untilted) strip: the row frame and the tail.
    pub fn screen_rects(&self) -> [(f32, f32, f32, f32); 2] {
        let (tx, ty, tw, th) = self.tail();
        [(self.left, self.top, self.frame_w(), self.frame_h()), (self.left + STRIP_FRAME + tx, self.top + STRIP_FRAME + ty, tw, th)]
    }
    /// Screen bounding box (x0, y0, x1, y1) of rect `r` once the strip is tilted about the frame
    /// centre (either sign: conservative).
    pub fn tilted_bbox(&self, r: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
        let c = Vec2::new(self.left + self.frame_w() * 0.5, self.top + self.frame_h() * 0.5);
        let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for a in [self.tilt, -self.tilt] {
            let (s, co) = a.sin_cos();
            for p in [Vec2::new(r.0, r.1), Vec2::new(r.0 + r.2, r.1), Vec2::new(r.0, r.1 + r.3), Vec2::new(r.0 + r.2, r.1 + r.3)] {
                let d = p - c;
                let q = c + Vec2::new(d.x * co - d.y * s, d.x * s + d.y * co);
                b = (b.0.min(q.x), b.1.min(q.y), b.2.max(q.x), b.3.max(q.y));
            }
        }
        b
    }
    /// Tilted bbox of the whole strip (row + tail).
    pub fn bbox(&self) -> (f32, f32, f32, f32) {
        let [row, tail] = self.screen_rects();
        let a = self.tilted_bbox(row);
        if tail.2 <= 0.0 {
            return a;
        }
        let b = self.tilted_bbox(tail);
        (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))
    }
    /// Distinct cell aspect ratios (to 0.05) in this strip.
    pub fn distinct_aspects(&self) -> u32 {
        let mut seen: Vec<f32> = Vec::new();
        for k in 0..self.n {
            let (_, _, w, h) = self.cell(k);
            let a = w / h.max(1.0);
            if !seen.iter().any(|s| (s - a).abs() < 0.05) {
                seen.push(a);
            }
        }
        seen.len() as u32
    }
    /// True when the strip covers the objective récitatif (it hides meanwhile).
    pub fn covers_objectives(&self) -> bool {
        let obj = (EDGE, EDGE, OBJ_W, 120.0);
        self.screen_rects().iter().any(|r| r.2 > 0.0 && rects_overlap(*r, obj))
    }
}

/// Health/stealth card height budget (bottom-left) the tall panel must stay above.
pub const HEALTH_CARD_H: f32 = 200.0;
/// Min screen margin of the tilted strip.
pub const STRIP_MARGIN: f32 = 8.0;

/// The default (plan 0, 1 deg) strip layout on screen `scr`, reticle row `ry`.
pub fn strip_layout(scr: Vec2, ry: f32) -> StripLayout {
    strip_layout_for(scr, ry, &strip_plan(0, 0))
}

/// H3 strip layout for `plan` on screen `scr` with the reticle row at `ry` (CAMERA's
/// `camera_reticle_y`): as tall as fits left of the radar, above the reticle keep-out zone and
/// the health card, fully on screen once tilted.
pub fn strip_layout_for(scr: Vec2, ry: f32, plan: &StripPlan) -> StripLayout {
    let n = plan.n.clamp(1, MAX_PANELS);
    let radar_left = scr.x - EDGE - 2.0 * RADAR_PX - 10.0 - GAP;
    let zone_top = centre_zone_at(scr, ry).1 - 10.0;
    let health_top = scr.y - 22.0 - HEALTH_CARD_H - 10.0;
    let tall = plan.tall.max(1.0);
    let k_w = plan.aspect[0] * tall + plan.aspect[1..n].iter().sum::<f32>();
    let fixed = 2.0 * STRIP_FRAME + (n as f32 + 1.0) * STRIP_GUTTER;
    let mut h = ((radar_left - EDGE - fixed) / k_w).min(scr.y * 0.24).floor().max(40.0);
    let mut lay = StripLayout { left: EDGE, top: EDGE, h, n, w: [0.0; MAX_PANELS], tall, tilt: plan.tilt };
    for _ in 0..60 {
        let mut w = [0.0; MAX_PANELS];
        w[0] = (plan.aspect[0] * h * tall).floor();
        for k in 1..n {
            w[k] = (plan.aspect[k] * h).floor();
        }
        lay = StripLayout { left: EDGE, top: EDGE, h, n, w, tall, tilt: plan.tilt };
        let b = lay.bbox();
        lay.left += (STRIP_MARGIN - b.0).max(0.0);
        lay.top += (STRIP_MARGIN - b.1).max(0.0);
        let b = lay.bbox();
        let row = lay.tilted_bbox(lay.screen_rects()[0]);
        let fits = b.2 <= radar_left && row.3 <= zone_top && b.3 <= health_top;
        if fits || h <= 40.0 {
            break;
        }
        h = (h * 0.95).floor().max(40.0);
    }
    lay
}

/// Strip slide offset (px, upward) at `vis` seconds on screen while `out` seconds into the
/// slide-out (None = not leaving). Slides DOWN in from above the screen, then back up.
pub fn strip_slide(vis: f32, out: Option<f32>, height: f32) -> f32 {
    let travel = height + EDGE + 12.0;
    let k_in = 1.0 - (vis / STRIP_IN_S).clamp(0.0, 1.0);
    let k_in = k_in * k_in;
    let k_out = out.map_or(0.0, |o| (o / STRIP_OUT_S).clamp(0.0, 1.0));
    travel * k_in.max(k_out * k_out)
}

/// True when the default strip covers the objective récitatif (it hides meanwhile).
#[cfg_attr(not(test), allow(dead_code))]
pub fn strip_covers_objectives(scr: Vec2, ry: f32) -> bool {
    strip_layout(scr, ry).covers_objectives()
}

/// Sprint speed line `i` of `n` (k = sprint 0..1, j = 0..1 jitter): (centre, angle, length,
/// thickness) in screen px. Lines start at the screen edge and point at the centre; they
/// never reach the reticle zone (length <= 22 % of the short side).
pub fn speed_line(i: usize, n: usize, scr: Vec2, k: f32, j: f32) -> (Vec2, f32, f32, f32) {
    let a = (i as f32 + 0.5 + (j - 0.5) * 0.6) / n as f32 * std::f32::consts::TAU;
    let d = Vec2::new(a.cos(), a.sin());
    let half = scr * 0.5;
    let t = (half.x / d.x.abs().max(1e-4)).min(half.y / d.y.abs().max(1e-4));
    let outer = half + d * t;
    let len = k.clamp(0.0, 1.0) * scr.min_element() * 0.22 * (0.65 + 0.35 * j);
    let inner = outer - d * len;
    ((outer + inner) * 0.5, d.y.atan2(d.x), len, 2.0 + 3.0 * k.clamp(0.0, 1.0))
}

/// Why `s` is developer text (None = player-facing). The F7 rule: no `CAP`, `REGEN`,
/// `slot`, `deg/count`, `CO_`, `SCRIPTED`, body-part enum names, file names, lane jargon.
pub fn dev_string(s: &str) -> Option<&'static str> {
    let up = s.to_uppercase();
    let subs = [
        ("REGEN", "regen"),
        ("DEG/", "deg/count"),
        ("/COUNT", "deg/count"),
        ("CO_", "CO_ env"),
        ("SCRIPTED", "scripted"),
        (".JSON", "file name"),
        ("PLACEHOLDER", "placeholder"),
        ("TELEMETRY", "telemetry"),
        (" LANE", "lane"),
    ];
    for (needle, why) in subs {
        if up.contains(needle) {
            return Some(why);
        }
    }
    let words: Vec<&str> = up.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    for (w, why) in [("CAP", "cap"), ("SLOT", "slot"), ("FPS", "fps"), ("DEBUG", "debug"), ("ADS", "ads")] {
        if words.contains(&w) {
            return Some(why);
        }
    }
    for p in BodyPart::ALL {
        let raw = p.label();
        if raw.chars().filter(|c| c.is_ascii_uppercase()).count() >= 2 && s.contains(raw.as_str()) {
            return Some("part enum");
        }
        let cap = part_enum_caption(p);
        if cap.contains(' ') {
            let n = cap.split(' ').count();
            if words.windows(n).any(|win| win.join(" ") == cap) {
                return Some("part enum");
            }
        }
    }
    None
}

/// G6 damage feedback: seconds a direction tick lives, max ticks on screen.
pub const DMG_TICK_LIFE: f32 = 2.0;
pub const N_DMG_TICKS: usize = 4;
/// H2: red "HIT!" flash on the health card (real s), edge-pulse decay per real s.
pub const HIT_FLASH_S: f32 = 0.9;
pub const DMG_PULSE_DECAY: f32 = 0.35;
/// Minimum edge-band alpha held this long (real s) after ANY hit (a 1-hp hit read as nothing).
pub const DMG_FLOOR: f32 = 0.7;
pub const DMG_FLOOR_S: f32 = 0.8;
/// H2: health fraction at or below which the health card + edge pulse like a heartbeat.
pub const LOW_HP_FRAC: f32 = 0.4;

/// H2 low-health state: (edge vignette floor alpha, card scale, number scale) at health
/// fraction `frac` and heartbeat phase `beat` 0..1 (0 = rest). Off above `LOW_HP_FRAC`.
pub fn low_hp_pulse(frac: f32, beat: f32) -> (f32, f32, f32) {
    if frac > LOW_HP_FRAC || frac <= 0.0 {
        return (0.0, 1.0, 1.0);
    }
    let depth = ((LOW_HP_FRAC - frac) / LOW_HP_FRAC).clamp(0.0, 1.0);
    let b = beat.clamp(0.0, 1.0);
    (0.4 + 0.25 * depth + 0.2 * b, 1.0 + 0.035 * b, 1.0 + 0.3 * b)
}

/// Heartbeat 0..1 at real time `t` (faster when lower): a sharp double thump per period.
pub fn heartbeat(t: f32, frac: f32) -> f32 {
    let period = 0.55 + 0.6 * (frac / LOW_HP_FRAC).clamp(0.0, 1.0);
    let p = (t / period).fract();
    let thump = |c: f32| (1.0 - ((p - c) / 0.07).powi(2)).max(0.0);
    thump(0.08).max(0.7 * thump(0.3))
}

/// Red edge-vignette pulse added by a hit of `damage` hp (0..1, clamps; never 0 for a hit).
pub fn dmg_pulse(damage: f32) -> f32 {
    (0.6 + damage.max(0.0) / 45.0).clamp(0.6, 1.0)
}

/// Screen direction (unit, y down, (0,-1) = straight ahead/up) of a damage source at `rel`
/// (world, source - player) for camera yaw `yaw`: the radar's rotation, normalised.
pub fn dmg_dir(rel: Vec3, yaw: f32) -> Vec2 {
    radar_xy(Vec3::new(rel.x, 0.0, rel.z), yaw).normalize_or(Vec2::NEG_Y)
}

/// Tick centre on an ellipse around the reticle point `c` (screen `scr`), pushed out along `d`.
pub fn dmg_tick_pos(c: Vec2, d: Vec2, scr: Vec2) -> Vec2 {
    let r = Vec2::new(scr.x * 0.21, scr.y * 0.24);
    c + d * r
}

/// Screen-relative bearing (deg, 0 = ahead, +90 = right) of a screen direction.
pub fn screen_bearing_deg(d: Vec2) -> f32 {
    d.x.atan2(-d.y).to_degrees()
}

// ---------------------------------------------------------------- textures

/// Damage vignette: an ink-hatched red band around the screen edge (alpha from the edge in),
/// diagonal hatching strokes inside the band, a solid thin rim. Tinted/faded by the node colour.
pub fn damage_rgba(w: u32, h: u32) -> Vec<u8> {
    let mut v = vec![0u8; (w * h * 4) as usize];
    // H2: a band ~1/5 of the short side, read at a glance: solid red wash toward the edge, dark
    // red ink hatching over it, an ink rim (V3: the 0.16 band at t^2 x 0.7 read as "no vignette").
    let band = 0.21 * w.min(h) as f32;
    for y in 0..h {
        for x in 0..w {
            // 256x144 is stretched to a 16:9 screen: texels are square there, one band on all sides.
            let d = (x.min(w - 1 - x).min(y.min(h - 1 - y))) as f32;
            if d > band {
                continue;
            }
            let t = 1.0 - d / band;
            let wob = 0.85 + 0.3 * hash2(x / 7, y / 7);
            let hatch = ((x + y) % 8) < 3;
            let rim = d < 2.5;
            let a = if rim { 1.0 } else if hatch { (t * 1.7 * wob).min(1.0) } else { (t.powf(1.4) * 0.9).min(1.0) };
            let (r, g, b) = if hatch || rim { (110u8, 6u8, 6u8) } else { (205u8, 22u8, 14u8) };
            let i = ((y * w + x) * 4) as usize;
            v[i] = r;
            v[i + 1] = g;
            v[i + 2] = b;
            v[i + 3] = (a * 255.0) as u8;
        }
    }
    v
}

/// Damage direction tick: an up-pointing inked red wedge (fill red, ink contour).
pub fn dmg_tick_rgba(size: u32) -> Vec<u8> {
    let mut v = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;
    let tri = |px: f32, py: f32, grow: f32| {
        // Wedge: apex at the top centre, base at 70 % height.
        let (ax, ay) = (0.5 * s, 0.06 * s - grow);
        let by = 0.72 * s + grow;
        if py < ay || py > by {
            return false;
        }
        let half = (py - ay) / (by - ay) * (0.42 * s + grow);
        (px - ax).abs() <= half
    };
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let i = ((y * size + x) * 4) as usize;
            if tri(px, py, -2.5) {
                v[i..i + 4].copy_from_slice(&[214, 30, 20, 255]);
            } else if tri(px, py, 0.0) {
                v[i..i + 4].copy_from_slice(&[16, 12, 14, 255]);
            }
        }
    }
    v
}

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

fn image_from(w: u32, h: u32, data: Vec<u8>) -> Image {
    Image::new(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

fn render_target_image((w, h): (u32, u32)) -> Image {
    let mut image = Image::new_fill(
        Extent3d { width: w, height: h, depth_or_array_layers: 1 },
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
    pub obj_title: Entity,
    pub obj_text: Entity,
    pub obj_card: Entity,
    pub status: Entity,
    pub alarm: Entity,
    pub speed: Vec<Entity>,
    pub dmg_vignette: Entity,
    pub dmg_ticks: Vec<Entity>,
    /// H2: hip / sprint ring (thin; greyed while sprinting).
    pub hip_ring: Entity,
    pub disc: DiscUi,
    pub know: KnowUi,
    pub cards: CardsUi,
}

/// The XIII strip on screen: one shared ink frame (root) + up to 3 cells.
pub struct Strip {
    pub root: Entity,
    pub cells: Vec<Entity>,
    pub cams: Vec<Entity>,
    pub lay: StripLayout,
    /// REAL seconds since the last cell arrived or the last re-arming headshot.
    pub age: f32,
    /// REAL seconds the strip has been on screen.
    pub vis: f32,
    /// REAL seconds into the slide-out (None = sliding in / holding).
    pub out: Option<f32>,
    pub expected: usize,
    pub plan: StripPlan,
    pub words: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct PanelReq {
    pub delay: f32,
    pub victim: co_core::EntityId,
    pub pos: Vec3,
    pub dir: Vec3,
    /// Cell index in the strip (kept for logs / QA).
    #[allow(dead_code)]
    pub word: usize,
    /// H3: the panel's view (VIEW_FACE / VIEW_IMPACT / VIEW_FALL / VIEW_EYES).
    pub view: usize,
    /// Opened by the QA hook (no hit): counted in `hud_panels_forced`.
    pub forced: bool,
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
    pub strip: Option<Strip>,
    /// Player Head BodyHits seen (the only panel trigger) and panels from the QA hook.
    pub head_hits: u32,
    pub panels_forced: u32,
    pub hit_killed: bool,
    /// G3: a player headshot while a strip is up re-arms its hold (every headshot gets a strip).
    pub strip_rearm: bool,
    /// Ages (real s) of player headshots not yet seen with the strip on screen.
    pub strip_pending: Vec<f32>,
    pub strip_served: u32,
    pub strip_missed: u32,
    /// On-screen seconds of the last finished strip; strip visible this frame.
    pub strip_last_s: f32,
    pub strip_shown: bool,
    /// Rendered lines of the objective récitatif (title + body), G6: <= 3.
    pub recit_lines: u32,
    /// G6 damage feedback: (source world pos, age real s), edge pulse, hits taken.
    pub dmg: Vec<(Vec3, f32)>,
    pub dmg_pulse: f32,
    pub dmg_hits: u32,
    pub dmg_tick_deg: f32,
    pub dmg_check_deg: f32,
    pub dmg_ticks_on: u32,
    pub alarm_offscreen: f32,
    pub alarm_dup: u32,
    /// HudRoot widgets hidden by the HUD-off pass (briefing, pause, cinematic), restored after.
    pub hud_hidden: Vec<Entity>,
    /// Active smoke clouds: (sphere centre, radius, seconds left).
    pub smokes: Vec<(Vec3, f32, f32)>,
    pub marks_smoked: u32,
    pub radar_smoked: u32,
    pub speed_k: f32,
    pub cinematic: bool,
    pub dev_strings: u32,
    pub texts_scanned: u32,
    /// Reticle row (fraction from the top) from CAMERA2's `camera_reticle_y`.
    pub reticle_y: f32,
    /// H2: reticle mode (0 hip / 1 ads / 2 sprint-greyed), drawn this frame.
    pub reticle_mode: u8,
    pub reticle_drawn: bool,
    /// H2: frames with the strip up while the HUD cards were hidden (must stay 0).
    pub strip_hud_off_frames: u32,
    /// H2 damage: a player BodyHit was seen this frame; health-card HIT! flash (real s left);
    /// last player hp; hp drops seen; drops that got no visible feedback; low-hp pulse on.
    pub dmg_hit_frame: bool,
    pub hit_flash: f32,
    /// Real seconds since the last hit taken (visibility floor of the edge band, CHAR4 review).
    pub dmg_age: f32,
    /// Edge-band alpha actually drawn this frame.
    pub dmg_alpha_drawn: f32,
    pub last_hp: Option<f32>,
    pub dmg_drops: u32,
    pub dmg_unfed: u32,
    pub lowhp: bool,
    /// H3: the player's last shot (caliber, suppressed, real-ish time) for the strip's SFX.
    pub shot_cal: Option<co_core::Caliber>,
    pub shot_sup: bool,
    pub shot_t: f32,
    pub shot_burst: bool,
    pub clock: f32,
    /// H3: strips opened (seeds the plan), current strip's plan / panels / tilt / word / class /
    /// distinct cell aspects / panel-1 face alignment (cos of the view vs the face direction).
    pub strips: u32,
    pub strip_plan: u32,
    pub strip_panels: u32,
    pub strip_tilt_deg: f32,
    pub strip_word: u32,
    pub strip_class: u32,
    pub strip_aspects: u32,
    pub strip_face_dot: f32,
    /// H3: plan + (shot word, fall word) indices for the strip about to open.
    pub next_plan: Option<(StripPlan, usize, usize)>,
    /// SETS4 / J30 #6: radar engaged-shrink 0 (full) .. 1 (aiming / firing: 0.6 scale, faded).
    pub radar_k: f32,
}

/// Top-level HUD containers (hidden while MISSIONS' briefing/debrief is up).
#[derive(Component)]
pub struct HudRoot;

fn abs_node(left: f32, top: f32, w: f32, h: f32) -> Node {
    Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), width: Val::Px(w), height: Val::Px(h), ..default() }
}

fn hard_shadow(ink: Color, o: f32) -> BoxShadow {
    BoxShadow::new(ink.with_alpha(0.9), Val::Px(o), Val::Px(o), Val::Px(0.0), Val::Px(0.0))
}

fn tfont(font: &Handle<Font>, size: f32) -> TextFont {
    TextFont { font: font.clone(), font_size: size, ..default() }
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
    st.panel_images = (0..MAX_PANELS).map(|k| images.add(render_target_image(PANEL_SIZES[k]))).collect();
    let star = images.add(image_from(64, 64, star_rgba(64)));
    st.star_img = star.clone();
    if args.no_hud {
        return;
    }
    let comic: Handle<Font> = asset_server.load(FONT_TEXT);
    let bang: Handle<Font> = asset_server.load(FONT_HEAD);
    st.fonts = Some((comic.clone(), bang.clone()));
    let splat = images.add(image_from(320, 180, splatter_rgba(320, 180, 3)));
    let ink = palette.ink;
    let paper = palette.paper;
    let shadow = |o: f32| hard_shadow(ink, o);

    // Vignette first (drawn under everything else).
    let vignette = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            ImageNode { image: splat, color: ink.with_alpha(0.0), ..default() },
            GlobalZIndex(1),
            HudRoot,
        ))
        .id();

    // G6: hit-taken red hatched edge vignette + direction ticks toward the shooter.
    let dmg_img = images.add(image_from(256, 144, damage_rgba(256, 144)));
    let dmg_vignette = commands
        .spawn((
            Node { position_type: PositionType::Absolute, left: Val::Px(0.0), top: Val::Px(0.0), width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            ImageNode { image: dmg_img, color: Color::WHITE.with_alpha(0.0), ..default() },
            GlobalZIndex(2),
            HudRoot,
        ))
        .id();
    let tick_img = images.add(image_from(48, 48, dmg_tick_rgba(48)));
    let dmg_ticks: Vec<Entity> = (0..N_DMG_TICKS)
        .map(|_| commands.spawn((abs_node(0.0, 0.0, 44.0, 44.0), ImageNode::new(tick_img.clone()), GlobalZIndex(12), Visibility::Hidden, HudRoot)).id())
        .collect();

    // Sprint speed lines (edge ink streaks, CAMERA2's camera_sprint).
    let speed: Vec<Entity> = (0..N_SPEED)
        .map(|_| commands.spawn((abs_node(0.0, 0.0, 10.0, 3.0), BackgroundColor(ink), GlobalZIndex(2), Visibility::Hidden, HudRoot)).id())
        .collect();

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
                HudRoot,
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
            HudRoot,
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
            HudRoot,
        ))
        .id();
    // H2: hip ring (thin ink ring at the drawn spread radius; greyed + no ticks while sprinting).
    let hip_ring = commands
        .spawn((
            Node { border: UiRect::all(Val::Px(2.0)), ..abs_node(0.0, 0.0, 40.0, 40.0) },
            BorderColor(ink),
            BorderRadius::MAX,
            Outline::new(Val::Px(1.5), Val::ZERO, halo.with_alpha(0.7)),
            GlobalZIndex(10),
            Visibility::Hidden,
            HudRoot,
        ))
        .id();
    // Comic hit tick: 4 inked slashes (paper fill, ink outline) + a lettered word.
    let mut hit_strokes = [Entity::PLACEHOLDER; 4];
    for h in &mut hit_strokes {
        *h = commands.spawn((abs_node(0.0, 0.0, 16.0, 4.5), BackgroundColor(paper), Outline::new(Val::Px(2.0), Val::ZERO, ink), GlobalZIndex(11), Visibility::Hidden, HudRoot)).id();
    }
    let hit_star = commands.spawn((abs_node(0.0, 0.0, 46.0, 46.0), ImageNode::new(star.clone()), GlobalZIndex(11), Visibility::Hidden, HudRoot)).id();
    let hit_label = commands
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Px(240.0), ..default() },
            Text::new(""),
            tfont(&bang, 22.0),
            TextColor(palette.accents[1]),
            TextShadow { offset: Vec2::splat(2.0), color: ink },
            TextLayout::new_with_justify(JustifyText::Center),
            Transform::from_rotation(Quat::from_rotation_z(-0.06)),
            GlobalZIndex(11),
            Visibility::Hidden,
            HudRoot,
        ))
        .id();

    // Same order as before the split: it decides what lies on top.
    let cards = cards::spawn_cards(&mut commands, &palette, &comic, &bang);
    let disc = disc::spawn_disc(&mut commands, &mut images, &palette, &bang);
    let know = know::spawn_marks(&mut commands, &palette, &bang);

    // Objective box as a BD récitatif (top-left): yellow caption, ink border, hard shadow.
    let ocard = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(EDGE),
                top: Val::Px(EDGE),
                width: Val::Px(OBJ_W),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(8.0)),
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
            BackgroundColor(CAPTION_YELLOW),
            BorderColor(ink),
            shadow(5.0),
            Transform::from_rotation(Quat::from_rotation_z(-0.01)),
            GlobalZIndex(8),
            HudRoot,
        ))
        .id();
    let obj_title = commands.spawn((Text::new(""), tfont(&bang, 22.0), TextColor(ink), Node { width: Val::Px(OBJ_W - 30.0), ..default() }, ChildOf(ocard))).id();
    // Definite width: wrapped text gets a correct measured height (else the last lines are culled).
    let obj_text = commands.spawn((Text::new(""), tfont(&comic, 16.0), TextColor(ink), Node { width: Val::Px(OBJ_W - 30.0), ..default() }, ChildOf(ocard))).id();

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

    // ALARM caption banner: a red récitatif (not an SFX burst), top centre, slides down.
    let alarm = commands
        .spawn((
            Node {
                border: UiRect::all(Val::Px(3.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..abs_node(0.0, 0.0, ALARM_W, ALARM_H)
            },
            BackgroundColor(ALARM_RED),
            BorderColor(ink),
            shadow(6.0),
            GlobalZIndex(19),
            Visibility::Hidden,
            HudRoot,
        ))
        .id();
    commands.spawn((Text::new("ALARM RAISED!"), tfont(&bang, 34.0), TextColor(paper), TextShadow { offset: Vec2::splat(2.5), color: ink }, ChildOf(alarm)));
    commands.spawn((Text::new("THEY KNOW YOU ARE HERE."), tfont(&comic, 17.0), TextColor(CAPTION_YELLOW), ChildOf(alarm)));

    st.ui = Some(HudUi {
        ticks, dot, ads_ring, hit_strokes, hit_star, hit_label, vignette, obj_title, obj_text, obj_card: ocard, status, alarm, speed, dmg_vignette, dmg_ticks,
        hip_ring, disc, know, cards,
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
#[allow(dead_code)]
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

    /// H3: choose the next strip page (never the same plan twice in a row), its tilt and SFX
    /// from the player's weapon; published as `hud_strip_*` and kept for `panels`.
    pub fn begin_strip(st: &mut HudState, victim: co_core::EntityId, weapon: &str) -> StripPlan {
        st.strips += 1;
        let seed = mix32(st.strips.wrapping_mul(0x9e37_79b9) ^ (victim.0 as u32).wrapping_mul(0x85eb_ca6b) ^ (st.clock * 1000.0) as u32);
        // Tilt sign alternates page to page, repeating one time in four (seed bit 0 = sign).
        let neg = if (seed >> 20) % 4 != 0 { st.strip_tilt_deg >= 0.0 } else { st.strip_tilt_deg < 0.0 };
        let seed = (seed & !1) | neg as u32;
        let mut id = next_plan_id(st.strip_plan, seed >> 2);
        // CHAR4 review: the panel COUNT changes page to page too (3-panel pages are the majority).
        for _ in 0..N_PLANS {
            if strip_plan(id, seed).n as u32 != st.strip_panels {
                break;
            }
            id = (id + 1) % N_PLANS;
        }
        let plan = strip_plan(id, seed);
        let class = strip_class(weapon, st.shot_cal, st.shot_sup);
        let shot = strip_shot_word(class, st.shot_burst, seed >> 5);
        let fall = strip_fall_word(seed);
        st.strip_plan = id;
        st.strip_class = class;
        st.strip_word = shot as u32;
        st.strip_panels = plan.n as u32;
        st.strip_tilt_deg = plan.tilt.to_degrees();
        st.next_plan = Some((plan, shot, fall));
        info!("[hud] strip plan {id} panels {} tilt {:.1} deg class {class} word {} / {} ({weapon})", plan.n, plan.tilt.to_degrees(), STRIP_WORDS[shot], STRIP_WORDS[fall]);
        plan
    }

    #[allow(clippy::too_many_arguments)]
    pub fn hud_events(
        time: Res<Time>,
        mut ev: EventReader<SimEvent>,
        mut st: ResMut<HudState>,
        player: Query<(&Actor, &LoadoutView, &GlobalTransform), With<Player>>,
        bots: Query<(&Actor, &GlobalTransform, &Health), With<Bot>>,
        gait: Query<&Kinematics, With<Player>>,
        args: Res<crate::cli::Args>,
        settings: Res<SettingsView>,
        mut force: Local<Option<Option<f32>>>,
        mut force_every: Local<f32>,
        mut alarm_at: Local<Option<Option<f32>>>,
    ) {
        let t0 = Instant::now();
        let dt = time.delta_secs().min(0.05);
        let st = &mut *st;
        st.cpu_ms = 0.0;
        let pl = player.single().ok();
        let pid = pl.map(|(a, _, _)| a.id);
        let strip_busy = st.strip.is_some() || !st.panel_queue.is_empty();
        // QA hook `CO_FXHUD_TEST_PANELS=<seconds>`: opens the strip on the nearest live bot
        // without a hit. Counted apart (`hud_panels_forced`); jury runs use a real headshot.
        // `CO_FXHUD_TEST_PANELS=<s>,<every>` re-opens it every <every> s (H3 variety captures).
        let when = *force.get_or_insert_with(|| {
            let v = std::env::var("CO_FXHUD_TEST_PANELS").ok()?;
            let mut it = v.split(',').map(|x| x.trim().parse::<f32>().ok());
            let at = it.next().flatten()?;
            *force_every = it.next().flatten().unwrap_or(0.0);
            Some(at)
        });
        if let (Some(at), Some((_, _, pgt))) = (when, pl) {
            if time.elapsed_secs() >= at && !args.no_hud && !strip_busy {
                *force = Some((*force_every > 0.0).then(|| time.elapsed_secs() + *force_every));
                let me = pgt.translation();
                if let Some((a, bgt, _)) = bots.iter().filter(|b| b.2.alive).min_by(|x, y| x.1.translation().distance(me).total_cmp(&y.1.translation().distance(me))) {
                    let pos = bgt.translation() + Vec3::Y * 1.7;
                    let name = pl.map(|p| p.1.weapon_name.clone()).unwrap_or_default();
                    let plan = begin_strip(st, a.id, &name);
                    for k in 0..plan.n {
                        st.panel_queue.push(PanelReq { delay: k as f32 * PANEL_GAP_S, victim: a.id, pos, dir: (pos - me).normalize_or(Vec3::NEG_Z), word: k, view: plan.views[k], forced: true });
                    }
                }
            }
        }
        // QA hook: `CO_FXHUD_TEST_ALARM=<seconds>` shows the ALARM caption (no sim change).
        let alarm_when = *alarm_at.get_or_insert_with(|| std::env::var("CO_FXHUD_TEST_ALARM").ok().and_then(|v| v.parse::<f32>().ok()));
        if alarm_when.is_some_and(|at| time.elapsed_secs() >= at) {
            *alarm_at = Some(None);
            st.alarm_age = Some(0.0);
            st.alarms += 1;
        }
        let sneaking = gait.single().is_ok_and(|k| k.gait == Gait::Sneak);
        st.clock += time.delta_secs();
        for e in ev.read() {
            match &e.0 {
                GameEvent::AlarmRaised { .. } => {
                    if st.alarm_age.is_none() {
                        st.alarm_age = Some(0.0);
                        st.alarms += 1;
                    }
                }
                GameEvent::ShotFired { shooter, caliber, suppressed, .. } if Some(*shooter) == pid => {
                    st.kick = (st.kick + 9.0).min(28.0);
                    // H3: the strip's SFX follows the shot that made it.
                    st.shot_burst = st.clock - st.shot_t < 0.35;
                    st.shot_t = st.clock;
                    st.shot_cal = Some(*caliber);
                    st.shot_sup = *suppressed;
                }
                GameEvent::BodyHit { victim, shooter, dir, damage, .. } if pid == Some(*victim) => {
                    // G6: hit taken -> red edge pulse + a tick toward the shooter.
                    let me = pl.map(|p| p.2.translation()).unwrap_or(Vec3::ZERO);
                    let src = bots.iter().find(|b| b.0.id == *shooter).map(|b| b.1.translation()).unwrap_or(me - dir.normalize_or(Vec3::NEG_Z) * 10.0);
                    st.dmg_hits += 1;
                    st.dmg_hit_frame = true;
                    st.hit_flash = HIT_FLASH_S;
                    st.dmg_pulse = (st.dmg_pulse + dmg_pulse(*damage)).min(1.0);
                    if let Some(old) = st.dmg.iter_mut().find(|d| d.0.distance(src) < 2.0) {
                        *old = (src, 0.0);
                    } else if st.dmg.len() < N_DMG_TICKS {
                        st.dmg.push((src, 0.0));
                    } else if let Some(old) = st.dmg.iter_mut().max_by(|a, b| a.1.total_cmp(&b.1)) {
                        *old = (src, 0.0);
                    }
                }
                GameEvent::BodyHit { victim, shooter, part, pos, dir, .. } if pid.is_none_or(|p| p == *shooter) => {
                    st.hit_t = 0.45;
                    st.hit_head = *part == BodyPart::Head;
                    st.hit_part = Some(*part);
                    st.hit_killed = false;
                    st.hits += 1;
                    let by_player = pid == Some(*shooter);
                    if *part == BodyPart::Head && by_player {
                        st.head_hits += 1;
                    }
                    let busy = st.strip.is_some() || !st.panel_queue.is_empty();
                    let n = if args.no_hud { 0 } else { headshot_panels(*part, by_player, settings.comic_panels, busy) };
                    if n > 0 {
                        info!("[hud] XIII strip: confirmed Head BodyHit on victim {} by the player -> {n} panels", victim.0);
                    }
                    // G3: EVERY player headshot gets the strip: one already up is re-armed (held
                    // again from now, slid back in if it was leaving).
                    if *part == BodyPart::Head && by_player && settings.comic_panels && !args.no_hud {
                        if busy {
                            st.strip_rearm = true;
                            info!("[hud] XIII strip: headshot on victim {} while the strip is up -> hold re-armed", victim.0);
                        }
                        st.strip_pending.push(0.0);
                    }
                    if n > 0 {
                        let name = pl.map(|p| p.1.weapon_name.clone()).unwrap_or_default();
                        let plan = begin_strip(st, *victim, &name);
                        for k in 0..plan.n {
                            st.panel_queue.push(PanelReq { delay: k as f32 * PANEL_GAP_S, victim: *victim, pos: *pos, dir: *dir, word: k, view: plan.views[k], forced: false });
                        }
                    }
                }
                GameEvent::Killed { killer, .. } if pid == Some(*killer) => {
                    st.hit_killed = true;
                    st.hit_t = st.hit_t.max(0.45);
                }
                GameEvent::SmokeDeployed { pos, radius, seconds } => {
                    let (c, r) = smoke_sphere(*pos, *radius);
                    st.smokes.push((c, r, *seconds));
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
        for s in st.smokes.iter_mut() {
            s.2 -= dt;
        }
        st.smokes.retain(|s| s.2 > 0.0);
        if let Some(a) = st.alarm_age.as_mut() {
            // Unclamped: the caption lasts ALARM_LIFE seconds even when frames are slow.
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
        mut tel: ResMut<Telemetry>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        // The reticle sits where CAMERA2 says the aim ray lands (framing tilt).
        st.reticle_y = reticle_y(&tel);
        tel.set("hud_reticle_follows_cam", 1.0);
        let Some(u) = &st.ui else { return };
        let (Ok(win), Ok((aim, k))) = (windows.single(), player.single()) else { return };
        let fov = match cam.single() {
            Ok(Projection::Perspective(p)) => p.fov,
            _ => 1.2,
        };
        let (w, h) = (win.width(), win.height());
        // CAMERA3: the reticle sits where the aim ray crosses the lens (`camera_reticle_x/_y`),
        // hidden when the aim points away from a scripted lens (`camera_reticle_vis` 0).
        let rx = tel.counters.get("camera_reticle_x").copied().unwrap_or(0.5).clamp(0.0, 1.0) as f32;
        let vis = tel.counters.get("camera_reticle_vis").copied().unwrap_or(1.0) >= 0.5;
        // H2: hip = thin ring + ticks + dot, ADS = heavy ring + ticks + dot, sprint = greyed ring.
        let mode = reticle_mode(aim.ads, k.gait == Gait::Sprint);
        st.reticle_mode = mode;
        st.reticle_drawn = vis;
        if !vis {
            for e in u.ticks.iter().chain([&u.dot, &u.ads_ring, &u.hip_ring]) {
                show(&mut ui, *e, false);
            }
            st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
            return;
        }
        let px_per_deg = (h * 0.5) / (fov * 0.5).tan() * std::f32::consts::PI / 180.0;
        let c = Vec2::new(w * rx, h * st.reticle_y) + Vec2::new(aim.sway_deg.x, -aim.sway_deg.y) * px_per_deg - Vec2::Y * st.kick * 0.25;
        let s = stability(aim.spread_deg, k.balance, aim.sway_deg.length());
        st.stability = s;
        let (r, len, th) = reticle_geom(aim.spread_deg, fov, h, st.kick, s);
        st.reticle_r = r;
        let col = if mode == 2 {
            Color::srgba(0.42, 0.42, 0.44, 0.8)
        } else if s > 0.66 {
            palette.ink
        } else if s > 0.33 {
            palette.accents[1]
        } else {
            palette.accents[0]
        };
        let dirs = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y];
        for (i, d) in dirs.iter().enumerate() {
            let e = u.ticks[i];
            show(&mut ui, e, mode != 2);
            let (tw, tt) = if d.x != 0.0 { (len, th) } else { (th, len) };
            let p = c + *d * (r + len * 0.5);
            size(&mut ui, e, Val::Px(tw), Val::Px(tt));
            place(&mut ui, e, p.x - tw * 0.5, p.y - tt * 0.5);
            set_bg(&mut bg, e, col);
        }
        show(&mut ui, u.dot, mode != 2);
        place(&mut ui, u.dot, c.x - 3.0, c.y - 3.0);
        set_bg(&mut bg, u.dot, col);
        let ads = mode == 1;
        show(&mut ui, u.ads_ring, ads);
        show(&mut ui, u.hip_ring, !ads);
        let (ring, d) = if ads { (u.ads_ring, 2.0 * r + 12.0) } else { (u.hip_ring, 2.0 * r) };
        size(&mut ui, ring, Val::Px(d), Val::Px(d));
        place(&mut ui, ring, c.x - d * 0.5, c.y - d * 0.5);
        let ring_col = if mode == 0 { col.with_alpha(0.85) } else { col };
        if let Ok(mut b) = borders.get_mut(ring) {
            if b.0 != ring_col {
                b.0 = ring_col;
            }
        }
        // Comic hit tick: head = burst star, other parts = 4 inked slashes; + a short word.
        let hit = st.hit_t > 0.0;
        let a = (st.hit_t / 0.45).clamp(0.0, 1.0);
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
                let p = c + dn * (16.0 + (1.0 - a) * 8.0);
                place(&mut ui, e, p.x - 8.0, p.y - 2.25);
                turn(&mut ui, e, dn.y.atan2(dn.x), 1.0);
            }
        }
        show(&mut ui, u.hit_label, hit);
        if hit {
            place(&mut ui, u.hit_label, c.x - 120.0, c.y + 28.0 + (1.0 - a) * 6.0);
            if let Some(part) = st.hit_part {
                let cap = hit_word(part, st.hit_killed).to_string();
                set_text(&mut txt, u.hit_label, &cap);
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    /// G6 damage feedback: red ink-hatched edge pulse on every hit taken + a red wedge on an
    /// ellipse around the reticle pointing at each recent shooter (follows as the player turns).
    #[allow(clippy::too_many_arguments)]
    pub fn damage_fx(
        mut st: ResMut<HudState>,
        real: Res<Time<Real>>,
        windows: Query<&Window>,
        player: Query<(&GlobalTransform, &AimState, &Health), With<Player>>,
        cam: Query<&GlobalTransform, With<MainCamera>>,
        mut ui: UiQ,
        mut img: Query<&mut ImageNode>,
        mut test_low: Local<Option<Option<f32>>>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        // QA hook `CO_FXHUD_TEST_LOWHP=<frac>`: DISPLAY the low-health state at that fraction (no sim change).
        let test_low = *test_low.get_or_insert_with(|| std::env::var("CO_FXHUD_TEST_LOWHP").ok().and_then(|v| v.parse::<f32>().ok()));
        let dt = real.delta_secs().min(0.1);
        st.dmg_pulse = (st.dmg_pulse - dt * DMG_PULSE_DECAY).max(0.0);
        st.hit_flash = (st.hit_flash - dt).max(0.0);
        st.dmg_age += dt;
        for d in st.dmg.iter_mut() {
            d.1 += dt;
        }
        st.dmg.retain(|d| d.1 < DMG_TICK_LIFE);
        // H2: every hp drop gets feedback, even one without a BodyHit this frame (blast, fall, a
        // hit event arriving a frame apart): pulse + HIT! flash.
        let hp = player.single().ok().map(|p| (p.2.hp, p.2.max.max(1.0), p.2.alive));
        let hit_frame = std::mem::take(&mut st.dmg_hit_frame);
        let mut dropped = false;
        if let (Some((cur, _, _)), Some(prev)) = (hp, st.last_hp) {
            if cur < prev - 0.5 {
                dropped = true;
                st.dmg_drops += 1;
                if !hit_frame {
                    st.dmg_pulse = (st.dmg_pulse + dmg_pulse(prev - cur)).min(1.0);
                }
                st.hit_flash = HIT_FLASH_S;
            }
        }
        if dropped || hit_frame {
            st.dmg_age = 0.0;
        }
        st.last_hp = hp.map(|h| h.0);
        let Some(u) = &st.ui else { return };
        let frac = test_low.unwrap_or_else(|| hp.map_or(1.0, |(c, m, alive)| if alive { c / m } else { 1.0 }));
        let beat = heartbeat(real.elapsed_secs(), frac);
        let (floor, card_k, num_k) = low_hp_pulse(frac, beat);
        st.lowhp = floor > 0.0;
        // Every hit reads, however small: the band holds >= DMG_FLOOR for DMG_FLOOR_S after it.
        let hit_floor = if st.dmg_hits + st.dmg_drops > 0 && st.dmg_age < DMG_FLOOR_S { DMG_FLOOR } else { 0.0 };
        let alpha = (st.dmg_pulse.powf(0.6) * 0.95).max(floor).max(hit_floor);
        st.dmg_alpha_drawn = alpha;
        set_img(&mut img, u.dmg_vignette, Color::WHITE.with_alpha(alpha));
        if dropped && (alpha <= 0.05 || st.hud_hidden.contains(&u.dmg_vignette)) {
            st.dmg_unfed += 1;
        }
        turn(&mut ui, u.cards.hp_card, 0.012, card_k);
        turn(&mut ui, u.cards.hp_text, 0.0, num_k);
        show(&mut ui, u.cards.hp_hit, st.hit_flash > 0.0);
        if st.hit_flash > 0.0 {
            let k = st.hit_flash / HIT_FLASH_S;
            turn(&mut ui, u.cards.hp_hit, 0.12 + 0.05 * (1.0 - k), 1.0 + 0.45 * (k - 0.75).max(0.0) * 4.0);
        }
        let (Ok(win), Ok((pgt, aim, _))) = (windows.single(), player.single()) else { return };
        let scr = Vec2::new(win.width(), win.height());
        let c = Vec2::new(scr.x * 0.5, scr.y * st.reticle_y);
        let me = pgt.translation();
        let mut on = 0;
        for (k, &e) in u.dmg_ticks.iter().enumerate() {
            let Some(&(src, age)) = st.dmg.get(k) else {
                show(&mut ui, e, false);
                continue;
            };
            let d = dmg_dir(src - me, aim.yaw);
            let p = dmg_tick_pos(c, d, scr);
            let a = (1.0 - age / DMG_TICK_LIFE).clamp(0.0, 1.0);
            let pop = 1.0 + 0.35 * (1.0 - (age / 0.15).min(1.0));
            show(&mut ui, e, true);
            place(&mut ui, e, p.x - 22.0, p.y - 22.0);
            turn(&mut ui, e, ui_angle(d), pop);
            set_img(&mut img, e, Color::WHITE.with_alpha(a.powf(0.6)));
            on += 1;
            if k == 0 {
                st.dmg_tick_deg = screen_bearing_deg(d);
                // Independent check from the camera transform (not AimState.yaw).
                if let Ok(cg) = cam.single() {
                    let f = cg.forward().as_vec3();
                    let r = cg.right().as_vec3();
                    let rel = src - me;
                    st.dmg_check_deg = rel.dot(Vec3::new(r.x, 0.0, r.z).normalize_or(Vec3::X)).atan2(rel.dot(Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::NEG_Z))).to_degrees();
                }
            }
        }
        st.dmg_ticks_on = on;
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn objectives(
        mut st: ResMut<HudState>,
        mission: Res<MissionStatus>,
        level: Res<LevelInfo>,
        mut txt: Query<&mut Text>,
        mut buf: Local<String>,
        mut roots: Query<(Entity, &mut Visibility), With<HudRoot>>,
        virt: Res<Time<Virtual>>,
        tel: Res<Telemetry>,
        camfx: Res<CameraFx>,
        windows: Query<&Window>,
        layout: Query<&bevy::text::TextLayoutInfo>,
    ) {
        let t0 = Instant::now();
        let st = &mut *st;
        // Hidden under the briefing/debrief, while the pause menu stops Time<Virtual>, and
        // during CAMERA's cinematic shots (`CameraFx.cinematic`; camera_mode 2/3 as fallback).
        let mode = tel.counters.get("camera_mode").copied().unwrap_or(0.0);
        let cine = camfx.cinematic > 0.5 || mode == 2.0 || mode == 3.0;
        st.cinematic = cine;
        let off = mission.briefing_open || mission.finished || virt.is_paused();
        // G3: the XIII strip IS the headshot kill-cam's payoff: it stays up through the kill-cam
        // beat (camera_mode 4); only the intro / death shots (2/3) hide it.
        let hard_cine = mode == 2.0 || mode == 3.0 || (camfx.cinematic > 0.5 && mode != 4.0);
        // H2: the kill-cam keeps health / ammo / radar too (V3 M10_J5, M1_J5: HUD ink 0.000 under the
        // strip); only the intro / death shots and other cinematics hide the HUD.
        let want = if off || hard_cine { Visibility::Hidden } else { Visibility::Inherited };
        let want_strip = if off || hard_cine { Visibility::Hidden } else { Visibility::Inherited };
        let strip_root = st.strip.as_ref().map(|s| s.root);
        // The récitatif steps aside while the XIII strip covers it.
        let scr = windows.single().map(|w| Vec2::new(w.width(), w.height())).unwrap_or(Vec2::new(1600.0, 900.0));
        let _ = scr;
        let covered = st.strip.as_ref().is_some_and(|s| s.lay.covers_objectives());
        let obj_card = st.ui.as_ref().map(|u| u.obj_card);
        // Only the containers this system owns are SET (strip, récitatif); every other HudRoot is
        // hidden while the HUD is off and given back afterwards, never forced visible: the widget
        // systems' own show(false) (hit star, marks, ticks...) must survive this pass.
        let hud_off = want == Visibility::Hidden;
        // H2 closure: frames where the strip is up but the HUD cards are hidden (must stay 0 in play;
        // briefing / pause / intro / death legitimately hide both).
        if st.strip_shown && hud_off && !off {
            st.strip_hud_off_frames += 1;
        }
        let want_card = if hud_off || covered { Visibility::Hidden } else { Visibility::Inherited };
        for (e, mut v) in &mut roots {
            if Some(e) == strip_root {
                if *v != want_strip {
                    *v = want_strip;
                }
            } else if Some(e) == obj_card {
                if *v != want_card {
                    *v = want_card;
                }
            } else if hud_off && *v != Visibility::Hidden {
                *v = Visibility::Hidden;
                st.hud_hidden.push(e);
            }
        }
        if !hud_off {
            for e in st.hud_hidden.drain(..) {
                if let Ok((_, mut v)) = roots.get_mut(e) {
                    *v = Visibility::Inherited;
                }
            }
        }
        let Some(u) = &st.ui else { return };
        // G6: the récitatif is at most 3 lines: PLACE — YEAR / the current objective / progress.
        // (No "ALARM RAISED!" here: the red banner says it once; the ALERT meter keeps it.)
        let title = recit_title(&level.name, level.era_year);
        set_text(&mut txt, u.obj_title, &title);
        buf.clear();
        let objs: Vec<(String, bool, bool)> = mission.objectives.iter().map(|(_, l, d, o)| (l.clone(), *d, *o)).collect();
        for (k, line) in recit_lines(&objs, mission.in_end_zone).iter().enumerate() {
            if k > 0 {
                buf.push('\n');
            }
            buf.push_str(line);
        }
        set_text(&mut txt, u.obj_text, &buf);
        // Rendered line count (title + body) from the text layout: G6 closure `hud_recit_lines`.
        let lines = |e: Entity| layout.get(e).ok().map(|l| l.glyphs.iter().map(|g| g.line_index + 1).max().unwrap_or(0)).unwrap_or(0);
        st.recit_lines = (lines(u.obj_title) + lines(u.obj_text)) as u32;
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    /// ALARM caption: on `GameEvent::AlarmRaised` (hud_events) or the rising edge of
    /// `MissionStatus.alarm_raised`; a red récitatif that slides down, holds, slides away.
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
            None => {
                show(&mut ui, u.alarm, false);
                st.alarm_offscreen = 0.0;
            }
            Some(a) => {
                show(&mut ui, u.alarm, true);
                let scr = Vec2::new(win.width(), win.height());
                let (l, top, w, h) = alarm_rect(scr, st.reticle_y);
                // G6: the banner never leaves the screen: it POPS in place (scale 0.6 -> 1.06 ->
                // 1.0, about its centre) and shrinks away, instead of sliding past the bottom edge.
                let sc = alarm_scale(a);
                place(&mut ui, u.alarm, l, top);
                size(&mut ui, u.alarm, Val::Px(w), Val::Px(h));
                turn(&mut ui, u.alarm, -0.012, sc);
                st.alarm_offscreen = alarm_offscreen((l, top, w, h), sc, -0.012, 6.0, scr);
            }
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    /// Sprint speed lines: ink streaks from the screen edges toward the centre, length by
    /// CAMERA2's `camera_sprint` (0..1), re-jittered every frame like hand-drawn strokes.
    pub fn speed_lines(mut st: ResMut<HudState>, tel: Res<Telemetry>, time: Res<Time>, windows: Query<&Window>, mut ui: UiQ, mut frame: Local<u32>) {
        let t0 = Instant::now();
        let st = &mut *st;
        let target = tel.counters.get("camera_sprint").copied().unwrap_or(0.0).clamp(0.0, 1.0) as f32;
        let dt = time.delta_secs().min(0.1);
        st.speed_k += (target - st.speed_k) * (1.0 - (-12.0 * dt).exp());
        let Some(u) = &st.ui else { return };
        let Ok(win) = windows.single() else { return };
        let scr = Vec2::new(win.width(), win.height());
        *frame = frame.wrapping_add(1);
        let on = st.speed_k > 0.05 && !st.cinematic;
        for (i, &e) in u.speed.iter().enumerate() {
            show(&mut ui, e, on);
            if !on {
                continue;
            }
            let j = hash2(i as u32, *frame / 2);
            let (c, ang, len, th) = speed_line(i, u.speed.len(), scr, st.speed_k, j);
            size(&mut ui, e, Val::Px(len), Val::Px(th));
            place(&mut ui, e, c.x - len * 0.5, c.y - th * 0.5);
            turn(&mut ui, e, ang, 1.0);
        }
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    /// F7 closure: every ~0.5 s scan all visible `Text` on screen (every lane's UI) for
    /// developer strings; `ui_dev_strings` must stay 0. Offenders are logged once.
    pub fn ui_audit(mut st: ResMut<HudState>, texts: Query<(&Text, &InheritedVisibility)>, mut frame: Local<u32>, mut seen: Local<Vec<String>>) {
        *frame = frame.wrapping_add(1);
        if *frame % 30 != 0 {
            return;
        }
        let t0 = Instant::now();
        let (mut bad, mut n, mut alarm) = (0, 0, 0);
        for (t, vis) in &texts {
            if !vis.get() || t.0.is_empty() {
                continue;
            }
            n += 1;
            alarm += t.0.to_uppercase().contains("ALARM RAISED") as u32;
            if let Some(why) = dev_string(&t.0) {
                bad += 1;
                if seen.len() < 64 && !seen.iter().any(|s| *s == t.0) {
                    seen.push(t.0.clone());
                    warn!("[hud] developer string on screen ({why}): {:?}", t.0);
                }
            }
        }
        st.dev_strings = bad;
        st.texts_scanned = n;
        // G6: "ALARM RAISED!" is lettered once (the banner), never again in the récitatif.
        st.alarm_dup = alarm.saturating_sub(1);
        st.cpu_ms += t0.elapsed().as_secs_f32() * 1000.0;
    }

    pub type ActorQ<'w, 's> = Query<'w, 's, (&'static Actor, Option<&'static HitboxSet>, &'static GlobalTransform, Option<&'static PoseC>, Option<&'static AimState>)>;

    fn head_of(victim: co_core::EntityId, actors: &ActorQ) -> Option<Vec3> {
        actors.iter().find(|(a, ..)| a.id == victim).map(|(_, hb, gt, ..)| {
            hb.and_then(|h| h.parts.iter().find(|(p, _)| *p == BodyPart::Head).map(|(_, c)| (c.a + c.b) * 0.5))
                .unwrap_or(gt.translation() + Vec3::Y * 1.7)
        })
    }

    /// H3: the victim's horizontal FACE direction: chest minus upper-back hit boxes (follows the
    /// pose, incl. a falling body), else the body yaw (`Kinematics.body_yaw`, forward = -Z).
    pub fn face_dir(victim: co_core::EntityId, actors: &ActorQ, kin: &Query<(&Actor, &Kinematics)>) -> Option<Vec3> {
        let from_boxes = actors.iter().find(|(a, ..)| a.id == victim).and_then(|(_, hb, ..)| {
            let hb = hb?;
            let c = |p: BodyPart| hb.parts.iter().find(|(q, _)| *q == p).map(|(_, cap)| (cap.a + cap.b) * 0.5);
            let d = c(BodyPart::Chest)? - c(BodyPart::UpperBack)?;
            let h = Vec3::new(d.x, 0.0, d.z);
            (h.length() > 0.04).then(|| h.normalize())
        });
        from_boxes.or_else(|| kin.iter().find(|(a, _)| a.id == victim).map(|(_, k)| Vec3::new(-k.body_yaw.sin(), 0.0, -k.body_yaw.cos())))
    }

    /// H3 (CHAR4's `co_body::face`): the DRAWN face of `victim` in world space — the same skull
    /// turn toward the aim the rig draws (live bodies) or the neck's direction (ragdolls).
    pub fn face_of(victim: co_core::EntityId, actors: &ActorQ) -> Option<co_body::face::FaceView> {
        let (_, _, gt, pc, aim) = actors.iter().find(|(a, ..)| a.id == victim)?;
        let pc = pc?;
        let pose = &pc.pose;
        if !pose.joints.iter().all(|j| j.is_finite()) || pose.get(co_body::Joint::HeadTop).distance(pose.get(co_body::Joint::Head)) < 0.05 {
            return None;
        }
        // head_k from the skull length vs the 1.8 m reference body.
        let ref_len = {
            let r = co_body::rest_pose(&co_body::Proportions::default());
            r.get(co_body::Joint::HeadTop).distance(r.get(co_body::Joint::Head)).max(0.05)
        };
        let head_k = (pose.get(co_body::Joint::HeadTop).distance(pose.get(co_body::Joint::Head)) / ref_len).clamp(0.6, 1.6);
        if pc.ragdoll {
            // Ragdoll poses are already in world space; the skull follows the neck.
            return Some(co_body::face::face_view(pose, None, head_k));
        }
        let (_, rot, _) = gt.to_scale_rotation_translation();
        let look = aim.map(|a| rot.inverse() * (Quat::from_euler(EulerRot::YXZ, a.yaw, a.pitch, 0.0) * Vec3::NEG_Z));
        let f = co_body::face::face_view(pose, look, head_k);
        Some(co_body::face::FaceView { eyes: gt.transform_point(f.eyes), fwd: (rot * f.fwd).normalize_or(Vec3::NEG_Z), up: (rot * f.up).normalize_or(Vec3::Y) })
    }

    /// Lens for the face / eye panels from the drawn face: a 3/4 portrait (face) or the eye
    /// letterbox, kept above the ground and pulled in front of any solid. None = no usable face
    /// (face buried in the floor or no pose): the caller falls back to `panel_view_clear`.
    pub fn face_lens(view: usize, f: co_body::face::FaceView, swing_sign: f32, solids: &WorldSolids) -> Option<(Vec3, Vec3, f32)> {
        if f.fwd.y < -0.6 {
            return None;
        }
        let (eye, look, fov) = match view {
            VIEW_EYES => {
                let (e, l) = co_body::face::portrait_lens(f, 0.42, 0.0);
                (e, l, 13.0)
            }
            _ => {
                let (e, l) = co_body::face::portrait_lens(f, 0.8, 0.3 * swing_sign);
                (e, l, 24.0)
            }
        };
        let ground = solids.ground_height(look.x, look.z, look.y + 0.3);
        let eye = Vec3::new(eye.x, eye.y.max(ground + 0.12), eye.z);
        let dist = eye.distance(look);
        let ray = co_core::Ray::new(look, eye - look);
        Some(match solids.raycast(&ray, dist) {
            Some((_, h)) if h.t_enter < dist => (look + ray.dir * (h.t_enter - 0.08).max(0.2), look, fov),
            _ => (eye, look, fov),
        })
    }

    /// Direction for panel `view` (the camera sits at head - dir * dist): the face and eye
    /// close-ups look the victim in the face, the others follow the shot.
    pub fn view_dir(view: usize, face: Option<Vec3>, shot: Vec3) -> Vec3 {
        match (view, face) {
            (VIEW_FACE | VIEW_EYES, Some(f)) => -f,
            _ => shot,
        }
    }

    /// Camera pose (eye, look-at, fov deg) for strip panel `view` on a head hit from `dir`:
    /// 0 = the victim's head close-up (face toward the shooter), 1 = the impact from the
    /// side, 2 = the fall (high, wider). The eye never drops below `ground + 0.35`.
    pub fn panel_view(view: usize, head: Vec3, dir: Vec3, ground: f32) -> (Vec3, Vec3, f32) {
        let d = Vec3::new(dir.x, 0.0, dir.z).normalize_or(Vec3::NEG_Z);
        let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
        let (eye, look, fov) = match view {
            // The face, a touch 3/4 (from the side toward the shooter) and just above eye level.
            VIEW_FACE => (head - d * 0.85 + side * 0.22 + Vec3::Y * 0.05, head + Vec3::Y * 0.01, 22.0),
            // XIII's eye letterbox: an extreme close-up of the eyes.
            VIEW_EYES => (head - d * 0.5 + Vec3::Y * 0.025, head + Vec3::Y * 0.02, 13.0),
            VIEW_IMPACT => (head + side * 1.0 + Vec3::Y * 0.12 - d * 0.2, head, 34.0),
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

    pub type PanelCamQ<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut PanelCam, Option<&'static mut InkPostSettings>), Without<MainCamera>>;

    #[allow(clippy::too_many_arguments)]
    pub fn panels(
        mut commands: Commands,
        real: Res<Time<Real>>,
        mut st: ResMut<HudState>,
        palette: Res<Palette>,
        actors: ActorQ,
        mut cams: PanelCamQ,
        main: Query<(&InkPostSettings, Option<&Exposure>), With<MainCamera>>,
        mut nodes: Query<(&mut Node, &mut Transform), (Without<PanelCam>, Without<MainCamera>)>,
        vis_q: Query<&Visibility, With<HudRoot>>,
        mut warm: Query<(Entity, &mut PanelWarm)>,
        solids: Res<WorldSolids>,
        windows: Query<&Window>,
        mut images: ResMut<Assets<Image>>,
        kin: Query<(&Actor, &Kinematics)>,
    ) {
        for (e, mut w) in &mut warm {
            w.0 = w.0.saturating_sub(1);
            if w.0 == 0 {
                commands.entity(e).despawn();
            }
        }
        let t0 = Instant::now();
        // REAL time: the kill-cam's slow motion (Time<Virtual> x0.35) must neither stretch nor
        // cut the strip; capped so a hitch does not skip the slide-in.
        let dt = real.delta_secs().min(0.1);
        let st = &mut *st;
        let Some((_, bang)) = st.fonts.clone() else { return };
        let scr = windows.single().map(|w| Vec2::new(w.width(), w.height())).unwrap_or(Vec2::new(1600.0, 900.0));
        let main_ink = main.single().ok().map(|(s, e)| (*s, e.cloned()));
        // Launch due requests into the strip.
        let sf = windows.single().map(|w| w.scale_factor()).unwrap_or(1.0).max(1.0);
        let mut i = 0;
        while i < st.panel_queue.len() {
            st.panel_queue[i].delay -= dt;
            if st.panel_queue[i].delay > 0.0 {
                i += 1;
                continue;
            }
            let req = st.panel_queue.remove(i);
            let Some(slot) = st.panel_busy.iter().position(|b| !*b) else { continue };
            // Strip: the first panel opens the WHOLE shared frame (all gutters drawn, empty cells
            // in cream) sliding down from above the screen; the panels then pop in one by one.
            if st.strip.is_none() {
                let (plan, shot, fall) = st.next_plan.take().unwrap_or((strip_plan(0, 0), 0, FALL_WORD0));
                let lay = strip_layout_for(scr, st.reticle_y, &plan);
                let root = commands
                    .spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(lay.left),
                            top: Val::Px(lay.top - strip_slide(0.0, None, lay.frame_h() + lay.cell_h(0))),
                            width: Val::Px(lay.frame_w()),
                            height: Val::Px(lay.frame_h()),
                            border: UiRect::all(Val::Px(STRIP_FRAME)),
                            ..default()
                        },
                        BorderColor(palette.ink),
                        BackgroundColor(palette.paper),
                        BoxShadow::new(palette.ink.with_alpha(0.9), Val::Px(7.0), Val::Px(7.0), Val::Px(0.0), Val::Px(0.0)),
                        Transform::from_rotation(Quat::from_rotation_z(lay.tilt)),
                        GlobalZIndex(20),
                        HudRoot,
                    ))
                    .id();
                // The L-shaped tail under a tall face panel (paper, ink sides + bottom).
                if lay.has_tail() {
                    let (tx, ty, tw, th) = lay.tail();
                    commands.spawn((
                        Node {
                            border: UiRect { left: Val::Px(STRIP_FRAME), right: Val::Px(STRIP_FRAME), top: Val::ZERO, bottom: Val::Px(STRIP_FRAME) },
                            ..abs_node(tx, ty, tw, th)
                        },
                        BorderColor(palette.ink),
                        BackgroundColor(palette.paper),
                        ChildOf(root),
                    ));
                }
                st.strip_aspects = lay.distinct_aspects();
                st.strip = Some(Strip { root, cells: Vec::new(), cams: Vec::new(), lay, age: 0.0, vis: 0.0, out: None, expected: plan.n, plan, words: (shot, fall) });
            }
            let (k, (cx, cy, cw, ch), plan, words, lay_h) = {
                let strip = st.strip.as_ref().expect("strip");
                let k = strip.cells.len().min(strip.lay.n.max(1) - 1);
                (k, strip.lay.cell(k), strip.plan, strip.words, strip.lay.h)
            };
            let view = req.view;
            // H3: the render target is made at the cell's PHYSICAL size (sharp at 3200 px, right aspect).
            let pw = (((cw - 6.0) * sf).round() as u32).clamp(32, PANEL_MAX_PX);
            let ph = (((ch - 6.0) * sf).round() as u32).clamp(32, PANEL_MAX_PX);
            let img = images.add(render_target_image((pw, ph)));
            st.panel_images[slot] = img.clone();
            let head = head_of(req.victim, &actors).unwrap_or(req.pos);
            let drawn = face_of(req.victim, &actors);
            let swing = if plan.tilt >= 0.0 { 1.0 } else { -1.0 };
            let (eye, look, fov) = match (view, drawn) {
                (VIEW_FACE | VIEW_EYES, Some(f)) => face_lens(view, f, swing, &solids),
                _ => None,
            }
            .unwrap_or_else(|| panel_view_clear(view, head, view_dir(view, face_dir(req.victim, &actors, &kin), req.dir), &solids));
            if view == VIEW_FACE {
                // Telemetry: is the lens in front of the DRAWN face? (cos of lens dir vs face fwd;
                // -2 = no pose, fell back to the hit-box chest axis).
                st.strip_face_dot = drawn.map_or(-2.0, |f| (eye - f.eyes).normalize_or(Vec3::Z).dot(f.fwd));
            }
            let mut cam = commands.spawn((
                Name::new("PanelCam"),
                Camera3d::default(),
                Camera { target: RenderTarget::Image(img.clone().into()), order: -10 - slot as isize, clear_color: ClearColorConfig::Custom(palette.paper), ..default() },
                Projection::Perspective(PerspectiveProjection { fov: fov.to_radians(), near: 0.05, far: 120.0, ..default() }),
                Transform::from_translation(eye).looking_at(look, Vec3::Y),
                PanelCam { slot, victim: req.victim, view, dir: req.dir, head },
                Msaa::Off,
            ));
            // Same ink pass as the main view (INK): prepass + the main camera's settings.
            if let Some((ink, exposure)) = main_ink {
                cam.insert((DepthPrepass, NormalPrepass, ink));
                if let Some(x) = exposure {
                    cam.insert(x);
                }
            }
            let cam = cam.id();
            st.panels_spawned += 1;
            if req.forced {
                st.panels_forced += 1;
            }
            let strip = st.strip.as_mut().expect("strip");
            let cell = commands
                .spawn((
                    Node { border: UiRect::all(Val::Px(3.0)), overflow: Overflow::clip(), ..abs_node(cx, cy, cw, ch) },
                    BorderColor(palette.ink),
                    BackgroundColor(palette.paper),
                    Transform::from_rotation(Quat::from_rotation_z(plan.cell_tilt[k])).with_scale(Vec3::splat(0.82)),
                    ChildOf(strip.root),
                    PanelUi { slot, age: 0.0, cam },
                ))
                .id();
            commands.spawn((Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() }, ImageNode::new(img), ChildOf(cell)));
            // H3: the shot word (per weapon class) breaks out of the impact panel's border (or the
            // second panel's when the page has no impact panel); the fall panel gets the fall word.
            let fs = (lay_h * 0.36).clamp(22.0, 60.0);
            let shot_cell = plan.views[..plan.n].iter().position(|v| *v == VIEW_IMPACT).unwrap_or(1.min(plan.n - 1));
            let mut words_here: Vec<(&str, f32, Color, f32, f32, f32)> = Vec::new();
            if k == shot_cell {
                let w = STRIP_WORDS[words.0];
                // The suppressed word is a whisper: paper, smaller (but still legible: V4 vision read a 0.6x
                // lowercase "pfft" as "SKFF").
                let whisper = w.starts_with("PFFT");
                let size = if whisper { fs * 0.85 } else if w.len() > 9 { fs * 0.72 } else { fs };
                // Paper lettering on the cream gutter vanished: every shot word is the yellow SFX colour.
                let col = palette.accents[1];
                words_here.push((w, size, col, 0.14 - 0.05 * (k as f32), cx - size * 0.4, cy + size * 0.02));
            }
            if view == VIEW_FALL {
                words_here.push((STRIP_WORDS[words.1], fs * 0.62, palette.paper, -0.08, cx + cw * 0.45, cy + ch - fs * 0.75));
            }
            for (w, size, col, rot, wx, wy) in words_here {
                commands.spawn((
                    Node { position_type: PositionType::Absolute, left: Val::Px(wx), top: Val::Px(wy), ..default() },
                    Text::new(w),
                    TextFont { font: bang.clone(), font_size: size, ..default() },
                    TextColor(col),
                    TextShadow { offset: Vec2::splat((size * 0.09).max(2.0)), color: palette.ink },
                    Transform::from_rotation(Quat::from_rotation_z(rot)),
                    ChildOf(strip.root),
                ));
            }
            strip.cells.push(cell);
            strip.cams.push(cam);
            strip.age = 0.0;
            st.panel_busy[slot] = true;
        }
        // Cameras track the victim's head (it falls with the ragdoll) and copy the ink settings.
        for (mut tf, mut pc, ink) in &mut cams {
            if let Some(h) = head_of(pc.victim, &actors) {
                pc.head = h;
            }
            let swing = st.strip.as_ref().map_or(1.0, |s| if s.plan.tilt >= 0.0 { 1.0 } else { -1.0 });
            let (eye, look, _) = match (pc.view, face_of(pc.victim, &actors)) {
                (VIEW_FACE | VIEW_EYES, Some(f)) => face_lens(pc.view, f, swing, &solids),
                _ => None,
            }
            .unwrap_or_else(|| panel_view_clear(pc.view, pc.head, view_dir(pc.view, face_dir(pc.victim, &actors, &kin), pc.dir), &solids));
            *tf = Transform::from_translation(eye).looking_at(look, Vec3::Y);
            if let (Some(mut ink), Some((m, _))) = (ink, main_ink) {
                let f = tf.forward();
                *ink = m;
                // No flash white-out / suppression in a panel; its own view direction and near.
                ink.b.x = 0.0;
                ink.b.y = 0.0;
                ink.a.y = 0.05;
                ink.d = Vec4::new(f.x, f.y, f.z, m.d.w);
            }
        }
        // Slide in (real time), cells pop, hold STRIP_HOLD_S after the last cell / re-arming
        // headshot, slide back up. A headshot during the slide-out slides it back in.
        let rearm = std::mem::take(&mut st.strip_rearm);
        let mut shown = false;
        if let Some(strip) = st.strip.as_mut() {
            if rearm {
                strip.age = 0.0;
                if let Some(o) = strip.out.take() {
                    // Resume from the same height: map the slide-out progress to slide-in time.
                    let k = (o / STRIP_OUT_S).clamp(0.0, 1.0);
                    strip.vis = strip.vis.max(STRIP_IN_S * (1.0 - k));
                }
            }
            let on = vis_q.get(strip.root).is_ok_and(|v| *v != Visibility::Hidden);
            if on {
                strip.vis += dt;
            }
            strip.age += dt;
            for &c in &strip.cells {
                if let Ok((_, mut tf)) = nodes.get_mut(c) {
                    let s = tf.scale.x;
                    if s < 1.0 {
                        tf.scale = Vec3::splat((s + dt * 2.2).min(1.0));
                    }
                }
            }
            let done = strip.cells.len() >= strip.expected || st.panel_queue.is_empty();
            if done && strip.out.is_none() && strip.age >= STRIP_HOLD_S {
                strip.out = Some(0.0);
            }
            if let Some(o) = strip.out.as_mut() {
                *o += dt;
            }
            let total_h = strip.lay.frame_h() + strip.lay.cell_h(0);
            let y = strip.lay.top - strip_slide(strip.vis, strip.out, total_h);
            if let Ok((mut n, _)) = nodes.get_mut(strip.root) {
                if n.top != Val::Px(y) {
                    n.top = Val::Px(y);
                }
            }
            // "On screen" = visible and at least half slid in.
            shown = on && y > strip.lay.top - total_h * 0.5;
            if strip.out.is_some_and(|o| o >= STRIP_OUT_S) {
                commands.entity(strip.root).despawn();
                for &c in &strip.cams {
                    commands.entity(c).despawn();
                }
                st.strip_last_s = strip.vis;
                info!("[hud] XIII strip closed after {:.2} s on screen", strip.vis);
                st.panel_busy = [false; MAX_PANELS];
                st.strip = None;
            }
        }
        st.strip_shown = shown;
        // G3 closure: a headshot is served when the strip is on screen within STRIP_SERVE_S.
        let mut served = 0;
        let mut missed = 0;
        st.strip_pending.retain_mut(|a| {
            *a += dt;
            if shown {
                served += 1;
                false
            } else if *a > STRIP_SERVE_S {
                missed += 1;
                false
            } else {
                true
            }
        });
        st.strip_served += served;
        st.strip_missed += missed;
        if missed > 0 {
            warn!("[hud] XIII strip: {missed} player headshot(s) without a strip on screen");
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
        let us = (st.cpu_ms + t0.elapsed().as_secs_f32() * 1000.0) as f64;
        tel.set("hud_cpu_ms", us);
        tel.set("hud_us", us * 1000.0);
        tel.set("hud_stability", st.stability as f64);
        tel.set("hud_panels_alive", alive as f64);
        tel.set("hud_panel_cams", cams.iter().count() as f64);
        tel.set("hud_panels_spawned", st.panels_spawned as f64);
        tel.set("hud_panels_forced", st.panels_forced as f64);
        tel.set("hud_head_hits", st.head_hits as f64);
        tel.set("hud_strip_cells", st.strip.as_ref().map_or(0, |s| s.cells.len()) as f64);
        tel.set("hud_strip_shown", st.strip_shown as u8 as f64);
        tel.set("hud_recit_lines", st.recit_lines as f64);
        tel.set("hud_dmg_hits", st.dmg_hits as f64);
        tel.set("hud_dmg_alpha", st.dmg_pulse as f64);
        tel.set("hud_dmg_ticks", st.dmg_ticks_on as f64);
        tel.set("hud_dmg_tick_deg", st.dmg_tick_deg as f64);
        tel.set("hud_dmg_check_deg", st.dmg_check_deg as f64);
        tel.set("hud_dmg_tick_err_deg", if st.dmg_ticks_on > 0 { ((st.dmg_tick_deg - st.dmg_check_deg + 540.0).rem_euclid(360.0) - 180.0).abs() as f64 } else { 0.0 });
        tel.set("hud_alarm_offscreen_px", st.alarm_offscreen as f64);
        tel.set("hud_alarm_dup", st.alarm_dup as f64);
        tel.set("hud_strip_vis_s", st.strip.as_ref().map_or(0.0, |s| s.vis) as f64);
        tel.set("hud_strip_last_s", st.strip_last_s as f64);
        tel.set("hud_strip_served", st.strip_served as f64);
        tel.set("hud_strip_missed", st.strip_missed as f64);
        tel.set("hud_radar_bots", st.radar_bots as f64);
        tel.set("hud_marks", st.marks_shown as f64);
        tel.set("hud_marks_smoked", st.marks_smoked as f64);
        tel.set("hud_radar_smoked", st.radar_smoked as f64);
        tel.set("hud_smokes", st.smokes.len() as f64);
        tel.set("hud_hits", st.hits as f64);
        tel.set("hud_noise_rings", st.noise.len() as f64);
        tel.set("hud_step_rings", st.step_rings as f64);
        tel.set("hud_reticle_r", st.reticle_r as f64);
        tel.set("hud_reticle_drawn", st.reticle_drawn as u8 as f64);
        tel.set("hud_reticle_mode", st.reticle_mode as f64);
        tel.set("hud_strip_hud_off_frames", st.strip_hud_off_frames as f64);
        tel.set("hud_dmg_vis_alpha", st.dmg_alpha_drawn as f64);
        tel.set("hud_dmg_drops", st.dmg_drops as f64);
        tel.set("hud_dmg_unfed", st.dmg_unfed as f64);
        tel.set("hud_lowhp", st.lowhp as u8 as f64);
        tel.set("hud_hit_flash", (st.hit_flash > 0.0) as u8 as f64);
        tel.set("hud_strips", st.strips as f64);
        tel.set("hud_strip_layout", st.strip_plan as f64);
        tel.set("hud_strip_panels", st.strip_panels as f64);
        tel.set("hud_strip_tilt_deg", st.strip_tilt_deg as f64);
        tel.set("hud_strip_word", st.strip_word as f64);
        tel.set("hud_strip_class", st.strip_class as f64);
        tel.set("hud_strip_aspects", st.strip_aspects as f64);
        tel.set("hud_strip_face_dot", st.strip_face_dot as f64);
        let (rs, ra) = radar_shrink(st.radar_k);
        tel.set("hud_radar_scale", rs as f64);
        tel.set("hud_radar_alpha", ra as f64);
        tel.set("hud_switch_source", st.sw_source as f64);
        tel.set("hud_alarms", st.alarms as f64);
        tel.set("hud_alarm_shown", st.alarm_age.is_some() as u8 as f64);
        tel.set("hud_alarm_age", st.alarm_age.unwrap_or(-1.0) as f64);
        tel.set("hud_debug_line", st.debug as u8 as f64);
        tel.set("hud_speed_k", st.speed_k as f64);
        tel.set("hud_cinematic", st.cinematic as u8 as f64);
        tel.set("ui_dev_strings", st.dev_strings as f64);
        tel.set("ui_texts_scanned", st.texts_scanned as f64);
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
    fn panel_cameras_stay_above_ground() {
        // Victim's head on the floor (y = 0.15): every view's eye is >= 0.35 m up.
        for v in 0..4 {
            let (eye, look, fov) = sys::panel_view(v, Vec3::new(0.0, 0.15, -12.0), Vec3::NEG_Z, 0.0);
            assert!(eye.y >= 0.35 - 1e-5 && eye.y > look.y, "view {v}: {eye} {look}");
            assert!(eye.distance(look) > 0.4 && fov <= 44.0);
        }
    }

    #[test]
    fn panel_camera_pulls_in_front_of_a_fence() {
        // Plywood fence 1 m in front of the victim, between it and the shooter.
        let fence = Solid { aabb: co_core::Aabb::from_center_half(Vec3::new(0.0, 1.0, -11.0), Vec3::new(3.0, 1.0, 0.02)), material: co_core::MaterialId::Plywood, chunk: 0, alive: true, entity: None, surface: co_core::Surface::of(co_core::MaterialId::Plywood, "") };
        let solids = WorldSolids { solids: vec![fence], ..Default::default() };
        let head = Vec3::new(0.0, 1.7, -12.0);
        let (eye, look, _) = sys::panel_view_clear(0, head, Vec3::NEG_Z, &solids);
        assert!(eye.z < -11.02 && eye.distance(look) >= 0.45 - 1e-4, "{eye}");
    }

    #[test]
    fn panels_open_only_on_a_confirmed_player_headshot() {
        // F5 closure rule: 0 panels without a Head BodyHit by the player.
        for p in BodyPart::ALL {
            let n = headshot_panels(p, true, true, false);
            assert_eq!(n, if p == BodyPart::Head { MAX_PANELS } else { 0 }, "{p:?}");
        }
        assert_eq!(headshot_panels(BodyPart::Head, false, true, false), 0, "a bot's headshot opens nothing");
        assert_eq!(headshot_panels(BodyPart::Head, true, false, false), 0, "comic panels off in settings");
        assert_eq!(headshot_panels(BodyPart::Head, true, true, true), 0, "one strip at a time");
        assert!(PANEL_SIZES.iter().all(|(w, h)| *w <= 480 && *h <= 352), "small pooled targets");
    }


    #[test]
    fn hip_reticle_scales_with_spread_and_stays_on_screen() {
        // H2 (J27): the hip reticle is a ring + ticks whose size follows the spread, never one
        // stray dash: V3 10.44 deg walk / 15.33 deg sprint / ~1 deg ADS at the hip FOV (52 deg).
        let fov = 52f32.to_radians();
        for h in [540.0f32, 720.0, 900.0, 1080.0] {
            let r = |sp: f32| reticle_geom(sp, fov, h, 0.0, 0.5).0;
            assert!(r(15.33) > 1.2 * r(10.44), "{h}: walk {} sprint {}", r(10.44), r(15.33));
            assert!(r(15.33) >= 3.0 * r(1.0), "{h}: sprint {} ads {}", r(15.33), r(1.0));
            let mut prev = 0.0;
            let (mut xs, mut ys) = (Vec::new(), Vec::new());
            for i in 0..=100 {
                let sp = 0.5 + i as f32 * 0.205;
                let (rr, len, _) = reticle_geom(sp, fov, h, 0.0, 0.0);
                assert!(rr >= prev, "{h}: monotonic at {sp}");
                prev = rr;
                // The top tick stays on screen with the reticle on the upper third.
                assert!(h * 0.333 - rr - len > 0.0, "{h}: tick off screen at {sp} deg ({rr} + {len})");
                xs.push(sp as f64);
                ys.push(rr as f64);
            }
            let n = xs.len() as f64;
            let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
            let cov: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
            let vx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
            let vy: f64 = ys.iter().map(|y| (y - my).powi(2)).sum();
            let pearson = cov / (vx * vy).sqrt();
            assert!(pearson >= 0.9, "{h}: pearson {pearson}");
        }
        assert_eq!(reticle_mode(1.0, true), 1, "ADS wins (breath hold sprint key)");
        assert_eq!(reticle_mode(0.0, true), 2, "sprint = greyed ring, never nothing");
        assert_eq!(reticle_mode(0.0, false), 0);
    }

    #[test]
    fn low_health_pulses_and_every_hit_has_a_flash() {
        assert_eq!(low_hp_pulse(0.5, 1.0), (0.0, 1.0, 1.0));
        let (f37, _, _) = low_hp_pulse(0.37, 0.0);
        let (f10, card, num) = low_hp_pulse(0.10, 1.0);
        assert!(f37 > 0.35 && f10 > f37 && f10 <= 0.95, "{f37} {f10}");
        assert!(card > 1.0 && card < 1.06 && num > 1.2);
        // The heartbeat beats (reaches ~1) and rests (0) within a period.
        let b: Vec<f32> = (0..200).map(|i| heartbeat(i as f32 * 0.01, 0.2)).collect();
        assert!(b.iter().cloned().fold(0.0, f32::max) > 0.95 && b.iter().any(|v| *v == 0.0));
        assert!(DMG_TICK_LIFE >= 2.0 && HIT_FLASH_S >= 0.8 && dmg_pulse(1.0) > 0.0);
    }

    #[test]
    fn strip_pages_vary_and_stay_on_screen() {
        // H3 (J23): 2/3/4 panels, varied widths, a tilt of 1-4 deg with either sign, panel 1 = face.
        let mut counts = std::collections::BTreeSet::new();
        let (mut pos, mut neg) = (0, 0);
        let mut prev = 0;
        for seed in 0..80u32 {
            let s = mix32(seed);
            let id = next_plan_id(prev, s);
            assert_ne!(id, prev, "same page twice in a row");
            prev = id;
            let plan = strip_plan(id, s);
            assert!((2..=4).contains(&plan.n) && plan.views[0] == VIEW_FACE, "{plan:?}");
            let deg = plan.tilt.to_degrees();
            assert!((1.0..=4.0 + 1e-4).contains(&deg.abs()), "{deg}");
            if deg > 0.0 { pos += 1 } else { neg += 1 }
            counts.insert(plan.n);
            for (scr, ry) in [540.0f32, 720.0, 900.0, 1080.0].iter().flat_map(|h| [0.5f32, 0.39, 0.333].map(|ry| (Vec2::new(h * 16.0 / 9.0, *h), ry))) {
                let lay = strip_layout_for(scr, ry, &plan);
                assert!(lay.distinct_aspects() >= 2, "plan {id}: one aspect");
                let b = lay.bbox();
                assert!(b.0 >= 0.0 && b.1 >= 0.0 && b.2 <= scr.x && b.3 <= scr.y, "plan {id} {scr} {b:?}");
                let radar_left = scr.x - EDGE - 2.0 * RADAR_PX - 10.0;
                assert!(b.2 <= radar_left, "plan {id} {scr} over the radar {b:?}");
                let zone = centre_zone_at(scr, ry);
                let row = lay.tilted_bbox(lay.screen_rects()[0]);
                assert!(row.3 <= zone.1, "plan {id} {scr} {ry} row into the reticle zone {row:?}");
                assert!(b.3 <= scr.y - 22.0 - HEALTH_CARD_H, "plan {id} {scr} over the health card {b:?}");
                assert!(lay.h >= 40.0);
            }
        }
        assert!(counts.len() >= 3 && pos > 10 && neg > 10, "{counts:?} {pos} {neg}");
        // SFX follow the weapon: >= 4 distinct shot words over the classes, never PAF!.
        let mut words = std::collections::BTreeSet::new();
        for (name, cal, sup) in [
            ("9mm compact SMG", co_core::Caliber::Para9, false),
            ("Silenced .22 spy pistol", co_core::Caliber::Lr22, false),
            (".357 six-shot revolver", co_core::Caliber::Magnum357, false),
            ("5.56 assault rifle", co_core::Caliber::Nato556, false),
            ("12 gauge pump shotgun", co_core::Caliber::Gauge12, false),
            ("7.65 pocket pistol", co_core::Caliber::Acp32, false),
        ] {
            let w = STRIP_WORDS[strip_shot_word(strip_class(name, Some(cal), sup), false, 0)];
            assert_ne!(w, "PAF!");
            words.insert(w);
        }
        assert!(words.len() >= 5, "{words:?}");
        assert_eq!(STRIP_WORDS[strip_shot_word(strip_class("Silenced .22 spy pistol", None, false), false, 0)], "PFFT...");
        assert_eq!(STRIP_WORDS[strip_shot_word(2, true, 0)], "TAC-TAC-TAC!");
        assert!((FALL_WORD0..STRIP_WORDS.len()).contains(&strip_fall_word(12345)));
    }

    #[test]
    fn face_panel_camera_sits_on_the_face_side() {
        // Victim faces +X, shot came from -Z: the face and eye panels look at the face, not the back.
        let head = Vec3::new(0.0, 1.7, 0.0);
        let face = Some(Vec3::X);
        for v in [VIEW_FACE, VIEW_EYES] {
            let (eye, _, fov) = sys::panel_view(v, head, sys::view_dir(v, face, Vec3::NEG_Z), 0.0);
            assert!(eye.x - head.x > 0.4, "view {v}: {eye}");
            assert!(fov <= 22.0);
        }
        // Without a face direction the close-up falls back to the shooter's side.
        let (eye, _, _) = sys::panel_view(VIEW_FACE, head, sys::view_dir(VIEW_FACE, None, Vec3::NEG_Z), 0.0);
        assert!(eye.z > 0.5, "{eye}");
    }

    #[test]
    fn hit_words_are_short_and_never_part_names() {
        for p in BodyPart::ALL {
            for k in [false, true] {
                let w = hit_word(p, k);
                assert!(w.len() <= 9 && w.ends_with('!'), "{w}");
                assert!(dev_string(w).is_none(), "{w}");
            }
        }
        assert_eq!(hit_word(BodyPart::Head, true), "HEADSHOT!");
        assert_eq!(hit_word(BodyPart::LowerArmL, false), "WINGED!");
        assert_eq!(hit_word(BodyPart::Chest, true), "DOWN!");
    }

    #[test]
    fn dev_strings_are_caught_and_player_text_passes() {
        // The V1 jury's quotes (F7) are all caught...
        for bad in ["100  (cap 100, 0 regen)", "READY  -  slot 2", "x1.00  (0.126 deg/count)", "LOWER ARM L", "LowerArmL", "LAYOUT HINT: AZERTY (from CO_INPUT_TEST)", "DEFAULTS (SCRIPTED RUN)", "SAVED TO /tmp/settings.json", "ADS  CROUCH"] {
            assert!(dev_string(bad).is_some(), "{bad}");
        }
        // ...and the HUD's own lettering passes.
        for ok in ["HEALTH", "100", "SEEN", "NOISE", "ALERT", "AIMING  CROUCH", "HOLSTERING...", "DRAWING...", "ALARM RAISED!", "THEY KNOW YOU ARE HERE.", "N", "?", "!", "THUD", "HEADSHOT!", "WERFEN CASTLE \u{2014} 1954", "\u{2714} OPEN THE GATE (BONUS)", "\u{25a1} REACH THE EXTRACTION POINT", "ESCAPE", "CAPTURE THE COURIER", "5.56 ASSAULT RIFLE", "28 / 60"] {
            assert_eq!(dev_string(ok), None, "{ok}");
        }
        for w in STRIP_WORDS {
            assert_eq!(dev_string(w), None);
        }
    }

    #[test]
    fn strip_is_tight_even_and_clear_of_the_hud() {
        for (scr, ry) in [540.0, 720.0, 900.0, 1080.0].iter().flat_map(|h| [0.5f32, 0.39, 0.333].map(|ry| (Vec2::new(h * 16.0 / 9.0, *h), ry))) {
            let zone = centre_zone_at(scr, ry);
            let radar = (scr.x - EDGE - 2.0 * RADAR_PX - 10.0, EDGE, 2.0 * RADAR_PX + 10.0, 2.0 * RADAR_PX + 10.0);
            let weapon_card = (scr.x - 22.0 - 320.0, scr.y - 22.0 - 160.0, 320.0, 160.0);
            let health_card = (22.0, scr.y - 22.0 - HEALTH_CARD_H, 306.0, HEALTH_CARD_H);
            let lay = strip_layout(scr, ry);
            for r in lay.screen_rects() {
                // Tilt / pop margin still clear of the reticle zone, radar and both cards.
                let grown = (r.0 - 6.0, r.1 - 6.0, r.2 + 12.0, r.3 + 12.0);
                assert!(!rects_overlap(grown, zone), "{scr} {ry} strip in the centre {r:?}");
                assert!(!rects_overlap(r, radar) && !rects_overlap(r, weapon_card) && !rects_overlap(r, health_card), "{scr} {r:?}");
                assert!(r.0 >= 0.0 && r.0 + r.2 <= scr.x && r.1 >= 0.0 && r.1 + r.3 <= scr.y, "{scr} {r:?}");
            }
            assert!(strip_covers_objectives(scr, ry), "the récitatif steps aside under the strip");
            // G3: varied panels: a TALL portrait close-up, a WIDE impact, the fall.
            let (_, _, w0, h0) = lay.cell(0);
            let (_, _, w1, h1) = lay.cell(1);
            let (_, _, w2, h2) = lay.cell(2);
            assert!(h0 > w0 && h0 >= 1.4 * h1, "{scr} panel 1 tall {w0}x{h0}");
            assert!(w1 >= 1.7 * h1 && w1 > w2 && w2 > h2, "{scr} panel 2 wide {w1}x{h1}, panel 3 {w2}x{h2}");
            assert!(lay.h >= 48.0, "{scr} {ry} row {}", lay.h);
            // Even gutters: every gap between cells (and to the frame) is STRIP_GUTTER.
            let inner = lay.frame_w() - 2.0 * STRIP_FRAME;
            let mut x = 0.0;
            for k in 0..lay.n {
                let (cx, cy, cw, _) = lay.cell(k);
                assert!((cx - x - STRIP_GUTTER).abs() < 1e-3 && (cy - STRIP_GUTTER).abs() < 1e-3);
                x = cx + cw;
            }
            assert!((inner - x - STRIP_GUTTER).abs() < 1e-3, "{scr} right gutter");
            // The tail keeps the same gutter under the tall panel and closes the L outline.
            let (tx, ty, tw, th) = lay.tail();
            let (cx, cy, cw, ch) = lay.cell(0);
            assert!((tx + tw - STRIP_FRAME - (cx + cw) - STRIP_GUTTER).abs() < 1e-3, "tail right gutter");
            assert!((ty + th - STRIP_FRAME - (cy + ch) - STRIP_GUTTER).abs() < 1.0 + 1e-3, "{scr} bottom gutter {ty} {th} {cy} {ch}");
            // The ALARM caption: below the reticle zone, on screen, clear of the strip, and
            // (from 1280 px up) clear of the health and weapon cards.
            let al = alarm_rect(scr, ry);
            for r in lay.screen_rects() {
                assert!(!rects_overlap(al, zone) && !rects_overlap(al, r), "{scr} {al:?}");
            }
            assert!(al.1 + al.3 <= scr.y + 1e-3 && al.0 >= 0.0, "{scr} {al:?}");
            if scr.x >= 1280.0 {
                let health_card = (22.0, scr.y - 22.0 - 160.0, 306.0, 160.0);
                assert!(!rects_overlap(al, health_card) && !rects_overlap(al, weapon_card), "{scr} {al:?}");
            }
            // G6: the banner is fully on screen at every moment of its life (pop, hold, shrink).
            for i in 0..=64 {
                let a = ALARM_LIFE * i as f32 / 64.0;
                assert_eq!(alarm_offscreen(al, alarm_scale(a), -0.012, 6.0, scr), 0.0, "{scr} t {a}");
            }
        }
        // Slide-in: from fully above the screen to in place in STRIP_IN_S, back up when leaving.
        assert!(strip_slide(0.0, None, 200.0) >= 200.0 + EDGE);
        assert_eq!(strip_slide(STRIP_IN_S, None, 200.0), 0.0);
        assert_eq!(strip_slide(5.0, Some(0.0), 200.0), 0.0);
        assert!(strip_slide(5.0, Some(STRIP_OUT_S), 200.0) >= 200.0 + EDGE);
        // Held at least 1.5 s fully in place (G3), measured in real time.
        assert!(STRIP_HOLD_S >= 1.5 && PANEL_GAP_S * (MAX_PANELS - 1) as f32 + STRIP_HOLD_S - STRIP_IN_S >= 1.5);
    }

    #[test]
    fn recitatif_is_three_lines_and_damage_ticks_point_at_the_shooter() {
        // G6: title + current objective + progress, whatever the number of objectives.
        let objs: Vec<(String, bool, bool)> = vec![
            ("Climb to the bougainvillea terrace above the pool house".into(), true, false),
            ("Lift the opal necklace from the safe".into(), false, false),
            ("Photograph the guest list".into(), false, true),
            ("Leave no guard alarmed".into(), false, true),
            ("Swap the necklace for the paste copy".into(), false, false),
        ];
        let l = recit_lines(&objs, false);
        assert_eq!(l.len(), 2);
        assert!(l[0].contains("LIFT THE OPAL NECKLACE") && l[1].contains("1/3") && l[1].contains("+2 BONUS"), "{l:?}");
        assert!(l.iter().all(|s| s.chars().count() <= RECIT_CHARS + 4), "{l:?}");
        assert!(!l.iter().any(|s| s.contains("ALARM")));
        let all: Vec<(String, bool, bool)> = objs.iter().map(|o| (o.0.clone(), true, o.2)).collect();
        assert!(recit_lines(&all, true)[0].contains("\u{2714} REACH THE EXTRACTION POINT"));
        assert!(ellipsize("CLIMB TO THE BOUGAINVILLEA TERRACE ABOVE THE POOL HOUSE", RECIT_CHARS).chars().count() <= RECIT_CHARS);
        assert!(recit_title("Villa Les Mouettes", 1959).starts_with("VILLA LES MOUETTES"));
        // Damage tick: a shooter dead ahead -> up; to the right -> right; behind -> down.
        let yaw = 0.3f32;
        let fwd = Vec3::new(-yaw.sin(), 0.0, -yaw.cos());
        let right = Vec3::new(yaw.cos(), 0.0, -yaw.sin());
        assert!(screen_bearing_deg(dmg_dir(fwd * 10.0, yaw)).abs() < 0.5);
        assert!((screen_bearing_deg(dmg_dir(right * 10.0, yaw)) - 90.0).abs() < 0.5);
        assert!((screen_bearing_deg(dmg_dir(-fwd * 10.0, yaw)).abs() - 180.0).abs() < 0.5);
        let scr = Vec2::new(1600.0, 900.0);
        let c = Vec2::new(800.0, 300.0);
        for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
            let p = dmg_tick_pos(c, d, scr);
            assert!(p.x >= 0.0 && p.x <= scr.x && p.y >= 0.0 && p.y <= scr.y, "{p}");
            assert!(!rects_overlap((p.x - 22.0, p.y - 22.0, 44.0, 44.0), centre_zone_at(scr, 0.333)), "tick clear of the reticle zone {p}");
        }
        assert!(dmg_pulse(0.0) >= 0.45 && dmg_pulse(100.0) <= 1.0);
        let v = damage_rgba(64, 36);
        assert!(v[3] > 200, "rim is solid");
        assert_eq!(v[((18 * 64 + 32) * 4 + 3) as usize], 0, "centre is clear");
    }

    #[test]
    fn speed_lines_stay_on_the_edges() {
        for scr in [Vec2::new(960.0, 540.0), Vec2::new(1600.0, 900.0)] {
            let zone = centre_zone(scr);
            for i in 0..N_SPEED {
                for j in [0.0, 0.5, 1.0] {
                    let (c, ang, len, _) = speed_line(i, N_SPEED, scr, 1.0, j);
                    let d = Vec2::new(ang.cos(), ang.sin());
                    let inner = c - d * len * 0.5;
                    let outer = c + d * len * 0.5;
                    assert!(!rects_overlap((inner.x - 1.0, inner.y - 1.0, 2.0, 2.0), zone), "{scr} line {i}");
                    let on_edge = outer.x.abs() < 1.0 || (outer.x - scr.x).abs() < 1.0 || outer.y.abs() < 1.0 || (outer.y - scr.y).abs() < 1.0;
                    assert!(on_edge, "{outer}");
                }
            }
            assert_eq!(speed_line(3, N_SPEED, scr, 0.0, 0.5).2, 0.0, "no sprint, no lines");
        }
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
    fn textures_have_expected_coverage() {
        let s = splatter_rgba(160, 90, 3);
        let alpha = |x: u32, y: u32| s[((y * 160 + x) * 4 + 3) as usize];
        assert_eq!(alpha(80, 45), 0, "centre stays clear");
        assert_eq!(alpha(0, 0), 255, "corner is inked");
        let st = star_rgba(64);
        assert_eq!(&st[((32 * 64 + 32) * 4) as usize..((32 * 64 + 32) * 4 + 4) as usize], &[255, 226, 60, 255]);
        assert_eq!(st[3], 0);
        let a = disc::arrow_rgba(32);
        assert_eq!(a[((4 * 32 + 16) * 4 + 3) as usize], 255, "tip row inked");
        let c = disc::cone_rgba(64, 30.0);
        assert!(c[((10 * 64 + 32) * 4 + 3) as usize] > 0, "ahead is lit");
        assert_eq!(c[((54 * 64 + 32) * 4 + 3) as usize], 0, "behind is clear");
    }
}
