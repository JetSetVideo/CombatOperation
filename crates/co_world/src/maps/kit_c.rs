//! SETS-C composite prop helpers (tower, mall, medina, range). Owner: SETS-C (wave 2).
//! Use `Kit::prop` / `Kit::glow` underneath; never change `kit.rs` signatures.
//! Everything here is DECORATION (`PropDef`, no collision).
//! Orientation: `yaw` follows the PropDef contract (rot = yaw, pitch, roll; Euler YXZ). A sign or
//! door with yaw `t` faces `n = (sin t, 0, cos t)` and reads along `r = (cos t, 0, -sin t)`.
#[allow(unused_imports)]
use super::kit::*;
use crate::def::PropShape::*;
use co_core::MaterialId::{self, *};
use co_core::Vec3;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Deterministic 0..1 hash (stable dressing without an RNG).
pub fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.0
}

/// Facing normal and reading direction for a yaw.
pub fn frame(yaw: f32) -> (Vec3, Vec3) {
    let (s, c) = yaw.sin_cos();
    (v(s, 0.0, c), v(c, 0.0, -s))
}

/// Yaw whose +Z face looks along `n` (horizontal).
pub fn yaw_of(n: Vec3) -> f32 {
    n.x.atan2(n.z)
}

/// A thin bar between two points lying in the vertical plane of yaw `yaw` (neon strokes, frames).
#[allow(clippy::too_many_arguments)]
pub fn bar(k: &mut Kit, a: Vec3, b: Vec3, yaw: f32, th: f32, depth: f32, col: [f32; 3], glow: f32, tag: &str) -> usize {
    let (_, r) = frame(yaw);
    let d = b - a;
    let dx = d.dot(r);
    let dy = d.y;
    let len = (dx * dx + dy * dy).sqrt();
    let roll = dy.atan2(dx);
    let c = (a + b) * 0.5;
    if glow > 0.0 {
        k.glow(Box, c, v(len + th, th, depth), v(yaw, 0.0, roll), col, glow, tag)
    } else {
        k.prop(Box, c, v(len + th, th, depth), v(yaw, 0.0, roll), col, SheetMetal, tag)
    }
}

/// A beam between two arbitrary 3D points (cables, poles, struts). Local X = a->b.
pub fn beam(k: &mut Kit, a: Vec3, b: Vec3, th: f32, col: [f32; 3], m: MaterialId, tag: &str) -> usize {
    let d = b - a;
    let len = d.length().max(0.01);
    // yaw t maps local X to (cos t, 0, -sin t) => t = atan2(-dz, dx); roll lifts X toward +Y.
    let yaw = (-d.z).atan2(d.x);
    let roll = d.y.atan2(v(d.x, 0.0, d.z).length());
    k.prop(Box, (a + b) * 0.5, v(len, th, th), v(yaw, 0.0, roll), col, m, tag)
}

// ------------------------------------------------------------------ stroke font
type Seg = (f32, f32, f32, f32);

