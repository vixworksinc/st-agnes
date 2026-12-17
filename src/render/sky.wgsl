// Night sky dome: a dark gradient with airglow and a faint town glow on one
// horizon, thousands of stars (colour by temperature, dimmed and twinkling near
// the horizon), the Milky Way with dark dust lanes, the moon with its maria and a
// scattering halo, and a raymarched layer of 3D volumetric clouds lit by the moon
// (Beer-Lambert shadowing, powder term, Henyey-Greenstein phase), so they show as
// dim silver-edged shapes that hide the stars behind them.

#import bevy_pbr::forward_io::VertexOutput
#import bevy_pbr::mesh_view_bindings::view

struct SkyParams {
    // xyz: direction toward the moon; w: time in seconds.
    sun: vec4<f32>,
    // xz: wind (m/s); y: coverage; w: daylight (0 night, 1 day: the title screen).
    wind: vec4<f32>,
};

@group(2) @binding(0) var<uniform> params: SkyParams;
@group(2) @binding(1) var noise_tex: texture_3d<f32>;
@group(2) @binding(2) var noise_samp: sampler;

const CLOUD_BOTTOM: f32 = 900.0;
const CLOUD_TOP: f32 = 1900.0;
const STEPS: i32 = 48;
const LIGHT_STEPS: i32 = 5;
const SUN_COLOR: vec3<f32> = vec3<f32>(0.72, 0.8, 1.0);
// The nearest town, a few miles off: a faint sodium glow low on that horizon.
const TOWN: vec3<f32> = vec3<f32>(0.8, 0.0, 0.6);

fn sky_color(d: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    let s = max(dot(d, sun), 0.0);
    let up = max(d.y, 0.0);
    // Moonlit night: deep blue overhead, a little lighter and greyer at the horizon (airglow, haze).
    let zenith = vec3<f32>(0.0018, 0.0028, 0.0068);
    let horizon = vec3<f32>(0.0085, 0.010, 0.016);
    let ground = vec3<f32>(0.002, 0.0022, 0.0028);
    var c = mix(horizon, zenith, pow(smoothstep(0.0, 0.6, up), 0.7));
    if (d.y < 0.0) {
        c = mix(horizon, ground, smoothstep(0.0, 0.06, -d.y));
    }
    // Moonlight scattered in the air: brighter, bluer sky near the moon.
    c += vec3<f32>(0.010, 0.013, 0.02) * pow(s, 6.0) + vec3<f32>(0.04, 0.045, 0.055) * pow(s, 80.0);
    // Town glow.
    let az = max(dot(normalize(vec3<f32>(d.x, 0.0, d.z)), TOWN), 0.0);
    c += vec3<f32>(0.018, 0.010, 0.004) * pow(az, 6.0) * exp(-max(d.y, 0.0) * 14.0);
    return c;
}

fn hash13(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 += dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash33(p: vec3<f32>) -> vec3<f32> {
    var p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yxz + 33.33);
    return fract((p3.xxy + p3.yxx) * p3.zyx);
}

// Black-body-ish star colours: red dwarfs to blue giants.
fn star_tint(t: f32) -> vec3<f32> {
    let warm = vec3<f32>(1.0, 0.72, 0.48);
    let sunlike = vec3<f32>(1.0, 0.94, 0.86);
    let blue = vec3<f32>(0.72, 0.82, 1.0);
    return select(mix(sunlike, blue, (t - 0.55) / 0.45), mix(warm, sunlike, t / 0.55), t < 0.55);
}

// One layer of stars on a grid of cells over the sphere: at most one star per cell.
fn star_layer(d: vec3<f32>, cells: f32, chance: f32, seed: f32, px: f32) -> vec3<f32> {
    let p = d * cells;
    let base = floor(p);
    var col = vec3<f32>(0.0);
    for (var z = 0; z <= 1; z++) {
        for (var y = 0; y <= 1; y++) {
            for (var x = 0; x <= 1; x++) {
                let c = base + vec3<f32>(f32(x), f32(y), f32(z)) - 0.5 + step(vec3<f32>(0.5), fract(p));
                let h = hash33(c + seed);
                if (h.x > chance) {
                    continue;
                }
                let star = normalize(c + hash33(c + seed + 7.0) - 0.5);
                let ang = acos(clamp(dot(d, star), -1.0, 1.0));
                // Most stars faint, a few bright.
                let mag = pow(h.y, 9.0) * 9.0 + 0.12;
                let width = px * (0.65 + 0.5 * pow(h.y, 6.0));
                col += star_tint(h.z) * mag * exp(-(ang * ang) / (width * width));
            }
        }
    }
    return col;
}

