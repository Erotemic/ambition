// A body's trail: particles a body leaves in the world as its hands move,
// drawn in one world-space quad about them. The particles stay where they
// were left; the quad is sized to them each frame (`body_trail.rs`). Each
// look is one arm of `shade`: the void's quads (`void_quads.wgsl`) are the
// first; a look for Fia's base form will be another.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_content::void_quads::{rank_quad, ink}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

const MAX_PARTICLES: i32 = 48;

struct Trail {
    // x = live particles, y = the look (0 = void), z = a particle's half
    // size at its largest (world px), w = unused.
    control: vec4<f32>,
    // x, y = the size of this quad (world px).
    area: vec4<f32>,
    // For each particle: x, y = where it is on this quad (world px from its
    // top left, y down); z = how far through its life (0 to 1); w = its
    // seed.
    particles: array<vec4<f32>, 48>,
    // For each particle: x = its age in seconds.
    ages: array<vec4<f32>, 48>,
}

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> trail: Trail;

const LOOK_VOID: i32 = 0;

fn void_look(p: vec2<f32>, px: f32) -> vec4<f32> {
    var laid = vec2<f32>(0.0);
    let count = min(i32(trail.control.x), MAX_PARTICLES);
    for (var k = 0; k < count; k++) {
        let particle = trail.particles[k];
        let seed = particle.w;
        let size = trail.control.z * mix(0.55, 1.0, fract(seed * 7.13));
        let key = vec2<f32>(seed * 101.0, 3.0);
        laid = max(laid, rank_quad(p, particle.xy, size, key, particle.z, trail.ages[k].x, px));
    }
    return ink(laid.x, laid.y);
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let p = mesh.uv * trail.area.xy;
    // One screen pixel, in world px. Taken before any branch.
    let px = max(length(fwidth(p)) * 0.7071, 1e-4);
    var colour = vec4<f32>(0.0);
    if i32(trail.control.y) == LOOK_VOID {
        colour = void_look(p, px);
    }
    if colour.a < 0.004 {
        discard;
    }
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(colour.rgb), colour.a);
#else
    return colour;
#endif
}