/// Unit-cell strokes (x right, y up, 0..1). Latin glyphs are drawn 0.62 wide.
fn glyph(c: char) -> &'static [Seg] {
    match c {
        'A' => &[(0.0, 0.0, 0.5, 1.0), (0.5, 1.0, 1.0, 0.0), (0.22, 0.4, 0.78, 0.4)],
        'B' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.8, 1.0), (0.8, 1.0, 0.8, 0.5), (0.0, 0.5, 1.0, 0.5), (1.0, 0.5, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'C' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        'D' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.7, 1.0), (0.7, 1.0, 1.0, 0.7), (1.0, 0.7, 1.0, 0.3), (1.0, 0.3, 0.7, 0.0), (0.7, 0.0, 0.0, 0.0)],
        'E' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (0.0, 0.5, 0.8, 0.5), (0.0, 0.0, 1.0, 0.0)],
        'F' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (0.0, 0.5, 0.8, 0.5)],
        'G' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 0.45), (1.0, 0.45, 0.5, 0.45)],
        'H' => &[(0.0, 0.0, 0.0, 1.0), (1.0, 0.0, 1.0, 1.0), (0.0, 0.5, 1.0, 0.5)],
        'I' => &[(0.5, 0.0, 0.5, 1.0)],
        'K' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 0.5, 1.0, 1.0), (0.0, 0.5, 1.0, 0.0)],
        'L' => &[(0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        'M' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 0.5, 0.45), (0.5, 0.45, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0)],
        'N' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)],
        'O' | '0' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'P' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5)],
        'R' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5), (0.4, 0.5, 1.0, 0.0)],
        'S' | '5' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.5), (0.0, 0.5, 1.0, 0.5), (1.0, 0.5, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        'T' => &[(0.0, 1.0, 1.0, 1.0), (0.5, 1.0, 0.5, 0.0)],
        'U' => &[(0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 1.0)],
        'V' => &[(0.0, 1.0, 0.5, 0.0), (0.5, 0.0, 1.0, 1.0)],
        'W' => &[(0.0, 1.0, 0.25, 0.0), (0.25, 0.0, 0.5, 0.6), (0.5, 0.6, 0.75, 0.0), (0.75, 0.0, 1.0, 1.0)],
        'X' => &[(0.0, 0.0, 1.0, 1.0), (0.0, 1.0, 1.0, 0.0)],
        'Y' => &[(0.0, 1.0, 0.5, 0.5), (1.0, 1.0, 0.5, 0.5), (0.5, 0.5, 0.5, 0.0)],
        'Z' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        '1' => &[(0.55, 0.0, 0.55, 1.0), (0.55, 1.0, 0.25, 0.75)],
        '2' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5), (0.0, 0.5, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0)],
        '3' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.2, 0.5, 1.0, 0.5)],
        '4' => &[(0.0, 1.0, 0.0, 0.45), (0.0, 0.45, 1.0, 0.45), (0.75, 1.0, 0.75, 0.0)],
        '6' => &[(1.0, 1.0, 0.0, 1.0), (0.0, 1.0, 0.0, 0.0), (0.0, 0.0, 1.0, 0.0), (1.0, 0.0, 1.0, 0.5), (1.0, 0.5, 0.0, 0.5)],
        '7' => &[(0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 0.4, 0.0)],
        '8' => &[(0.0, 0.0, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0), (0.0, 0.5, 1.0, 0.5)],
        '9' => &[(1.0, 0.5, 0.0, 0.5), (0.0, 0.5, 0.0, 1.0), (0.0, 1.0, 1.0, 1.0), (1.0, 1.0, 1.0, 0.0), (1.0, 0.0, 0.0, 0.0)],
        '-' => &[(0.15, 0.5, 0.85, 0.5)],
        '!' => &[(0.5, 1.0, 0.5, 0.3), (0.5, 0.08, 0.5, 0.0)],
        // --- CJK (full-width cell)
        '一' => &[(0.05, 0.5, 0.95, 0.5)],
        '十' => &[(0.05, 0.55, 0.95, 0.55), (0.5, 1.0, 0.5, 0.0)],
        '三' => &[(0.15, 0.95, 0.85, 0.95), (0.2, 0.5, 0.8, 0.5), (0.05, 0.05, 0.95, 0.05)],
        '工' => &[(0.15, 0.95, 0.85, 0.95), (0.5, 0.95, 0.5, 0.05), (0.05, 0.05, 0.95, 0.05)],
        '王' => &[(0.1, 0.95, 0.9, 0.95), (0.2, 0.5, 0.8, 0.5), (0.05, 0.05, 0.95, 0.05), (0.5, 0.95, 0.5, 0.05)],
        '土' => &[(0.2, 0.6, 0.8, 0.6), (0.05, 0.05, 0.95, 0.05), (0.5, 0.05, 0.5, 1.0)],
        '上' => &[(0.45, 0.05, 0.45, 1.0), (0.45, 0.55, 0.85, 0.55), (0.05, 0.05, 0.95, 0.05)],
        '口' => &[(0.15, 0.1, 0.15, 0.85), (0.15, 0.85, 0.85, 0.85), (0.85, 0.85, 0.85, 0.1), (0.85, 0.1, 0.15, 0.1)],
        '日' => &[(0.2, 0.0, 0.2, 1.0), (0.2, 1.0, 0.8, 1.0), (0.8, 1.0, 0.8, 0.0), (0.8, 0.0, 0.2, 0.0), (0.2, 0.5, 0.8, 0.5)],
        '中' => &[(0.1, 0.3, 0.1, 0.78), (0.1, 0.78, 0.9, 0.78), (0.9, 0.78, 0.9, 0.3), (0.9, 0.3, 0.1, 0.3), (0.5, 1.0, 0.5, 0.0)],
        '田' => &[(0.1, 0.05, 0.1, 0.95), (0.1, 0.95, 0.9, 0.95), (0.9, 0.95, 0.9, 0.05), (0.9, 0.05, 0.1, 0.05), (0.1, 0.5, 0.9, 0.5), (0.5, 0.95, 0.5, 0.05)],
        '山' => &[(0.5, 0.0, 0.5, 1.0), (0.1, 0.6, 0.1, 0.0), (0.9, 0.6, 0.9, 0.0), (0.1, 0.0, 0.9, 0.0)],
        '大' => &[(0.05, 0.65, 0.95, 0.65), (0.5, 1.0, 0.5, 0.65), (0.5, 0.65, 0.05, 0.0), (0.5, 0.65, 0.95, 0.0)],
        '人' => &[(0.5, 1.0, 0.1, 0.0), (0.45, 0.6, 0.9, 0.0)],
        '元' => &[(0.25, 0.95, 0.75, 0.95), (0.05, 0.65, 0.95, 0.65), (0.38, 0.65, 0.1, 0.0), (0.62, 0.65, 0.62, 0.05), (0.62, 0.05, 0.95, 0.05)],
        '七' => &[(0.05, 0.55, 0.95, 0.7), (0.4, 1.0, 0.4, 0.1), (0.4, 0.1, 0.95, 0.1)],
        '金' => &[(0.5, 1.0, 0.0, 0.6), (0.5, 1.0, 1.0, 0.6), (0.25, 0.6, 0.75, 0.6), (0.2, 0.35, 0.8, 0.35), (0.5, 0.6, 0.5, 0.0), (0.0, 0.0, 1.0, 0.0), (0.28, 0.25, 0.36, 0.1), (0.72, 0.25, 0.64, 0.1)],
        // wave 3 (M9 eye-level street signs): 入 (entrance), 行 (goldsmith 金行), 道 (road)
        '入' => &[(0.3, 0.95, 0.55, 0.82), (0.55, 0.82, 0.1, 0.0), (0.5, 0.62, 0.95, 0.0)],
        '行' => &[(0.25, 1.0, 0.05, 0.8), (0.28, 0.75, 0.02, 0.48), (0.17, 0.6, 0.17, 0.0), (0.45, 0.9, 0.95, 0.9), (0.4, 0.62, 1.0, 0.62), (0.78, 0.62, 0.78, 0.0), (0.78, 0.0, 0.66, 0.1)],
        '道' => &[
            (0.06, 0.95, 0.16, 0.85),
            (0.04, 0.62, 0.18, 0.62),
            (0.18, 0.62, 0.18, 0.15),
            (0.18, 0.15, 0.34, 0.02),
            (0.34, 0.02, 1.0, 0.02),
            (0.48, 1.0, 0.54, 0.9),
            (0.86, 1.0, 0.8, 0.9),
            (0.36, 0.88, 1.0, 0.88),
            (0.45, 0.76, 0.45, 0.2),
            (0.45, 0.76, 0.9, 0.76),
            (0.9, 0.76, 0.9, 0.2),
            (0.45, 0.2, 0.9, 0.2),
            (0.45, 0.57, 0.9, 0.57),
            (0.45, 0.38, 0.9, 0.38),
        ],
        '茶' => &[(0.05, 0.85, 0.95, 0.85), (0.3, 1.0, 0.3, 0.72), (0.7, 1.0, 0.7, 0.72), (0.5, 0.72, 0.05, 0.45), (0.5, 0.72, 0.95, 0.45), (0.2, 0.35, 0.8, 0.35), (0.5, 0.45, 0.5, 0.0), (0.5, 0.3, 0.2, 0.08), (0.5, 0.3, 0.8, 0.08)],
        '港' => &[
            (0.05, 0.9, 0.15, 0.8),
            (0.0, 0.58, 0.12, 0.5),
            (0.0, 0.02, 0.2, 0.42),
            (0.3, 0.82, 1.0, 0.82),
            (0.25, 0.62, 1.0, 0.62),
            (0.45, 1.0, 0.45, 0.55),
            (0.8, 1.0, 0.8, 0.55),
            (0.45, 0.55, 0.3, 0.42),
            (0.8, 0.55, 0.95, 0.42),
            (0.4, 0.38, 0.85, 0.38),
            (0.85, 0.38, 0.85, 0.22),
            (0.85, 0.22, 0.4, 0.22),
            (0.4, 0.38, 0.4, 0.0),
            (0.4, 0.0, 0.95, 0.0),
        ],
        _ => &[],
    }
}

