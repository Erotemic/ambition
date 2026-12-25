// A body's trail: particles a body leaves in the world as its hands move,
// drawn in one world-space quad about them. The particles stay where they
// were left; the quad is sized to them each frame (`body_trail.rs`). Each
// Each particle keeps its look until it fades.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_content::void_quads::{rank_quad, ink, cut, FIGHTER_RED, FIGHTER_HIGHLIGHT}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

const MAX_PARTICLES: i32 = 24;

struct Trail {
    // x = number of particles.
    control: vec4<f32>,
    // x, y = the size of this quad (world px).
    area: vec4<f32>,
    // For each particle: x, y = where it is on this quad (world px from its
    // top left, y down); z = how far through its life (0 to 1); w = its
    // seed.
    particles: array<vec4<f32>, 24>,
    // x = age in seconds, y = half size in world px, z = look.
    ages: array<vec4<f32>, 24>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> trail: Trail;

fn shade(p: vec2<f32>, px: f32) -> vec4<f32> {
    var laid = vec2<f32>(0.0);
    var red = 0.0;
    let count = min(i32(trail.control.x), MAX_PARTICLES);
    for (var k = 0; k < count; k++) {
        let particle = trail.particles[k];
        let seed = particle.w;
        let facts = trail.ages[k];
        let size = facts.y * mix(0.70, 1.0, fract(seed * 7.13));
        if facts.z < 0.5 {
            let key = vec2<f32>(seed * 101.0, 3.0);
            laid = max(laid, rank_quad(p, particle.xy, size, key, particle.z, facts.x, px));
        } else {
            let d = length((p - particle.xy) * vec2<f32>(1.0, 1.6));
            let mark = 1.0 - cut(d, size * (1.0 - 0.45 * particle.z), px);
            red = max(red, mark * (1.0 - particle.z) * 0.8);
        }
    }
    let dark = ink(laid.x, laid.y);
    let alpha = red + dark.a * (1.0 - red);
    let warm = mix(FIGHTER_RED, FIGHTER_HIGHLIGHT, red * 0.55);
    return vec4<f32>((dark.rgb * dark.a * (1.0 - red) + warm * red) / max(alpha, 1e-4), alpha);
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let p = mesh.uv * trail.area.xy;
    // One screen pixel, in world px. Taken before any branch.
    let px = max(length(fwidth(p)) * 0.7071, 1e-4);
    let colour = shade(p, px);
    if colour.a < 0.004 {
        discard;
    }
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(colour.rgb), colour.a);
#else
    return colour;
#endif
}
