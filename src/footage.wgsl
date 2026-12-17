// Camcorder overlay, drawn over the whole screen as a UI material: it can only
// darken and lighten what's under it. Vignette, 24 fps grain, scanlines, a slow
// rolling tracking band, head-switching noise along the bottom, a faint flicker,
// and static and tearing when `glitch` is up.

#import bevy_ui::ui_vertex_output::UiVertexOutput

// x: time, y: glitch 0..1, z: strength (0 = only the glitch), w: aspect.
@group(1) @binding(0) var<uniform> params: vec4<f32>;

fn hash(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let px = in.position.xy;
    let t = params.x;
    let g = params.y;
    let k = params.z;
    let ft = floor(t * 24.0);

    var dark = 0.0;
    var light = 0.0;

    // Vignette.
    let c = (uv - 0.5) * vec2<f32>(params.w, 1.0);
    dark += smoothstep(0.2, 1.1, dot(c, c)) * 0.7 * k;

    // Grain, new every frame of tape. Mostly darkening (it scales with the
    // picture, so the night stays dark); a whisper of light speckle on top.
    let n = hash(floor(px / 1.5) + vec2<f32>(ft * 17.13, ft * 3.7));
    dark += n * n * 0.16 * k;
    light += step(0.996, n) * 0.02 * k;

    // Scanlines.
    dark += step(0.5, fract(px.y / 3.0)) * 0.035 * k;

    // A tracking band drifting up the picture.
    let band_y = 1.0 - fract(t * 0.045);
    let band = smoothstep(0.03, 0.0, abs(uv.y - band_y));
    light += band * hash(vec2<f32>(floor(px.y / 2.0), ft)) * 0.03 * k;

    // Head-switching noise along the bottom edge.
    let bottom = smoothstep(0.975, 1.0, uv.y);
    light += bottom * hash(vec2<f32>(floor(px.x / 7.0) + ft, floor(px.y / 2.0))) * 0.18 * k;
    dark += bottom * 0.3 * k;

    // Exposure flicker.
    dark += hash(vec2<f32>(ft, 3.0)) * 0.025 * k;

    // Interference: static, and whole lines torn bright.
    if (g > 0.001) {
        let s = hash(floor(px / 2.0) + vec2<f32>(ft * 31.0, ft * 7.0));
        let row = hash(vec2<f32>(floor(px.y / 5.0), ft));
        let tear = step(1.0 - g * 0.3, row);
        light += s * g * g * (0.8 + tear * 0.6);
        dark += (1.0 - s) * g * 0.5;
    }

    let a = clamp(dark + light, 0.0, 1.0);
    let col = vec3<f32>(clamp(light / max(dark + light, 0.0001), 0.0, 1.0));
    return vec4<f32>(col, a);
}