fn is_cjk(c: char) -> bool {
    (c as u32) > 0x2E80
}

fn glyph_w(ch: char, h: f32) -> f32 {
    if is_cjk(ch) {
        h
    } else if ch == ' ' {
        h * 0.4
    } else if matches!(ch, 'I' | '1' | '!') {
        h * 0.3
    } else {
        h * 0.62
    }
}

/// Neon lettering. `c` = centre of the text block, `h` = glyph height. Vertical text stacks
/// downward (Hong Kong blade signs). `board` = dark backing panel colour (adds a neon outline).
/// Returns the number of props added.
#[allow(clippy::too_many_arguments)]
pub fn neon(k: &mut Kit, text: &str, c: Vec3, yaw: f32, h: f32, col: [f32; 3], glow: f32, vertical: bool, board: Option<[f32; 3]>) -> usize {
    let n0 = k.l.props.len();
    let (n, r) = frame(yaw);
    let th = (h * 0.09).max(0.035);
    let gap = h * 0.28;
    let chars: Vec<char> = text.chars().collect();
    let cnt = chars.len() as f32;
    let (tw, tht) = if vertical {
        (chars.iter().map(|&ch| glyph_w(ch, h)).fold(0.0, f32::max), cnt * h + (cnt - 1.0).max(0.0) * gap)
    } else {
        (chars.iter().map(|&ch| glyph_w(ch, h)).sum::<f32>() + (cnt - 1.0).max(0.0) * gap, h)
    };
    if let Some(bc) = board {
        let m = h * 0.45;
        k.prop(Box, c - n * 0.06, v(tw + 2.0 * m, tht + 2.0 * m, 0.08), v(yaw, 0.0, 0.0), bc, SheetMetal, "sign board");
    }
    let origin = c + n * 0.03 - r * (tw * 0.5) + Vec3::Y * (tht * 0.5);
    let mut cur = 0.0;
    // wave 3: strokes carry the text (`neon:<TEXT>`) so VERIFY's worldprobe can list every sign of a level
    let tag = format!("neon:{text}");
    for &ch in &chars {
        let w = glyph_w(ch, h);
        let base = if vertical { origin + r * ((tw - w) * 0.5) - Vec3::Y * (cur + h) } else { origin + r * cur - Vec3::Y * h };
        for &(x0, y0, x1, y1) in glyph(ch) {
            let a = base + r * (x0 * w) + Vec3::Y * (y0 * h);
            let b = base + r * (x1 * w) + Vec3::Y * (y1 * h);
            bar(k, a, b, yaw, th, 0.05, col, glow, &tag);
        }
        cur += if vertical { h + gap } else { w + gap };
    }
    k.l.props.len() - n0
}

/// Neon tube outline (rectangle `w` x `h` centred on `c`) in the plane of yaw `yaw`.
#[allow(clippy::too_many_arguments)]
pub fn neon_frame(k: &mut Kit, c: Vec3, yaw: f32, w: f32, h: f32, th: f32, col: [f32; 3], glow: f32) {
    let (n, r) = frame(yaw);
    let (hw, hh) = (w * 0.5, h * 0.5);
    let o = c + n * 0.03;
    for (x0, y0, x1, y1) in [(-hw, -hh, hw, -hh), (hw, -hh, hw, hh), (hw, hh, -hw, hh), (-hw, hh, -hw, -hh)] {
        bar(k, o + r * x0 + Vec3::Y * y0, o + r * x1 + Vec3::Y * y1, yaw, th, 0.04, col, glow, "neon frame");
    }
}

// ------------------------------------------------------------------ flags and banners
/// Union flag flat on a wall/pole face. `c` centre, `w` width (height = w/2).
pub fn union_flag(k: &mut Kit, c: Vec3, yaw: f32, w: f32) {
    let n = frame(yaw).0;
    let h = w * 0.5;
    let (blue, red, white) = ([0.05, 0.14, 0.42], [0.80, 0.07, 0.12], [0.96, 0.96, 0.94]);
    k.prop(Box, c, v(w, h, 0.03), v(yaw, 0.0, 0.0), blue, Fabric, "union flag");
    let d = (h / w).atan();
    let diag = (w * w + h * h).sqrt();
    for s in [d, -d] {
        k.prop(Box, c + n * 0.02, v(diag, h * 0.2, 0.02), v(yaw, 0.0, s), white, Fabric, "union flag");
        k.prop(Box, c + n * 0.03, v(diag, h * 0.07, 0.02), v(yaw, 0.0, s), red, Fabric, "union flag");
    }
    k.prop(Box, c + n * 0.04, v(w, h * 0.33, 0.02), v(yaw, 0.0, 0.0), white, Fabric, "union flag");
    k.prop(Box, c + n * 0.04, v(h * 0.33, h, 0.02), v(yaw, 0.0, 0.0), white, Fabric, "union flag");
    k.prop(Box, c + n * 0.05, v(w, h * 0.2, 0.02), v(yaw, 0.0, 0.0), red, Fabric, "union flag");
    k.prop(Box, c + n * 0.05, v(h * 0.2, h, 0.02), v(yaw, 0.0, 0.0), red, Fabric, "union flag");
}

