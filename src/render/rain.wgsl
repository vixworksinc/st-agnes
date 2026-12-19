// Pouring rain: one mesh of thousands of quads, every one of them moved here. Each streak falls
// through a box that stays round the camera, stops at whatever roof or ground is under it (the
// height map), and is lit by the lamps, the torches and the lightning near it. The rest of the
// quads are the splashes where it lands.

#import bevy_pbr::mesh_view_bindings::view

const LIGHTS: i32 = 8;
// The box of rain round the camera.
const BOX: vec3<f32> = vec3<f32>(30.0, 16.0, 30.0);
const SPLASH_BOX: f32 = 18.0;
const CELL: f32 = 0.5;
const CELLS: f32 = 320.0;

struct RainParams {
    // x: time; yz: wind (m/s); w: how bright the lightning is.
    now: vec4<f32>,
    // xyz: where; w: how far it reaches.
    place: array<vec4<f32>, 8>,
    // rgb: its light (candela); w: cosine of the cone (-1: all round).
    color: array<vec4<f32>, 8>,
    aim: array<vec4<f32>, 8>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> rain: RainParams;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var heights: texture_2d<f32>;

struct In {
    @location(0) seed: vec3<f32>,
    @location(1) corner: vec2<f32>,
    @location(2) kind: vec2<f32>,
};

struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) light: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) splash: f32,
};

fn top_at(p: vec2<f32>) -> f32 {
    let c = floor(p / CELL + CELLS * 0.5);
    if (any(c < vec2<f32>(0.0)) || any(c >= vec2<f32>(CELLS))) {
        return 0.0;
    }
    return textureLoad(heights, vec2<i32>(c), 0).r;
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    var q = fract(p.xyx * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yzx + 33.33);
    return fract((q.xx + q.yz) * q.zy);
}

fn lit(p: vec3<f32>) -> vec3<f32> {
    // Next to nothing from the sky, and the lightning.
    var l = vec3<f32>(0.022, 0.025, 0.031) + vec3<f32>(0.30, 0.35, 0.46) * rain.now.w;
    for (var i = 0; i < LIGHTS; i++) {
        let to = p - rain.place[i].xyz;
        let far = length(to);
        let reach = rain.place[i].w;
        if (far >= reach) {
            continue;
        }
        let edge = 1.0 - pow(far / reach, 4.0);
        let cone = rain.color[i].w;
        let within = select(smoothstep(cone, mix(cone, 1.0, 0.5), dot(to / max(far, 0.01), rain.aim[i].xyz)), 1.0, cone < -0.5);
        l += rain.color[i].rgb * view.exposure * within * edge * edge / max(far * far, 0.5);
    }
    return min(l, vec3<f32>(2.2));
}

@vertex
fn vertex(in: In) -> Out {
    var out: Out;
    out.uv = in.corner;
    out.splash = in.kind.x;
    // (Nothing to draw: all four corners in one place.)
    out.clip = vec4<f32>(0.0, 0.0, -1.0, 1.0);
    let cam = view.world_position;
    let t = rain.now.x;
    let some = in.kind.y;

    if (in.kind.x < 0.5) {
        let vel = vec3<f32>(rain.now.y, -(9.0 + 2.5 * some), rain.now.z);
        let at = in.seed * BOX + vel * t;
        let p = cam + (fract((at - cam) / BOX) - 0.5) * BOX;
        let far = distance(p, cam);
        if (p.y < top_at(p.xz) || far < 1.1) {
            return out;
        }
        let along = normalize(vel);
        let side = normalize(cross(along, p - cam));
        // Never thinner than about a pixel: fainter instead.
        let thin = 0.0005;
        let width = max(thin, far * 0.00027);
        let pos = p + side * in.corner.x * width - along * in.corner.y * (0.34 + 0.2 * some);
        let fade = (1.0 - smoothstep(9.0, 15.0, far)) * smoothstep(1.1, 2.8, far) * (0.35 + 0.65 * thin / width);
        out.light = lit(p) * fade * 1.1;
        out.clip = view.clip_from_world * vec4<f32>(pos, 1.0);
        return out;
    }

    // A splash: somewhere new every time round.
    let turn = t * 3.4 + some * 7.0;
    let age = fract(turn);
    let spot = (in.seed.xz + hash2(vec2<f32>(floor(turn) * 0.37, some * 97.0))) * SPLASH_BOX;
    let xz = cam.xz + (fract((spot - cam.xz) / SPLASH_BOX) - 0.5) * SPLASH_BOX;
    let top = top_at(xz);
    let foot = vec3<f32>(xz.x, top + 0.012, xz.y);
    let far = distance(foot, cam);
    if (top > cam.y || cam.y - top > 6.0) {
        return out;
    }
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.0), foot - cam));
    let wide = 0.010 + 0.026 * age;
    let high = 0.034 * sin(min(age * 1.25, 1.0) * 3.14159) + 0.004;
    let pos = foot + side * in.corner.x * wide + vec3<f32>(0.0, in.corner.y * high, 0.0);
    out.light = lit(foot) * (1.0 - age) * (1.0 - smoothstep(4.0, 9.0, far)) * 0.42;
    out.clip = view.clip_from_world * vec4<f32>(pos, 1.0);
    return out;
}

@fragment
fn fragment(in: Out) -> @location(0) vec4<f32> {
    var a: f32;
    if (in.splash < 0.5) {
        // Soft at both ends, brightest low down.
        a = (1.0 - in.uv.x * in.uv.x) * smoothstep(0.0, 0.12, in.uv.y) * smoothstep(1.0, 0.3, in.uv.y);
    } else {
        // A crown: up and out on either side, and a wet spot in the middle.
        let rim = abs(abs(in.uv.x) - (0.35 + 0.6 * in.uv.y));
        a = smoothstep(0.5, 0.0, rim) * (1.0 - in.uv.y) * 0.8 + smoothstep(0.25, 0.0, in.uv.y) * (1.0 - abs(in.uv.x)) * 0.6;
    }
    // (Added to what's behind: no alpha.)
    return vec4<f32>(in.light * a, 0.0);
}
