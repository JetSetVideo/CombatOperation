//! Wave 6, lane FX: every drawn mark of the page that is not a mesh: letters, stun stars and their trails, snow prints, shout
//! balloons. One vertex buffer, ONE draw, between the ink pass and the flash overlay (Grade, Ink, Letter, Flash, FXAA; the node is
//! registered in render.rs). It reads the depth prepass, so people and pillars pass in front of a word, and no ink line of
//! the wall is printed over it. Nothing to draw = no pass. Shader: `letters.wgsl`; atlases: `assets/fonts/letters/make.py`.
//! `fx/letters.rs`, `fx/stars.rs` and `fx/prints.rs` fill `LetterFrame` every frame.
use crate::state::MainCamera;
use bevy::core_pipeline::prepass::ViewPrepassTextures;
use bevy::ecs::query::QueryItem;
use bevy::image::{ImageLoaderSettings, ImageSampler};
use bevy::prelude::*;
use bevy::render::diagnostic::RecordDiagnostics;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_graph::{NodeRunError, RenderGraphContext, RenderLabel, ViewNode};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, texture_depth_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderSet};

/// Kinds of the shader.
pub const K_LETTER: f32 = 0.0;
pub const K_RIBBON: f32 = 1.0;
pub const K_STAR: f32 = 2.0;
pub const K_PRINT: f32 = 3.0;
pub const K_BALLOON: f32 = 4.0;
/// Most marks of one frame: 96 letters, 6 rings of 3 stars with trails, 512 prints, balloons.
pub const MARKS_MAX: usize = 1100;

/// One quad in the world.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// Lower left, lower right, upper right, upper left.
    pub at: [Vec3; 4],
    /// Atlas: left, top, right, bottom.
    pub uv: [f32; 4],
    /// Place inside the mark: x0, y0 (bottom), x1, y1.
    pub cell: [f32; 4],
    /// Height / width.
    pub ratio: f32,
    /// Which hand drew the letter (0, 1, 2).
    pub hand: f32,
    /// Linear colours.
    pub fill: [f32; 4],
    pub line: [f32; 4],
    /// contour, worn, jag, kind.
    pub a: [f32; 4],
    /// seed, depth slack (negative = on top), hollow, free.
    pub b: [f32; 4],
}

impl Default for Mark {
    fn default() -> Self {
        Self { at: [Vec3::ZERO; 4], uv: [0.0; 4], cell: [0.0, 0.0, 1.0, 1.0], ratio: 1.0, hand: 0.0, fill: [1.0; 4], line: [0.0, 0.0, 0.0, 1.0], a: [0.0; 4], b: [0.0, 0.03, 0.0, 0.0] }
    }
}

impl Mark {
    /// A flat mark round `c` with half axes `r` (right) and `u` (up).
    pub fn flat(c: Vec3, r: Vec3, u: Vec3) -> Self {
        Self { at: [c - r - u, c + r - u, c + r + u, c - r + u], ratio: u.length() / r.length().max(1e-6), ..default() }
    }

    fn write(&self, out: &mut Vec<f32>) {
        let (u, c) = (self.uv, self.cell);
        for (k, p) in self.at.iter().enumerate() {
            let (right, top) = (k == 1 || k == 2, k >= 2);
            out.extend_from_slice(&[p.x, p.y, p.z]);
            out.extend_from_slice(&[if right { u[2] } else { u[0] }, if top { u[1] } else { u[3] }]);
            out.extend_from_slice(&[if right { c[2] } else { c[0] }, if top { c[3] } else { c[1] }, self.ratio, self.hand]);
            for v in [&self.fill, &self.line, &self.a, &self.b] {
                out.extend_from_slice(v);
            }
        }
    }
}

/// Everything the pass draws this frame. Writer: the FX files; cleared by the first of them (`fx::letters::write_words`).
#[derive(Resource, Clone, Default, ExtractResource)]
pub struct LetterFrame {
    pub marks: Vec<Mark>,
    pub atlas: Handle<Image>,
}

/// The camera whose page is lettered (never the small panels).
#[derive(Component, Clone, Copy, ExtractComponent)]
pub struct Lettered;

pub struct LetterPassPlugin;

impl Plugin for LetterPassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LetterFrame>()
            .add_plugins((ExtractResourcePlugin::<LetterFrame>::default(), ExtractComponentPlugin::<Lettered>::default()))
            .add_systems(PostUpdate, tag_camera);
    }

    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
        render_app.init_resource::<LetterPipeline>().init_resource::<LetterBuffers>().add_systems(Render, prepare_letters.in_set(RenderSet::PrepareResources));
    }
}

fn tag_camera(mut commands: Commands, q: Query<Entity, (With<MainCamera>, Without<Lettered>)>) {
    for e in &q {
        commands.entity(e).insert(Lettered);
    }
}

/// Load an atlas as plain numbers, not as sRGB colour.
pub fn load_atlas(server: &AssetServer, era: usize) -> Handle<Image> {
    server.load_with_settings(format!("fonts/letters/era{era}.png"), |s: &mut ImageLoaderSettings| {
        s.is_srgb = false;
        s.sampler = ImageSampler::linear();
    })
}

const FLOATS: usize = 25;

#[derive(Resource, Default)]
struct LetterBuffers {
    vertices: Option<Buffer>,
    indices: Option<Buffer>,
    count: u32,
    scratch: Vec<f32>,
}

