// A spatial scenery card: its art times its tint, faded toward the room's
// atmosphere by its haze, at its opacity. See `scenery_material.rs`.
#import bevy_pbr::forward_io::VertexOutput

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> haze: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var card_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var card_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(card_texture, card_sampler, in.uv);
    let rgb = mix(texel.rgb * tint.rgb, haze.rgb, haze.a);
    return vec4<f32>(rgb, texel.a * tint.a);
}