/// Hong Kong SAR flag (red field, white five-petal bauhinia).
pub fn sar_flag(k: &mut Kit, c: Vec3, yaw: f32, w: f32) {
    let (n, r) = frame(yaw);
    let h = w * 0.66;
    k.prop(Box, c, v(w, h, 0.03), v(yaw, 0.0, 0.0), [0.86, 0.06, 0.10], Fabric, "sar flag");
    for i in 0..5 {
        let a = i as f32 * TAU / 5.0 + 0.3;
        let p = c + n * 0.03 + (r * a.cos() + Vec3::Y * a.sin()) * (h * 0.17);
        k.prop(Sphere, p, v(h * 0.3, h * 0.13, 0.02), v(yaw, 0.0, a), [0.98, 0.98, 0.96], Fabric, "sar flag");
    }
}

/// Long vertical red banner with gold lettering (handover eve: "七一", "1997").
pub fn banner(k: &mut Kit, c: Vec3, yaw: f32, text: &str, h: f32) {
    let n = frame(yaw).0;
    let len = text.chars().count() as f32 * h * 1.3 + h * 0.6;
    k.prop(Box, c, v(h * 1.5, len, 0.03), v(yaw, 0.0, 0.0), [0.78, 0.05, 0.08], Fabric, "banner");
    k.prop(Box, c + Vec3::Y * (len * 0.5 + 0.05), v(h * 1.8, 0.08, 0.08), v(yaw, 0.0, 0.0), [0.85, 0.65, 0.20], Wood, "banner rod");
    neon(k, text, c + n * 0.02, yaw, h, [1.0, 0.82, 0.25], 1.2, true, None);
}

// ------------------------------------------------------------------ city furniture
/// Office tower backdrop block with lit-window bands on the face looking along `n`.
#[allow(clippy::too_many_arguments)]
pub fn skyscraper(k: &mut Kit, x: f32, z: f32, w: f32, h: f32, n: Vec3, body: [f32; 3], lit: [f32; 3], seed: u32) {
    let yaw = yaw_of(n);
    let (_, r) = frame(yaw);
    k.prop(Box, v(x, h * 0.5, z), v(w, h, w), v(yaw, 0.0, 0.0), body, Concrete, "skyline");
    let rows = ((h - 6.0) / 7.0).floor().max(1.0) as u32;
    let mut lit_n = 0;
    for i in 0..rows {
        if hash(seed * 31 + i) < 0.45 || lit_n >= 2 {
            continue;
        }
        lit_n += 1;
        let y = 5.0 + i as f32 * 7.0 + 2.0;
        let span = w * (0.35 + 0.55 * hash(seed * 17 + i));
        let off = (hash(seed * 13 + i) - 0.5) * (w - span);
        k.glow(Box, v(x, y, z) + n * (w * 0.5 + 0.05) + r * off, v(span, 1.4, 0.1), v(yaw, 0.0, 0.0), lit, 1.6, "lit window");
    }
    k.glow(Sphere, v(x, h + 1.2, z), v(2.4, 2.4, 2.4), Vec3::ZERO, [1.0, 0.15, 0.10], 3.5, "beacon");
}

/// String of glowing bulbs hanging between `a` and `b` with `sag` metres of droop.
pub fn string_lights(k: &mut Kit, a: Vec3, b: Vec3, n: usize, sag: f32, cols: &[[f32; 3]], size: f32) {
    for i in 0..n {
        let t = (i as f32 + 0.5) / n as f32;
        let p = a.lerp(b, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t));
        k.glow(Sphere, p, Vec3::splat(size), Vec3::ZERO, cols[i % cols.len()], 2.5, "string light");
    }
}

/// Christmas tree (stacked cones, glowing baubles, star, presents).
pub fn xmas_tree(k: &mut Kit, base: Vec3, h: f32) {
    k.prop(Cylinder, base + Vec3::Y * (h * 0.06), v(h * 0.08, h * 0.12, h * 0.08), Vec3::ZERO, [0.40, 0.25, 0.15], Wood, "xmas trunk");
    for (i, f) in [(0, 0.62f32), (1, 0.48), (2, 0.34), (3, 0.2)] {
        let y = h * (0.28 + 0.19 * i as f32);
        k.prop(Cone, base + Vec3::Y * y, v(h * f, h * 0.32, h * f), Vec3::ZERO, [0.10, 0.42, 0.22], Wood, "xmas tree");
    }
    let cols = [[1.0, 0.15, 0.15], [1.0, 0.85, 0.20], [0.25, 0.55, 1.0], [1.0, 1.0, 0.95]];
    let nb = ((h * 2.2) as u32).clamp(6, 14);
    for i in 0..nb {
        let t = i as f32 / nb as f32;
        let y = h * (0.16 + 0.70 * t);
        // radius of the cone stack at this height (max over the tiers), baubles sit on the skin
        let mut rad: f32 = 0.0;
        for (ti, f) in [0.62f32, 0.48, 0.34, 0.2].into_iter().enumerate() {
            let bottom = h * (0.28 + 0.19 * ti as f32) - h * 0.16;
            let u = (y - bottom) / (h * 0.32);
            if (0.0..=1.0).contains(&u) {
                rad = rad.max(h * f * 0.5 * (1.0 - u));
            }
        }
        let rad = rad * 0.97;
        let a = i as f32 * 2.4;
        k.glow(Sphere, base + v(a.sin() * rad, y, a.cos() * rad), Vec3::splat(h * 0.045), Vec3::ZERO, cols[i as usize % 4], 2.8, "bauble");
    }
    let top = base + Vec3::Y * h;
    for roll in [0.0f32, FRAC_PI_2, PI * 0.25, -PI * 0.25] {
        k.glow(Box, top, v(h * 0.12, h * 0.025, h * 0.025), v(0.0, 0.0, roll), [1.0, 0.85, 0.3], 4.0, "xmas star");
    }
    for (i, (dx, dz)) in [(0.35f32, 0.2f32), (-0.3, 0.3), (0.1, -0.38), (-0.25, -0.2)].into_iter().enumerate() {
        let s = h * (0.07 + 0.02 * i as f32);
        let c = base + v(dx * h, s * 0.5, dz * h);
        let col = [[0.85, 0.10, 0.12], [0.10, 0.45, 0.85], [0.95, 0.80, 0.20], [0.20, 0.65, 0.35]][i];
        k.prop(Box, c, Vec3::splat(s), v(i as f32 * 0.5, 0.0, 0.0), col, Fabric, "present");
        k.prop(Box, c, v(s * 1.02, s * 1.02, s * 0.2), v(i as f32 * 0.5, 0.0, 0.0), [1.0, 0.95, 0.85], Fabric, "ribbon");
    }
}

