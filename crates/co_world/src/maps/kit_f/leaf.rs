//! Door leaves by era. SWITCH turns the door's entity, `plugins/world.rs` puts these parts on it as one mesh.
use super::*;
use std::f32::consts::FRAC_PI_2;

/// One part of a leaf in the leaf's own frame: origin at its centre, +x from the hinge to the handle, +y up, +-z the two faces.
#[derive(Clone, Debug, PartialEq)]
pub struct LeafPart {
    pub shape: PropShape,
    pub center: Vec3,
    pub size: Vec3,
    pub rot: Vec3,
    /// Linear.
    pub color: Rgb,
    pub material: MaterialId,
}

/// Yaw that brings the leaf's +x onto the world direction from hinge to handle: +X or +Z.
pub fn leaf_yaw(size: Vec3) -> f32 {
    if size.x >= size.z {
        0.0
    } else {
        -FRAC_PI_2
    }
}

/// Parts of the leaf of door `id` (empty if there is no such door).
pub fn leaf(l: &LevelDef, id: u32, rows: Rows) -> Vec<LeafPart> {
    let Some(d) = l.interactives.iter().find(|i| i.id == id && i.kind == InteractiveKind::Door) else { return vec![] };
    let x = if rows.f3 { vary(seed_at(l.mission_id, d.center)) } else { PLAIN };
    leaf_parts(&style(l.mission_id), d.size.x.max(d.size.z), d.size.y, &x)
}

