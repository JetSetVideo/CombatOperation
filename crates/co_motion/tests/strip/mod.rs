//! ANIM-11: pose strips without the game. Capsules of a pose, orthographic, side / front / top, written as PNG.
//! `W6_STRIPS=<dir> cargo test -p co_motion --test motion7` writes them; without the variable nothing is written.
#![allow(dead_code)]
use co_body::gear::GunSpec;
use co_body::{Joint, Pose, Proportions};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    /// From the character's right: he faces the right edge of the picture.
    Side,
    /// He looks at you.
    Front,
    Top,
}

pub struct Frame<'a> {
    pub pose: Pose,
    pub gun: Option<&'a GunSpec>,
    /// Shift of the picture centre (character-local, m), for poses that travel.
    pub at: Vec3,
    pub ground: &'a dyn Fn(f32, f32) -> f32,
}

struct Cap {
    a: Vec3,
    b: Vec3,
    r: f32,
    col: [f32; 3],
}

fn caps(f: &Frame) -> Vec<Cap> {
    use co_core::body::Side;
    let props = Proportions::default();
    let mut v = Vec::new();
    co_body::hitboxes_into(&f.pose, &props, &mut v);
    let mut out: Vec<Cap> = v
        .iter()
        .map(|(p, c)| Cap {
            a: c.a,
            b: c.b,
            r: c.radius,
            col: match (p, p.side()) {
                (co_core::BodyPart::Head, _) => [0.95, 0.78, 0.62],
                (_, Side::Left) => [0.35, 0.55, 0.9],
                (_, Side::Right) => [0.92, 0.45, 0.35],
                _ => [0.75, 0.75, 0.72],
            },
        })
        .collect();
    // Nose: shows where the head points in the side view.
    let (h, t) = (f.pose.get(Joint::Head), f.pose.get(Joint::HeadTop));
    let up = (t - h).normalize_or(Vec3::Y);
    let r = f.pose.get(Joint::ShoulderR) - f.pose.get(Joint::ShoulderL);
    let n = up.cross(r).normalize_or(Vec3::NEG_Z);
    out.push(Cap { a: h + (t - h) * 0.45, b: h + (t - h) * 0.45 + n * 0.11, r: 0.018, col: [0.95, 0.78, 0.62] });
    if let Some(g) = f.gun {
        let (o, q) = co_motion::fit::held_place(&f.pose, g);
        let at = |z: f32, y: f32| o + q * Vec3::new(0.0, y, -z);
        let ink = [0.12, 0.12, 0.14];
        out.push(Cap { a: at(0.0, -0.01), b: at(g.length, 0.0), r: 0.016, col: ink });
        out.push(Cap { a: at(0.02, -0.03), b: at(g.grip_from_butt + 0.12, -0.01), r: 0.026, col: ink });
    }
    out
}

const PX: f32 = 150.0;
const W: usize = 260;
const H: usize = 330;

fn draw(f: &Frame, view: View) -> Vec<[u8; 3]> {
    let cs = caps(f);
    // (right, up, toward the eye)
    let (r, u, e) = match view {
        View::Side => (Vec3::NEG_Z, Vec3::Y, Vec3::X),
        View::Front => (Vec3::NEG_X, Vec3::Y, Vec3::NEG_Z),
        View::Top => (Vec3::X, Vec3::NEG_Z, Vec3::Y),
    };
    let base = if view == View::Top { H as f32 * 0.5 } else { 25.0 };
    let world = |x: usize, y: usize| ((x as f32 + 0.5 - W as f32 * 0.5) / PX + f.at.dot(r), (H as f32 - y as f32 - 0.5 - base) / PX + if view == View::Top { f.at.dot(u) } else { 0.0 });
    let mut img = vec![[250u8, 247, 238]; W * H];
    let mut depth = vec![f32::MIN; W * H];
    let mut id = vec![usize::MAX; W * H];
    for y in 0..H {
        for x in 0..W {
            let (px, py) = world(x, y);
            let i = y * W + x;
            if view != View::Top {
                let p = r * px;
                let g = if view == View::Side { (f.ground)(f.at.x, p.z) } else { (f.ground)(p.x, f.at.z) };
                if py < g {
                    img[i] = [205, 198, 180];
                }
            }
            for (k, c) in cs.iter().enumerate() {
                let (ax, ay, bx, by) = (c.a.dot(r), c.a.dot(u), c.b.dot(r), c.b.dot(u));
                let (dx, dy) = (bx - ax, by - ay);
                let t = (((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-9)).clamp(0.0, 1.0);
                let (ox, oy) = (px - ax - dx * t, py - ay - dy * t);
                let d2 = ox * ox + oy * oy;
                if d2 < c.r * c.r {
                    let h = (c.r * c.r - d2).sqrt();
                    let z = c.a.lerp(c.b, t).dot(e) + h;
                    if z > depth[i] {
                        depth[i] = z;
                        id[i] = k;
                        let l = (0.55 + 0.45 * (0.7 * h / c.r + 0.5 * oy / c.r - 0.2 * ox / c.r)).clamp(0.35, 1.0);
                        img[i] = c.col.map(|v| (v * l * 255.0) as u8);
                    }
                }
            }
        }
    }
    // Ink where the depth breaks.
    let src = depth.clone();
    for y in 1..H - 1 {
        for x in 1..W - 1 {
            let i = y * W + x;
            if [i - 1, i + 1, i - W, i + W].iter().any(|&j| src[j] - src[i] > 0.05 || (src[j] == f32::MIN) != (src[i] == f32::MIN)) {
                img[i] = [20, 20, 24];
            }
        }
    }
    img
}

/// One row of frames per view.
pub fn sheet(name: &str, frames: &[Frame], views: &[View]) {
    let Ok(dir) = std::env::var("W6_STRIPS") else { return };
    let (w, h) = (W * frames.len(), H * views.len());
    let mut rgb = vec![0u8; w * h * 3];
    for (vi, v) in views.iter().enumerate() {
        for (fi, f) in frames.iter().enumerate() {
            let im = draw(f, *v);
            for y in 0..H {
                for x in 0..W {
                    let o = ((vi * H + y) * w + fi * W + x) * 3;
                    let c = if x == 0 { [120, 120, 120] } else { im[y * W + x] };
                    rgb[o..o + 3].copy_from_slice(&c);
                }
            }
        }
    }
    std::fs::create_dir_all(&dir).unwrap();
    let path = format!("{dir}/{name}.png");
    std::fs::write(&path, png(w as u32, h as u32, &rgb)).unwrap();
    println!("STRIP {path}");
}

/// Uncompressed PNG.
fn png(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    fn crc(d: &[u8]) -> u32 {
        !d.iter().fold(!0u32, |mut c, b| {
            c ^= *b as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            c
        })
    }
    let mut out = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10];
    let mut chunk = |t: &[u8; 4], d: &[u8]| {
        out.extend((d.len() as u32).to_be_bytes());
        let mut b = t.to_vec();
        b.extend(d);
        out.extend(&b);
        out.extend(crc(&b).to_be_bytes());
    };
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    let mut raw = Vec::with_capacity(rgb.len() + h as usize);
    for row in rgb.chunks(w as usize * 3) {
        raw.push(0);
        raw.extend(row);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw {
        a = (a + *x as u32) % 65521;
        b = (b + a) % 65521;
    }
    let mut z = vec![0x78, 1];
    let n = raw.chunks(65535).len();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    z.extend(((b << 16) | a).to_be_bytes());
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}
