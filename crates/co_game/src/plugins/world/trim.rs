//! Wave 8, lane FRAME. Bakes the frames, junctions and door leaves of `co_world::maps::kit_f` into few meshes: thousands of
//! boards become one mesh per 16 m square and finish, colours in the vertices (same pipeline as the grown things).
use super::*;
use bevy::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::render::render_asset::RenderAssetUsages;
use co_world::maps::kit_f::{self, LeafPart, Piece, Rows};
use co_world::{PropDef, PropShape};

const CELL_M: f32 = 16.0;

pub fn rows() -> Rows {
    Rows { f1: !w8_off("F1"), f2: !w8_off("F2"), f3: !w8_off("F3") }
}

/// Unit mesh of a shape, coarser than the props: these things are small.
fn unit(shape: PropShape) -> Mesh {
    match shape {
        PropShape::Box => Cuboid::new(1.0, 1.0, 1.0).into(),
        PropShape::Cylinder => Cylinder::new(0.5, 1.0).mesh().resolution(12).into(),
        PropShape::Cone => Cone { radius: 0.5, height: 1.0 }.mesh().resolution(8).into(),
        PropShape::Sphere => Sphere::new(0.5).mesh().ico(1).unwrap(),
        PropShape::Capsule => Capsule3d::new(0.25, 0.5).into(),
        PropShape::Wedge => Extrusion::new(Triangle2d::new(Vec2::new(-0.5, -0.5), Vec2::new(0.5, -0.5), Vec2::new(-0.5, 0.5)), 1.0).into(),
        PropShape::Torus => Torus { minor_radius: 0.1, major_radius: 0.4 }.mesh().minor_resolution(8).major_resolution(20).into(),
    }
}

/// Grows by one transformed, coloured unit shape at a time.
#[derive(Default)]
struct Bake {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    rgba: Vec<[f32; 4]>,
    idx: Vec<u32>,
}

impl Bake {
    fn add(&mut self, units: &mut HashMap<u8, Mesh>, shape: PropShape, at: Transform, c: [f32; 3]) {
        let m = units.entry(shape as u8).or_insert_with(|| unit(shape));
        let read = |a| match m.attribute(a) {
            Some(VertexAttributeValues::Float32x3(v)) => v.as_slice(),
            _ => &[],
        };
        let base = self.pos.len() as u32;
        self.pos.extend(read(Mesh::ATTRIBUTE_POSITION).iter().map(|p| at.transform_point(Vec3::from(*p)).to_array()));
        self.nrm.extend(read(Mesh::ATTRIBUTE_NORMAL).iter().map(|n| (at.rotation * (Vec3::from(*n) / at.scale)).normalize_or(Vec3::Y).to_array()));
        self.rgba.resize(self.pos.len(), [c[0], c[1], c[2], 1.0]);
        self.idx.extend(m.indices().into_iter().flat_map(|i| i.iter()).map(|i| base + i as u32));
    }
    fn mesh(self) -> Mesh {
        let uv: Vec<[f32; 2]> = self.pos.iter().map(|p| [p[0] + p[2], p[1]]).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.rgba)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// What RAIN has to know of: the drip edges, and the overhang that keeps the wall below it dry.
fn is_drip_prop(tag: &str) -> bool {
    tag.starts_with("eave") || tag == "junction roof edge"
}

fn placed(p: &PropDef) -> Transform {
    Transform { translation: p.center, rotation: Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z), scale: p.size.max(Vec3::splat(0.001)) }
}

/// Bare metal shines, everything else is paint.
fn finish(m: MaterialId) -> MaterialId {
    if matches!(m, MaterialId::Steel | MaterialId::SheetMetal) { MaterialId::SheetMetal } else { MaterialId::Wood }
}

/// White, vertex-coloured, drawn from both sides: exactly the pipeline of the grown things, so nothing new to compile.
#[derive(Default)]
pub struct Finishes(HashMap<u8, Handle<StandardMaterial>>);

impl Finishes {
    fn get(&mut self, m: MaterialId, mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        let m = finish(m);
        self.0.entry(m as u8).or_insert_with(|| mats.add(StandardMaterial { cull_mode: None, double_sided: false, ..pbr(m, Color::WHITE) })).clone()
    }
}

/// Where a baked mesh goes: free in a square, or on the solid it dies with.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Place {
    Square(i32, i32),
    Host(usize),
}

