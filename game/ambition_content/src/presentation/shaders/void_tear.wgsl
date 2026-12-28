// A hole in the world, made of the void's quads: the same quads that Fia's
// aura has (`void_quads.wgsl`). See `void_tear.rs`.
#import ambition_sprite_fx::mesh_fragment::{MeshFragment, globals}
#import ambition_content::void_quads::{hash, cut, rotation, quad_distance, rank_quad, ink, TAU}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

// x, y = the box in world units. z = 1: a tear, with what goes to it and
// comes from it; 0: loose quads only. w = a seed.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> place: vec4<f32>;

// The quads that the tear is the union of.
const LINKS: i32 = 13;
// The small ones that peel off it or go to it, and the large slow ones.
const SMALL: i32 = 24;
const LARGE: i32 = 5;
const LOOSE: i32 = 9;

// The middle of the tear at `s`, 0 at its foot and 1 at its top.
fn spine(s: f32) -> vec2<f32> {
    let bend = 0.055 * sin(s * 5.1 + place.w) * s + 0.03 * sin(s * 13.0 + place.w * 2.3) * s;
    return vec2<f32>(0.5 + bend, 0.878 - 0.76 * s) * place.xy;
}

fn half_width(s: f32) -> f32 {
    return place.x * (0.030 + 0.092 * pow(max(sin(3.0 * min(s, 0.999) + 0.12), 0.0), 0.9)) * (1.0 - 0.55 * s);
}

// The signed distance to the tear. Each quad of it turns slowly, so its
// outline is never still.
fn tear(p: vec2<f32>, t: f32) -> f32 {
    var d = 1e6;
    for (var k = 0; k < LINKS; k++) {
        let i = f32(k);
        let s = (i + 0.5) / f32(LINKS);
        let key = vec2<f32>(i + place.w, 3.1);
        let w = half_width(s) * (1.0 + 0.10 * sin(t * mix(0.5, 1.1, hash(key)) + i * 1.9));
        let c = spine(s) + (vec2<f32>(hash(key + 1.3), hash(key + 2.7)) - 0.5) * w * 0.7;
        if length(p - c) > w * 2.4 + 60.0 {
            d = min(d, length(p - c) - w * 2.4);
            continue;
        }
        let turn = hash(key + 4.1) * TAU + t * (hash(key + 5.9) - 0.5) * 0.34;
        // Longer along the tear than across it.
        let m = rotation(0.22 * sin(i * 2.7)) * mat2x2<f32>(w * 0.62, 0.0, 0.0, w * 1.25) * rotation(turn);
        d = min(d, quad_distance(p, c, m));
    }
    return d;
}

// One free quad of a slot, about the tear or loose in the box.
fn free_quad(p: vec2<f32>, slot: f32, large: bool, t: f32, px: f32) -> vec2<f32> {
    let seed = slot + place.w * 7.0;
    let life_time = select(mix(2.2, 4.2, hash(vec2<f32>(seed, 1.3))), mix(7.0, 11.0, hash(vec2<f32>(seed, 1.3))), large);
    let life = t / life_time + hash(vec2<f32>(seed, 2.1));
    let u = fract(life);
    let age = u * life_time;
    let key = vec2<f32>(seed, floor(life));
    var center: vec2<f32>;
    var size = select(mix(4.0, 13.0, pow(hash(key + 5.3), 1.6)), mix(20.0, 34.0, hash(key + 5.3)), large);
    if place.z < 0.5 {
        let start = vec2<f32>(mix(0.08, 0.92, hash(key + 1.1)), mix(0.2, 0.95, hash(key + 2.3))) * place.xy;
        center = start + vec2<f32>((hash(key + 3.3) - 0.5) * 14.0, -9.0) * age;
        size = size * 0.8;
    } else {
        let s = mix(0.02, 0.98, hash(key + 1.1));
        let way = select(-1.0, 1.0, hash(key + 3.7) < 0.5);
        let edge = spine(s) + vec2<f32>(way * half_width(s) * 0.8, 0.0);
        let out = normalize(vec2<f32>(way, (hash(key + 2.3) - 0.62) * 1.5));
        let far = select(mix(70.0, 190.0, hash(key + 4.4)), mix(90.0, 210.0, hash(key + 4.4)), large);
        // Half of them come off it. The others are what it takes: they start
        // as a piece of the wall, and are nothing when they get there.
        let gone = select(1.0 - pow(1.0 - u, 1.6), 1.0 - pow(u, 1.8), hash(key + 6.6) < 0.5);
        center = edge + out * far * gone + vec2<f32>(0.0, 5.0 * sin(age * 1.3 + slot));
    }
    return rank_quad(p, center, size, key, u, age, px);
}

fn shade(mesh: MeshFragment) -> vec4<f32> {
    let p = mesh.uv * place.xy;
    // One screen pixel in world units. Taken before any branch.
    let px = max(length(fwidth(p)) * 0.7071, 1e-4);
    let t = globals.time;
    var black = 0.0;
    var white = 0.0;
    if place.z > 0.5 {
        let d = tear(p, t);
        let line = 1.5 * px;
        black = 1.0 - cut(d, 0.0, px);
        let edge = 1.0 - cut(abs(d), line, px);
        let glow = exp(-max(d - line, 0.0) / (3.0 * px)) * 0.42 * cut(d, 0.0, px);
        // Inside, its own outline again and again, going away.
        let deep = max(-d, 0.0);
        let step_in = 11.0;
        let at = fract(deep / step_in - t * 0.22);
        let nest = (1.0 - cut(abs(at - 0.5) * step_in, 0.5 * px, px)) * exp(-deep / 15.0) * 0.5 * step(0.5, deep);
        white = max(edge, max(glow, nest * black));
    }
    var free = vec2<f32>(0.0);
    let small = select(LOOSE, SMALL, place.z > 0.5);
    for (var k = 0; k < small; k++) {
        free = max(free, free_quad(p, f32(k), false, t, px));
    }
    if place.z > 0.5 {
        for (var k = 0; k < LARGE; k++) {
            free = max(free, free_quad(p, 40.0 + f32(k), true, t, px));
        }
    }
    // A free quad lies over the tear: black first, then its own edge.
    white = max(white * (1.0 - free.x), free.y);
    black = max(black, free.x);
    let border = min(min(p.x, place.x - p.x), min(p.y, place.y - p.y));
    let room = smoothstep(0.0, 18.0, border);
    var laid = ink(black * room, white * room);
    // On her, the black is lifted a little so that it reads against her
    // clothes. A hole this large is black.
    laid = vec4<f32>(max(laid.rgb - 0.03, vec3<f32>(0.0)) / 0.97, laid.a);
    if laid.a < 0.004 {
        discard;
    }
    return laid;
}

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let colour = shade(mesh);
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(colour.rgb), colour.a);
#else
    return colour;
#endif
}
