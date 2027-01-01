#define_import_path ambition_render::part_paint

// The masks of a part, each with three paint slots, and the colour that each slot
// adds to the art. A part with one mask has no colour in the last three slots.
struct PartPaint {
    // From the UV of the art to the UV of each mask: scale (xy), offset (zw).
    mask_uv: array<vec4<f32>, 2>,
    colours: array<vec4<f32>, 6>,
}

// Art in the paint of a character, at `uv` of its page. A part that many
// characters share is a neutral picture, and each slot adds a colour
// (`authoring/part_paint.py` of the sprite renderer). A part in other colours is the
// picture of the base character, and each slot adds the difference of a colour
// (`authoring/recolour.py`). The answer is linear, with straight alpha.
//
// The four texels round `uv` are painted first and blended after that, as the
// sampler does with art that has its final colours. Do not blend the art and the
// masks before the paint: where two colours meet, the amounts of both are then
// too large, and there is a bright line between them.
fn part_painted(art: texture_2d<f32>, mask: texture_2d<f32>, more_mask: texture_2d<f32>, mask_sampler: sampler,
    uv: vec2<f32>, paint: PartPaint) -> vec4<f32> {
    let size = vec2<f32>(textureDimensions(art));
    let at = uv * size - 0.5;
    let first = floor(at);
    let near = at - first;
    var sum = vec4<f32>(0.0);
    for (var corner = 0; corner < 4; corner++) {
        let step = vec2<f32>(f32(corner & 1), f32(corner >> 1));
        let texel = clamp(first + step, vec2<f32>(0.0), size - 1.0);
        let sides = mix(1.0 - near, near, step);
        let shown = textureLoad(art, vec2<i32>(texel), 0);
        let weight = sides.x * sides.y * shown.a;
        if weight <= 0.0 {
            continue;
        }
        let centre = (texel + 0.5) / size;
        // The pages are sRGB textures, and an amount is a plain number.
        let amount = paint_to_srgb(textureSampleLevel(mask, mask_sampler, centre * paint.mask_uv[0].xy + paint.mask_uv[0].zw, 0.0).rgb);
        let more = paint_to_srgb(textureSampleLevel(more_mask, mask_sampler, centre * paint.mask_uv[1].xy + paint.mask_uv[1].zw, 0.0).rgb);
        let added = amount.r * paint.colours[0].rgb + amount.g * paint.colours[1].rgb + amount.b * paint.colours[2].rgb
            + more.r * paint.colours[3].rgb + more.g * paint.colours[4].rgb + more.b * paint.colours[5].rgb;
        // The art was split in sRGB values, so it is put together in sRGB values.
        let whole = clamp(paint_to_srgb(shown.rgb) + added / shown.a, vec3<f32>(0.0), vec3<f32>(1.0));
        sum += vec4<f32>(paint_to_linear(whole), 1.0) * weight;
    }
    if sum.a <= 0.0 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(sum.rgb / sum.a, sum.a);
}

fn paint_to_linear(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn paint_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - vec3<f32>(0.055), c * 12.92, c <= vec3<f32>(0.0031308));
}