/// CRT monitor + keyboard on a desk top (`at.y` = desk top), screen facing `yaw`.
pub fn crt(k: &mut Kit, at: Vec3, yaw: f32, screen: [f32; 3]) {
    crt_kb(k, at, yaw, screen, true);
}

/// CRT monitor with an optional keyboard (the keyboard is invisible beyond ~5 m: prop budget).
pub fn crt_kb(k: &mut Kit, at: Vec3, yaw: f32, screen: [f32; 3], keyboard: bool) {
    let n = frame(yaw).0;
    // casing: beige "putty" plastic lit by its own screen (unlit, low emissive) so the night grade cannot turn it
    // navy (V3 vision check: unlit casings read dark blue in the M8 offices)
    k.glow(Box, at + Vec3::Y * 0.2, v(0.42, 0.38, 0.40), v(yaw, 0.0, 0.0), [0.60, 0.56, 0.46], 1.0, "crt");
    k.glow(Box, at + Vec3::Y * 0.21 + n * 0.205, v(0.32, 0.25, 0.01), v(yaw, 0.0, 0.0), screen, 1.3, "crt screen");
    if keyboard {
        k.prop(Box, at + Vec3::Y * 0.015 + n * 0.38, v(0.45, 0.03, 0.16), v(yaw, 0.0, 0.0), [0.78, 0.76, 0.68], Rubber, "keyboard");
    }
}

/// Office swivel chair (post + seat disc + back), facing `yaw`.
pub fn chair(k: &mut Kit, at: Vec3, yaw: f32, col: [f32; 3]) {
    let n = frame(yaw).0;
    k.prop(Cylinder, at + Vec3::Y * 0.25, v(0.08, 0.5, 0.08), Vec3::ZERO, [0.15, 0.15, 0.16], Steel, "chair");
    k.prop(Cylinder, at + Vec3::Y * 0.48, v(0.5, 0.08, 0.5), Vec3::ZERO, col, Fabric, "chair");
    k.prop(Box, at + Vec3::Y * 0.8 - n * 0.24, v(0.45, 0.55, 0.07), v(yaw, -0.1, 0.0), col, Fabric, "chair");
}

/// Potted plant (office ficus / rooftop geranium).
pub fn pot_plant(k: &mut Kit, at: Vec3, h: f32, pot: [f32; 3], leaf: [f32; 3]) {
    k.prop(Cylinder, at + Vec3::Y * (h * 0.15), v(h * 0.3, h * 0.3, h * 0.3), Vec3::ZERO, pot, Plaster, "pot");
    k.prop(Sphere, at + Vec3::Y * (h * 0.62), v(h * 0.55, h * 0.7, h * 0.55), Vec3::ZERO, leaf, Wood, "plant");
}

/// Street lamp arm + glowing globe on top of an existing post.
pub fn lamp_head(k: &mut Kit, top: Vec3, arm: Vec3, col: [f32; 3]) {
    beam(k, top, top + arm, 0.1, [0.12, 0.12, 0.14], Steel, "lamp arm");
    k.glow(Sphere, top + arm - Vec3::Y * 0.15, v(0.55, 0.35, 0.55), Vec3::ZERO, col, 4.0, "lamp head");
}

/// Satellite dish on a short mast, dish looking along `yaw`, tilted up.
pub fn sat_dish(k: &mut Kit, base: Vec3, yaw: f32, d: f32) {
    let n = frame(yaw).0;
    k.prop(Cylinder, base + Vec3::Y * 0.4, v(0.06, 0.8, 0.06), Vec3::ZERO, [0.55, 0.55, 0.58], Steel, "dish mast");
    let c = base + Vec3::Y * (0.8 + d * 0.3);
    k.prop(Cone, c, v(d, d * 0.45, d), v(yaw, -2.0, 0.0), [0.93, 0.93, 0.90], SheetMetal, "satellite dish");
    let _ = n;
}

/// Striped awning sloping out from a wall face (normal from `yaw`), `w` wide.
pub fn awning(k: &mut Kit, top_mid: Vec3, yaw: f32, w: f32, depth: f32, cols: &[[f32; 3]]) {
    let (n, r) = frame(yaw);
    let stripes = cols.len().max(1) * 2;
    let sw = w / stripes as f32;
    let tilt: f32 = 0.45;
    let c0 = top_mid + n * (depth * 0.5 * tilt.cos()) - Vec3::Y * (depth * 0.5 * tilt.sin());
    for i in 0..stripes {
        let off = -w * 0.5 + sw * (i as f32 + 0.5);
        k.prop(Box, c0 + r * off, v(sw, 0.04, depth), v(yaw, tilt, 0.0), cols[i % cols.len()], Fabric, "awning");
    }
    let lip = top_mid + n * (depth * tilt.cos()) - Vec3::Y * (depth * tilt.sin() + 0.12);
    k.prop(Box, lip, v(w, 0.25, 0.03), v(yaw, 0.0, 0.0), cols[0], Fabric, "awning");
}