fn stars(d: vec3<f32>, t: f32, milky: f32) -> vec3<f32> {
    // Roughly a pixel's angular size at 1080p.
    let px = 0.00085;
    var s = star_layer(d, 140.0, 0.2, 0.0, px) * 0.05;
    s += star_layer(d, 380.0, 0.05 + milky * 0.22, 19.0, px) * 0.01;
    s += star_layer(d, 60.0, 0.22, 41.0, px * 1.1) * 0.09;
    // Fewer, dimmer, redder and twinklier down through the thick air near the horizon.
    let air = 1.0 / max(d.y + 0.06, 0.06);
    let ext = exp(-air * 0.09);
    let tw = 1.0 + (0.5 * sin(t * 9.0 + hash13(floor(d * 500.0)) * 60.0)) * smoothstep(0.5, 0.0, d.y);
    return s * ext * tw * vec3<f32>(1.0, mix(0.85, 1.0, ext), mix(0.7, 1.0, ext));
}

// The Milky Way: a broad band round a great circle, clumpy, with dust lanes down the middle.
fn milky_way(d: vec3<f32>) -> vec2<f32> {
    let n = normalize(vec3<f32>(0.35, 0.55, -0.76));
    let off = dot(d, n);
    let band = exp(-off * off / 0.022);
    let core = exp(-off * off / 0.004);
    let clump = textureSampleLevel(noise_tex, noise_samp, d * 0.9 + vec3<f32>(0.2, 0.5, 0.1), 0.0).r;
    let fine = textureSampleLevel(noise_tex, noise_samp, d * 3.1, 0.0).g;
    let dust = smoothstep(0.35, 0.75, textureSampleLevel(noise_tex, noise_samp, d * 1.7 + vec3<f32>(0.7, 0.3, 0.9), 0.0).r) * core;
    let glow = band * (0.45 + 0.9 * clump) * (0.6 + 0.6 * fine) * (1.0 - dust * 0.85);
    return vec2<f32>(glow, band);
}

fn remap(v: f32, lo: f32, hi: f32, a: f32, b: f32) -> f32 {
    return a + (v - lo) / (hi - lo) * (b - a);
}

fn density(p: vec3<f32>, detail: bool) -> f32 {
    let t = params.sun.w;
    let wind = vec3<f32>(params.wind.x, 0.0, params.wind.z) * t;
    let h = clamp((p.y - CLOUD_BOTTOM) / (CLOUD_TOP - CLOUD_BOTTOM), 0.0, 1.0);
    // Flat bottoms, rounded tops.
    let shape = smoothstep(0.0, 0.12, h) * smoothstep(1.0, 0.45, h);
    let n = textureSampleLevel(noise_tex, noise_samp, (p + wind) / 5200.0, 0.0);
    // Large-scale weather: where clouds can form at all.
    let weather = textureSampleLevel(noise_tex, noise_samp, (p + wind * 0.5) / 24000.0 + vec3<f32>(0.3, 0.0, 0.7), 0.0).r;
    let coverage = params.wind.y * (0.55 + 0.9 * weather);
    let nr = clamp(n.r * 1.8, 0.0, 1.0);
    var base = clamp(remap(nr, 1.0 - coverage, 1.0, 0.0, 1.0), 0.0, 1.0) * shape;
    if (detail && base > 0.0) {
        // Erode the edges with fine, billowy detail.
        let d = textureSampleLevel(noise_tex, noise_samp, (p + wind * 2.0) / 900.0, 0.0).g;
        base = clamp(remap(base, d * 0.35, 1.0, 0.0, 1.0), 0.0, 1.0);
    }
    return base * 2.5;
}

