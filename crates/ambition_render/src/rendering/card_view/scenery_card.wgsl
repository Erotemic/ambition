// A spatial scenery card (or, with SCENERY_CORE, its opaque interior): its
// art times its tint, faded toward the room's
// atmosphere by its haze, at its opacity. See `scenery_material.rs`.
//
// The fade is a blend of sRGB values, as the Scene Composer draws it: a blend
// of linear values toward a pale colour hides far more of the art.
#import bevy_pbr::forward_io::{Vertex, VertexOutput}
#import bevy_pbr::mesh_functions
#import bevy_pbr::mesh_view_bindings::globals
#import bevy_pbr::view_transformations::position_world_to_clip

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> haze: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var card_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var card_sampler: sampler;

// The sRGB transfer functions, approximated: the exact forms cost three
// `pow`s a channel, paid twice by every hazed fragment of every layer.
// A hazed colour comes out within 2.5 of 255 of the exact blend at worst
// (measured over [0, 1]), and much closer over most of the range.
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let s1 = sqrt(x);
    let s2 = sqrt(s1);
    let s3 = sqrt(s2);
    return max(0.662002687 * s1 + 0.684122060 * s2 - 0.323583601 * s3 - 0.0225411470 * x, vec3<f32>(0.0));
}

fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let s = max(c, vec3<f32>(0.0));
    return s * (s * (s * 0.305306011 + 0.682171111) + 0.012522878);
}

// A plant leans in the wind (`spatial_scenery.rs`): the second UV set has how
// far each corner goes in a full wind, and the mesh tag has the wind. The
// phase goes along the room, so a gust is seen to cross a field, and corners
// at one place move together: pieces of a card do not part.
fn blown(lean: f32, x: f32, tag: u32) -> f32 {
    let strength = f32(tag & 63u) / 32.0;
    let side = select(1.0, -1.0, (tag & 64u) != 0u);
    let t = globals.time;
    let along = x * 0.006 * side;
    let gust = 0.5 + 0.5 * sin(t * 0.55 - along);
    let flutter = sin(t * 2.3 - along * 5.0) * 0.30 + sin(t * 3.9 - along * 9.0) * 0.12;
    return lean * side * strength * (0.25 + 0.75 * gust + flutter);
}

@vertex
fn vertex(vertex: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let world_from_local = mesh_functions::get_world_from_local(vertex.instance_index);
    out.world_position = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(vertex.position, 1.0));
#ifdef VERTEX_UVS_B
    let tag = mesh_functions::get_tag(vertex.instance_index);
    out.world_position.x += blown(vertex.uv_b.x, out.world_position.x, tag);
    out.uv_b = vertex.uv_b;
#endif
    out.position = position_world_to_clip(out.world_position.xyz);
#ifdef VERTEX_NORMALS
    out.world_normal = mesh_functions::mesh_normal_local_to_world(vertex.normal, vertex.instance_index);
#endif
#ifdef VERTEX_UVS_A
    out.uv = vertex.uv;
#endif
#ifdef VERTEX_OUTPUT_INSTANCE_INDEX
    out.instance_index = vertex.instance_index;
#endif
    return out;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let texel = textureSample(card_texture, card_sampler, in.uv);
#ifdef SCENERY_CORE
    // The opaque interior draws only what is opaque: it writes depth, and a
    // texel it drew that the card shows translucent would hide too much.
    if texel.a < 1.0 {
        discard;
    }
#endif
    // A card's quad covers the bounding box of its art: its clear texels
    // blend nothing, and most of a large card can be clear.
    if texel.a <= 0.0 {
        discard;
    }
    let lit = texel.rgb * tint.rgb;
    // `haze` is uniform over the draw: a card without haze skips the two
    // sRGB conversions, which a fragment otherwise pays three powers for.
    if haze.a <= 0.0 {
        return vec4<f32>(lit, texel.a * tint.a);
    }
    let rgb = to_linear(mix(to_srgb(lit), haze.rgb, haze.a));
    return vec4<f32>(rgb, texel.a * tint.a);
}