/// Horseshoe-arch doorway on a wall face: tiled frame (box + disc) behind a coloured door
/// (box + wider disc => horseshoe). `bottom` = doorway centre on the wall surface at floor level.
pub fn arch_door(k: &mut Kit, bottom: Vec3, yaw: f32, w: f32, h: f32, door: [f32; 3], tile: [f32; 3]) {
    let n = frame(yaw).0;
    let rh = h - w * 0.5; // spring line
    let fw = w + 0.5;
    k.prop(Box, bottom + n * 0.02 + Vec3::Y * (rh * 0.5 + 0.05), v(fw, rh + 0.1, 0.04), v(yaw, 0.0, 0.0), tile, Plaster, "tile frame");
    k.prop(Cylinder, bottom + n * 0.02 + Vec3::Y * rh, v(fw * 1.12, 0.04, fw * 1.12), v(yaw, FRAC_PI_2, 0.0), tile, Plaster, "tile frame");
    k.prop(Box, bottom + n * 0.05 + Vec3::Y * (rh * 0.5), v(w, rh, 0.04), v(yaw, 0.0, 0.0), door, Wood, "door");
    k.prop(Cylinder, bottom + n * 0.05 + Vec3::Y * rh, v(w * 1.16, 0.04, w * 1.16), v(yaw, FRAC_PI_2, 0.0), door, Wood, "door");
}

/// Laundry line between two wall points with hanging clothes.
pub fn laundry(k: &mut Kit, a: Vec3, b: Vec3, seed: u32) {
    beam(k, a, b, 0.02, [0.2, 0.2, 0.2], Rubber, "laundry line");
    let d = b - a;
    let yaw = yaw_of(v(-d.z, 0.0, d.x).normalize_or_zero());
    let cols = [[0.85, 0.20, 0.20], [0.20, 0.45, 0.80], [0.95, 0.85, 0.30], [0.95, 0.95, 0.92], [0.35, 0.65, 0.40], [0.80, 0.40, 0.65]];
    let nn = ((d.length() / 0.9) as usize).clamp(2, 6);
    for i in 0..nn {
        if hash(seed * 7 + i as u32) < 0.25 {
            continue;
        }
        let t = (i as f32 + 0.5) / nn as f32;
        let hgt = 0.5 + 0.4 * hash(seed * 11 + i as u32);
        let p = a.lerp(b, t) - Vec3::Y * (hgt * 0.5 + 0.05);
        k.prop(Box, p, v(0.55, hgt, 0.02), v(yaw, 0.0, 0.0), cols[(seed as usize + i) % cols.len()], Fabric, "laundry");
    }
}

/// Bird cage hanging from `hook` (teahouse): dome, rings, bars, base, bird.
pub fn birdcage(k: &mut Kit, hook: Vec3, col: [f32; 3]) {
    let h = 0.55;
    let top = hook - Vec3::Y * 0.35;
    k.prop(Box, hook - Vec3::Y * 0.17, v(0.02, 0.35, 0.02), Vec3::ZERO, [0.2, 0.2, 0.2], Steel, "cage hook");
    k.prop(Sphere, top - Vec3::Y * 0.05, v(0.42, 0.25, 0.42), Vec3::ZERO, col, Wood, "cage dome");
    for (i, y) in [0.1f32, 0.52].into_iter().enumerate() {
        let s = 0.42 + 0.02 * i as f32;
        k.prop(Torus, top - Vec3::Y * y, v(s, 0.12, s), Vec3::ZERO, col, Wood, "cage ring");
    }
    for i in 0..4 {
        let a = i as f32 * TAU / 4.0 + 0.4;
        k.prop(Box, top + v(a.sin() * 0.19, -h * 0.5, a.cos() * 0.19), v(0.015, h, 0.015), Vec3::ZERO, col, Wood, "cage bar");
    }
    k.prop(Cylinder, top - Vec3::Y * (h + 0.02), v(0.46, 0.05, 0.46), Vec3::ZERO, col, Wood, "cage base");
    k.prop(Sphere, top - Vec3::Y * (h * 0.65), v(0.1, 0.08, 0.14), Vec3::ZERO, [0.95, 0.85, 0.25], Fabric, "bird");
}

/// Chinese paper lantern (glowing red sphere with gold caps + tassel).
pub fn lantern(k: &mut Kit, c: Vec3, s: f32) {
    k.glow(Sphere, c, v(s, s * 0.85, s), Vec3::ZERO, [1.0, 0.18, 0.12], 2.6, "lantern");
    k.prop(Cylinder, c + Vec3::Y * (s * 0.45), v(s * 0.5, s * 0.1, s * 0.5), Vec3::ZERO, [0.9, 0.7, 0.2], Wood, "lantern cap");
    k.prop(Box, c - Vec3::Y * (s * 0.8), v(0.03, s * 0.5, 0.03), Vec3::ZERO, [0.95, 0.75, 0.2], Fabric, "tassel");
}

/// Escalator dressing over an existing step flight going `dir` from `base` (bottom centre),
/// rising `rise` over `run`: glass balustrades, black handrails, steel truss skirts, comb plate.
pub fn escalator_dress(k: &mut Kit, base: Vec3, dir: Dir, w: f32, rise: f32, run: f32) {
    let d = dir.vec();
    let s = dir.side();
    let len = (rise * rise + run * run).sqrt();
    // panel plane contains d and Y: yaw so that its reading axis r == d
    let yaw = (-d.z).atan2(d.x);
    let ang = (rise / run).atan();
    for side in [-1.0f32, 1.0] {
        let off = s * (side * (w * 0.5 + 0.05));
        let mid = base + d * (run * 0.5) + Vec3::Y * (rise * 0.5) + off;
        k.glow(Box, mid + Vec3::Y * 0.55, v(len, 0.9, 0.03), v(yaw, 0.0, ang), [0.55, 0.85, 0.95], 0.35, "escalator glass");
        k.prop(Box, mid + Vec3::Y * 1.05, v(len + 0.6, 0.09, 0.12), v(yaw, 0.0, ang), [0.05, 0.05, 0.06], Rubber, "handrail");
        k.prop(Box, mid - Vec3::Y * 0.35, v(len, 0.7, 0.08), v(yaw, 0.0, ang), [0.70, 0.72, 0.75], SheetMetal, "escalator truss");
    }
    k.prop(Box, base + Vec3::Y * 0.02 - d * 0.4, v(0.8, 0.04, w), v(yaw, 0.0, 0.0), [0.75, 0.75, 0.70], Steel, "comb plate");
    k.prop(Box, base + d * (run + 0.4) + Vec3::Y * (rise + 0.02), v(0.8, 0.04, w), v(yaw, 0.0, 0.0), [0.75, 0.75, 0.70], Steel, "comb plate");
}