fn group(pieces: &[Piece]) -> std::collections::BTreeMap<(Place, u8), Vec<&Piece>> {
    let mut out: std::collections::BTreeMap<(Place, u8), Vec<&Piece>> = Default::default();
    for p in pieces {
        let c = p.prop.center / CELL_M;
        let at = p.host.map_or(Place::Square(c.x.floor() as i32, c.z.floor() as i32), Place::Host);
        out.entry((at, finish(p.prop.material) as u8)).or_default().push(p);
    }
    out
}

/// Spawns all trim. `first` = index of the level's first solid in `WorldSolids`.
#[allow(clippy::too_many_arguments)]
pub fn spawn(def: &mut LevelDef, rows: Rows, first: usize, solids: &WorldSolids, commands: &mut Commands, meshes: &mut Assets<Mesh>, mats: &mut Assets<StandardMaterial>, fin: &mut Finishes, tel: &mut Telemetry) {
    let t0 = std::time::Instant::now();
    let pieces = kit_f::trim(def, rows);
    let (mut units, mut tris, mut n) = (HashMap::new(), 0, 0);
    for ((place, _), list) in group(&pieces) {
        let host = match place {
            Place::Host(i) => solids.solids.get(first + i).and_then(|s| s.entity).map(|e| (e, def.solids[i].center)),
            Place::Square(..) => None,
        };
        let origin = host.map_or(Vec3::ZERO, |h| h.1);
        let mut b = Bake::default();
        for p in &list {
            let mut t = placed(&p.prop);
            t.translation -= origin;
            b.add(&mut units, p.prop.shape, t, p.prop.color);
        }
        tris += b.idx.len() / 3;
        n += 1;
        let mat = fin.get(list[0].prop.material, mats);
        let mut e = commands.spawn((Mesh3d(meshes.add(b.mesh())), MeshMaterial3d(mat), Transform::default(), Name::new("Trim")));
        if let Some((h, _)) = host {
            e.insert(ChildOf(h));
        }
    }
    // the drip edges stay readable as props: RAIN hangs its drops on them
    def.props.extend(pieces.iter().filter(|p| is_drip_prop(&p.prop.tag)).map(|p| p.prop.clone()));
    for (k, v) in [("world_trim_pieces", pieces.len()), ("world_trim_meshes", n), ("world_trim_tris", tris)] {
        tel.set(k, v as f64);
    }
    tel.set("world_trim_ms", t0.elapsed().as_secs_f64() * 1000.0);
}

/// The leaf of a door as one mesh around its centre, turned so that +x of the leaf runs from the hinge (low end) to the handle.
pub fn leaf_mesh(parts: &[LeafPart], size: Vec3) -> Mesh {
    let q = Quat::from_rotation_y(kit_f::leaf_yaw(size));
    let (mut units, mut b) = (HashMap::new(), Bake::default());
    for p in parts {
        let r = Quat::from_euler(EulerRot::YXZ, p.rot.x, p.rot.y, p.rot.z);
        b.add(&mut units, p.shape, Transform { translation: q * p.center, rotation: q * r, scale: p.size }, p.color);
    }
    b.mesh()
}

