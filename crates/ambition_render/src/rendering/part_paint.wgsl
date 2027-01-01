#define_import_path ambition_render::part_paint

// The masks of a part, each with three paint slots, and the colour that each slot
// adds to the art. A part with one mask has no colour in the last three slots.
struct PartPaint {
    // From the UV of the art to the UV of each mask: scale (xy), offset (zw).
    mask_uv: array<vec4<f32>, 2>,
    colours: array<vec4<f32>, 6>,
}

// Art in the paint of a character. A part that many characters share is a
// neutral picture, and each slot adds a colour (`authoring/part_paint.py` of the
// sprite renderer). A part in other colours is the picture of the base character,
// and each slot adds the difference of a colour (`authoring/recolour.py`).
// The samples are linear (the pages are sRGB textures). The art was split in
// sRGB values, so it is put together in sRGB values. The answer is linear, with
// straight alpha.
fn part_painted(neutral: vec4<f32>, mask: vec3<f32>, more_mask: vec3<f32>, colours: array<vec4<f32>, 6>) -> vec4<f32> {
    if neutral.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    let amount = paint_to_srgb(mask);
    let more = paint_to_srgb(more_mask);
    let paint = amount.r * colours[0].rgb + amount.g * colours[1].rgb + amount.b * colours[2].rgb
        + more.r * colours[3].rgb + more.g * colours[4].rgb + more.b * colours[5].rgb;
    let art = clamp(paint_to_srgb(neutral.rgb) + paint / neutral.a, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(paint_to_linear(art), neutral.a);
}

fn paint_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn paint_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), c * 12.92, c <= vec3<f32>(0.0031308));
}
