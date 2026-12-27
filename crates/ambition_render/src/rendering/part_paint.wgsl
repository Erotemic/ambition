#define_import_path ambition_render::part_paint

// Art in a character's own paint: the neutral picture and the mask of its three
// paint slots, as `authoring/part_paint.py` of the sprite renderer splits them.
// Both samples are linear (the pages are sRGB textures). The art was split in
// sRGB values, so it is put together in sRGB values. The answer is linear, with
// straight alpha.
fn part_painted(neutral: vec4<f32>, mask: vec3<f32>, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec4<f32> {
    if neutral.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let amount = paint_to_srgb(mask);
    let paint = amount.r * a + amount.g * b + amount.b * c;
    let art = clamp(paint_to_srgb(neutral.rgb) + paint / neutral.a, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(paint_to_linear(art), neutral.a);
}

fn paint_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn paint_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), c * 12.92, c <= vec3<f32>(0.0031308));
}
