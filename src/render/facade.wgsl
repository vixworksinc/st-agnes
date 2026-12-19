// Weathered exterior render: the scanned plaster (for its pits, flakes and
// normal detail), recoloured into faded pink / beige / grey zones, with patches
// where the render has fallen off and the brick shows through, rain streaks,
// and rising damp along the base. Everything is placed in world space, so a
// 60 m wall never repeats.

#import bevy_pbr::{
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::alpha_discard,
}
#import st_agnes::parallax::parallax_uv
#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
    prepass_io::{VertexOutput, FragmentOutput},
    pbr_deferred_functions::deferred_output,
}
#else
#import bevy_pbr::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
}
#endif

struct Facade {
    // x: seed, y: how much render has come away (0..1), z: brick row height, w: camera exposure
    params: vec4<f32>,
}
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> facade: Facade;
// xyz: toward the sun, w: sky fill brightness (nits)
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var<uniform> sky: vec4<f32>;
// parallax: x depth scale, y layers (0 = off), z relief steps, w fade distance (m)
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var<uniform> par: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var depth_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var depth_smp: sampler;

fn hash2(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash2(i);
    let b = hash2(i + vec2<f32>(1.0, 0.0));
    let c = hash2(i + vec2<f32>(0.0, 1.0));
    let d = hash2(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p0: vec2<f32>) -> f32 {
    var p = p0;
    var s = 0.0;
    var a = 0.5;
    for (var i = 0; i < 5; i++) {
        s += a * vnoise(p);
        p = p * 2.03 + vec2<f32>(11.7, 5.3);
        a *= 0.5;
    }
    return s / 0.97;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    // The scanned render's pits and flakes get real depth; the weathering painted
    // over it below is flat, in world space.
    var pin = in;
#ifdef VERTEX_TANGENTS
    pin.uv = parallax_uv(depth_tex, depth_smp, par, in.uv, in.world_position.xyz, in.world_normal, in.world_tangent);
#endif
    var pbr_input = pbr_input_from_standard_material(pin, is_front);
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    let n = normalize(in.world_normal);
    let wp = in.world_position.xyz;
    let side = abs(n.x) > 0.5;
    let vertical = 1.0 - step(0.5, abs(n.y));
    // Position on the wall: along it, and up.
    let u = select(wp.x, wp.z + 113.0, side) + facade.params.x;
    let y = wp.y;
    let p = vec2<f32>(u, y);

    // ---- the render: faded paint in big zones ----------------------------------
    let scan = pbr_input.material.base_color.rgb;
    let l = dot(scan, vec3<f32>(0.3, 0.59, 0.11));
    let zone = fbm(p * 0.045);
    var tint = mix(vec3<f32>(0.74, 0.50, 0.48), vec3<f32>(0.74, 0.62, 0.50), smoothstep(0.38, 0.62, zone));
    tint = mix(tint, vec3<f32>(0.62, 0.60, 0.57), smoothstep(0.58, 0.78, fbm(p * 0.09 + 17.0)) * 0.75);
    // Patched-up sections in a yellower render, low down.
    tint = mix(tint, vec3<f32>(0.78, 0.64, 0.40), smoothstep(0.64, 0.68, fbm(p * vec2<f32>(0.16, 0.22) + 5.0)) * (1.0 - smoothstep(2.5, 4.0, y)) * 0.85);
    var col = tint * clamp(0.35 + l * 1.15, 0.55, 1.25);

    // ---- where the render has fallen off: brick -----------------------------------
    let shape = fbm(p * vec2<f32>(0.32, 0.42) + 3.0) + vnoise(p * 5.0) * 0.07 + vnoise(p * 1.3) * 0.05;
    let lost = facade.params.y + (1.0 - smoothstep(0.0, 2.2, y)) * 0.1;
    let m = shape + lost * 0.25;
    let exposed = smoothstep(0.655, 0.665, m) * vertical;
    let rim = (smoothstep(0.62, 0.655, m) - exposed) * vertical;

    let bh = facade.params.z;
    let row = floor(y / bh);
    let bu = u / 0.25 + 0.5 * (row - 2.0 * floor(row * 0.5));
    let cell = vec2<f32>(floor(bu), row);
    let f = vec2<f32>(fract(bu), fract(y / bh));
    let mortar = 1.0 - smoothstep(0.0, 0.05, f.x) * smoothstep(1.0, 0.95, f.x) * smoothstep(0.0, 0.16, f.y) * smoothstep(1.0, 0.84, f.y);
    let h = hash2(cell + 91.0);
    var brick = mix(vec3<f32>(0.58, 0.55, 0.50), vec3<f32>(0.52, 0.32, 0.24), smoothstep(0.45, 0.75, h));
    brick = mix(brick, vec3<f32>(0.34, 0.30, 0.27), step(0.9, h));
    brick *= 0.8 + 0.35 * vnoise(p * 40.0) * vnoise(p * 9.0 + 3.0) + 0.1 * hash2(cell);
    let mortar_col = vec3<f32>(0.46, 0.44, 0.40);
    var bare = mix(brick, mortar_col, mortar);
    // The render stands proud of the brick: a shadow just inside the edge.
    bare *= 0.62 + 0.38 * smoothstep(0.665, 0.72, m);
    col = mix(col, bare, exposed);
    // A clean, whiter break line where it came away.
    col = mix(col, vec3<f32>(0.82, 0.80, 0.74) * clamp(l * 1.6, 0.7, 1.1), rim * 0.7);

    // ---- rain streaks and soot ------------------------------------------------------
    let streak = smoothstep(0.5, 0.9, vnoise(vec2<f32>(u * 1.6, y * 0.05 + 7.0))) * (0.45 + 0.55 * vnoise(vec2<f32>(u * 11.0, y * 0.25)));
    col *= 1.0 - 0.55 * streak;
    col *= 0.68 + 0.32 * fbm(p * 0.6 + 40.0);
    // Rising damp: dark, slightly green, with a ragged tide line.
    let tide = 0.6 + 0.9 * fbm(vec2<f32>(u * 0.35, 3.0));
    let damp = 1.0 - smoothstep(tide - 0.25, tide + 0.05, y);
    col = mix(col, col * vec3<f32>(0.5, 0.54, 0.46), damp * 0.85 * vertical);

    pbr_input.material.base_color = vec4<f32>(col, pbr_input.material.base_color.a);
    // Skylight: the open sky lights the outside walls far more than the dim
    // ambient (which is set for the dark interior). Strongest on the shaded side,
    // less near the ground where the trees and rubble block the sky.
    let shade = 1.0 - max(dot(n, normalize(sky.xyz)), 0.0);
    let view = 0.55 + 0.45 * smoothstep(0.0, 6.0, y);
    // Pre-exposed (alpha 0): the deferred renderer drops the exposure scale on emissive.
    pbr_input.material.emissive = vec4<f32>(col * sky.w * shade * view * vertical * pbr_input.diffuse_occlusion.x * facade.params.w, 0.0);
    pbr_input.material.perceptual_roughness = clamp(mix(pbr_input.material.perceptual_roughness, 0.93, exposed) - damp * 0.15, 0.3, 1.0);
    pbr_input.diffuse_occlusion *= 1.0 - mortar * exposed * 0.45;
    // Bare brick doesn't have the render's flake relief.
    pbr_input.N = normalize(mix(pbr_input.N, n, exposed * 0.8));

#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
