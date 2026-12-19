// Inside walls and floors without the obvious repeat. The scan is read twice,
// shifted by two different random offsets, and the two are cross-faded in big
// soft blobs laid out in world space: any one feature of the photo turns up in
// different places along a wall instead of every 2-3 m. Most of the surface
// needs only one read; only the cross-fade bands pay for two. On top: large,
// slow light/dark variation and grime gathering along the bottom of the walls.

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

// x: seed, y: blob scale (1/m), z: storey height (m), w: grime strength
@group(#{MATERIAL_BIND_GROUP}) @binding(100) var<uniform> anti: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(101) var brick_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(102) var brick_smp: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(103) var brick_nrm: texture_2d<f32>;
// parallax: x depth scale, y layers (0 = off), z relief steps, w fade distance (m)
@group(#{MATERIAL_BIND_GROUP}) @binding(104) var<uniform> par: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(105) var depth_tex: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(106) var depth_smp: sampler;

// This fragment's UV with parallax applied (for a UV already shifted by the anti-tiling).
fn pom(in: VertexOutput, uv: vec2<f32>) -> vec2<f32> {
#ifdef VERTEX_TANGENTS
    return parallax_uv(depth_tex, depth_smp, par, uv, in.world_position.xyz, in.world_normal, in.world_tangent);
#else
    return uv;
#endif
}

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

// Height above the floor of the storey this point is on. The basement's floor
// (-4.2 m) is off the storey grid, so it is measured from there.
fn storey_h0(y: f32) -> f32 {
    if (y < -0.3) {
        return y + 4.2;
    }
    return y - floor((y + 0.3) / anti.z) * anti.z;
}

fn offset(i: f32) -> vec2<f32> {
    return vec2<f32>(hash2(vec2<f32>(i, 3.17 + anti.x)), hash2(vec2<f32>(i + 0.5, 7.71 - anti.x)));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let n = normalize(in.world_normal);
    let wp = in.world_position.xyz;
    let flat = abs(n.y) > 0.5;
    // Where we are on this surface, in metres.
    let p = select(select(wp.xy, vec2<f32>(wp.z, wp.y), abs(n.x) > 0.5), wp.xz, flat);

    var pbr_input: bevy_pbr::pbr_types::PbrInput;
#ifdef VERTEX_UVS_A
    if (flat) {
        // Floors and ceilings are tiles and panels laid on a grid: shifting the read
        // would break the grout lines, so they keep their own UVs.
        var f = in;
        f.uv = pom(in, in.uv);
        pbr_input = pbr_input_from_standard_material(f, is_front);
    } else {
    // Which two offsets, and how far between them.
    let k = (vnoise(p * anti.y + anti.x) * 0.65 + vnoise(p * anti.y * 2.3 + 17.0) * 0.35) * 7.0;
    let i = floor(k);
    let w = smoothstep(0.32, 0.68, fract(k));
    var a = in;
    a.uv = pom(in, in.uv + offset(i));
    if (w < 0.999) {
        pbr_input = pbr_input_from_standard_material(a, is_front);
        if (w > 0.001) {
            var b = in;
            b.uv = pom(in, in.uv + offset(i + 1.0));
            let pb = pbr_input_from_standard_material(b, is_front);
            pbr_input.material.base_color = mix(pbr_input.material.base_color, pb.material.base_color, w);
            pbr_input.material.perceptual_roughness = mix(pbr_input.material.perceptual_roughness, pb.material.perceptual_roughness, w);
            pbr_input.diffuse_occlusion = mix(pbr_input.diffuse_occlusion, pb.diffuse_occlusion, w);
            pbr_input.N = normalize(mix(pbr_input.N, pb.N, w));
        }
    } else {
        var b = in;
        b.uv = pom(in, in.uv + offset(i + 1.0));
        pbr_input = pbr_input_from_standard_material(b, is_front);
    }
    }
#else
    var f = in;
    f.uv = pom(in, in.uv);
    pbr_input = pbr_input_from_standard_material(f, is_front);
#endif
    pbr_input.material.base_color = alpha_discard(pbr_input.material, pbr_input.material.base_color);

    // Big, slow patches lighter and darker (damp, sun-bleach, soot).
    let macro_v = vnoise(p * 0.11 + 31.0 + anti.x) * 0.6 + vnoise(p * 0.37 - 9.0) * 0.4;
    var shade = mix(0.72, 1.1, macro_v);
    if (!flat) {
        // Grime along the bottom of each storey's walls, in uneven tide marks.
        let h = storey_h0(wp.y);
        let tide = 0.35 + vnoise(vec2<f32>(p.x * 0.8, 0.0)) * 0.5;
        shade *= 1.0 - anti.w * (1.0 - smoothstep(0.0, tide, h));
    }
    pbr_input.material.base_color = vec4<f32>(pbr_input.material.base_color.rgb * shade, pbr_input.material.base_color.a);

    // ---- decades of neglect --------------------------------------------------
    var col = pbr_input.material.base_color.rgb;
    var rough = pbr_input.material.perceptual_roughness;
    // Plaster fallen away here and there, mostly low down where the damp got in,
    // the brickwork behind showing through. Small, occasional patches with a soft
    // edge, not whole walls of brick.
    if (!flat && anti.w > 0.0) {
        let m = vnoise(p * 0.32 + 211.0 + anti.x) * 0.62 + vnoise(p * 1.3 - 40.0) * 0.26 + vnoise(p * 6.0 + 3.0) * 0.12;
        let low = 1.0 - smoothstep(0.0, 1.6, storey_h0(wp.y));
        let v = m + low * 0.1;
        let bare = smoothstep(0.76, 0.775, v) * smoothstep(1.6, 1.7, storey_h0(wp.y));
        let rim = smoothstep(0.72, 0.76, v) * (1.0 - bare);
        if (bare > 0.0) {
            let buv = p / vec2<f32>(1.4, 1.4);
            let bc = textureSample(brick_tex, brick_smp, buv).rgb * 0.85;
            let bn = textureSample(brick_nrm, brick_smp, buv).xyz * 2.0 - 1.0;
            col = mix(col, bc, bare);
            rough = mix(rough, 0.92, bare);
            let t = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.x) > 0.5);
            let bump = normalize(n + t * bn.x * 0.8 + vec3<f32>(0.0, 1.0, 0.0) * bn.y * 0.8);
            pbr_input.N = normalize(mix(pbr_input.N, bump, bare));
        }
        col *= 1.0 - rim * 0.3;
    }
    // ---- the house style: one scheme through the whole building ----------------
    // Walls: a dark base row, glazed mint tiles to shoulder height with a cream cap,
    // then cream plaster with moss coming down it. Floors: black and white check.
    // The scan underneath still gives the relief (and shows where tiles are gone).
    let storey_h = storey_h0(wp.y);
    let scan_l = clamp(dot(col, vec3<f32>(0.3, 0.55, 0.15)) * 2.4, 0.55, 1.3);
    var tiles = 0.0;
    if (!flat && anti.w > 0.0) {
        let t = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(n.x) > 0.5);
        let up = vec3<f32>(0.0, 1.0, 0.0);
        let side = sign(dot(n, select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.x) > 0.5)));
        let cap0 = 1.42;
        if (storey_h < 0.13) {
            // The base row: near-black glazed tile, scuffed.
            col = vec3<f32>(0.018, 0.026, 0.024) * mix(0.8, 1.3, vnoise(p * 9.0));
            rough = 0.32;
            let e = min(storey_h, 0.13 - storey_h);
            pbr_input.N = normalize(n + up * (1.0 - smoothstep(0.0, 0.02, e)) * sign(storey_h - 0.065) * 0.6);
            tiles = 1.0;
        } else if (storey_h < cap0) {
            // Glazed tiles, 15 cm, grout pressed in between, edges rounded over.
            let tc = vec2<f32>(p.x / 0.15, (storey_h - 0.13) / 0.15);
            let cell = floor(tc);
            let f = fract(tc);
            let h = hash2(cell + anti.x * 0.37 + vec2<f32>(storey_h - storey_h0(wp.y), 0.0));
            let ex = min(f.x, 1.0 - f.x);
            let ey = min(f.y, 1.0 - f.y);
            let grout = 1.0 - smoothstep(0.025, 0.05, min(ex, ey));
            // Some fallen off (more low down): the grey adhesive and the scan behind.
            let gone = step(h, 0.035 + 0.06 * (1.0 - smoothstep(0.1, 0.8, storey_h)));
            var tile = vec3<f32>(0.33, 0.55, 0.42) * mix(0.82, 1.06, hash2(cell * 1.7 + 5.0));
            // Crazed, stained glaze: darker in blotches, moss in the joints.
            tile *= mix(0.8, 1.0, vnoise(p * 5.0 + cell));
            let moss_j = smoothstep(0.55, 0.8, vnoise(p * 1.4 + 77.0)) * grout;
            col = mix(tile, vec3<f32>(0.2, 0.2, 0.17), grout);
            col = mix(col, vec3<f32>(0.05, 0.08, 0.03), moss_j * 0.8);
            // Old glaze, crazed and filmed over: a satin sheen, sharper on the cleaner tiles.
            rough = mix(mix(0.22, 0.4, hash2(cell * 3.1 + 9.0) * 0.6 + vnoise(p * 3.0) * 0.4), 0.9, grout);
            // Bevel: the normal rolls over toward each edge; the grout sits back.
            let bx = (1.0 - smoothstep(0.04, 0.14, ex)) * sign(f.x - 0.5) * side;
            let by = (1.0 - smoothstep(0.04, 0.14, ey)) * sign(f.y - 0.5);
            let bev = normalize(n + t * bx * 0.55 + up * by * 0.55);
            pbr_input.N = normalize(mix(bev, pbr_input.N, grout * 0.7));
            if (gone > 0.5) {
                col = mix(vec3<f32>(0.24, 0.23, 0.2), col * 0.6, 0.4) * scan_l;
                rough = 0.95;
                pbr_input.N = normalize(mix(pbr_input.N, n, 0.3));
            }
            tiles = 1.0;
        } else if (storey_h < cap0 + 0.08) {
            // The cap: a rounded cream bullnose standing proud of the tiles.
            let k = (storey_h - cap0) / 0.08;
            col = vec3<f32>(0.6, 0.58, 0.48) * mix(0.85, 1.0, vnoise(p * 6.0));
            rough = 0.3;
            pbr_input.N = normalize(n + up * (k - 0.5) * 1.6);
            tiles = 1.0;
        } else {
            // Plaster, painted cream, the scan's cracks and flaking for its surface.
            var plaster = vec3<f32>(0.64, 0.62, 0.5) * scan_l;
            rough = 0.55;
            // Paint peeled off in sheets: the grey coat under it, a lifted edge round it.
            let pv = vnoise(p * 0.9 + 400.0 + anti.x) * 0.7 + vnoise(p * 4.0 - 7.0) * 0.3;
            let peel = smoothstep(0.66, 0.68, pv);
            let lip = smoothstep(0.6, 0.66, pv) * (1.0 - peel);
            plaster = mix(plaster, vec3<f32>(0.3, 0.29, 0.25) * scan_l, peel);
            plaster *= 1.0 - lip * 0.35;
            rough = mix(rough, 0.95, peel);
            // Moss: down from the ceiling in long green-black runs, and in patches
            // spreading over the cap.
            let mx = p.x * 1.6;
            let run_len = (anti.z - 0.35 - cap0) * (0.3 + vnoise(vec2<f32>(mx, 13.0)) * 0.9);
            let from_top = anti.z - 0.35 - storey_h;
            let runs = smoothstep(0.45, 0.75, vnoise(vec2<f32>(mx, 61.0 + anti.x))) * (1.0 - smoothstep(run_len * 0.5, run_len, from_top));
            let moss_patch = smoothstep(0.62, 0.8, vnoise(p * 0.8 + 19.0)) * (1.0 - smoothstep(0.0, 0.9, storey_h - cap0 - 0.08));
            let moss = clamp(max(runs, moss_patch) * (0.6 + vnoise(p * 7.0) * 0.6), 0.0, 1.0);
            plaster = mix(plaster, vec3<f32>(0.09, 0.13, 0.05) * scan_l, moss * 0.85);
            rough = mix(rough, 1.0, moss);
            col = plaster;
        }
    } else if (n.y > 0.5 && anti.w < 0.01) {
        // Floors: 30 cm black and white check, glazed, grout lines, chips and gaps.
        let tc = p / 0.3;
        let cell = floor(tc);
        let f = fract(tc);
        let h = hash2(cell + 3.3);
        let dark = (i32(cell.x) + i32(cell.y)) % 2 != 0;
        var tile = select(vec3<f32>(0.5, 0.48, 0.41), vec3<f32>(0.012, 0.012, 0.014), dark);
        tile *= mix(0.85, 1.08, hash2(cell * 2.3 + 1.0)) * mix(0.82, 1.0, vnoise(p * 6.0 + cell));
        let e = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
        let grout = 1.0 - smoothstep(0.012, 0.03, e);
        col = mix(tile, vec3<f32>(0.12, 0.115, 0.1), grout);
        // Worn: polished where the feet went, dull and scuffed elsewhere.
        rough = mix(mix(0.18, 0.45, hash2(cell * 1.9 + 4.0) * 0.5 + vnoise(p * 0.9 + 3.0) * 0.5), 0.85, grout);
        let bx = (1.0 - smoothstep(0.02, 0.07, min(f.x, 1.0 - f.x))) * sign(f.x - 0.5);
        let bz = (1.0 - smoothstep(0.02, 0.07, min(f.y, 1.0 - f.y))) * sign(f.y - 0.5);
        pbr_input.N = normalize(n + vec3<f32>(bx, 0.0, bz) * 0.35);
        if (step(h, 0.05) > 0.5) {
            // Lifted: the screed under it.
            col = vec3<f32>(0.2, 0.19, 0.17) * scan_l;
            rough = 0.95;
            pbr_input.N = n;
        }
        tiles = 1.0;
    }
    // No metal in tile, grout or plaster (the scans' metal channel stays out of it).
    if (!flat && anti.w > 0.0 || n.y > 0.5 && anti.w < 0.01) {
        pbr_input.material.metallic = 0.0;
    }
    // Everything faded, yellowed and greyed (the tiles keep more of their colour).
    let lum = dot(col, vec3<f32>(0.3, 0.55, 0.15));
    col = mix(col, vec3<f32>(lum) * vec3<f32>(1.05, 0.98, 0.84), mix(0.35, 0.12, tiles)) * mix(0.86, 0.95, tiles);
    if (!flat) {
        let room_h = anti.z - 0.35;
        // Rising damp: a brown stain up from the floor with a dark, ragged tide line.
        let line = 0.7 + vnoise(vec2<f32>(p.x * 0.45, 3.0)) * 0.75 + vnoise(vec2<f32>(p.x * 3.0, 9.0)) * 0.12;
        let below = 1.0 - smoothstep(line - 0.04, line, storey_h);
        let rim = smoothstep(line - 0.12, line - 0.02, storey_h) * below;
        col = mix(col, col * vec3<f32>(0.62, 0.52, 0.38), below * mix(0.75, 0.3, tiles));
        col *= 1.0 - rim * 0.45;
        // Water run down from the slab above: streaks hanging from the ceiling.
        let colx = p.x * 2.2;
        let streak = smoothstep(0.72, 0.9, vnoise(vec2<f32>(colx, 41.0 + anti.x)));
        let reach = room_h * (0.25 + vnoise(vec2<f32>(colx, 7.0)) * 0.75);
        let from_top = room_h - storey_h;
        let run = streak * (1.0 - smoothstep(reach * 0.6, reach, from_top)) * step(0.0, from_top);
        col = mix(col, col * vec3<f32>(0.45, 0.38, 0.28), run * 0.8);
        rough = mix(rough, rough * 0.7, run);
        // Soot and grime gathered under the ceiling.
        col *= 1.0 - 0.5 * smoothstep(room_h - 1.1, room_h, storey_h);
    } else if (n.y > 0.5) {
        // Dust settled thick where nobody walks: grey, matte, gathering along walls.
        let dust = smoothstep(0.35, 0.75, vnoise(p * 0.6 + 13.0) * 0.7 + vnoise(p * 3.1) * 0.3);
        col = mix(col, vec3<f32>(0.2, 0.19, 0.17), dust * 0.25);
        rough = mix(rough, 1.0, dust * 0.45);
        // Old dark stains soaked into the floor.
        let stain = smoothstep(0.7, 0.76, vnoise(p * 0.45 + 101.0));
        col *= 1.0 - stain * 0.55;
    } else if (anti.w < 0.01) {
        // Ceilings: a suspended ceiling of 60 cm fibre tiles in a painted T-bar grid,
        // water-stained, some cracked and sagging, some gone (the dark void above,
        // the grid still hanging across it).
        let tc = p / 0.6;
        let cell = floor(tc);
        let f = fract(tc);
        let h = hash2(cell + 41.0);
        let e = min(min(f.x, 1.0 - f.x), min(f.y, 1.0 - f.y));
        let bar = 1.0 - smoothstep(0.018, 0.03, e);
        // Fissured mineral fibre: speckled, pinholed, the scan's grain under it.
        var tile = vec3<f32>(0.6, 0.58, 0.5) * mix(0.8, 1.1, scan_l - 0.4);
        tile *= 0.9 + 0.1 * hash2(floor(p * 70.0)) - 0.12 * smoothstep(0.7, 0.9, vnoise(p * 25.0));
        tile *= mix(0.85, 1.05, hash2(cell * 1.3 + 2.0));
        var tn = normalize(n + vec3<f32>((1.0 - smoothstep(0.03, 0.1, min(f.x, 1.0 - f.x))) * sign(f.x - 0.5), 0.0, (1.0 - smoothstep(0.03, 0.1, min(f.y, 1.0 - f.y))) * sign(f.y - 0.5)) * 0.4);
        var tr = 0.95;
        // Brown water rings and tide marks.
        let v = vnoise(p * 0.5 + 57.0);
        let ring = smoothstep(0.58, 0.62, v) * (1.0 - smoothstep(0.62, 0.7, v));
        let soak = smoothstep(0.62, 0.7, v);
        tile = mix(tile, tile * vec3<f32>(0.62, 0.5, 0.33), soak * 0.75);
        tile *= 1.0 - ring * 0.45;
        if (h < 0.11) {
            // Gone: black up there, just the ducts and the dark.
            tile = vec3<f32>(0.008, 0.008, 0.008) * (0.6 + vnoise(p * 3.0));
            tn = n;
        } else if (h < 0.24) {
            // Cracked across and sagging at one corner, soaked through.
            let crack = 1.0 - smoothstep(0.0, 0.02, abs(f.x * 0.8 + f.y * 0.6 - 0.75 - (vnoise(p * 8.0) - 0.5) * 0.15));
            tile = mix(tile * vec3<f32>(0.7, 0.6, 0.45), vec3<f32>(0.02), crack);
            let c = select(vec2<f32>(0.0), vec2<f32>(1.0), hash2(cell + 9.0) > 0.5);
            let sag = (1.0 - length(f - c) / 1.4);
            tn = normalize(n + vec3<f32>(f.x - c.x, 0.0, f.y - c.y) * sag * 0.9);
        }
        // The grid: dull off-white paint on steel, a little sheen, rust spots.
        let grid = mix(vec3<f32>(0.46, 0.45, 0.4), vec3<f32>(0.25, 0.15, 0.08), smoothstep(0.75, 0.9, vnoise(p * 4.0)));
        col = mix(tile, grid, bar);
        rough = mix(tr, 0.45, bar);
        pbr_input.N = normalize(mix(tn, n, bar));
        pbr_input.material.metallic = 0.0;
    } else {
        // Ceilings: brown water rings where the roof leaked for years.
        let v = vnoise(p * 0.5 + 57.0);
        let ring = smoothstep(0.58, 0.62, v) * (1.0 - smoothstep(0.62, 0.7, v));
        let inside = smoothstep(0.62, 0.7, v);
        col = mix(col, col * vec3<f32>(0.6, 0.48, 0.32), inside * 0.7);
        col *= 1.0 - ring * 0.5;
    }
    pbr_input.material.base_color = vec4<f32>(col, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = rough;

    // Floors: water pooled in the low spots. Dark, glassy, filling the cracks, so
    // the torch throws a sharp reflection off it. Ragged edges with a damp halo.
    if (n.y > 0.5 && anti.w < 0.01) {
        let blob = vnoise(p * 0.32 + 71.0 + anti.x) * 0.7 + vnoise(p * 1.1 - 3.0) * 0.3;
        let edge = vnoise(p * 4.0 + 5.0) * 0.06;
        let wet = smoothstep(0.62, 0.68, blob + edge);
        let damp = smoothstep(0.5, 0.64, blob + edge) * (1.0 - wet);
        let r = pbr_input.material.perceptual_roughness;
        pbr_input.material.perceptual_roughness = mix(mix(r, r * 0.55, damp), 0.04, wet);
        pbr_input.material.reflectance = mix(pbr_input.material.reflectance, vec3<f32>(0.6), wet);
        let c = pbr_input.material.base_color.rgb;
        pbr_input.material.base_color = vec4<f32>(c * mix(mix(1.0, 0.78, damp), 0.45, wet), pbr_input.material.base_color.a);
        pbr_input.N = normalize(mix(pbr_input.N, n, wet * 0.9));
    }

#ifdef PREPASS_PIPELINE
    let out = deferred_output(in, pbr_input);
#else
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
#endif
    return out;
}
