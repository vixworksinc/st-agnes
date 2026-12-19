// Storm sky dome: thick black cloud from horizon to horizon, rolling with the wind, and now
// and then lightning a long way off: the clouds over there light up from inside, and for a
// moment there's the bolt itself.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct SkyParams {
    // w: time in seconds.
    sun: vec4<f32>,
    // xz: wind (m/s).
    wind: vec4<f32>,
    // x: how bright the lightning is (0 to 1); yz: which way it is; w: which bolt.
    storm: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> params: SkyParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var noise_tex: texture_3d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var noise_samp: sampler;

fn noise(p: vec3<f32>) -> vec2<f32> {
    return textureSampleLevel(noise_tex, noise_samp, p, 0.0).rg;
}

fn hash11(p: f32) -> f32 {
    var q = fract(p * 0.1031);
    q *= q + 33.33;
    q *= q + q;
    return fract(q);
}

// A jagged line: straight between random points.
fn jag(y: f32, seed: f32) -> f32 {
    let i = floor(y);
    return mix(hash11(i + seed), hash11(i + 1.0 + seed), fract(y)) - 0.5;
}

fn bolt_at(y: f32, seed: f32) -> f32 {
    return jag(y * 9.0, seed) * 0.11 + jag(y * 31.0, seed + 40.0) * 0.03 + jag(y * 110.0, seed + 90.0) * 0.009;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let d = normalize(in.world_position.xyz - view.world_position);
    let t = params.sun.w;
    let up = max(d.y, 0.0);

    // The underside of the cloud, as a flat layer overhead that closes up towards the horizon.
    let wind = params.wind.xz * t * 0.00045;
    let p = d.xz / (up + 0.16) * 0.11 + wind;
    let warp = noise(vec3<f32>(p * 0.7, t * 0.0012)) - 0.5;
    let big = noise(vec3<f32>(p + warp * 0.16, 0.2 + t * 0.0016));
    let mid = noise(vec3<f32>(p * 2.6 + warp * 0.3 - wind * 0.6, 0.6 + t * 0.0025));
    let fine = noise(vec3<f32>(p * 7.0 + warp * 0.5, 0.9));
    // 0: the thick black bellies; 1: the thinner grey between them.
    let thin = smoothstep(0.15, 1.05, big.r * 0.75 + mid.r * 0.38 + (fine.g - 0.5) * 0.22);

    var col = mix(vec3<f32>(0.0007, 0.0008, 0.0011), vec3<f32>(0.0078, 0.0088, 0.0112), thin * thin);
    // Rain haze low down, where it all runs together.
    col = mix(vec3<f32>(0.0058, 0.0066, 0.0085), col, smoothstep(0.0, 0.28, d.y));
    col = mix(vec3<f32>(0.002, 0.0022, 0.0028), col, smoothstep(-0.08, 0.0, d.y));

    let flash = params.storm.x;
    if (flash > 0.001) {
        let to = normalize(params.storm.yz);
        let flat = normalize(d.xz + vec2<f32>(1e-5, 0.0));
        let az = max(dot(flat, to), 0.0);
        // From inside the cloud, strongest over where it is.
        let near = pow(az, 14.0) * exp(-up * 2.6);
        let spread = 0.030 + 0.085 * pow(az, 3.0) * exp(-up * 1.2);
        let depth = 0.22 + 1.1 * thin + 0.35 * (mid.g - 0.4);
        let tint = vec3<f32>(0.66, 0.76, 1.0);
        col += tint * flash * (near * 0.75 + spread) * max(depth, 0.06);
        // The bolt.
        let across = dot(flat, vec2<f32>(-to.y, to.x));
        if (dot(flat, to) > 0.8 && d.y > 0.0) {
            let seed = params.storm.w * 17.0;
            let top = smoothstep(0.52, 0.34, d.y);
            let gap = abs(across - bolt_at(d.y, seed));
            // A branch off it, part of the way up.
            let root = 0.2 + 0.1 * hash11(seed + 3.0);
            let side = sign(hash11(seed + 5.0) - 0.5);
            let off = bolt_at(root, seed) + side * (root - d.y) * 0.6 + jag(d.y * 60.0, seed + 7.0) * 0.02;
            let branch = select(9.0, abs(across - off), d.y < root && d.y > root - 0.13);
            let line = exp(-pow(gap / 0.0017, 2.0)) * 5.0 + exp(-pow(branch / 0.0010, 2.0)) * 1.8;
            let glow = exp(-gap * 42.0) * 0.22;
            col += vec3<f32>(0.8, 0.87, 1.0) * (line + glow) * top * smoothstep(0.12, 0.75, flash);
        }
    }
    return vec4<f32>(col, 1.0);
}
