//! Tiny software renderer for model sheets: flat view, three tones, ink where normals or depth break (the rules of
//! ink_post.wgsl as quoted in SCULPT.md: normals from 20 deg, full at 35 deg, taps 4 px apart).
use co_mesh::PMesh;
use glam::{Mat3, Quat, Vec2, Vec3};
use std::io::Write;

pub struct Page {
    pub w: usize,
    pub h: usize,
    rgb: Vec<[u8; 3]>,
    /// Interior ink pixels per drawn figure.
    pub ink: Vec<usize>,
}

impl Page {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, rgb: vec![[236, 230, 214]; w * h], ink: vec![] }
    }

    /// Draws `m` with the world origin at pixel `at`, `scale` pixels per metre, seen from `yaw` (0 = front, 90 = from the
    /// character's right, 180 = back) and `pitch` degrees above. `black` = silhouette only.
    pub fn draw(&mut self, m: &PMesh, at: Vec2, scale: f32, yaw: f32, pitch: f32, black: bool) {
        let turn = Mat3::from_quat(Quat::from_rotation_x(-pitch.to_radians()) * Quat::from_rotation_y(yaw.to_radians()));
        let b = m.bake();
        let (w, h) = (self.w, self.h);
        let mut z = vec![f32::MAX; w * h];
        let mut nrm = vec![Vec3::ZERO; w * h];
        let mut col = vec![Vec3::ZERO; w * h];
        // Camera in front looks along +Z: page right = -X.
        let light = Vec3::new(-0.45, 0.75, -0.6).normalize();
        let put: Vec<(Vec3, Vec3)> = b.pos.iter().zip(&b.nrm).map(|(p, n)| {
            let q = turn * Vec3::from(*p);
            (Vec3::new(at.x - q.x * scale, at.y - q.y * scale, q.z), turn * Vec3::from(*n))
        }).collect();
        for t in b.idx.chunks(3) {
            let v = [put[t[0] as usize], put[t[1] as usize], put[t[2] as usize]];
            let p = v.map(|x| x.0.truncate());
            let area = (p[1] - p[0]).perp_dot(p[2] - p[0]);
            if area == 0.0 {
                continue;
            }
            // Back faces show in magenta: any hole or flipped face is visible at once.
            let back = area > 0.0;
            let c = b.rgba[t[0] as usize];
            let c = if back { Vec3::new(1.0, 0.0, 0.8) } else { Vec3::new(c[0], c[1], c[2]).powf(1.0 / 2.2) };
            let (lo, hi) = (p[0].min(p[1]).min(p[2]).max(Vec2::ZERO), p[0].max(p[1]).max(p[2]));
            for y in lo.y as usize..(hi.y as usize + 1).min(h) {
                for x in lo.x as usize..(hi.x as usize + 1).min(w) {
                    let q = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let k = [(p[2] - p[1]).perp_dot(q - p[1]) / area, (p[0] - p[2]).perp_dot(q - p[2]) / area, (p[1] - p[0]).perp_dot(q - p[0]) / area];
                    if k.iter().any(|k| *k < 0.0) {
                        continue;
                    }
                    let d = v[0].0.z * k[0] + v[1].0.z * k[1] + v[2].0.z * k[2];
                    if d < z[y * w + x] {
                        z[y * w + x] = d;
                        nrm[y * w + x] = (v[0].1 * k[0] + v[1].1 * k[1] + v[2].1 * k[2]).normalize_or_zero();
                        col[y * w + x] = c;
                    }
                }
            }
        }
        let mut ink = 0;
        for y in 2..h - 2 {
            for x in 2..w - 2 {
                let i = y * w + x;
                let near = [(i - 2, i + 2), (i - 2 * w, i + 2 * w), (i - 1 - w, i + 1 + w), (i + 1 - w, i - 1 + w)];
                let on = |i: usize| z[i] < f32::MAX;
                if !on(i) {
                    if near.iter().any(|n| on(n.0) || on(n.1)) {
                        self.rgb[i] = [18, 16, 20];
                    }
                    continue;
                }
                if black {
                    self.rgb[i] = [18, 16, 20];
                    continue;
                }
                let (mut bend, mut step) = (0.0f32, false);
                for (a, b) in near {
                    if on(a) && on(b) {
                        bend = bend.max((nrm[a] - nrm[b]).length());
                        step |= (z[a] + z[b] - 2.0 * z[i]).abs() > 0.055;
                    }
                }
                let line = if step { 1.0 } else { ((bend - 0.35) / 0.25).clamp(0.0, 1.0) };
                ink += (line > 0.5) as usize;
                let lit = nrm[i].dot(light);
                let tone = if lit > 0.35 { 1.0 } else if lit > -0.1 { 0.74 } else { 0.5 };
                let c = (col[i] * tone).lerp(Vec3::splat(0.07), line) * 255.0;
                self.rgb[i] = [c.x as u8, c.y as u8, c.z as u8];
            }
        }
        self.ink.push(ink);
    }

    pub fn save(&self, path: &str) {
        let mut f = std::fs::File::create(path).expect("create image");
        writeln!(f, "P6 {} {} 255", self.w, self.h).unwrap();
        f.write_all(&self.rgb.concat()).unwrap();
        println!("{path} {}x{} ink {:?}", self.w, self.h, self.ink);
    }
}
