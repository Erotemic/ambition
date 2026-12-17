#import ambition_sprite_fx::mesh_fragment::{MeshFragment, globals}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> field: vec4<f32>;

// Fade the curved sheet at each end. A white edge makes the dark cut visible.
fn ribbon(p: vec2<f32>, t: f32, offset: f32, width: f32) -> vec2<f32> {
    let y = (p.y + 0.62) / 1.47;
    let taper = smoothstep(0.0, 0.23, y) * (1.0 - smoothstep(0.61, 1.0, y));
    let bend = sin(y * 3.8 - 0.6) * 0.20 + y * 0.12;
    let flow = sin(y * 9.0 - t * 2.2 + offset * 17.0) * 0.055;
    let edge = abs(p.x - (offset + bend + flow)) - width * taper;
    let cut = 1.0 - smoothstep(-0.024, 0.008, edge);
    let rim = 1.0 - smoothstep(0.003, 0.026, abs(edge));
    let break_in_edge = smoothstep(-0.48, 0.48, sin(y * 23.0 - t * 3.3 + offset * 15.0));
    return vec2<f32>(cut, rim * (0.38 + 0.62 * break_in_edge)) * taper;
}

fn mote(p: vec2<f32>, side: f32, t: f32) -> vec2<f32> {
    let lane = clamp(floor((p.x - 0.22) * 4.9), 0.0, 3.0);
    let travel = (p.y + 0.9) * 2.65 - t * (0.53 + lane * 0.14);
    let cell = floor(travel);
    let seed = fract(sin(cell * 117.7 + lane * 38.9 + side * 29.3) * 43758.5);
    let center = 0.32 + lane * 0.185 + 0.028 * sin(5.0 * p.y + seed * 9.0 + t * 1.8);
    let local = vec2<f32>(p.x - center, (fract(travel) - 0.48) / 2.65);
    let shard = abs(local.x + local.y * (seed - 0.5)) * 1.9 + abs(local.y);
    let size = 0.025 + seed * 0.022;
    let fade = smoothstep(-0.75, -0.46, p.y) * (1.0 - smoothstep(0.47, 0.94, p.y));
    let fragment = (1.0 - smoothstep(size - 0.007, size + 0.006, shard)) * fade;
    let core = (1.0 - smoothstep(size * 0.43, size * 0.63, shard)) * step(0.37, seed);
    return vec2<f32>(fragment * core, fragment * (1.0 - core));
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let strength = field.x;
    let p = (mesh.uv - 0.5) * vec2<f32>(2.0, -2.0);
    let side = sign(p.x);
    let t = globals.time + field.z + side * 0.75;
    let flank = vec2<f32>(abs(p.x), p.y);
    let veil = ribbon(flank, t, 0.19, 0.13 + 0.03 * strength);
    let filament = ribbon(flank, t + 0.58, 0.40, 0.038);
    let sparks = mote(flank, side, t) * field.y;
    let edge = 1.0 - smoothstep(0.82, 1.0, max(abs(p.x), abs(p.y)));
    let dark = max(veil.x * 0.80, max(filament.x * 0.54, sparks.x));
    let light = max(sparks.y * 0.96, max(veil.y * 0.9, filament.y * 0.68));
    let value = mix(0.005, 0.92, light / max(0.001, max(light, dark)));
    let alpha = (light + dark * (1.0 - light)) * edge * min(strength, 1.0);
    let color = vec3<f32>(value);
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(color), alpha);
#else
    return vec4<f32>(color, alpha);
#endif
}
