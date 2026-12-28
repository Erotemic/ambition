// A flat card: its art times its colour. See `flat_material.rs`.
//
// A card paints a large part of the screen, and cards stack several deep, so
// this is the most repeated work of a frame. Keep the fragment stage to the
// one texture read. All that a vertex can do is done there.
#import bevy_pbr::forward_io::Vertex
#import bevy_pbr::mesh_functions
#import bevy_pbr::view_transformations::position_world_to_clip

struct FlatCard {
    color: vec4<f32>,
    // The 2x2 part of the UV transform, by columns.
    uv_axes: vec4<f32>,
    uv_origin: vec2<f32>,
    cutoff: f32,
    // The colours of the paint slots, and the UV of the mask from the art's.
    paint: array<vec4<f32>, 3>,
    mask_uv: vec4<f32>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> card: FlatCard;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var card_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var card_sampler: sampler;
#ifdef CARD_PAINTED
#import ambition_render::part_paint::part_painted
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var mask_texture: texture_2d<f32>;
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

@fragment
fn fragment(in: CardVertex) -> @location(0) vec4<f32> {
#ifdef CARD_PAINTED
    let mask = textureSample(mask_texture, card_sampler, in.uv * card.mask_uv.xy + card.mask_uv.zw);
    let color = part_painted(textureSample(card_texture, card_sampler, in.uv), mask.rgb,
        card.paint[0].rgb, card.paint[1].rgb, card.paint[2].rgb) * in.color;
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
