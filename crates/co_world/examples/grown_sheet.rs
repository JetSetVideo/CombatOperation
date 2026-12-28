//! Offline picture of grown plants, no GPU: `cargo run --release -p co_world --example grown_sheet -- out.png`
//! Second argument: species names with commas, or `boats` (each from the bow quarter and from the side).
//! Rows = species, columns = the five variants, a 1.8 m man beside each. Flat cel light, ink on depth and normal steps.
use co_core::Vec3;
use co_world::grown::{boats::Boat, plant, GrownMesh, Species};

struct Img {
    w: usize,
    z: Vec<f32>,
    n: Vec<Vec3>,
    c: Vec<[f32; 3]>,
}

impl Img {
    fn draw(&mut self, m: &GrownMesh, at: Vec3, yaw: f32, scale: f32, x0: usize, y0: usize, cell: [usize; 2], px: f32) {
        let q = glam::Quat::from_rotation_y(yaw);
        let tilt = glam::Quat::from_rotation_x(0.12);
        let v: Vec<Vec3> = m.pos.iter().map(|p| tilt * (q * Vec3::from_array(*p) * scale + at)).collect();
        let sx = |p: Vec3| [x0 as f32 + cell[0] as f32 * 0.5 + p.x * px, y0 as f32 + cell[1] as f32 * 0.95 - p.y * px];
        for t in m.idx.chunks_exact(3) {
            let i = [t[0] as usize, t[1] as usize, t[2] as usize];
            let (a, b, c) = (sx(v[i[0]]), sx(v[i[1]]), sx(v[i[2]]));
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-6 {
                continue;
            }
            let lo = [a[0].min(b[0]).min(c[0]).max(x0 as f32) as usize, a[1].min(b[1]).min(c[1]).max(y0 as f32) as usize];
            let hi = [(a[0].max(b[0]).max(c[0]).ceil() as usize).min(x0 + cell[0] - 1), (a[1].max(b[1]).max(c[1]).ceil().max(0.0) as usize).min(y0 + cell[1] - 1)];
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let w1 = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / area;
                    let w2 = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                    let w0 = 1.0 - w1 - w2;
                    if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                        continue;
                    }
                    let z = v[i[0]].z * w0 + v[i[1]].z * w1 + v[i[2]].z * w2;
                    let k = y * self.w + x;
                    if z > self.z[k] {
                        self.z[k] = z;
                        let nn = |j: usize| Vec3::from_array(m.nrm[i[j]]);
                        self.n[k] = (tilt * (q * (nn(0) * w0 + nn(1) * w1 + nn(2) * w2))).normalize_or(Vec3::Y);
                        let cc = |j: usize, e: usize| m.rgba[i[j]][e];
                        self.c[k] = std::array::from_fn(|e| cc(0, e) * w0 + cc(1, e) * w1 + cc(2, e) * w2);
                    }
                }
            }
        }
    }
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or("grown.png".into());
    let boats = std::env::args().nth(2).is_some_and(|f| f == "boats");
    let list: Vec<Species> = Species::ALL.into_iter().filter(|s| std::env::args().nth(2).is_none_or(|f| f.split(',').any(|x| format!("{s:?}") == x))).collect();
    let cell = if boats { [1000usize, 330usize] } else { [250usize, 270usize] };
    let cols = if boats { 2 } else { 10 };
    let (w, h) = (cell[0] * cols, cell[1] * if boats { Boat::ALL.len() } else { list.len().div_ceil(2) });
    let mut im = Img { w, z: vec![-1e9; w * h], n: vec![Vec3::ZERO; w * h], c: vec![[0.80, 0.78, 0.70]; w * h] };
    let mut man = GrownMesh::default();
    let (hw, t) = (0.22, 1.8);
    let c = [Vec3::new(-hw, 0.0, 0.0), Vec3::new(hw, 0.0, 0.0), Vec3::new(hw, t, 0.0), Vec3::new(-hw, t, 0.0)];
    for f in [[0usize, 1, 2], [0, 2, 3]] {
        for i in f {
            man.pos.push(c[i].to_array());
            man.nrm.push([0.0, 0.0, 1.0]);
            man.rgba.push([0.5, 0.06, 0.05, 1.0]);
            man.idx.push(man.idx.len() as u32);
        }
    }
    for (r, s) in list.iter().enumerate().filter(|_| !boats) {
        for v in 0..5 {
            let m = plant(*s, v);
            let (x0, y0) = ((r % 2 * 5 + v as usize) * cell[0], r / 2 * cell[1]);
            let wide = m.pos.iter().map(|p| p[0].hypot(p[2])).fold(0.0, f32::max);
            let px = (cell[1] as f32 * 0.86 / s.nominal().max(1.9)).min(cell[0] as f32 * 0.48 / wide.max(1.0));
            im.draw(&m, Vec3::ZERO, 0.4, 1.0, x0, y0, cell, px);
            im.draw(&man, Vec3::new(cell[0] as f32 * -0.42 / px, 0.0, 0.0), 0.0, 1.0, x0, y0, cell, px);
        }
    }
    if boats {
        for (r, b) in Boat::ALL.into_iter().enumerate() {
            let m = co_world::grown::boats::boat(b);
            let top = m.pos.iter().map(|p| p[1]).fold(0.0, f32::max);
            for (c, yaw) in [-2.35f32, std::f32::consts::FRAC_PI_2].into_iter().enumerate() {
                let px = (cell[0] as f32 * 0.92 / b.loa_beam().0).min(cell[1] as f32 * 0.62 / top);
                im.draw(&m, Vec3::Y * 26.0 / px, yaw, 1.0, c * cell[0], r * cell[1], cell, px);
                im.draw(&man, Vec3::new(cell[0] as f32 * -0.48 / px, 26.0 / px, 0.0), 0.0, 1.0, c * cell[0], r * cell[1], cell, px);
            }
        }
    }
    let sun = Vec3::new(-0.5, 0.75, 0.45).normalize();
    let mut buf = vec![0u8; w * h * 3];
    let mut ink = 0usize;
    let mut body = 0usize;
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let k = y * w + x;
            let hit = im.z[k] > -1e8;
            let l = if !hit { 1.0 } else if im.n[k].dot(sun) > 0.25 { 1.0 } else { 0.55 };
            let line = [k + 1, k + w].iter().any(|j| (im.z[k] - im.z[*j]).abs() > 0.45 || (hit && im.z[*j] > -1e8 && im.n[k].dot(im.n[*j]) < 0.5));
            body += hit as usize;
            ink += (hit && line) as usize;
            for e in 0..3 {
                buf[k * 3 + e] = if line { 20 } else { ((im.c[k][e] * l).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8 };
            }
        }
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&out).unwrap()), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&buf).unwrap();
    println!("{out}: {:?}; ink {:.0} % of the plant pixels", list, 100.0 * ink as f32 / body.max(1) as f32);
}