fn hg(c: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159 * pow(1.0 + g2 - 2.0 * g * c, 1.5));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let cam = view.world_position;
    let d = normalize(in.world_position.xyz - cam);
    let sun = normalize(params.sun.xyz);
    var col = sky_color(d, sun);

    let cos_a = dot(d, sun);
    let r = acos(clamp(cos_a, -1.0, 1.0));
    let above = smoothstep(-0.01, 0.04, d.y);

    // The Milky Way and the stars, washed out a little close to the bright moon.
    let moon_wash = 1.0 - 0.8 * pow(max(cos_a, 0.0), 30.0);
    let mw = milky_way(d);
    let air = exp(-0.12 / max(d.y + 0.05, 0.05));
    col += vec3<f32>(0.010, 0.011, 0.014) * mw.x * air * above * moon_wash;
    col += stars(d, params.sun.w, mw.y) * above * moon_wash;

    // The moon: maria, a soft terminator-free full disk, and a halo.
    let disk_r = 0.0115;
    if (r < disk_r * 1.3) {
        let right = normalize(cross(sun, vec3<f32>(0.0, 1.0, 0.0)));
        let upv = cross(right, sun);
        let uv = vec2<f32>(dot(d, right), dot(d, upv)) / disk_r;
        let x = clamp(length(uv), 0.0, 1.0);
        let sphere = sqrt(max(1.0 - x * x, 0.0));
        let maria = textureSampleLevel(noise_tex, noise_samp, vec3<f32>(uv * 0.28 + 0.3, 0.41), 0.0).r;
        let craters = textureSampleLevel(noise_tex, noise_samp, vec3<f32>(uv * 0.9, 0.77), 0.0).g;
        let albedo = mix(1.0, 0.55, smoothstep(0.42, 0.62, maria)) * (0.85 + 0.25 * craters);
        let edge = 1.0 - smoothstep(0.96, 1.04, length(uv));
        col = mix(col, vec3<f32>(2.6, 2.75, 2.9) * albedo * (0.82 + 0.18 * sphere), edge);
    }
    col += vec3<f32>(0.05, 0.058, 0.07) * pow(max(cos_a, 0.0), 2200.0) * (1.0 - smoothstep(disk_r * 0.9, disk_r * 1.1, r));

    // Clouds.
    var cover = 0.0;
    var lit = 1.0;
    if (d.y > 0.015) {
        let t0 = (CLOUD_BOTTOM - cam.y) / d.y;
        let t1 = min((CLOUD_TOP - cam.y) / d.y, 60000.0);
        let dt = (t1 - t0) / f32(STEPS);
        let jitter = hash12(in.position.xy + fract(params.sun.w * 13.0) * 100.0);
        let phase = mix(hg(cos_a, 0.65), hg(cos_a, -0.15), 0.35);
        let ambient = vec3<f32>(0.0035, 0.0045, 0.008);
        var trans = 1.0;
        var light = vec3<f32>(0.0);
        for (var i = 0; i < STEPS; i++) {
            let t = t0 + (f32(i) + jitter) * dt;
            let p = cam + d * t;
            let dens = density(p, true);
            if (dens > 0.003) {
                // How much cloud lies between here and the sun.
                var shadow = 0.0;
                for (var j = 1; j <= LIGHT_STEPS; j++) {
                    let lp = p + sun * f32(j * j) * 22.0;
                    shadow += density(lp, false) * f32(2 * j - 1) * 22.0;
                }
                let beer = exp(-shadow * 0.006);
                let powder = 1.0 - exp(-dens * 0.02 * dt);
                let height = clamp((p.y - CLOUD_BOTTOM) / (CLOUD_TOP - CLOUD_BOTTOM), 0.0, 1.0);
                let sunlit = SUN_COLOR * 0.14 * beer * mix(0.6, 1.0, powder) * phase * 4.0;
                // Underside picks up the town's orange glow.
                let town = vec3<f32>(0.012, 0.007, 0.003) * pow(max(dot(normalize(vec3<f32>(d.x, 0.0, d.z)), TOWN), 0.0), 4.0) * (1.0 - height);
                let amb = ambient * (0.35 + 0.65 * height);
                let step_t = exp(-dens * 0.012 * dt);
                light += trans * (1.0 - step_t) * (sunlit + amb + town);
                trans *= step_t;
                if (trans < 0.02) {
                    break;
                }
            }
        }
        // Thin out toward the horizon, where the layer is far away and hazy.
        let fade = smoothstep(0.015, 0.12, d.y);
        let aerial = 1.0 - exp(-t0 * 0.00004);
        let clouds = mix(light, sky_color(d, sun) * (1.0 - trans), aerial * 0.6);
        col = mix(col, col * trans + clouds, fade);
        cover = (1.0 - trans) * fade;
        lit = clamp(length(light) * 6.0, 0.35, 1.0);
    }
    // Daytime: a hazy summer-blue sky, a bright sun, the same clouds in white.
    let day = params.wind.w;
    if (day > 0.0) {
        let h = clamp(d.y, 0.0, 1.0);
        var sky = mix(vec3<f32>(1.05, 1.12, 1.2), vec3<f32>(0.28, 0.5, 1.05), pow(h, 0.45));
        sky += vec3<f32>(1.6, 1.4, 1.0) * pow(max(cos_a, 0.0), 8.0) * 0.35;
        sky += vec3<f32>(30.0, 28.0, 24.0) * (1.0 - smoothstep(0.009, 0.012, r));
        sky = mix(sky, vec3<f32>(1.5, 1.52, 1.55) * mix(0.8, 1.0, lit), cover);
        sky = mix(vec3<f32>(0.7, 0.75, 0.78), sky, smoothstep(-0.05, 0.05, d.y));
        col = mix(col, sky, day);
    }
    return vec4<f32>(col, 1.0);
}
