// One part of a body in the paint of its character. See `painted.rs`.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import ambition_render::part_paint::{PartPaint, part_painted}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

struct PaintedPart {
    color: vec4<f32>,
    paint: PartPaint,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> part: PaintedPart;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var neutral_page: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var neutral_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var mask_page: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var mask_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var more_mask_page: texture_2d<f32>;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let neutral = textureSample(neutral_page, neutral_sampler, mesh.uv);
    let at = part.paint.mask_uv;
    let mask = textureSample(mask_page, mask_sampler, mesh.uv * at[0].xy + at[0].zw);
    let more_mask = textureSample(more_mask_page, mask_sampler, mesh.uv * at[1].xy + at[1].zw);
    let art = part_painted(neutral, mask.rgb, more_mask.rgb, part.paint.colours) * part.color;
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(art.rgb), art.a);
#else
    return art;
#endif
}
