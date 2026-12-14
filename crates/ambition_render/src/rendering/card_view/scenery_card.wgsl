// A spatial scenery card: its art times its tint, faded toward the room's
// atmosphere by its haze, at its opacity. See `scenery_material.rs`.
//
// The fade is a blend of sRGB values, as the Scene Composer draws it: a blend
// of linear values toward a pale colour hides far more of the art.
#import bevy_pbr::forward_io::VertexOutput

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> haze: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var card_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var card_sampler: sampler;

fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let low = c * 12.92;
    let high = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, c <= vec3<f32>(0.0031308));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((max(c, vec3<f32>(0.0)) + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(card_texture, card_sampler, in.uv);
    let art = to_srgb(texel.rgb * tint.rgb);
    let rgb = to_linear(mix(art, haze.rgb, haze.a));
    return vec4<f32>(rgb, texel.a * tint.a);
}
