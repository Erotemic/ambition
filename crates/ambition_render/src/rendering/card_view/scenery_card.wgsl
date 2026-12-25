// A spatial scenery card (or, with SCENERY_CORE, its opaque interior): its
// art times its tint, faded toward the room's
// atmosphere by its haze, at its opacity. See `scenery_material.rs`.
//
// The fade is a blend of sRGB values, as the Scene Composer draws it: a blend
// of linear values toward a pale colour hides far more of the art.
#import bevy_pbr::forward_io::VertexOutput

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
