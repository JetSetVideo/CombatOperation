//! inkbench: replays the ink pass OUTSIDE the game on inputs dumped from it (CO_INK_DUMP), so two shaders see the SAME
//! colour, depth, normals and uniforms. Exact pixel differences + pure GPU cost. No window.
//!   inkbench diff  <a.wgsl> <b.wgsl> <out_dir|-> <dump_dir>...      sRGB 8-bit difference of the pass output
//!   inkbench time  <reps> <n> <dump_dir> <a.wgsl> <b.wgsl>...       ms per pass, order A B A C A ..., n passes per batch
//!   inkbench png   <a.wgsl> <out.png> <dump_dir>
//! Env: IB_MODE overrides InkSettings.a.z (debug modes), IB_SET="i.x=1;b.x=0.5" pokes uniform fields (a..i . xyzw).
use half::f16;
use std::{fs, path::Path, time::Instant};
use wgpu::*;

struct Gpu { dev: Device, q: Queue }
struct Scene { w: u32, h: u32, color: Texture, depth: Texture, normal: Texture, ink: Buffer, view: Buffer }

fn src(path: &str) -> String {
    let home = std::env::var("HOME").unwrap();
    let reg = fs::read_dir(format!("{home}/.cargo/registry/src")).unwrap().map(|e| e.unwrap().path().join("bevy_render-0.16.1/src/view/view.wgsl")).find(|p| p.exists()).unwrap();
    let v = fs::read_to_string(reg).unwrap();
    let a = v.find("struct ColorGrading").unwrap();
    let b = v[a..].find("frame_count: u32,").unwrap() + a;
    let view = format!("{} frame_count: u32, }}", &v[a..b]);
    // "file.wgsl+DEF+DEF" = Bevy shader_defs
    let mut parts = path.split('+');
    let file = parts.next().unwrap();
    let defs: Vec<&str> = parts.collect();
    let raw = fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let (mut s, mut on) = (String::new(), vec![true]);
    for l in raw.lines() {
        let t = l.trim();
        if let Some(d) = t.strip_prefix("#ifdef ") { on.push(defs.contains(&d.trim())) } else if let Some(d) = t.strip_prefix("#ifndef ") { on.push(!defs.contains(&d.trim())) }
        else if t == "#else" { let v = on.pop().unwrap(); on.push(!v) } else if t == "#endif" { on.pop(); } else if on.iter().all(|v| *v) { s.push_str(l); s.push('\n') }
    }
    s.replace("#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput", "struct FullscreenVertexOutput { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32>, }")
        .replace("#import bevy_render::view::View", &view)
        + "\n@vertex fn ib_vs(@builtin(vertex_index) i: u32) -> FullscreenVertexOutput { let uv = vec2<f32>(f32(i >> 1u), f32(i & 1u)) * 2.0; return FullscreenVertexOutput(vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0), uv); }\n"
}
fn tex(g: &Gpu, w: u32, h: u32, f: TextureFormat, usage: TextureUsages) -> Texture {
    g.dev.create_texture(&TextureDescriptor { label: None, size: Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: TextureDimension::D2, format: f, usage, view_formats: &[] })
}
fn upload(g: &Gpu, t: &Texture, b: &[u8], bpp: u32) {
    g.q.write_texture(t.as_image_copy(), b, TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.width() * bpp), rows_per_image: None }, t.size());
}
fn buf(g: &Gpu, b: &[u8]) -> Buffer {
    let mut v = b.to_vec();
    v.resize(v.len().div_ceil(256) * 256, 0);
    let x = g.dev.create_buffer(&BufferDescriptor { label: None, size: v.len() as u64, usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST, mapped_at_creation: false });
    g.q.write_buffer(&x, 0, &v);
    x
}
fn module(g: &Gpu, s: String) -> ShaderModule {
    // Bevy compiles its shaders without runtime bounds checks: do the same, or the cost is not comparable
    unsafe { g.dev.create_shader_module_trusted(ShaderModuleDescriptor { label: None, source: ShaderSource::Wgsl(s.into()) }, ShaderRuntimeChecks::unchecked()) }
}
fn pipe(g: &Gpu, m: &ShaderModule, vs: &str, fs_: &str, target: Option<TextureFormat>, depth: bool, layout: Option<&BindGroupLayout>) -> RenderPipeline {
    let pl = layout.map(|l| g.dev.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[l], push_constant_ranges: &[] }));
    let t = [target.map(|f| f.into())];
    g.dev.create_render_pipeline(&RenderPipelineDescriptor { label: None, layout: pl.as_ref(),
        vertex: VertexState { module: m, entry_point: Some(vs), compilation_options: Default::default(), buffers: &[] },
        fragment: Some(FragmentState { module: m, entry_point: Some(fs_), compilation_options: Default::default(), targets: if target.is_some() { &t } else { &[] } }),
        primitive: Default::default(),
        depth_stencil: depth.then(|| DepthStencilState { format: TextureFormat::Depth32Float, depth_write_enabled: true, depth_compare: CompareFunction::Always, stencil: Default::default(), bias: Default::default() }),
        multisample: Default::default(), multiview: None, cache: None })
}
fn scene(g: &Gpu, dir: &str) -> Scene {
    let m: Vec<f32> = fs::read_to_string(format!("{dir}/meta.txt")).unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
    let (w, h) = (m[0] as u32, m[1] as u32);
    let tb = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let color = tex(g, w, h, TextureFormat::Rgba16Float, tb | TextureUsages::RENDER_ATTACHMENT);
    upload(g, &color, &fs::read(format!("{dir}/color.bin")).unwrap(), 8);
    let geo = fs::read(format!("{dir}/geo.bin")).unwrap();
    let f = |i: usize| f32::from_le_bytes(geo[i * 4..i * 4 + 4].try_into().unwrap());
    let (mut nb, mut db) = (Vec::with_capacity(geo.len() / 4), Vec::with_capacity(geo.len() / 4));
    for i in 0..(w * h) as usize {
        db.extend_from_slice(&f(i * 4).to_le_bytes());
        let q = |k: usize| (f(i * 4 + k) * 1023.0).round() as u32 & 1023;
        nb.extend_from_slice(&(q(1) | q(2) << 10 | q(3) << 20 | 3 << 30).to_le_bytes());
    }
    let normal = tex(g, w, h, TextureFormat::Rgb10a2Unorm, tb | TextureUsages::RENDER_ATTACHMENT);
    upload(g, &normal, &nb, 4);
    let r = tex(g, w, h, TextureFormat::R32Float, tb);
    upload(g, &r, &db, 4);
    let depth = tex(g, w, h, TextureFormat::Depth32Float, TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT);
    let m = module(g, "@group(0) @binding(0) var t: texture_2d<f32>;\n@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> { return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0); }\n@fragment fn fs(@builtin(position) p: vec4<f32>) -> @builtin(frag_depth) f32 { return textureLoad(t, vec2<i32>(p.xy), 0).x; }".into());
    let l = g.dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &[BindGroupLayoutEntry { binding: 0, visibility: ShaderStages::FRAGMENT, ty: BindingType::Texture { sample_type: TextureSampleType::Float { filterable: false }, view_dimension: TextureViewDimension::D2, multisampled: false }, count: None }] });
    let p = pipe(g, &m, "vs", "fs", None, true, Some(&l));
    let bg = g.dev.create_bind_group(&BindGroupDescriptor { label: None, layout: &l, entries: &[BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&r.create_view(&Default::default())) }] });
    let mut e = g.dev.create_command_encoder(&Default::default());
    {
        let mut rp = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[], depth_stencil_attachment: Some(RenderPassDepthStencilAttachment { view: &depth.create_view(&Default::default()), depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Store }), stencil_ops: None }), ..Default::default() });
        rp.set_pipeline(&p); rp.set_bind_group(0, &bg, &[]); rp.draw(0..3, 0..1);
    }
    g.q.submit([e.finish()]);
    let mut ink = fs::read(format!("{dir}/ink.bin")).unwrap();
    let mut poke = |i: usize, v: f32| ink[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
    if let Ok(v) = std::env::var("IB_MODE") { poke(2, v.parse().unwrap()) }
    if let Ok(v) = std::env::var("IB_SET") {
        // order in InkSettings: a b c d paper ink tint e f g h i
        for kv in v.split(';') { let (k, x) = kv.split_once('=').unwrap(); let (n, c) = k.split_once('.').unwrap();
            let r = ["a", "b", "c", "d", "paper", "ink", "tint", "e", "f", "g", "h", "i"].iter().position(|q| *q == n).unwrap();
            poke(r * 4 + "xyzw".find(c).unwrap(), x.parse().unwrap()) }
    }
    ink.resize(ink.len().max(512), 0); // spare room: a shader may declare new fields at the END before the host has them
    let (ink, view) = (buf(g, &ink), buf(g, &fs::read(format!("{dir}/view.bin")).unwrap()));
    Scene { w, h, color, depth, normal, ink, view }
}
struct Ink { p: RenderPipeline, l: BindGroupLayout, pre: Option<Box<Ink>> }
struct Bound { bg: BindGroup, pre: Option<(BindGroup, TextureView)> }
fn ink(g: &Gpu, path: &str) -> Ink {
    let t = |b: u32, ty: BindingType| BindGroupLayoutEntry { binding: b, visibility: ShaderStages::FRAGMENT, ty, count: None };
    let tx = |s: TextureSampleType| BindingType::Texture { sample_type: s, view_dimension: TextureViewDimension::D2, multisampled: false };
    let ub = BindingType::Buffer { ty: BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None };
    let code = src(path);
    let has_pre = code.contains("@binding(6)");
    let mut en = vec![t(0, tx(TextureSampleType::Float { filterable: true })), t(1, BindingType::Sampler(SamplerBindingType::Filtering)), t(2, tx(TextureSampleType::Depth)), t(3, tx(TextureSampleType::Float { filterable: false })), t(4, ub), t(5, ub)];
    if has_pre { en.push(t(6, tx(TextureSampleType::Float { filterable: true }))) }
    let l = g.dev.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &en });
    let m = module(g, code);
    // the pre-pass lives beside the shader: <name>_pre.wgsl
    let pre = has_pre.then(|| Box::new(ink(g, &format!("{}_pre.wgsl", path.split(".wgsl").next().unwrap()))));
    Ink { pre, p: pipe(g, &m, "ib_vs", "fragment", Some(TextureFormat::Rgba16Float), false, Some(&l)), l }
}
fn bind(g: &Gpu, i: &Ink, s: &Scene) -> Bound {
    let sm = g.dev.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..Default::default() });
    let v = |t: &Texture| t.create_view(&Default::default());
    let (c, d, n) = (v(&s.color), v(&s.depth), v(&s.normal));
    let mk = |l: &BindGroupLayout, extra: Option<&TextureView>| {
        let mut e = vec![BindGroupEntry { binding: 0, resource: BindingResource::TextureView(&c) }, BindGroupEntry { binding: 1, resource: BindingResource::Sampler(&sm) },
            BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&d) }, BindGroupEntry { binding: 3, resource: BindingResource::TextureView(&n) },
            BindGroupEntry { binding: 4, resource: s.ink.as_entire_binding() }, BindGroupEntry { binding: 5, resource: s.view.as_entire_binding() }];
        if let Some(x) = extra { e.push(BindGroupEntry { binding: 6, resource: BindingResource::TextureView(x) }) }
        g.dev.create_bind_group(&BindGroupDescriptor { label: None, layout: l, entries: &e })
    };
    match &i.pre {
        Some(p) => {
            let t = v(&tex(g, s.w.div_ceil(4), s.h.div_ceil(4), TextureFormat::Rgba16Float, TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING));
            Bound { bg: mk(&i.l, Some(&t)), pre: Some((mk(&p.l, None), t)) }
        }
        None => Bound { bg: mk(&i.l, None), pre: None },
    }
}
fn draw(e: &mut CommandEncoder, i: &Ink, b: &Bound, out: &TextureView) {
    let mut go = |p: &RenderPipeline, bg: &BindGroup, out: &TextureView| {
        let mut rp = e.begin_render_pass(&RenderPassDescriptor { label: None, color_attachments: &[Some(RenderPassColorAttachment { view: out, resolve_target: None, ops: Operations::default() })], ..Default::default() });
        rp.set_pipeline(p); rp.set_bind_group(0, bg, &[]); rp.draw(0..3, 0..1);
    };
    if let (Some(p), Some((bg, t))) = (&i.pre, &b.pre) { go(&p.p, bg, t) }
    go(&i.p, &b.bg, out);
}
fn image(g: &Gpu, i: &Ink, s: &Scene) -> Vec<u8> {
    let out = tex(g, s.w, s.h, TextureFormat::Rgba16Float, TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC);
    let bpr = (s.w * 8).div_ceil(256) * 256;
    let b = g.dev.create_buffer(&BufferDescriptor { label: None, size: (bpr * s.h) as u64, usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut e = g.dev.create_command_encoder(&Default::default());
    draw(&mut e, i, &bind(g, i, s), &out.create_view(&Default::default()));
    e.copy_texture_to_buffer(out.as_image_copy(), TexelCopyBufferInfo { buffer: &b, layout: TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: None } }, out.size());
    g.q.submit([e.finish()]);
    b.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    g.dev.poll(Maintain::Wait);
    let d = b.slice(..).get_mapped_range();
    // linear half -> sRGB 8 bit through a table (what the swapchain stores)
    let lut: Vec<u8> = (0..=65535u32).map(|x| { let v = f16::from_bits(x as u16).to_f32(); let v = if v.is_nan() { 1.0 } else { v.clamp(0.0, 1.0) }; ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 }) * 255.0 + 0.5) as u8 }).collect();
    let mut o = Vec::with_capacity((s.w * s.h * 3) as usize);
    for y in 0..s.h as usize { for x in 0..s.w as usize { let p = y * bpr as usize + x * 8; for c in 0..3 { o.push(lut[u16::from_le_bytes([d[p + c * 2], d[p + c * 2 + 1]]) as usize]); } } }
    o
}
fn save(path: &str, w: u32, h: u32, rgb: &[u8]) {
    let mut e = png::Encoder::new(std::io::BufWriter::new(fs::File::create(path).unwrap()), w, h);
    e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
}
/// Register pressure: compile the pass as a compute kernel and read Metal's maxTotalThreadsPerThreadgroup (1024 = few registers).
fn regs(path: &str) {
    let s = src(path).replace("@fragment\nfn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32>", "fn fragment(in: FullscreenVertexOutput) -> vec4<f32>");
    let s = s.replace("textureSample(screen_texture, texture_sampler, in.uv + vec2<f32>(shim, 0.0))", "textureSampleLevel(screen_texture, texture_sampler, in.uv + vec2<f32>(shim, 0.0), 0.0)").replace("in.uv + bl).rgb", "in.uv + bl, 0.0).rgb").replace("textureSample(screen", "textureSampleLevel(screen");
    let s = s[..s.find("@vertex fn ib_vs").unwrap()].to_string() + "@group(1) @binding(0) var ib_out: texture_storage_2d<rgba16float, write>;\n@compute @workgroup_size(8, 8) fn ib_cs(@builtin(global_invocation_id) id: vec3<u32>) { let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(3200.0, 1800.0); textureStore(ib_out, id.xy, fragment(FullscreenVertexOutput(vec4<f32>(0.0), uv))); }";
    let m = naga::front::wgsl::parse_str(&s).unwrap_or_else(|e| panic!("{}", e.emit_to_string(&s)));
    let i = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all()).validate(&m).unwrap();
    let o = naga::back::msl::Options { lang_version: (2, 4), fake_missing_bindings: true, zero_initialize_workgroup_memory: false, force_loop_bounding: false, ..Default::default() };
    let (t, _) = naga::back::msl::write_string(&m, &i, &o, &Default::default()).unwrap();
    if let Ok(f) = std::env::var("IB_MSL") { fs::write(f, &t).unwrap() }
    let d = metal::Device::system_default().unwrap();
    let c = metal::CompileOptions::new(); c.set_fast_math_enabled(true); c.set_language_version(metal::MTLLanguageVersion::V2_4);
    let l = d.new_library_with_source(&t, &c).unwrap();
    let p = d.new_compute_pipeline_state_with_function(&l.get_function("ib_cs", None).unwrap()).unwrap();
    println!("{:<34} threads {}  (msl {} lines)", path.rsplit('/').next().unwrap(), p.max_total_threads_per_threadgroup(), t.lines().count());
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "regs" { for p in &a[1..] { regs(p) } return }
    let inst = Instance::new(&InstanceDescriptor { backends: Backends::METAL, ..Default::default() });
    let ad = futures_lite::future::block_on(inst.request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    let (dev, q) = futures_lite::future::block_on(ad.request_device(&DeviceDescriptor { label: None, required_features: Features::empty(), required_limits: ad.limits(), memory_hints: Default::default() }, None)).unwrap();
    let g = Gpu { dev, q };
    match a[0].as_str() {
        "png" => { let s = scene(&g, &a[3]); save(&a[2], s.w, s.h, &image(&g, &ink(&g, &a[1]), &s)); }
        "diff" => {
            let (x, y) = (ink(&g, &a[1]), ink(&g, &a[2]));
            println!("{:<12} {:>8} {:>8} {:>8} {:>8} {:>8} {:>5}", "view", "%px>0", "%px>2", "%px>8", "%px>32", "mean", "max");
            for d in &a[4..] {
                let s = scene(&g, d);
                let (p, r) = (image(&g, &x, &s), image(&g, &y, &s));
                let (mut n, mut sum, mut mx) = ([0u64; 4], 0u64, 0u8);
                let mut dv = Vec::with_capacity(p.len());
                for (u, v) in p.chunks(3).zip(r.chunks(3)) {
                    let m = (0..3).map(|c| u[c].abs_diff(v[c])).max().unwrap();
                    for (k, t) in [0u8, 2, 8, 32].iter().enumerate() { n[k] += (m > *t) as u64 }
                    sum += m as u64; mx = mx.max(m);
                    dv.extend([255 - m.saturating_mul(8); 3]);
                }
                let t = (s.w * s.h) as f64;
                let name = Path::new(d).file_name().unwrap().to_string_lossy().to_string();
                println!("{:<12} {:>8.3} {:>8.3} {:>8.4} {:>8.4} {:>8.4} {:>5}", name, n[0] as f64 / t * 100.0, n[1] as f64 / t * 100.0, n[2] as f64 / t * 100.0, n[3] as f64 / t * 100.0, sum as f64 / t, mx);
                if a[3] != "-" { fs::create_dir_all(&a[3]).unwrap(); for (k, i) in [("a", &p), ("b", &r), ("d", &dv)] { save(&format!("{}/{name}_{k}.png", a[3]), s.w, s.h, i) } }
            }
        }
        "time" => {
            let (reps, n) = (a[1].parse::<usize>().unwrap(), a[2].parse::<usize>().unwrap());
            let s = scene(&g, &a[3]);
            let out = tex(&g, s.w, s.h, TextureFormat::Rgba16Float, TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
            let sh: Vec<(Ink, Bound)> = a[4..].iter().map(|p| { let i = ink(&g, p); let b = bind(&g, &i, &s); (i, b) }).collect();
            let run = |k: usize| { let t = Instant::now(); let mut e = g.dev.create_command_encoder(&Default::default()); for _ in 0..n { draw(&mut e, &sh[k].0, &sh[k].1, &out); } let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)); let d2 = done.clone(); g.q.submit([e.finish()]); g.q.on_submitted_work_done(move || d2.store(true, std::sync::atomic::Ordering::Release));
                // never Maintain::Wait here: wgpu-hal waits with sleep(1 ms), which this machine stretches to ~9 ms
                while !done.load(std::sync::atomic::Ordering::Acquire) { g.dev.poll(Maintain::Poll); std::hint::spin_loop(); }
                t.elapsed().as_secs_f64() * 1e3 / n as f64 };
            for k in 0..sh.len() { run(k); run(k); }
            let mut t = vec![vec![]; sh.len()];
            for _ in 0..reps { t[0].push(run(0)); for k in 1..sh.len() { t[k].push(run(k)); t[0].push(run(0)); } }
            for (k, v) in t.iter_mut().enumerate() { v.sort_by(f64::total_cmp); println!("{:<40} med {:.3} ms  min {:.3}  max {:.3}  n{}", a[4 + k].rsplit('/').take(2).collect::<Vec<_>>().join("<"), v[v.len() / 2], v[0], v[v.len() - 1], v.len()); }
        }
        _ => panic!("diff|time|png"),
    }
}
