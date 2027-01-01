#import ambition_sprite_fx::mesh_fragment::{MeshFragment, globals}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> ink: vec4<f32>;
// Width, height and the direction of gravity in room coordinates.
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> field: vec4<f32>;

fn shade(uv: vec2<f32>) -> vec4<f32> {
    let size = field.xy;
    let dir = field.zw;
    let half_size = size * 0.5;
    let p = (uv - vec2<f32>(0.5)) * size;
    let along = dot(p, dir);
    let across = dot(p, vec2<f32>(-dir.y, dir.x));
    let edge = half_size - abs(p);
    let width = clamp(0.23 * min(size.x, size.y), 2.0, 32.0);
    let mask = smoothstep(0.0, width, min(edge.x, edge.y));
    let end = dot(half_size, abs(dir)) - along;
    let glow = exp(-abs(end - 0.44 * width) * 3.2 / width);
    // Stagger the streams so that a whole row never crosses an edge at once.
    let pitch = clamp(dot(size, abs(dir.yx)) * 0.42, 25.0, 88.0);
    let lane = floor(across / pitch + 0.5);
    let x = abs(across - lane * pitch);
    let phase = fract(lane * 0.618034);
    let y = (fract((along - globals.time * 34.0) / 108.0 + phase + 0.5) - 0.5) * 108.0;
    let aa = clamp(fwidth(along) + fwidth(across), 1.0, 5.0) * 0.52;
    let span = min(8.0, pitch * 0.18);
    let arrow = (1.0 - smoothstep(1.1 - aa, 1.1 + aa, abs(y + 0.74 * x))) *
        (1.0 - smoothstep(span - aa, span + aa, x));
    let trail = (1.0 - smoothstep(0.0, 1.8 + aa, x)) *
        smoothstep(-32.0, -4.0, y) * (1.0 - smoothstep(-5.0, -2.0, y));
    let light = glow * 0.52 + arrow * 0.68 + trail * 0.35;
    let alpha = mask * (0.105 + 0.065 * (0.5 + along / dot(size, abs(dir))) + light);
    return vec4<f32>(mix(ink.rgb, vec3<f32>(1.0), 0.48 * light), clamp(alpha, 0.0, 0.9));
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let color = shade(mesh.uv);
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(color.rgb), color.a);
#else
    return color;
#endif
}
