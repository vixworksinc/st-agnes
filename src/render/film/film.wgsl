// The film pass: runs on the world camera after tonemapping. In order:
//   lens (distortion, fringing) -> VHS picture damage (line wobble, tracking band,
//   head switching, luma/chroma bleed, ringing, ghosts, smear) -> the eye (night
//   vision: desaturate, tint, blur, peripheral gain, foveal mask) -> lens flare ->
//   white balance, vignette -> film grain (display space) -> tape dropouts, static,
//   banding, scanlines -> display gamma.

// What Bevy's fullscreen vertex shader hands on (since 0.20 that shader is WESL, so it's
// written out here rather than imported).
struct FullscreenVertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Film {
    // time, aspect, vhs strength, glitch
    a: vec4<f32>,
    // grain, iso grain scale, chromatic aberration (fraction of height), flare
    b: vec4<f32>,
    // vignette, lens k1, sensitivity gain, brightness exponent
    c: vec4<f32>,
    // white balance gain rgb, display gamma exponent (0 = sRGB)
    wb: vec4<f32>,
    // adaptation log10 cd/m2, eye strength, foveal mask, peripheral gain
    eye: vec4<f32>,
    // the trip: strength 0..1, flash scale 0..1
    trip: vec4<f32>,
}

@group(0) @binding(0) var screen: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var<uniform> film: Film;

const PI: f32 = 3.14159265;

fn hash11(x: f32) -> f32 {
    var q = fract(x * 0.1031);
    q *= q + 33.33;
    q *= q + q;
    return fract(q);
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// Smooth line noise: value noise across lines (about 7 lines per cell) and across time, so
// neighbouring lines move together and a jittering edge wobbles instead of tearing into blocks.
fn lnoise(line: f32, t: f32) -> f32 {
    let y = line / 7.0;
    let yi = floor(y);
    let yf = smoothstep(0.0, 1.0, fract(y));
    let tt = t * 6.0;
    let ti = floor(tt);
    let tf = smoothstep(0.0, 1.0, fract(tt));
    let a = mix(hash12(vec2<f32>(yi, ti)), hash12(vec2<f32>(yi + 1.0, ti)), yf);
    let b = mix(hash12(vec2<f32>(yi, ti + 1.0)), hash12(vec2<f32>(yi + 1.0, ti + 1.0)), yf);
    return mix(a, b, tf) - 0.5;
}

fn lum(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn srgb_enc(x: vec3<f32>) -> vec3<f32> {
    let c = max(x, vec3<f32>(0.0));
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, 12.92 * c, c <= vec3<f32>(0.0031308));
}

fn srgb_dec(x: vec3<f32>) -> vec3<f32> {
    let c = max(x, vec3<f32>(0.0));
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn tex(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(screen, samp, uv, 0.0).rgb;
}

// The picture through the lens: red and blue fringes pulled apart toward the corners.
fn fetch(uv: vec2<f32>) -> vec3<f32> {
    let ca = film.b.z;
    if (ca < 0.00001) {
        return tex(uv);
    }
    let d = (uv - 0.5) * 2.0 * vec2<f32>(ca / film.a.y, ca);
    return vec3<f32>(tex(uv + d).r, tex(uv).g, tex(uv - d).b);
}

fn distort(uv: vec2<f32>) -> vec2<f32> {
    let k1 = film.c.y;
    if (abs(k1) < 0.00001) {
        return uv;
    }
    let c = (uv - 0.5) * vec2<f32>(film.a.y, 1.0);
    let r2 = dot(c, c);
    let f = 1.0 + k1 * r2;
    return 0.5 + (c * f) / vec2<f32>(film.a.y, 1.0);
}

// A soft disc of taps around uv, radius in image heights.
fn blurred(uv: vec2<f32>, radius: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    var wsum = 0.0;
    let sx = radius / film.a.y;
    for (var i = 0; i < 16; i++) {
        let fi = f32(i) + 0.5;
        let r = sqrt(fi / 16.0);
        let a = fi * 2.399963;
        let o = vec2<f32>(cos(a) * sx, sin(a) * radius) * r;
        let w = 1.0 - r * 0.5;
        sum += tex(uv + o) * w;
        wsum += w;
    }
    return sum / wsum;
}

fn rgb2yiq(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        dot(c, vec3<f32>(0.299, 0.587, 0.114)),
        dot(c, vec3<f32>(0.596, -0.274, -0.322)),
        dot(c, vec3<f32>(0.211, -0.523, 0.312)),
    );
}

fn yiq2rgb(c: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        c.x + 0.956 * c.y + 0.621 * c.z,
        c.x - 0.272 * c.y - 0.647 * c.z,
        c.x - 1.106 * c.y + 1.703 * c.z,
    );
}

