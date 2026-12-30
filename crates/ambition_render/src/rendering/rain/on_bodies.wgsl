#ifdef AMBITION_CARD_MESH
#import bevy_pbr::mesh_view_bindings::globals
#import bevy_pbr::mesh_functions::{get_tag, get_world_from_local, mesh_position_local_to_clip}
#else
#import bevy_sprite::mesh2d_view_bindings::globals
#import bevy_sprite::mesh2d_functions::{get_tag, get_world_from_local, mesh2d_position_local_to_clip}
#endif
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> uv_rect: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> size: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var color_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var color_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> seed: vec4<f32>;

struct RainVertex {
    @builtin(instance_index) instance_index: u32,
    @location(0) position: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct Rain {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) weather: u32,
}

@vertex
fn vertex(in: RainVertex) -> Rain {
    var out: Rain;
    let world_from_local = get_world_from_local(in.instance_index);
    let position = vec4<f32>(in.position, 1.0);
#ifdef AMBITION_CARD_MESH
    out.position = mesh_position_local_to_clip(world_from_local, position);
#else
    out.position = mesh2d_position_local_to_clip(world_from_local, position);
#endif
    out.uv = in.uv;
    out.weather = get_tag(in.instance_index);
    return out;
}

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn body(p: vec2<f32>) -> f32 {
    var uv = p / size.xy;
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) { return 0.0; }
    let flip = u32(size.w);
    if (flip & 1u) != 0u { uv.x = 1.0 - uv.x; }
    if (flip & 2u) != 0u { uv.y = 1.0 - uv.y; }
    let inset = 0.5 / vec2<f32>(textureDimensions(color_texture));
    let texel = clamp(mix(uv_rect.xy, uv_rect.zw, uv), uv_rect.xy + inset, uv_rect.zw - inset);
    return textureSampleLevel(color_texture, color_sampler, texel, 0.0).a;
}

fn cell(id: f32, salt: f32) -> f32 { return hash2(vec2<f32>(id + seed.x, salt)); }
fn turn(id: f32, rate: f32) -> f32 { return fract(globals.time * rate + cell(id, 1.0)); }
fn active_drop(id: f32, salt: f32, wet: f32) -> f32 {
    let at = cell(id, salt) * 0.9;
    return smoothstep(at, at + 0.1, wet);
}

// The first opaque sample brackets the edge. Refine it for a smooth fall.
fn edge(p: vec2<f32>, way: vec2<f32>, step_px: f32, count: i32) -> f32 {
    for (var i = 1; i <= count; i++) {
        let d = f32(i) * step_px;
        if body(p + way * d) >= 0.5 {
            let mid = d - step_px * 0.5;
            return select(d, mid, body(p + way * mid) >= 0.5);
        }
    }
    return 100.0;
}

fn shade(mesh: Rain) -> vec4<f32> {
    if seed.y < 0.5 { discard; }
    let weather = unpack4x8unorm(mesh.weather);
    let soak = weather.x;
    let fall = weather.y;
    let angle = weather.z * (6.2831853 * 255.0 / 256.0);
    let rain = vec2<f32>(cos(angle), sin(angle));
    let down = seed.zw;
    let water = vec3<f32>(0.66, 0.77, 0.92) * (2.0 * weather.w);
    let p = mesh.uv * (size.xy + 2.0 * size.z) - size.z;
    let a = body(p);
    if a >= 0.5 {
        // Keep the highlight on the lip. A wide band hides thin features.
        let rim = 1.0 - smoothstep(0.15, 0.85, body(p - rain * 1.5));
        let col = dot(p, vec2<f32>(down.y, -down.x)) / 5.0;
        let id = floor(col);
        let y = fract(dot(p, down) / 90.0 - turn(id, 40.0 / 90.0)) * 90.0;
        let run = active_drop(id, 3.0, 0.35 * soak) * (1.0 - smoothstep(0.0, 1.0, abs(fract(col) - 0.5) * 5.0))
            * (1.0 - smoothstep(2.0, 7.0, y));
        let light = max(0.35 * run, 0.32 * soak * rim);
        let alpha = light + (1.0 - light) * 0.09 * soak;
        return vec4<f32>(water * light / max(alpha, 0.001), a * alpha);
    }

    let col = dot(p, vec2<f32>(rain.y, -rain.x)) / 7.0;
    let id = floor(col);
    let u = turn(id, 2.6) / 0.45;
    let crown = active_drop(id, 2.0, 0.75 * fall);
    var alpha = 0.0;
    if crown > 0.0 && u < 1.0 {
        let h = edge(p, rain, 2.4, 5);
        let dx = abs(fract(col) - 0.5) * 7.0 - 5.0 * u;
        let r = length(vec2<f32>(dx, h - 16.0 * u * (1.0 - u)));
        let drops = 1.0 - smoothstep(0.45, 1.35, r);
        alpha = crown * 0.8 * (1.0 - u) * max(drops, select(0.0, 0.8, h <= 1.21 && u < 0.3));
    }
    let lane = dot(p, vec2<f32>(down.y, -down.x)) / 9.0;
    let drip = active_drop(floor(lane), 4.0, 0.5 * soak);
    if drip > 0.0 && abs(fract(lane) - 0.5) < 0.22 {
        let d = edge(p, -down, 3.5, 4);
        let t = turn(floor(lane), 0.7);
        let seconds = max(0.0, t - 0.55) / 0.7;
        let centre = min(1.0, t / 0.55) * 2.0 + 450.0 * seconds * seconds;
        let r = length(vec2<f32>((fract(lane) - 0.5) * 9.0, d - centre));
        alpha = max(alpha, drip * (1.0 - smoothstep(10.0, 14.0, d)) * (1.0 - smoothstep(0.6, 1.9, r)));
    }
    return vec4<f32>(water, alpha);
}

@fragment
fn fragment(mesh: Rain) -> @location(0) vec4<f32> {
    let colour = shade(mesh);
    if colour.a < 0.01 { discard; }
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(colour.rgb), colour.a);
#else
    return colour;
#endif
}
