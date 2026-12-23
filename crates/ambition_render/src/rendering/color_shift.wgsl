// The colour shift of a character, for each shader that draws one.
#define_import_path ambition_render::color_shift

// `rgb` (sRGB, 0..1) with its hue turned by `shift.x` turns and its
// saturation and value scaled by `shift.y` and `shift.z`.
fn shifted(rgb: vec3<f32>, shift: vec3<f32>) -> vec3<f32> {
    let hi = max(rgb.r, max(rgb.g, rgb.b));
    let lo = min(rgb.r, min(rgb.g, rgb.b));
    let delta = hi - lo;
    var hue = 0.0;
    if delta > 0.0 {
        if hi == rgb.r {
            hue = (rgb.g - rgb.b) / delta;
        } else if hi == rgb.g {
            hue = 2.0 + (rgb.b - rgb.r) / delta;
        } else {
            hue = 4.0 + (rgb.r - rgb.g) / delta;
        }
        hue = fract(hue / 6.0);
    }
    let saturation = select(0.0, delta / hi, hi > 0.0);
    let h = fract(hue + shift.x) * 6.0;
    let s = clamp(saturation * shift.y, 0.0, 1.0);
    let v = clamp(hi * shift.z, 0.0, 1.0);
    // Offsets in sixths of a turn for r, g, b (checked against Python's colorsys
    // over 2000 random colours and shifts: exact; (5, 3, 1) turned red magenta).
    let k = vec3<f32>(0.0, 4.0, 2.0);
    let p = clamp(abs(fract((h + k) / 6.0) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return v * mix(vec3<f32>(1.0), p, s);
}
