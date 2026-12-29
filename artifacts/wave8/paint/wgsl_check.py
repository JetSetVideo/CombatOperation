#!/usr/bin/env python3
"""naga 24 check of a post-pass shader, both #ifdef pages. Usage: python3 artifacts/wave8/paint/wgsl_check.py <file.wgsl> [DEF ...]
(copy of artifacts/ink2/wgsl_check.py of the main tree with its own output file and with shader_defs; naga itself is read from there)"""
import re, subprocess, sys, pathlib, os
REG = next(pathlib.Path.home().glob(".cargo/registry/src/*/bevy_render-0.16.1"))
v = re.sub(r"#define_import_path.*\n", "", (REG / "src/view/view.wgsl").read_text())
structs = "\n".join(m.group(0) for m in re.finditer(r"struct \w+ \{.*?\n\};?", v, re.S))
FS = "struct FullscreenVertexOutput {\n @builtin(position) position: vec4<f32>,\n @location(0) uv: vec2<f32>,\n};"
defs, out, on = set(sys.argv[2:]), [], [True]
for l in pathlib.Path(sys.argv[1]).read_text().splitlines():
    t = l.split()
    if t[:1] == ["#ifdef"]: on.append(t[1] in defs)
    elif t[:1] == ["#ifndef"]: on.append(t[1] not in defs)
    elif t[:1] == ["#else"]: on[-1] = not on[-1]
    elif t[:1] == ["#endif"]: on.pop()
    elif all(on): out.append(l)
src = "\n".join(out).replace("#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput", FS).replace("#import bevy_render::view::View", structs)
o = pathlib.Path.home() / ".hermes/cache/scratch/w8/paint/check.wgsl"
o.write_text(src)
r = subprocess.run([str(pathlib.Path.home() / "Desktop/CombatOperation/artifacts/ink2/tools/bin/naga"), str(o)], capture_output=True, text=True)
print(pathlib.Path(sys.argv[1]).name, sorted(defs), r.stdout[-300:], r.stderr[-2500:], "rc", r.returncode)
sys.exit(r.returncode)