/// Cut a rectangular hole `[x0, z0, x1, z1]` into every solid tagged `floor`/`roof`/`gallery`
/// whose top is at `top` (atriums, light wells): each overlapping slab is replaced by up to
/// four pieces around the hole. Returns the number of solids added minus removed.
pub fn cut_slab(k: &mut Kit, top: f32, hole: [f32; 4]) -> i32 {
    let [hx0, hz0, hx1, hz1] = hole;
    let before = k.l.solids.len() as i32;
    let mut keep = Vec::with_capacity(k.l.solids.len());
    let mut add = vec![];
    for s in k.l.solids.drain(..) {
        let lo = s.center - s.size * 0.5;
        let hi = s.center + s.size * 0.5;
        let slab = matches!(s.tag.as_str(), "floor" | "roof" | "gallery");
        let hit = slab && (hi.y - top).abs() < 0.02 && lo.x < hx1 && hi.x > hx0 && lo.z < hz1 && hi.z > hz0;
        if !hit {
            keep.push(s);
            continue;
        }
        let mut parts = vec![];
        if hz0 > lo.z + 0.01 {
            parts.push([lo.x, lo.z, hi.x, hz0]);
        }
        if hz1 < hi.z - 0.01 {
            parts.push([lo.x, hz1, hi.x, hi.z]);
        }
        let (mz0, mz1) = (hz0.max(lo.z), hz1.min(hi.z));
        if hx0 > lo.x + 0.01 {
            parts.push([lo.x, mz0, hx0, mz1]);
        }
        if hx1 < hi.x - 0.01 {
            parts.push([hx1, mz0, hi.x, mz1]);
        }
        for p in parts {
            let mut n = s.clone();
            n.center = v((p[0] + p[2]) * 0.5, s.center.y, (p[1] + p[3]) * 0.5);
            n.size = v(p[2] - p[0], s.size.y, p[3] - p[1]);
            add.push(n);
        }
    }
    k.l.solids = keep;
    k.l.solids.extend(add);
    k.l.solids.len() as i32 - before
}

