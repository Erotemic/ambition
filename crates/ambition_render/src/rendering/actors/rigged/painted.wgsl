// One part of a body in the paint of its character. See `painted.rs`.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import ambition_render::part_paint::part_painted
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

struct PaintedPart {
    color: vec4<f32>,
    paint_a: vec4<f32>,
    paint_b: vec4<f32>,
    paint_c: vec4<f32>,
    // The mask is at `uv * mask_uv.xy + mask_uv.zw`.
    mask_uv: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> part: PaintedPart;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var neutral_page: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var neutral_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var mask_page: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var mask_sampler: sampler;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let neutral = textureSample(neutral_page, neutral_sampler, mesh.uv);
    let mask = textureSample(mask_page, mask_sampler, mesh.uv * part.mask_uv.xy + part.mask_uv.zw);
    let art = part_painted(neutral, mask.rgb, part.paint_a.rgb, part.paint_b.rgb, part.paint_c.rgb) * part.color;
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(art.rgb), art.a);
#else
    return art;
#endif
}