// Only real light sources flare: very bright, with a soft knee, so a wall the torch
// merely lights up never does.
fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = tex(uv);
    let l = max(c.r, max(c.g, c.b));
    return c * smoothstep(0.9, 1.0, l);
}

// A small blur of the bright parts, so a ghost is a soft blob, not a copy of the pixels.
fn bright_soft(uv: vec2<f32>) -> vec3<f32> {
    let r = 0.010;
    return (bright(uv) * 2.0
        + bright(uv + vec2<f32>(r, 0.0)) + bright(uv - vec2<f32>(r, 0.0))
        + bright(uv + vec2<f32>(0.0, r)) + bright(uv - vec2<f32>(0.0, r))) / 6.0;
}

// Lens flare from the brightest parts: faint ghosts through the middle, a short streak along x.
fn flare(uv: vec2<f32>) -> vec3<f32> {
    let c = uv - 0.5;
    var f = vec3<f32>(0.0);
    var scales = array<f32, 3>(-0.55, -1.15, 0.7);
    var tints = array<vec3<f32>, 3>(vec3<f32>(0.5, 0.8, 1.0), vec3<f32>(1.0, 0.6, 0.4), vec3<f32>(0.6, 1.0, 0.7));
    for (var i = 0; i < 3; i++) {
        let g = 0.5 + c * scales[i];
        let edge = smoothstep(0.5, 0.1, length((g - 0.5) * vec2<f32>(film.a.y, 1.0)));
        f += bright_soft(g) * tints[i] * edge * 0.25;
    }
    for (var i = -6; i <= 6; i++) {
        let w = exp(-abs(f32(i)) * 0.5);
        f += bright(uv + vec2<f32>(f32(i) * 0.014, 0.0)) * w * vec3<f32>(0.35, 0.55, 1.0) * 0.06;
    }
    return f;
}

// ---- the trip (gameplay/party): all of it is skipped while trip.x == 0 ----------

// Breathing, melting and (toward the edges, at full strength) kaleidoscope-folded picture.
fn trip_warp(uv: vec2<f32>, t: f32, k: f32, aspect: f32) -> vec2<f32> {
    var p = (uv - 0.5) * vec2<f32>(aspect, 1.0);
    let r = length(p);
    p *= 1.0 + k * 0.05 * sin(t * 1.1 + r * 5.0);
    p.y += k * 0.014 * sin(p.x * 9.0 + t * 1.3) + k * 0.01 * sin(p.x * 3.0 - t * 0.7);
    p.x += k * 0.014 * sin(p.y * 7.0 - t * 0.9);
    let a = atan2(p.y, p.x) + t * 0.04;
    let seg = 6.2831853 / 6.0;
    let af = abs((a - floor(a / seg) * seg) - seg * 0.5);
    let kp = vec2<f32>(cos(af), sin(af)) * length(p);
    let fold = smoothstep(0.5, 1.0, k) * smoothstep(0.3, 0.8, r) * 0.55;
    p = mix(p, kp, fold);
    return p / vec2<f32>(aspect, 1.0) + 0.5;
}

fn hue_rot(c: vec3<f32>, a: f32) -> vec3<f32> {
    let y = rgb2yiq(c);
    let ca = cos(a);
    let sa = sin(a);
    return yiq2rgb(vec3<f32>(y.x, y.y * ca - y.z * sa, y.y * sa + y.z * ca));
}