fn bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn prepare_letters(frame: Option<Res<LetterFrame>>, mut b: ResMut<LetterBuffers>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let b = &mut *b;
    b.count = 0;
    let Some(frame) = frame else { return };
    let n = frame.marks.len().min(MARKS_MAX);
    if n == 0 {
        return;
    }
    if b.vertices.is_none() {
        b.vertices = Some(device.create_buffer(&BufferDescriptor { label: Some("letter_vertices"), size: (MARKS_MAX * 4 * FLOATS * 4) as u64, usage: BufferUsages::VERTEX | BufferUsages::COPY_DST, mapped_at_creation: false }));
        let idx: Vec<u8> = (0..MARKS_MAX as u32).flat_map(|k| [0, 1, 2, 0, 2, 3].map(|i| k * 4 + i)).flat_map(|i| i.to_le_bytes()).collect();
        b.indices = Some(device.create_buffer_with_data(&BufferInitDescriptor { label: Some("letter_indices"), contents: &idx, usage: BufferUsages::INDEX }));
    }
    b.scratch.clear();
    for m in &frame.marks[..n] {
        m.write(&mut b.scratch);
    }
    if let Some(v) = &b.vertices {
        queue.write_buffer(v, 0, &bytes(&b.scratch));
    }
    b.count = n as u32 * 6;
}

#[derive(Debug, Hash, PartialEq, Eq, Clone, RenderLabel)]
pub struct LetterLabel;

#[derive(Default)]
pub struct LetterNode;

impl ViewNode for LetterNode {
    type ViewQuery = (&'static ViewTarget, &'static ViewPrepassTextures, &'static ViewUniformOffset, &'static Lettered);

    fn run(&self, _graph: &mut RenderGraphContext, ctx: &mut RenderContext, (target, prepass, view_offset, _): QueryItem<Self::ViewQuery>, world: &World) -> Result<(), NodeRunError> {
        let (Some(pipe), Some(buf), Some(frame)) = (world.get_resource::<LetterPipeline>(), world.get_resource::<LetterBuffers>(), world.get_resource::<LetterFrame>()) else { return Ok(()) };
        let (Some(v), Some(i), true) = (&buf.vertices, &buf.indices, buf.count > 0) else { return Ok(()) };
        let Some(pipeline) = world.resource::<PipelineCache>().get_render_pipeline(if target.is_hdr() { pipe.hdr } else { pipe.sdr }) else { return Ok(()) };
        let (Some(depth), Some(view)) = (prepass.depth_view(), world.resource::<ViewUniforms>().uniforms.binding()) else { return Ok(()) };
        let Some(atlas) = world.resource::<RenderAssets<GpuImage>>().get(&frame.atlas) else { return Ok(()) };
        let diagnostics = ctx.diagnostic_recorder();
        let group = ctx.render_device().create_bind_group("letter_group", &pipe.layout, &BindGroupEntries::sequential((view, depth, &atlas.texture_view, &atlas.sampler)));
        let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("letter_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: target.main_texture_view(), resolve_target: None, ops: Operations { load: LoadOp::Load, store: StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        let span = diagnostics.pass_span(&mut pass, "letter_pass");
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[view_offset.offset]);
        pass.set_vertex_buffer(0, v.slice(..));
        pass.set_index_buffer(i.slice(..), 0, IndexFormat::Uint32);
        pass.draw_indexed(0..buf.count, 0, 0..1);
        span.end(&mut pass);
        Ok(())
    }
}

#[derive(Resource)]
struct LetterPipeline {
    layout: BindGroupLayout,
    hdr: CachedRenderPipelineId,
    sdr: CachedRenderPipelineId,
}

impl FromWorld for LetterPipeline {
    fn from_world(world: &mut World) -> Self {
        let layout = world.resource::<RenderDevice>().create_bind_group_layout(
            "letter_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::VERTEX_FRAGMENT,
                (uniform_buffer::<ViewUniform>(true), texture_depth_2d(), texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering)),
            ),
        );
        let shader: Handle<Shader> = world.load_asset("shaders/render/letters.wgsl");
        let make = |format: TextureFormat| {
            world.resource::<PipelineCache>().queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("letter_pipeline".into()),
                layout: vec![layout.clone()],
                vertex: VertexState {
                    shader: shader.clone(),
                    shader_defs: vec![],
                    entry_point: "vertex".into(),
                    buffers: vec![VertexBufferLayout::from_vertex_formats(
                        VertexStepMode::Vertex,
                        [VertexFormat::Float32x3, VertexFormat::Float32x2, VertexFormat::Float32x4, VertexFormat::Float32x4, VertexFormat::Float32x4, VertexFormat::Float32x4, VertexFormat::Float32x4],
                    )],
                },
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: vec![],
                    entry_point: "fragment".into(),
                    targets: vec![Some(ColorTargetState { format, blend: Some(BlendState::ALPHA_BLENDING), write_mask: ColorWrites::COLOR })],
                }),
                primitive: PrimitiveState { cull_mode: None, ..default() },
                depth_stencil: None,
                multisample: MultisampleState::default(),
                push_constant_ranges: vec![],
                zero_initialize_workgroup_memory: false,
            })
        };
        let (hdr, sdr) = (make(ViewTarget::TEXTURE_FORMAT_HDR), make(TextureFormat::bevy_default()));
        Self { layout, hdr, sdr }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mark_is_four_vertices_with_upright_letters() {
        let m = Mark { uv: [0.1, 0.2, 0.3, 0.4], ..Mark::flat(Vec3::ZERO, Vec3::X, Vec3::Y * 2.0) };
        let mut v = Vec::new();
        m.write(&mut v);
        assert_eq!((v.len(), m.ratio), (4 * FLOATS, 2.0));
        // the first vertex is the lower left one: it reads the bottom row of the glyph
        assert_eq!((&v[0..5], v[6]), (&[-1.0, -2.0, 0.0, 0.1, 0.4][..], 0.0));
        assert_eq!(v[2 * FLOATS + 4], 0.2, "the upper right one reads the top row");
    }
}
