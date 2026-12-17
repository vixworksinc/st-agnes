// Parallax (relief) mapping for the custom wall, floor and facade shaders.
// Same idea as Bevy's own `bevy_pbr::parallax_mapping` (steep layers, then a
// binary search between the last two), with the things it lacks:
//  - a distance fade: beyond `par.w` metres the effect is gone (and the layer
//    count drops on the way there), so far surfaces cost nothing and don't swim;
//  - grazing-angle control: the ray's tangent-space slope is capped and the
//    depth scale eased to zero as the view runs along the surface, so the
//    texture doesn't slide around near silhouettes;
//  - a mip level that follows distance, so the height field doesn't shimmer.
// The callers apply this to the UV *before* each texture read (each of the
// anti-tiling reads shifts its UV first, then gets its own parallax).

#define_import_path st_agnes::parallax

#import bevy_pbr::{mesh_view_bindings::view, pbr_functions::calculate_tbn_mikktspace}

// par: x depth scale (UV units at full strength), y max layers (0 = off),
//      z relief refinement steps, w fade-out distance in metres (0 = no fade).
// The depth map holds 1 - height (1 = deepest), like Bevy's `depth_map`.
fn parallax_uv(
    depth_tex: texture_2d<f32>,
    depth_smp: sampler,
    par: vec4<f32>,
    uv: vec2<f32>,
    world_pos: vec3<f32>,
    world_normal: vec3<f32>,
    world_tangent: vec4<f32>,
) -> vec2<f32> {
    if (par.y < 1.0 || par.x <= 0.0 || dot(world_tangent.xyz, world_tangent.xyz) < 1.0e-6) {
        return uv;
    }
    let to_cam = view.world_position - world_pos;
    let dist = max(length(to_cam), 1.0e-4);
    var fade = 1.0;
    if (par.w > 0.0) {
        fade = 1.0 - smoothstep(par.w * 0.6, par.w, dist);
    }
    let tbn = calculate_tbn_mikktspace(world_normal, world_tangent);
    let v = to_cam / dist;
    // Toward the camera in tangent space, then flipped to point into the surface.
    let vt = -vec3<f32>(dot(v, tbn[0]), dot(v, tbn[1]), dot(v, tbn[2]));
    let steep = abs(vt.z);
    // Ease out as the view runs along the surface, and cap the slope that is left.
    let graze = smoothstep(0.06, 0.3, steep);
    let scale = par.x * fade * graze;
    if (scale < 1.0e-5) {
        return uv;
    }
    let slope = vt.xy * vec2<f32>(1.0, -1.0) / max(steep, 0.3);
    let layers = max(mix(par.y, 2.0, steep) * mix(0.35, 1.0, fade), 2.0);
    let layer_depth = 1.0 / layers;
    var delta = scale * layer_depth * slope;
    // Far away the finest mips of the height field only flicker.
    let lod = clamp(log2(max(dist, 1.0)) - 1.0, 0.0, 4.0);

    var p = uv;
    var cur = 0.0;
    var d = textureSampleLevel(depth_tex, depth_smp, p, lod).r;
    for (var i = 0; i < 64; i++) {
        if (!(d > cur) || f32(i) > layers) {
            break;
        }
        cur += layer_depth;
        p += delta;
        d = textureSampleLevel(depth_tex, depth_smp, p, lod).r;
    }
    // Relief refinement: binary search between the last two layers.
    delta *= 0.5;
    var dd = 0.5 * layer_depth;
    p -= delta;
    cur -= dd;
    let steps = i32(par.z);
    for (var i = 0; i < steps; i++) {
        d = textureSampleLevel(depth_tex, depth_smp, p, lod).r;
        delta *= 0.5;
        dd *= 0.5;
        if (d > cur) {
            p += delta;
            cur += dd;
        } else {
            p -= delta;
            cur -= dd;
        }
    }
    return p;
}