fn palette(x: f32) -> vec3<f32> {
    return 0.5 + 0.5 * cos(6.2831853 * (vec3<f32>(x) + vec3<f32>(0.0, 0.33, 0.67)));
}

// Fractal-ish plasma that crawls over everything, so surfaces seem to breathe colour.
fn trip_pattern(uv: vec2<f32>, t: f32, aspect: f32) -> vec3<f32> {
    var p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 3.0;
    var acc = 0.0;
    for (var i = 0; i < 4; i++) {
        let fi = f32(i);
        p = abs(p) / max(dot(p, p), 0.35) - vec2<f32>(0.8 + 0.1 * sin(t * 0.13), 0.5);
        acc += sin(length(p) * 3.0 + t * (0.3 + 0.1 * fi) + fi);
    }
    return palette(acc * 0.12 + t * 0.05);
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let t = film.a.x;
    let aspect = film.a.y;
    let g = film.a.w;
    // VHS strength: on is 1, interference pushes it way past.
    let vi = film.a.z + g * 1.4;
    let dims = vec2<f32>(textureDimensions(screen));
    let px = in.position.xy;
    let ft = floor(t * 30.0);
    var uv = distort(in.uv);
    let trip = film.trip.x;
    if (trip > 0.001) {
        uv = trip_warp(uv, t, trip, aspect);
    }

    // ---- VHS: the picture itself comes apart -----------------------------------
    var dx = 0.0;
    var in_band = 0.0;
    var seam = 0.0;
    if (vi > 0.001) {
        // Vertical hold: the picture rolls up the screen on a glitch.
        let roll = step(0.55, hash11(floor(t * 9.0) + 4.0)) * g * g * fract(t * 2.3);
        uv.y = fract(uv.y + roll);
        seam = smoothstep(0.03, 0.0, abs(in.uv.y - (1.0 - roll))) * step(0.001, roll);

        let line = floor(uv.y * 240.0);
        // Every line a little off, a slow wave through all of them.
        dx += lnoise(line, t) * 0.0035 * vi;
        dx += sin(uv.y * 7.0 + t * 1.7) * 0.0022 * vi + sin(uv.y * 29.0 - t * 5.0) * 0.001 * vi;
        // The whole field lurches now and then.
        dx += (hash11(ft) - 0.5) * 0.006 * vi * step(0.75, hash11(ft + 9.0));

        // Tracking error: a band that crawls up, tears and drags the picture sideways.
        let band_c = 1.0 - fract(t * 0.09 + 0.3);
        let band_w = 0.045 + 0.03 * vi + g * 0.12;
        let bd = uv.y - band_c;
        in_band = smoothstep(band_w, 0.0, abs(bd));
        dx += in_band * (0.012 * sin(bd * 40.0 + t * 8.0) + lnoise(line + 31.0, t * 2.0) * 0.03) * (0.5 + 0.35 * vi);
        // A second, thin tear that moves the other way.
        let c2 = fract(t * 0.17 + 0.6);
        let b2 = smoothstep(0.012, 0.0, abs(uv.y - c2));
        dx -= b2 * 0.02 * sin(t * 9.0 + uv.y * 60.0) * vi;
        in_band = max(in_band, b2);

        // Head switching: the bottom lines skew hard to one side.
        let hs = smoothstep(0.9, 1.0, uv.y);
        dx += hs * hs * 0.11 * vi + hs * lnoise(line + 57.0, t) * 0.02 * vi;

        // Glitch: whole bands of lines thrown across the screen.
        let blk = floor(uv.y * 14.0 + hash11(ft) * 5.0);
        let tear = step(1.0 - g * 0.55, hash12(vec2<f32>(blk, ft)));
        dx += tear * (hash12(vec2<f32>(blk, ft + 5.0)) - 0.5) * 0.5 * g;
        // Slow-moving smear of vertical position under a tear.
        uv.y += tear * (hash12(vec2<f32>(blk, ft + 8.0)) - 0.5) * 0.04 * g;
    }
    let su = uv + vec2<f32>(dx, 0.0);

    var col = fetch(su);
    if (trip > 0.001) {
        // Echo: ghosts of where things were, smeared outward from the middle in rainbow tints.
        var ghost = vec3<f32>(0.0);
        for (var i = 1; i < 5; i++) {
            let fi = f32(i);
            let z = 1.0 - fi * 0.012 * trip;
            let sway = vec2<f32>(sin(t * 0.7 + fi), cos(t * 0.6 + fi * 1.7)) * 0.004 * fi * trip;
            let g = fetch(0.5 + (su - 0.5) * z + sway);
            ghost += hue_rot(g, fi * 0.9 + t * 0.4) * (1.0 - fi * 0.2);
        }
        col = max(col, ghost * 0.32 * trip);
        col = mix(col, hue_rot(col, t * 0.35 + length(su - 0.5) * 6.0), trip * 0.85);
    }

    if (vi > 0.001) {
        // Luma and chroma are separate signals: chroma is low bandwidth, smeared
        // to the right and late; luma is a touch soft with ringing around edges.
        let bw = 0.5 + 0.5 * min(vi, 2.0);
        let yl = rgb2yiq(fetch(su - vec2<f32>(0.0013, 0.0)));
        let yc = rgb2yiq(col);
        let yr = rgb2yiq(fetch(su + vec2<f32>(0.0013, 0.0)));
        var luma = yl.x * 0.25 + yc.x * 0.5 + yr.x * 0.25;
        var iq = vec2<f32>(0.0);
        var wsum = 0.0;
        for (var i = 0; i < 10; i++) {
            let w = exp(-f32(i) * 0.28);
            let s = rgb2yiq(fetch(su + vec2<f32>(-0.002 + f32(i) * 0.0032 * bw, 0.0)));
            iq += s.yz * w;
            wsum += w;
        }
        iq /= wsum;
        // Hue wanders a little with the bleed.
        let rot = 0.07 * vi * sin(t * 0.8 + uv.y * 3.0);
        iq = vec2<f32>(iq.x * cos(rot) - iq.y * sin(rot), iq.x * sin(rot) + iq.y * cos(rot));
        // Ringing: overshoot either side of an edge, and dot crawl where colour changes.
        let lb = rgb2yiq(fetch(su - vec2<f32>(0.0035, 0.0))).x * 0.5 + rgb2yiq(fetch(su + vec2<f32>(0.0035, 0.0))).x * 0.5;
        luma += (luma - lb) * 1.1 * vi;
        let cedge = length(yc.yz - iq);
        luma += sin(px.x * 2.094 + floor(px.y) * 1.5708 + ft * 2.0) * cedge * 0.5 * vi;
        // Ghost echoes off the cable, to the right of everything.
        luma += rgb2yiq(fetch(su - vec2<f32>(0.021 + 0.01 * vi, 0.0))).x * 0.16 * min(vi, 1.6);
        luma += rgb2yiq(fetch(su - vec2<f32>(0.047 + 0.02 * vi, 0.0))).x * 0.08 * min(vi, 1.6);
        col = yiq2rgb(vec3<f32>(luma, iq * (1.28 + 0.2 * vi)));
        // Colour fringing on top of the lens's.
        let f = vec2<f32>(0.0035 * vi * (1.0 + g * 2.0), 0.0);
        col.r = mix(col.r, fetch(su + f).r, 0.55);
        col.b = mix(col.b, fetch(su - f).b, 0.55);
        // Blown highlights smear to the right and glow.
        var sm = vec3<f32>(0.0);
        for (var i = 1; i < 9; i++) {
            let s = fetch(su - vec2<f32>(f32(i) * 0.007, 0.0));
            sm += max(s - vec3<f32>(0.62), vec3<f32>(0.0)) * exp(-f32(i) * 0.38);
        }
        col += sm * vec3<f32>(1.0, 0.85, 0.7) * 0.5 * min(vi, 2.0);
        col = max(col, vec3<f32>(0.0));
    }

    // ---- the eye: night vision -------------------------------------------------
    let adapt = film.eye.x;
    let strength = film.eye.y * (1.0 - trip);
    let centre = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    let rr = length(centre) / 0.9;
    var w_s = 0.0;
    if (strength > 0.001) {
        let soft = blurred(su, 0.0065);
        // What the eye is adapted to, plus what this part of the picture is giving it.
        let local = pow(10.0, adapt) + lum(soft) * 8.0;
        w_s = (1.0 - smoothstep(-2.3, 0.5, log2(local) * 0.30103)) * strength;
        if (w_s > 0.001) {
            let rods = mix(col, soft, w_s * 0.65);
            let sl = dot(rods, vec3<f32>(0.062, 0.608, 0.330));
            let tint = sl * vec3<f32>(0.706, 0.990, 1.966);
            let night = mix(vec3<f32>(sl), tint, 0.4);
            col = mix(rods, night, w_s);
            // Nothing in the very middle: no rods in the fovea.
            col *= 1.0 - film.eye.z * w_s * 0.85 * exp(-pow(length(centre) / 0.07, 2.0));
        }
    }
    // The eye only ever dims (flash blindness); it never lifts the dark.
    col *= min(film.c.z, 1.0);
    if (trip > 0.001) {
        // Colour floods in: saturation up, the dark lifted by a crawling pattern, breathing.
        let fl = film.trip.y;
        let hz = mix(0.45, 1.6, fl);
        let l = lum(col);
        col = mix(vec3<f32>(l), col, 1.0 + 2.2 * trip) * (1.0 + 1.4 * trip);
        let pat = trip_pattern(in.uv, t, aspect);
        let glow = (0.05 + 0.5 * smoothstep(0.0, 0.25, l)) * trip;
        let pulse = 0.75 + 0.25 * mix(0.3, 1.0, fl) * sin(t * 6.2831853 * hz);
        col += pat * glow * 0.45 * pulse;
        col = max(col, pat * 0.045 * trip * pulse);
    }

    // ---- lens flare, white balance, vignette -----------------------------------
    if (film.b.w > 0.001) {
        col += flare(in.uv) * film.b.w;
    }
    col *= film.wb.xyz;
    let vc = (in.uv - 0.5) * vec2<f32>(aspect, 1.0);
    col *= 1.0 - clamp(film.c.x + 0.12 * vi + trip * (0.12 + 0.12 * sin(t * 4.2)) * mix(0.4, 1.0, film.trip.y), 0.0, 1.0) * smoothstep(0.2, 1.1, dot(vc, vc));

    // ---- grain, in display space, shadows and midtones -------------------------
    var enc = srgb_enc(col);
    let ey = lum(enc);
    let cell = floor(px / max(1.0, dims.y / 900.0));
    let gs = floor(t * 24.0);
    let gw = (1.0 - smoothstep(0.4, 1.0, ey)) * (0.55 + 0.45 * smoothstep(0.0, 0.2, ey));
    // Crushed blacks stay black: no grain floor where there is no picture.
    let dg = 0.06 + 0.94 * smoothstep(0.03, 0.3, ey);
    let gw2 = gw * smoothstep(0.004, 0.05, ey);
    let n1 = hash12(cell + vec2<f32>(gs * 17.13, gs * 3.7)) + hash12(cell + vec2<f32>(gs * 5.1 + 41.0, gs * 29.3)) - 1.0;
    let n2 = hash12(cell + vec2<f32>(gs * 7.9 + 13.0, gs * 11.1)) - 0.5;
    let n3 = hash12(cell + vec2<f32>(gs * 2.3 + 71.0, gs * 19.7)) - 0.5;
    enc += (vec3<f32>(n1) + vec3<f32>(n2, n3, n2 - n3) * 0.35) * film.b.x * film.b.y * gw2;
    // Rod noise: coarse, slow and grey, strongest where it is darkest.
    if (w_s > 0.001) {
        let rs = floor(t * 12.0);
        let rc = floor(px / max(2.0, dims.y / 520.0));
        let rn = hash12(rc + vec2<f32>(rs * 13.7, rs * 5.3)) - 0.5;
        enc += vec3<f32>(rn) * 0.09 * w_s * (1.0 - smoothstep(0.0, 0.5, ey)) * smoothstep(0.004, 0.05, ey);
    }
    col = srgb_dec(enc);

    // ---- VHS on top: dropouts, static, banding, scanlines ----------------------
    if (vi > 0.001) {
        let line = floor(in.uv.y * 240.0);
        // Dropouts: white flecks of missing tape, a streak along the line.
        let prob = 0.0006 * min(vi, 1.0) + 0.03 * g + 0.001 * vi;
        let h = hash12(vec2<f32>(line, floor(t * 12.0)));
        if (h > 1.0 - prob) {
            let x0 = hash12(vec2<f32>(line, 7.0 + floor(t * 12.0)));
            let len = 0.03 + 0.12 * hash12(vec2<f32>(line, 13.0 + floor(t * 12.0)));
            let u = in.uv.x - x0;
            if (u > 0.0 && u < len) {
                let soft = smoothstep(0.0, 0.02, u) * smoothstep(len, len - 0.03, u);
                let sp = hash12(vec2<f32>(floor(in.uv.x * 160.0), line + ft));
                col = mix(col, vec3<f32>(0.8 + 0.1 * sp), (0.25 + 0.2 * sp) * soft);
            }
        }
        // Static: heavy in the tracking band, a flood on a glitch.
        let sn = hash12(floor(px / 2.0) + vec2<f32>(ft * 31.0, ft * 7.0));
        col = mix(col, vec3<f32>(sn * sn * 0.5), in_band * 0.16 * min(vi, 1.0) * dg);
        col = mix(col, vec3<f32>(sn * sn * 0.9), clamp(g * g * 0.5 + seam * 0.5, 0.0, 0.9) * dg);
        // Head switching noise right at the bottom.
        let bot = smoothstep(0.975, 1.0, in.uv.y);
        col = mix(col, vec3<f32>(hash12(vec2<f32>(floor(px.x / 5.0) + ft, floor(px.y / 2.0)))), bot * 0.85 * clamp(vi * 2.0, 0.0, 1.0) * dg);
        // Luma noise all over, in fat tape-sized blobs.
        let ln = hash12(floor(vec2<f32>(px.x / 2.5, px.y / 1.5)) + vec2<f32>(ft * 13.0, ft * 5.0)) - 0.5;
        col = srgb_dec(srgb_enc(col) + vec3<f32>(ln * 0.05 * vi * dg));
        // Auto-gain pumping and field flicker.
        col *= 1.0 + (hash11(ft) - 0.5) * 0.12 * vi + sin(t * 0.7) * 0.03 * vi;
        // Scanlines, and every other line a field brighter.
        let sl = 0.5 + 0.5 * sin(in.uv.y * dims.y * PI / 2.0);
        col *= 1.0 - 0.22 * min(vi, 1.5) * sl;
        let fld = (floor(in.uv.y * 480.0) + ft) % 2.0;
        col *= 1.0 + (fld - 0.5) * 0.08 * vi;
        // Colour banding: the tape only holds so many levels.
        let levels = mix(64.0, 14.0, clamp(vi * 0.45, 0.0, 1.0));
        col = srgb_dec(floor(srgb_enc(col) * levels + 0.5) / levels);
        // Berserk: inverted flashes, colour channels swapped, the picture screaming.
        let inv = step(1.0 - g * 0.14, hash11(floor(t * 17.0) + 31.0));
        col = mix(col, vec3<f32>(1.0) - col, inv * 0.9);
        let swap = step(1.0 - g * 0.2, hash11(floor(t * 11.0) + 57.0));
        col = mix(col, col.gbr, swap);
    }

    // ---- the display -----------------------------------------------------------
    col = pow(max(col, vec3<f32>(0.0)), vec3<f32>(film.c.w));
    if (film.wb.w > 0.0) {
        col = srgb_dec(pow(col, vec3<f32>(1.0 / film.wb.w)));
    }
    col = max(col, vec3<f32>(0.0));
    return vec4<f32>(col, 1.0);
}
