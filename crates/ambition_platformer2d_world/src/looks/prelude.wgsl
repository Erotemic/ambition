// What a look shader gets. An author writes `fn look(in: LookIn) -> vec4<f32>`
// and can use `sprite`, `picture` and `noise`. Colours are linear, with straight alpha.

struct LookIn {
    // The place on the picture as it is in the sheet: 0 to 1, from the top
    // left. It goes past 0 and 1 in the `reach` of the row.
    uv: vec2<f32>,
    // The picture there.
    color: vec4<f32>,
    // Seconds.
    time: f32,
    // 1: the picture is mirrored, as a body that faces left.
    mirrored: f32,
    // The picture, in world units.
    size: vec2<f32>,
    // A number of this body, 0 to 1.
    seed: f32,
    // How far the look has come: 0 to 1, over `fade_s`.
    amount: f32,
}

struct LookRow {
    // The cell of the picture in its page.
    image_rect: vec4<f32>,
    // The picture in that cell.
    picture_rect: vec4<f32>,
    // time, mirrored (1: x, 2: y), amount, opacity
    now: vec4<f32>,
    // size (world units), seed, effects of `mix`
    body: vec4<f32>,
    // The quad for the cell.
    grow: vec4<f32>,
    effects: array<vec4<f32>, 4>,
    colors: array<vec4<f32>, 4>,
    params: array<vec4<f32>, 2>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> row: LookRow;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var look_image: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var look_sampler: sampler;

@group(#{MATERIAL_BIND_GROUP}) @binding(3) var look_picture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var look_picture_sampler: sampler;

// A number of the row's `params`, from 0.
fn param(index: i32) -> f32 {
    return row.params[index / 4][index % 4];
}

// A colour of the row's `colors`, from 0.
fn row_color(index: i32) -> vec4<f32> {
    return row.colors[index];
}

// The picture at a place. Outside the picture there is nothing.
fn sprite(uv: vec2<f32>) -> vec4<f32> {
    let at = mix(row.picture_rect.xy, row.picture_rect.zw, uv);
    let texel = textureSampleLevel(look_image, look_sampler, mix(row.image_rect.xy, row.image_rect.zw, clamp(at, vec2<f32>(0.0), vec2<f32>(1.0))), 0.0);
    let inside = step(vec2<f32>(0.0), at) * step(at, vec2<f32>(1.0));
    return vec4<f32>(texel.rgb, texel.a * inside.x * inside.y);
}

// The `picture` of the row. It repeats past 0 and 1. A row without one has white.
fn picture(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(look_picture, look_picture_sampler, fract(uv), 0.0);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// Smooth noise, 0 to 1.
fn noise(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    let w = f * f * (vec2<f32>(3.0) - 2.0 * f);
    return mix(mix(hash(cell), hash(cell + vec2<f32>(1.0, 0.0)), w.x),
               mix(hash(cell + vec2<f32>(0.0, 1.0)), hash(cell + vec2<f32>(1.0, 1.0)), w.x), w.y);
}
