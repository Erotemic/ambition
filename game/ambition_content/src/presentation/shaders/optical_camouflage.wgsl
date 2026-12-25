// A faint, prismatic surface on the current body image. The ordinary body
// fades beneath this surface. No scene texture is read in this material.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::frame_in_sprite
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> uv_rect: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> control: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame_rect: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> geometry: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var body_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var body_sampler: sampler;

const TAU: f32 = 6.28318530718;

fn art_at(uv: vec2<f32>) -> vec4<f32> {
    let flips = frame_in_sprite::flip_axes(control.y);
    let bounded = frame_in_sprite::on_quad(uv, frame_rect, flips);
    let q = frame_in_sprite::mirror_uv(frame_in_sprite::quad_uv(bounded, frame_rect, flips), flips);
    let texel = textureSampleLevel(body_texture, body_sampler, mix(uv_rect.xy, uv_rect.zw, q), 0.0);
    let lo = step(vec2<f32>(0.0), uv);
    let hi = step(uv, vec2<f32>(1.0));
    return vec4<f32>(texel.rgb, texel.a * lo.x * lo.y * hi.x * hi.y);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn shade(mesh: MeshFragment) -> vec4<f32> {
    let uv = frame_in_sprite::frame_uv(mesh.uv, frame_rect, frame_in_sprite::flip_axes(control.y));
    let base = art_at(uv);
    if base.a < 0.004 || control.z <= 0.0 {
        discard;
    }
    let t = control.x;
    let strength = clamp(control.z, 0.0, 1.0);
    // Use the frame's aspect ratio so the facets do not become long strips.
    let p = uv * vec2<f32>(12.0 * geometry.x / max(geometry.y, 1.0), 12.0);
    let warp = vec2<f32>(0.18 * sin(p.y * 1.7 + t * 1.0),
                         0.10 * sin(p.x * 2.1 - t * 0.8));
    let lattice = p + warp;
    let a = lattice.x + 0.5 * lattice.y;
    let b = lattice.y;
    let c = a - b;
    let f = fract(vec3<f32>(a, b, c));
    let d = min(f, vec3<f32>(1.0) - f);
    let seam = 1.0 - smoothstep(0.015, 0.065, min(d.x, min(d.y, d.z)));
    let tile = hash(vec2<f32>(floor(a) + 0.5 * step(0.5, fract(c)), floor(b)));
    let sweep = pow(0.5 + 0.5 * sin(TAU * (uv.x * 1.3 + uv.y * 0.7) - 2.8 * t + tile * 1.3), 8.0);
    let glint = 0.18 + 0.82 * sweep;
    let film = vec3<f32>(0.5) + 0.5 * cos(vec3<f32>(TAU * (tile + uv.y * 0.7) - t * 1.8) + vec3<f32>(0.0, 2.094, 4.188));
    // A tiny alpha-gradient sample makes a light-catching rim inside the
    // silhouette, not a thick aura around the whole sprite.
    let px = 1.2 / max(geometry.xy, vec2<f32>(1.0));
    let neighbor = min(min(art_at(uv + vec2<f32>(px.x, 0.0)).a, art_at(uv - vec2<f32>(px.x, 0.0)).a),
                       min(art_at(uv + vec2<f32>(0.0, px.y)).a, art_at(uv - vec2<f32>(0.0, px.y)).a));
    let rim = clamp(base.a - neighbor, 0.0, 1.0);
    // A soft wave on activation or deactivation; it vanishes at either end.
    let wave_distance = (uv.y - (1.0 - strength)) / 0.10;
    let transition = sin(3.14159265 * strength) * exp(-wave_distance * wave_distance);
    let light = clamp(0.20 + 0.58 * seam * glint + 0.28 * rim + 0.22 * transition, 0.0, 1.0);
    let glass = mix(vec3<f32>(0.27, 0.23, 0.40), vec3<f32>(0.48, 0.55, 0.78), tile * 0.7);
    let iridescence = mix(glass, film * 0.65 + vec3<f32>(0.30), light);
    let colour = mix(iridescence, vec3<f32>(0.90, 0.96, 1.0), clamp(seam * sweep * 0.45 + transition * 0.35, 0.0, 1.0));
    let alpha = clamp(0.028 + 0.065 * tile + 0.21 * seam * glint + 0.12 * rim + 0.33 * transition, 0.0, 0.6);
    return vec4<f32>(colour, base.a * alpha * strength * control.w);
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let colour = shade(mesh);
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(colour.rgb), colour.a);
#else
    return colour;
#endif
}
