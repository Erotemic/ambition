// Falloff of the room lights, round or a beam.
#define_import_path ambition_render::lamps

const MAX_LAMPS: u32 = 64u;
struct Lamps {
    // Per light: x, y, radius, intensity.
    at: array<vec4<f32>, 64>,
    // Per light: r, g, b.
    color: array<vec4<f32>, 64>,
    // Per light: the way of a beam, half its width at the lens (0: a round
    // light), and how much each half gets wider for each unit of way.
    beam: array<vec4<f32>, 64>,
    count: u32,
    // How many of the last of them a player carries.
    carried: u32,
};

// How much of the light goes to `p` (`Lamp::beam_part`).
fn beam_part(beam: vec4<f32>, at: vec2<f32>, p: vec2<f32>) -> f32 {
    if beam.z <= 0.0 {
        return 1.0;
    }
    let offset = p - at;
    let along = dot(offset, beam.xy);
    let across = abs(offset.x * beam.y - offset.y * beam.x);
    let half = beam.z + max(along, 0.0) * beam.w;
    return (1.0 - smoothstep(0.0, 1.0, across / half)) * smoothstep(-beam.z, beam.z, along);
}

// Inside `core` the lamp gives its full intensity.
fn radial_light(lamp: vec4<f32>, p: vec2<f32>, core: f32) -> f32 {
    let d = distance(p, lamp.xy) / max(lamp.z, 1.0);
    if d >= 1.0 {
        return 0.0;
    }
    let s = clamp((d - core) / (1.0 - core), 0.0, 1.0);
    return lamp.w * (1.0 - s * s * (3.0 - 2.0 * s));
}

// The light that lamp `n` gives at `p`.
fn light_of(lamp: vec4<f32>, beam: vec4<f32>, p: vec2<f32>, core: f32) -> f32 {
    let light = radial_light(lamp, p, core);
    if light <= 0.0 {
        return 0.0;
    }
    return light * beam_part(beam, lamp.xy, p);
}