/// `w` x `h` metres. Nothing leaves that rectangle; the plate stays within 5 cm of the middle plane, the handle within 13 cm.
pub fn leaf_parts(st: &FrameStyle, w: f32, h: f32, x: &Vary) -> Vec<LeafPart> {
    use MaterialId::*;
    let mut out: Vec<LeafPart> = Vec::new();
    let mut add = |shape, center: Vec3, size: Vec3, rot: Vec3, c: Rgb, material| out.push(LeafPart { shape, center, size, rot, color: srgb(c[0], c[1], c[2]), material });
    use PropShape::{Box as Bx, Cone, Cylinder, Sphere, Torus};
    let (hw, hh) = (w * 0.5, h * 0.5);
    let col = x.tint(st.leaf, st.wear);
    let dark = col.map(|c| c * 0.74);
    let light = col.map(|c| (c * 1.12).min(1.0));
    let iron = st.iron;
    let zero = Vec3::ZERO;
    let across = v(0.0, FRAC_PI_2, 0.0); // a cylinder or ring that looks at the reader
    match st.leaf_kind {
        LeafKind::Planks | LeafKind::Studs => {
            let pw = w / 6.0;
            for i in 0..6 {
                let t = 1.0 + (x.r(i) - 0.5) * 0.24;
                add(Bx, v(-hw + pw * (i as f32 + 0.5), 0.0, 0.0), v(pw - 0.012, h, 0.06), zero, col.map(|c| c * t), Wood);
            }
            add(Bx, zero, v(w - 0.02, h - 0.02, 0.036), zero, dark.map(|c| c * 0.6), Wood);
            if st.leaf_kind == LeafKind::Planks {
                for y in [-0.68, 0.0, 0.68] {
                    add(Bx, v(-0.09, y * hh, 0.0), v(w - 0.18, 0.085, 0.082), zero, iron, Steel);
                    add(Cone, v(hw - 0.13, y * hh, 0.0), v(0.13, 0.12, 0.082), v(0.0, 0.0, -FRAC_PI_2), iron, Steel);
                }
            } else {
                for i in 0..20 {
                    let (r, k) = ((i / 4) as f32, (i % 4) as f32);
                    add(Sphere, v(-hw + 0.13 + (w - 0.26) * k / 3.0, -hh + 0.2 + (h - 0.4) * r / 4.0, 0.0), v(0.075, 0.075, 0.10), zero, iron, Steel);
                }
            }
        }
        LeafKind::Panels | LeafKind::French => {
            let s = 0.12;
            for sg in [-1.0f32, 1.0] {
                add(Bx, v(sg * (hw - s * 0.5), 0.0, 0.0), v(s, h, 0.06), zero, col, st.mat);
            }
            for (y, t) in [(-hh + 0.13, 0.26), (-0.12, 0.13), (hh - 0.07, 0.14)] {
                add(Bx, v(0.0, y, 0.0), v(w - 2.0 * s, t, 0.06), zero, col, st.mat);
            }
            for (i, (a, b)) in [(-hh + 0.26, -0.185), (-0.055, hh - 0.14)].into_iter().enumerate() {
                let (mid, ph, pw) = ((a + b) * 0.5, b - a, w - 2.0 * s);
                if st.leaf_kind == LeafKind::French && i == 1 {
                    // the pane is opaque on purpose: a shut door blocks sight, so it must not look like a window
                    add(Bx, v(0.0, mid, 0.0), v(pw, ph, 0.012), zero, [0.56, 0.72, 0.78], Glass);
                    if st.year < 1980 {
                        for k in 1..3 {
                            add(Bx, v(0.0, a + ph * k as f32 / 3.0, 0.0), v(pw, 0.035, 0.054), zero, col, st.mat);
                        }
                        add(Bx, v(0.0, mid, 0.0), v(0.035, ph, 0.034), zero, col, st.mat);
                    }
                    for (dx, len) in [(-0.12, 0.55), (-0.02, 0.32)] {
                        add(Bx, v(dx, mid + 0.1, 0.0), v(0.022, ph * len, 0.018), v(0.0, 0.0, -0.45), [0.90, 0.96, 0.97], Glass);
                    }
                } else {
                    add(Bx, v(0.0, mid, 0.0), v(pw, ph, 0.022), zero, dark, st.mat);
                    add(Bx, v(0.0, mid, 0.0), v(pw - 0.14, ph - 0.14, 0.044), zero, light, st.mat);
                }
            }
        }
        LeafKind::Sheet => {
            add(Bx, zero, v(w, h, 0.044), zero, col, SheetMetal);
            for y in [-0.80f32, -0.28, 0.80] {
                add(Bx, v(0.0, y * hh, 0.0), v(w - 0.12, 0.05, 0.068), zero, light, SheetMetal);
            }
            for sg in [-1.0f32, 1.0] {
                add(Bx, v(sg * (hw - 0.03), 0.0, 0.0), v(0.06, h, 0.074), zero, light, SheetMetal);
            }
            add(Bx, v(0.0, 0.50, 0.0), v(0.42, 0.18, 0.066), zero, dark, Steel);
            add(Bx, v(0.0, 0.50, 0.0), v(0.34, 0.10, 0.088), zero, [0.52, 0.66, 0.70], Glass);
            // rust creeps up from the floor
            for i in 0..x.patches {
                let t = 0.12 + 0.16 * x.r(40 + i);
                add(Bx, v(-hw + 0.2 + (w - 0.4) * x.r(44 + i), -hh + t * 0.5, 0.0), v(0.16, t, 0.056), zero, [0.44, 0.25, 0.14], SheetMetal);
            }
        }
        LeafKind::Hatch | LeafKind::Blast => {
            add(Bx, zero, v(w, h, 0.05), zero, col, Steel);
            add(Bx, zero, v(w - 0.2, h - 0.2, 0.072), zero, light, Steel);
            for y in [-0.62f32, 0.62] {
                add(Bx, v(0.0, y * hh, 0.0), v(w - 0.06, 0.10, 0.094), zero, dark, Steel);
            }
            if st.leaf_kind == LeafKind::Blast {
                let bw = (w - 0.24) / 6.0;
                for i in 0..6 {
                    let c = if i % 2 == 0 { [0.93, 0.72, 0.12] } else { [0.10, 0.10, 0.11] };
                    add(Bx, v(-hw + 0.12 + bw * (i as f32 + 0.5), -hh + 0.24, 0.0), v(bw, 0.16, 0.092), zero, c, Steel);
                }
            }
            for (sx, sy) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
                add(Cylinder, v(sx * (hw - 0.05), sy * (hh - 0.05), 0.0), v(0.06, 0.08, 0.06), across, dark, Steel);
            }
        }
        LeafKind::Bamboo => {
            let pw = w / 9.0;
            for i in 0..9 {
                let t = 1.0 + (x.r(i) - 0.5) * 0.3;
                add(Cylinder, v(-hw + pw * (i as f32 + 0.5), 0.02 * (x.r(20 + i) - 0.5), 0.0), v(pw * 0.86, h - 0.03, 0.07), zero, col.map(|c| (c * t).min(1.0)), Wood);
            }
            for y in [-0.72f32, 0.05, 0.76] {
                add(Bx, v(0.0, y * hh, 0.0), v(w, 0.06, 0.09), zero, dark, Wood);
            }
            add(Bx, v(0.0, 0.42 * hh, 0.0), v(w * 0.7, 0.55, 0.078), zero, x.tint([0.62, 0.30, 0.20], 1.0), Fabric);
        }
    }
    // knuckles of the hinges on the low end
    for y in [-0.7f32, 0.7] {
        add(Cylinder, v(-hw + 0.02, y * hh, 0.0), v(0.035, 0.16, 0.10), zero, iron, Steel);
    }
    // handle on the other end, both faces, 1.02 m over the floor
    let y = 1.02 - hh;
    let at = hw - 0.09;
    for sg in [-1.0f32, 1.0] {
        let z = |d: f32| sg * (0.035 + d);
        match st.handle {
            Handle::Ring => {
                add(Bx, v(at, y, z(0.0)), v(0.09, 0.22, 0.03), zero, iron, Steel);
                add(Torus, v(at, y - 0.05, z(0.03)), v(0.17, 0.17, 0.17), across, iron, Steel);
            }
            Handle::Knob => {
                add(Bx, v(at, y, z(0.0)), v(0.07, 0.20, 0.014), zero, iron, Steel);
                add(Sphere, v(at, y, z(0.05)), v(0.08, 0.08, 0.08), zero, iron, Steel);
            }
            Handle::Lever => {
                add(Bx, v(at, y, z(0.0)), v(0.05, 0.22, 0.02), zero, iron, Steel);
                add(Bx, v(at, y + 0.03, z(0.025)), v(0.026, 0.026, 0.05), zero, iron, Steel);
                add(Bx, v(at - 0.055, y + 0.03, z(0.05)), v(0.15, 0.028, 0.022), zero, iron, Steel);
            }
            Handle::Wheel => {
                add(Torus, v(0.05, y, z(0.055)), v(0.46, 0.34, 0.46), across, iron, Steel);
                add(Cylinder, v(0.05, y, z(0.03)), v(0.09, 0.08, 0.09), across, dark, Steel);
                for a in [0.0f32, 1.05, 2.09] {
                    add(Bx, v(0.05, y, z(0.055)), v(0.38, 0.03, 0.022), v(0.0, 0.0, a + x.amount), iron, Steel);
                }
            }
            Handle::PushBar => {
                add(Bx, v(0.0, y, z(0.05)), v(w - 0.22, 0.05, 0.035), zero, iron, Steel);
                for sx in [-1.0f32, 1.0] {
                    add(Bx, v(sx * (hw - 0.13), y, z(0.02)), v(0.06, 0.09, 0.05), zero, iron, Steel);
                }
            }
            Handle::Rope => add(Torus, v(at - 0.02, y, z(0.03)), v(0.15, 0.24, 0.20), across, iron, Fabric),
        }
    }
    out
}
