// The colour shift of a character, for each shader that draws one.
#define_import_path ambition_render::color_shift

// Hue in turns, saturation, value of `rgb` (sRGB, 0..1).
fn hsv_of(rgb: vec3<f32>) -> vec3<f32> {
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
    return vec3<f32>(hue, select(0.0, delta / hi, hi > 0.0), hi);
}

fn rgb_of(h: f32, s: f32, v: f32) -> vec3<f32> {
    // Offsets in sixths of a turn for r, g, b (checked against Python's colorsys
    // over 2000 random colours and shifts: exact; (5, 3, 1) turned red magenta).
    let k = vec3<f32>(0.0, 4.0, 2.0);
    let p = clamp(abs(fract((fract(h) * 6.0 + k) / 6.0) * 6.0 - 3.0) - 1.0, vec3<f32>(0.0), vec3<f32>(1.0));
    return v * mix(vec3<f32>(1.0), p, s);
}

// 1 in the range `low`..`high`, 0 out of it, soft by `edge` on each side.
fn in_range(x: f32, low: f32, high: f32, edge: f32) -> f32 {
    return smoothstep(low - edge, low + edge, x) * (1.0 - smoothstep(high - edge, high + edge, x));
}

// One colour swap (`CharacterColorShift::swap_rows`) of the art colour `c` (hue,
// saturation, value): the new colour, and how much of the pixel takes it.
fn swapped(c: vec3<f32>, hue: vec4<f32>, saturation: vec4<f32>, value: vec4<f32>) -> vec4<f32> {
    let turn = fract(c.x - hue.x + 0.5) - 0.5;
    // 4 degrees of soft edge. A reach of half a turn is each hue.
    let near = select(1.0 - smoothstep(hue.y - 0.0111, hue.y + 0.0111, abs(turn)), 1.0, hue.y >= 0.5);
    let share = near * in_range(c.y, saturation.z, saturation.w, 0.05) * in_range(c.z, value.z, value.w, 0.03);
    // The shading stays: a darker pixel of the old colour is as much darker in
    // the new one. A grey has no hue and no saturation to keep.
    let grey = saturation.x < 0.15;
    let s = select(c.y * saturation.y / max(saturation.x, 0.001), saturation.y, grey);
    let h = hue.z + select(turn * 0.5, 0.0, grey);
    return vec4<f32>(rgb_of(h, clamp(s, 0.0, 1.0), clamp(c.z * value.y / max(value.x, 0.001), 0.0, 1.0)), share);
}

// `rgb` after the first `count` of `swaps`. Each swap reads the colour of the
// art, and a pixel has one whole to share between them.
fn with_swaps(rgb: vec3<f32>, count: u32, swaps: array<vec4<f32>, 9>) -> vec3<f32> {
    let art = hsv_of(rgb);
    var rows = swaps;
    var out = rgb;
    var left = 1.0;
    for (var at = 0u; at < min(count, 3u); at++) {
        let to = swapped(art, rows[at * 3u], rows[at * 3u + 1u], rows[at * 3u + 2u]);
        out += (to.rgb - rgb) * to.a * left;
        left *= 1.0 - to.a;
    }
    return clamp(out, vec3<f32>(0.0), vec3<f32>(1.0));
}

// `rgb` (sRGB, 0..1) with its hue turned by `shift.x` turns and its
// saturation and value scaled by `shift.y` and `shift.z`.
fn shifted(rgb: vec3<f32>, shift: vec3<f32>) -> vec3<f32> {
    let c = hsv_of(rgb);
    return rgb_of(c.x + shift.x, clamp(c.y * shift.y, 0.0, 1.0), clamp(c.z * shift.z, 0.0, 1.0));
}
