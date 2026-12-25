// A piece of a hazed scenery card in the 2D view: its texels times the card's
// tint, faded toward the room's atmosphere by its haze, at its opacity. See
// `plane_haze.rs`; the card view's is `card_view/scenery_card.wgsl`.

#import ambition_sprite_fx::mesh_fragment::MeshFragment

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> tint: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> haze: vec4<f32>;
// The page part of the piece: its corner at uv (0, 0), then at (1, 1).
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> part: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var page: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var page_sampler: sampler;

// The sRGB transfer functions, approximated: see `scenery_card.wgsl`.
fn to_srgb(c: vec3<f32>) -> vec3<f32> {
    let x = max(c, vec3<f32>(0.0));
    let s1 = sqrt(x);
    let s2 = sqrt(s1);
    let s3 = sqrt(s2);
    return max(0.662002687 * s1 + 0.684122060 * s2 - 0.323583601 * s3 - 0.0225411470 * x, vec3<f32>(0.0));
}

fn to_linear(s: vec3<f32>) -> vec3<f32> {
    return s * (s * (s * 0.305306011 + 0.682171111) + 0.012522878);
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let texel = textureSample(page, page_sampler, mix(part.xy, part.zw, mesh.uv));
    if texel.a <= 0.0 {
        discard;
    }
    // The fade is a blend of sRGB values, as the Scene Composer draws it.
    let faded = mix(to_srgb(texel.rgb * tint.rgb), haze.rgb, haze.a);
    // The camera blends in the space its main texture stores.
#ifdef SRGB_OUTPUT
    return vec4<f32>(faded, texel.a * tint.a);
#else
    return vec4<f32>(to_linear(faded), texel.a * tint.a);
#endif
}
