// A thin envelope about the body image of Fia's powered looks: a pale, grey
// band that hugs her drawn silhouette (her authored field with it), wavers in
// width, and runs upward. It is the image's own alpha, grown; nothing is
// drawn that her picture does not shape. See `fia_aura.rs`.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::frame_in_sprite
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

// The body's cell in its image.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> uv_rect: vec4<f32>;
// x = seconds, y = flip bits, z = strength (0 to 1), w = the body's opacity.
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> control: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame_rect: vec4<f32>;
// x, y = the frame in image pixels; z = how far this quad reaches past the
// body's quad on each side (a part of it); w = the band's width, in pixels.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> geometry: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var body_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var body_sampler: sampler;

const TAU: f32 = 6.28318530718;
const DIRECTIONS: i32 = 12;

fn alpha_at(uv: vec2<f32>) -> f32 {
    let flips = frame_in_sprite::flip_axes(control.y);
    let bounded = frame_in_sprite::on_quad(uv, frame_rect, flips);
    let q = frame_in_sprite::mirror_uv(frame_in_sprite::quad_uv(bounded, frame_rect, flips), flips);
    let texel = textureSampleLevel(body_texture, body_sampler, mix(uv_rect.xy, uv_rect.zw, q), 0.0);
    let lo = step(vec2<f32>(0.0), uv);
    let hi = step(uv, vec2<f32>(1.0));
    return texel.a * lo.x * lo.y * hi.x * hi.y;
}

fn shade(mesh: MeshFragment) -> vec4<f32> {
    let strength = clamp(control.z, 0.0, 1.0);
    if strength <= 0.0 {
        discard;
    }
    // This quad is larger than the body's: back to the body's quad, then to
    // the frame.
    let quad = (mesh.uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    let uv = frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
    let own = alpha_at(uv);
    let t = control.x;
    let pixels = max(geometry.xy, vec2<f32>(1.0));
    // The width wavers along her and the waver runs up her (y is down).
    let p = uv * pixels;
    let waver = 0.5 + 0.5 * sin(p.y / 11.0 + t * 3.4 + 1.3 * sin(p.x / 17.0 - t * 1.1));
    let width = geometry.w * (0.55 + 0.6 * waver) * mix(0.6, 1.0, strength);
    let reach = width / pixels;
    var near = 0.0;
    var far = 0.0;
    for (var k = 0; k < DIRECTIONS; k++) {
        let angle = TAU * (f32(k) + 0.5 * fract(t * 0.37)) / f32(DIRECTIONS);
        let step_out = vec2<f32>(cos(angle), sin(angle)) * reach;
        near = max(near, alpha_at(uv + step_out * 0.4));
        far = max(far, alpha_at(uv + step_out));
    }
    // Inside her picture there is nothing to add.
    let inner = clamp(near - own, 0.0, 1.0);
    let outer = clamp(far - max(near, own), 0.0, 1.0);
    if inner + outer < 0.004 {
        discard;
    }
    // Near her: pale, nearly white. Further out: a thin grey veil, the room
    // with its colour taken.
    let colour = mix(vec3<f32>(0.52), vec3<f32>(0.93), inner / max(inner + outer, 0.0001));
    let alpha = (inner * 0.7 + outer * 0.42) * strength * control.w;
    return vec4<f32>(colour, alpha);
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
