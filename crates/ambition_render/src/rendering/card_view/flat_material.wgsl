// A flat card: its art times its colour. See `flat_material.rs`.
//
// A card paints a large part of the screen, and cards stack several deep, so
// this is the most repeated work of a frame. Keep the fragment stage to the
// one texture read unless the room asks for a soft backdrop.
#import bevy_pbr::forward_io::Vertex
#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip
#import ambition_render::part_paint::{PartPaint, part_painted}

struct FlatCard {
    color: vec4<f32>,
    // The 2x2 part of the UV transform, by columns.
    uv_axes: vec4<f32>,
    uv_origin: vec2<f32>,
    cutoff: f32,
    blur_radius: f32,
    paint: PartPaint,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> card: FlatCard;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var card_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var card_sampler: sampler;
#ifdef CARD_PAINTED
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var mask_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var more_mask_texture: texture_2d<f32>;
#endif

// The colour of this card (`skin.rs`): the complement of its sRGB bytes.
fn tint(instance_index: u32) -> vec4<f32> {
    let color = unpack4x8unorm(~mesh_functions::get_tag(instance_index));
    let low = color.rgb / 12.92;
    let high = pow((color.rgb + 0.055) / 1.055, vec3<f32>(2.4));
    return vec4<f32>(select(high, low, color.rgb <= vec3<f32>(0.04045)), color.a);
}

struct CardVertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
}

@vertex
fn vertex(vertex: Vertex) -> CardVertex {
    var out: CardVertex;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    let world = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
    out.position = position_world_to_clip(world.xyz);
#ifdef VERTEX_UVS_A
    out.uv = card.uv_axes.xy * vertex.uv.x + card.uv_axes.zw * vertex.uv.y + card.uv_origin;
#else
    out.uv = card.uv_origin;
#endif
    out.color = card.color * tint(vertex.instance_index);
#ifdef VERTEX_COLORS
    out.color *= vertex.color;
#endif
    return out;
}

#ifdef CARD_SOFT
// Only separate backdrop images use this filter. Weight the colour by
// opacity so clear texels cannot give a dark rim to a cloud.
fn weighted(uv: vec2<f32>) -> vec4<f32> {
    let c = textureSample(card_texture, card_sampler, uv);
    return vec4<f32>(c.rgb * c.a, c.a);
}

fn soft(uv: vec2<f32>) -> vec4<f32> {
    let x = dpdx(uv) * card.blur_radius;
    let y = dpdy(uv) * card.blur_radius;
    let axis = weighted(uv + x) + weighted(uv - x) + weighted(uv + y) + weighted(uv - y);
    let corners = weighted(uv + x + y) + weighted(uv + x - y) + weighted(uv - x + y) + weighted(uv - x - y);
    let c = (4.0 * weighted(uv) + 2.0 * axis + corners) / 16.0;
    return vec4<f32>(c.rgb / max(c.a, 0.00001), c.a);
}
#endif

@fragment
fn fragment(in: CardVertex) -> @location(0) vec4<f32> {
#ifdef CARD_PAINTED
    let color = part_painted(card_texture, mask_texture, more_mask_texture, card_sampler, in.uv, card.paint) * in.color;
#else ifdef CARD_SOFT
    let color = soft(in.uv) * in.color;
#else
    let color = textureSample(card_texture, card_sampler, in.uv) * in.color;
#endif
#ifdef CARD_OPAQUE
    return vec4<f32>(color.rgb, 1.0);
#else ifdef CARD_MASK
    if color.a < card.cutoff {
        discard;
    }
    return vec4<f32>(color.rgb, 1.0);
#else
    // A card's quad covers the bounding box of its art: its clear texels
    // blend nothing.
    if color.a <= 0.0 {
        discard;
    }
    return color;
#endif
}