/// Count props of a level whose tag satisfies `pred` (tests / notes).
pub fn count_tag(l: &crate::def::LevelDef, pred: impl Fn(&str) -> bool) -> usize {
    l.props.iter().filter(|p| pred(&p.tag)).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{HEADROOM, STEP_UP};
    use crate::def::LevelDef;
    use crate::maps::level;

    fn blocked(l: &LevelDef, p: Vec3) -> Option<String> {
        for s in l.solids.iter().filter(|s| !matches!(s.tag.as_str(), "stairs" | "ladder" | "escalator" | "steps")) {
            let h = s.size * 0.5 + v(0.2, 0.0, 0.2);
            let lo = s.center.y - s.size.y * 0.5;
            let hi = s.center.y + s.size.y * 0.5;
            if (p.x - s.center.x).abs() < h.x && (p.z - s.center.z).abs() < h.z && lo < p.y + HEADROOM && hi > p.y + STEP_UP {
                return Some(format!("{} {:?} c{:?} s{:?}", s.tag, s.material, s.center, s.size));
            }
        }
        None
    }

    /// F12 closure: M10 has three distinct ways north — street, west roofs, east roofs —
    /// each reaches the end terrace on the walk grid with only its own corridor allowed.
    #[test]
    fn m10_three_routes_reach_the_end() {
        use crate::analysis::WalkGrid;
        let l = level(10).unwrap();
        let g = WalkGrid::build(&l);
        let s = g.nearest(l.player_spawn).unwrap();
        let e = g.nearest(l.end_zone.center().with_y(l.end_zone.min.y)).unwrap();
        let routes: [(&str, std::boxed::Box<dyn Fn(Vec3) -> bool>); 3] = [
            ("street", std::boxed::Box::new(|p: Vec3| p.y < 0.6 || p.z < -50.0)),
            ("west roofs", std::boxed::Box::new(|p: Vec3| p.z > 56.0 || (p.x <= -0.6 && p.y > 3.0))),
            ("east roofs", std::boxed::Box::new(|p: Vec3| p.z > 18.0 || (p.x >= 0.6 && p.y > 3.0) || (p.z < -62.0 && p.y > 3.0))),
        ];
        let mut ok = 0;
        for (name, allow) in routes.iter() {
            let mut dist = vec![u32::MAX; g.nodes.len()];
            let mut q = std::collections::VecDeque::new();
            dist[s as usize] = 0;
            q.push_back(s);
            let mut nb = vec![];
            while let Some(n) = q.pop_front() {
                nb.clear();
                g.neighbours(n, &mut nb);
                for &(m, _) in &nb {
                    if dist[m as usize] == u32::MAX && allow(g.pos(m)) {
                        dist[m as usize] = dist[n as usize] + 1;
                        q.push_back(m);
                    }
                }
            }
            let d = dist[e as usize];
            println!("M10 route {name}: {}", if d == u32::MAX { "BLOCKED".to_string() } else { format!("reaches the end in {d} cells (~{:.0} m)", d as f32 * 0.5) });
            if d != u32::MAX {
                ok += 1;
            }
        }
        assert_eq!(ok, 3, "M10 needs 3 routes to the end");
    }

    /// Wave 4 (H9) closure: walk-grid BFS from the spawn inside a corridor `allow`; returns the cell count to the
    /// node nearest `goal` (None = unreachable) and that node's position.
    fn bfs_to(l: &LevelDef, allow: impl Fn(Vec3) -> bool, goal: Vec3) -> (Option<u32>, Vec3) {
        use crate::analysis::WalkGrid;
        let g = WalkGrid::build(l);
        let s = g.nearest(l.player_spawn).unwrap();
        let e = g.nearest(goal).unwrap();
        let mut dist = vec![u32::MAX; g.nodes.len()];
        let mut q = std::collections::VecDeque::new();
        dist[s as usize] = 0;
        q.push_back(s);
        let mut nb = vec![];
        while let Some(n) = q.pop_front() {
            nb.clear();
            g.neighbours(n, &mut nb);
            for &(m, _) in &nb {
                if dist[m as usize] == u32::MAX && allow(g.pos(m)) {
                    dist[m as usize] = dist[n as usize] + 1;
                    q.push_back(m);
                }
            }
        }
        let d = dist[e as usize];
        ((d != u32::MAX).then_some(d), g.pos(e))
    }

    /// H9 (J30 #5): on M10 walking STRAIGHT ahead from the spawn (a 1.2 m corridor on the spawn x, what the jury
    /// reel does) climbs the street stair onto the terrace walk at roof height (y 4) by z 52.
    #[test]
    fn m10_spawn_line_climbs_to_the_roofs() {
        let l = level(10).unwrap();
        let x = l.player_spawn.x;
        let (d, at) = bfs_to(&l, |p| (p.x - x).abs() <= 0.6, v(x, 4.0, 52.0));
        println!("M10 spawn line -> terrace walk: {d:?} cells, goal node {at:?}, spawn {:?}", l.player_spawn);
        assert!(d.is_some() && at.y > 3.9, "M10: the spawn line must reach the roof-height terrace walk");
    }

    /// H9 (J30 "balconies are scenery"): on M9 the street escalator + podium deck reach the L1 gallery WITHOUT the
    /// ground-floor entrance (corridor = street side z > 30.5, or anything at y > 4.5).
    #[test]
    fn m9_podium_escalator_reaches_l1() {
        let l = level(9).unwrap();
        let (d, at) = bfs_to(&l, |p| p.z > 30.5 || p.y > 4.5, v(0.0, 5.0, 20.0));
        println!("M9 street -> podium escalator -> L1 gallery: {d:?} cells, goal node {at:?}");
        assert!(d.is_some() && (at.y - 5.0).abs() < 0.3, "M9: podium escalator must lead onto the L1 gallery");
    }

    /// F3 closure numbers for SETS-C levels (print with --nocapture) + budgets.
    #[test]
    fn sets_c_budgets() {
        for id in [0u32, 8, 9, 10] {
            let l = level(id).unwrap();
            let glow = l.props.iter().filter(|p| p.emissive > 0.0).count();
            println!(
                "SETS-C level {id} {}: solids {} props {} (glowing {}) lights {} shadow {}",
                l.name,
                l.solids.len(),
                l.props.len(),
                glow,
                l.lights.len(),
                l.lights.iter().filter(|x| x.shadows).count()
            );
            let mut hist: std::collections::BTreeMap<&str, usize> = Default::default();
            for p in &l.props {
                *hist.entry(p.tag.as_str()).or_default() += 1;
            }
            let mut hv: Vec<_> = hist.into_iter().collect();
            hv.sort_by(|a, b| b.1.cmp(&a.1));
            println!("  top tags: {:?}", &hv[..hv.len().min(14)]);
            // wave 5 (SETS5): +40 solids for the D1 altitude pieces
            assert!(l.solids.len() <= 440, "{}: {} solids", l.name, l.solids.len());
            // wave 3: 600 -> 700. world.rs dedups prop materials by (colour, emissive, material) and every prop
            // shares one unit mesh per shape, so Bevy batches same-colour props; G8 dressing needs the room.
            // wave 4 (H9): 700 -> 760 for the M9 podium escalator + M10 terrace walk dressing (M5 runs 930+ props).
            // wave 5 (SETS5): 760 -> 1100 (skill budget) for the D2 sky / mid / near layers.
            assert!(l.props.len() <= 1100, "{}: {} props", l.name, l.props.len());
            for p in &l.props {
                assert!(p.size.is_finite() && p.center.is_finite() && p.rot.is_finite(), "{}: bad prop {}", l.name, p.tag);
            }
        }
    }

    /// The scripted mission-8 run (`mission_8_run.json`, CAMPAIGN routegen) must stay walkable:
    /// no waypoint and no straight same-floor leg may run into a solid.
    #[test]
    fn mission_8_run_route_not_blocked() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../co_game/scenarios/mission_8_run.json");
        let Ok(txt) = std::fs::read_to_string(path) else { return };
        let j: serde_json::Value = serde_json::from_str(&txt).unwrap();
        let l = level(8).unwrap();
        let f = |x: &serde_json::Value| x.as_f64().unwrap() as f32;
        let pts: Vec<Vec3> = j["keys"].as_array().unwrap().iter().filter_map(|k| k.get("goto")).map(|g| v(f(&g[0]), f(&g[1]), f(&g[2]))).collect();
        assert!(pts.len() > 20);
        let mut bad = vec![];
        for w in pts.windows(2) {
            if (w[0].y - w[1].y).abs() > 0.05 {
                continue; // stair legs: endpoints only
            }
            let n = ((w[1] - w[0]).length() / 0.2).ceil().max(1.0) as usize;
            for i in 0..=n {
                let p = w[0].lerp(w[1], i as f32 / n as f32);
                if let Some(s) = blocked(&l, p) {
                    bad.push(format!("{:?}->{:?} at {:?}: {s}", w[0], w[1], p));
                    break;
                }
            }
        }
        for p in &pts {
            if let Some(s) = blocked(&l, *p) {
                bad.push(format!("waypoint {:?}: {s}", p));
            }
        }
        assert!(bad.is_empty(), "{} blocked:\n{}", bad.len(), bad.join("\n"));
    }
}