pub fn leaf_finish(fin: &mut Finishes, mats: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
    fin.get(MaterialId::Wood, mats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::mesh::MeshAabb;

    /// Few draws, bounded triangles, normals of unit length that point away from the shape.
    #[test]
    fn a_level_of_trim_is_a_few_meshes() {
        for id in co_world::maps::all_level_ids() {
            let l = co_world::maps::level(id).unwrap();
            let pieces = kit_f::trim(&l, kit_f::ALL_ROWS);
            let g = group(&pieces);
            println!("M{id}: props {} pieces {} meshes {} of them on breakable hosts {}", l.props.len(), pieces.len(), g.len(), g.keys().filter(|(p, _)| matches!(p, Place::Host(_))).count());
            assert!(g.len() * 4 <= l.props.len(), "M{id}: {} meshes beside {} props", g.len(), l.props.len());
            assert_eq!(g.values().map(Vec::len).sum::<usize>(), pieces.len());
        }
    }

    #[test]
    fn baked_normals_look_outwards_under_uneven_scale() {
        let (mut units, at) = (HashMap::new(), Transform { translation: Vec3::new(3.0, 1.0, -2.0), rotation: Quat::from_euler(EulerRot::YXZ, 0.7, 0.3, -0.4), scale: Vec3::new(2.0, 0.1, 0.5) });
        for shape in [PropShape::Box, PropShape::Cylinder, PropShape::Sphere, PropShape::Cone] {
            let mut b = Bake::default();
            b.add(&mut units, shape, at, [0.5; 3]);
            assert!(b.pos.len() > 8 && b.idx.len() % 3 == 0 && b.idx.iter().all(|i| (*i as usize) < b.pos.len()));
            for (p, n) in b.pos.iter().zip(&b.nrm) {
                let (p, n) = (Vec3::from(*p) - at.translation, Vec3::from(*n));
                assert!((n.length() - 1.0).abs() < 1e-3 && p.dot(n) > -1e-3, "{shape:?} {p} {n}");
            }
        }
    }

    #[test]
    fn a_leaf_fits_its_door_in_both_directions() {
        for size in [Vec3::new(1.2, 2.2, 0.08), Vec3::new(0.08, 2.2, 1.2)] {
            let m = leaf_mesh(&kit_f::leaf_parts(&kit_f::style(1), 1.2, 2.2, &kit_f::PLAIN), size);
            let b = m.compute_aabb().unwrap();
            let thin = if size.x < 0.5 { b.half_extents.x } else { b.half_extents.z };
            let wide = if size.x < 0.5 { b.half_extents.z } else { b.half_extents.x };
            assert!(thin < 0.14 && (0.59..0.61).contains(&wide) && b.center.length() < 0.02, "{b:?}");
        }
    }

    /// Review of RAIN, and the seam between us: along one gutter water leaves in ONE line, not from the roof and from the gutter.
    #[test]
    fn a_gutter_drips_once() {
        for (id, rain) in [(9, 60.0), (11, 15.0), (5, 0.8)] {
            let mut l = co_world::maps::level(id).unwrap();
            let trim = kit_f::trim(&l, kit_f::ALL_ROWS);
            l.props.extend(trim.into_iter().filter(|p| is_drip_prop(&p.prop.tag)).map(|p| p.prop));
            let f = crate::plugins::water::find::survey(&l, &co_core::water::WaterLaw::default(), rain, 1.0);
            let (mut one, mut two, mut none) = (0, 0, 0);
            for e in kit_f::eaves(&l).iter().filter(|e| e.a.distance(e.b) > 3.0) {
                let u = (e.b - e.a).normalize();
                let at: Vec<f32> = f.drips.iter().filter(|d| (d.at.y - e.y).abs() < 0.3 && (0.0..e.a.distance(e.b)).contains(&(d.at - e.a).dot(u))).map(|d| (d.at - e.a).dot(e.out)).filter(|o| (-0.7..0.35).contains(o)).collect();
                let (lo, hi) = at.iter().fold((9.0f32, -9.0f32), |(a, b), x| (a.min(*x), b.max(*x)));
                match hi - lo {
                    d if d < 0.0 => none += 1,
                    d if d < 0.03 => one += 1,
                    _ => {
                        two += 1;
                        println!("M{id} {e:?}: lines from {lo} to {hi} m");
                    }
                }
            }
            println!("M{id}: {one} gutters drip in one line, {two} in more, {none} dry");
            assert!(two == 0 && one > 0, "M{id}");
        }
    }

    /// Review of RAIN: the halls of M11 have only a drawn roof. A man inside must stand under it, a man in the yard must not.
    #[test]
    fn drawn_roofs_keep_the_halls_dry() {
        let l = co_world::maps::level(11).unwrap();
        let f = crate::plugins::water::find::survey(&l, &co_core::water::WaterLaw::default(), 15.0, 0.8);
        let up = |x: f32, z: f32| crate::plugins::water::find::tent_hit(&f.tents, Vec3::new(x, 4.0, z), Vec3::Y, 25.0).is_some();
        for (x, z) in [(-24.0, 38.5), (-16.0, 38.5), (-10.0, 38.5), (-18.0, 33.0), (7.5, 33.0), (10.0, 38.5), (13.0, 34.0), (16.0, 38.5)] {
            assert!(up(x, z), "rain in the hall at {x} {z}");
        }
        assert!(!up(0.0, 33.0) && !up(-18.0, 43.0), "the yard is open");
    }
}
