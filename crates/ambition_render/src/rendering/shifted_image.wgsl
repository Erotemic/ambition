// A UI image in other colours: `CharacterColorShift` on an `ImageNode`.
#import bevy_ui::ui_vertex_output::UiVertexOutput
#import ambition_render::color_shift::{shifted, with_swaps}

// (hue in turns, saturation, value, count of swaps).
@group(1) @binding(0) var<uniform> shift: vec4<f32>;
// The rectangle of the texture that the node shows, in texels. All 0: the whole.
@group(1) @binding(1) var<uniform> rect: vec4<f32>;
@group(1) @binding(2) var picture: texture_2d<f32>;
@group(1) @binding(3) var picture_sampler: sampler;
@group(1) @binding(4) var<uniform> swaps: array<vec4<f32>, 9>;

@fragment
fn fragment(in: UiVertexOutput) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(picture));
    let whole = rect.z <= rect.x || rect.w <= rect.y;
    let low = select(rect.xy / size, vec2<f32>(0.0), whole);
    let high = select(rect.zw / size, vec2<f32>(1.0), whole);
    let pixel = textureSample(picture, picture_sampler, mix(low, high, in.uv));
    // The shift is made in the sRGB space of the art, as on a body.
    let encoded = select(1.055 * pow(pixel.rgb, vec3<f32>(1.0 / 2.4)) - 0.055, pixel.rgb * 12.92,
                         pixel.rgb <= vec3<f32>(0.0031308));
    let turned = shifted(with_swaps(encoded, u32(shift.w), swaps), shift.xyz);
    let decoded = select(pow((turned + 0.055) / 1.055, vec3<f32>(2.4)), turned / 12.92,
                         turned <= vec3<f32>(0.04045));
    return vec4<f32>(decoded, pixel.a);
}
