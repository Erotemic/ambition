// Draw a small red field during a base-form strike. Draw rising cuts and
// fragments on Void forms. The Touched field is around the hands.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::frame_in_sprite
#import ambition_content::void_quads::{hash, cut, rotation, rank_quad, ink, TAU, FIGHTER_RED, FIGHTER_HIGHLIGHT}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

// The body's cell in its image.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> uv_rect: vec4<f32>;
// x = seconds, y = flip bits, z = strength (0 to 1), w = the body's opacity.
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> control: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame_rect: vec4<f32>;
// x, y = the frame in image pixels; z = how far this quad reaches past the
// body's quad on each side (a part of it); w = one band, the unit of the
// aura, in image pixels.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> geometry: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var body_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var body_sampler: sampler;
// Her hands on this quad (mesh uv, y down): xy near, zw far; below 0 for a
// hand that is not drawn.
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> hands: vec4<f32>;
// x = 1: the quads stream off her body (void forms); 0: off her hands.
// y = 1: this is the overlay in front of her; 0: the one behind.
// z = 1: red field. w = power.
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> style: vec4<f32>;

// Quads alive at once, at most (a slot whose birth misses her is empty).
const SLOTS: i32 = 20;
// The part of the quads drawn in front of her.
const FRONT: f32 = 0.16;

fn alpha_at(uv: vec2<f32>) -> f32 {
    let flips = frame_in_sprite::flip_axes(control.y);
    let bounded = frame_in_sprite::on_quad(uv, frame_rect, flips);
    let q = frame_in_sprite::mirror_uv(frame_in_sprite::quad_uv(bounded, frame_rect, flips), flips);
    let texel = textureSampleLevel(body_texture, body_sampler, mix(uv_rect.xy, uv_rect.zw, q), 0.0);
    let lo = step(vec2<f32>(0.0), uv);
    let hi = step(uv, vec2<f32>(1.0));
    return texel.a * lo.x * lo.y * hi.x * hi.y;
}

// A hand on this quad (mesh uv) as a frame uv; far away when not drawn.
fn hand_uv(mesh_uv: vec2<f32>) -> vec2<f32> {
    if mesh_uv.x < 0.0 {
        return vec2<f32>(-100.0);
    }
    let quad = (mesh_uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    return frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
}

// The quads at `p` (bands, y down): x = black, y = white. `px` is one screen
// pixel in bands.
fn quads(p: vec2<f32>, uv_per_band: vec2<f32>, t: f32, px: f32) -> vec2<f32> {
    var laid = vec2<f32>(0.0);
    let whole = style.x > 0.5;
    let front = style.y > 0.5;
    let near_hand = hand_uv(hands.xy);
    let far_hand = hand_uv(hands.zw);
    let slots = min(SLOTS, i32(6.0 + style.w * 9.0));
    for (var k = 0; k < slots; k++) {
        let slot = f32(k);
        let length_of_life = mix(0.75, 1.45, hash(vec2<f32>(slot, 1.3)));
        let life = t / length_of_life + hash(vec2<f32>(slot, 2.1));
        let u = fract(life);
        let key = vec2<f32>(slot, floor(life));
        if (hash(key + 0.7) < FRONT) != front {
            continue;
        }
        // Where it is born, and the way it flies from there (uv, y down).
        var birth: vec2<f32>;
        var out: vec2<f32>;
        if whole {
            birth = vec2<f32>(0.5, 0.52) + (vec2<f32>(hash(key + 1.1), hash(key + 2.3)) - 0.5) * vec2<f32>(0.6, 0.8);
            if alpha_at(birth) < 0.5 {
                continue;
            }
            // In front of her, none is born over her head or shoulders.
            if front && birth.y < 0.42 {
                continue;
            }
            out = (birth - vec2<f32>(0.5, 0.52)) * vec2<f32>(1.0, 0.45);
        } else {
            let hand = select(far_hand, near_hand, hash(key + 3.7) < 0.5);
            if hand.x < -50.0 {
                continue;
            }
            // Fewer at her hands: they sit close, and a crowd is a scribble.
            if hash(key + 4.9) > 0.45 {
                continue;
            }
            let spread = vec2<f32>(hash(key + 1.1), hash(key + 2.3)) - 0.5;
            birth = hand + spread * 0.9 * uv_per_band;
            out = spread;
        }
        let up = vec2<f32>(0.0, -1.0);
        let dir = normalize(normalize(out + vec2<f32>(1e-4, 0.0)) * 0.85 + up);
        let speed = select(1.8, mix(1.8, 3.0, hash(key + 4.1)), whole);
        let age = u * length_of_life;
        let side = vec2<f32>(-dir.y, dir.x);
        let center = birth / uv_per_band + dir * speed * age + side * 0.6 * sin(age * 2.3 + slot);
        // Small, as the comic's shards are; smaller at her hands, and smaller
        // still in front of her, so they never hide her.
        let size = mix(0.40, 0.85, hash(key + 5.3)) * select(0.8, 1.0, whole) * select(1.0, 0.6, front) * (1.0 - 0.3 * u);
        laid = max(laid, rank_quad(p, center, size, key, u, age, px));
    }
    return laid;
}

// Pointed shapes rise behind the body. The width decreases toward the tip.
fn rise(uv: vec2<f32>, pixel: vec2<f32>, t: f32, red: bool) -> vec2<f32> {
    var result = vec2<f32>(0.0);
    let count = select(5, 3, red);
    for (var k = 0; k < count; k++) {
        let i = f32(k);
        let phase = t * (0.65 + 0.11 * i) + i * 0.61;
        let age = fract(phase);
        let seed = hash(vec2<f32>(i, floor(phase)));
        let side = select(-1.0, 1.0, k % 2 == 0);
        let x = 0.5 + side * (0.21 + 0.14 * seed);
        let length = mix(0.12, 0.32, seed) * mix(0.55, 1.25, min(style.w, 1.6) / 1.6);
        let height = length * select(1.0, 0.55, red);
        let base = mix(0.93, select(0.19, 0.59, red), age);
        let up = (base - uv.y) / height;
        let taper = max(0.0, 1.0 - up);
        let half_width = (0.017 + seed * 0.018) * taper;
        let dx = abs(uv.x - x - side * (0.03 * up - 0.035 * age));
        let width_px = max(pixel.x, 1e-4);
        let mask = smoothstep(0.0, 0.15, up) * (1.0 - smoothstep(0.82, 1.0, up));
        let life = smoothstep(0.0, 0.18, age) * (1.0 - smoothstep(0.66, 1.0, age));
        let core = 1.0 - cut(dx, half_width, width_px);
        let edge = 1.0 - cut(abs(dx - half_width), 0.65 * width_px, width_px);
        result = max(result, vec2<f32>(core, edge) * mask * life);
    }
    return result;
}

// Two tilted rings about a fist at `hand` (bands), turning, each broken into
// two arcs. The half of each ring nearer the viewer is drawn by the front
// overlay, the far half by the one behind her.
fn rings(p: vec2<f32>, hand: vec2<f32>, t: f32, px: f32) -> f32 {
    var light = 0.0;
    for (var k = 0; k < 2; k++) {
        let tilt = 0.5 + f32(k) * 1.9 + t * (0.5 + 0.3 * f32(k));
        let d = rotation(-tilt) * (p - hand);
        let squash = vec2<f32>(1.0, 2.8 - 0.9 * f32(k));
        let radius = 1.7 + 0.5 * f32(k);
        let r = length(d * squash);
        let angle = atan2(d.y * squash.y, d.x);
        let arcs = step(0.3, fract(angle / TAU * 2.0 - t * (1.4 + 0.6 * f32(k))));
        // The near half of a tilted ring is the one below its axis.
        let near_half = step(0.0, d.y);
        let mine = select(1.0 - near_half, near_half, style.y > 0.5);
        let off = abs(r - radius) / max(squash.x, 1.0);
        let line = 1.0 - cut(off, 1.2 * px, px);
        let glow = exp(-off / (1.4 * px)) * 0.4;
        light = max(light, max(line, glow) * arcs * mine);
    }
    return light;
}

fn shade(mesh: MeshFragment) -> vec4<f32> {
    // This quad is larger than the body's: back to the body's quad, then to
    // the frame.
    let quad = (mesh.uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    let uv = frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
    let pixels = max(geometry.xy, vec2<f32>(1.0));
    let band = max(geometry.w, 1.0);
    let uv_per_band = band / pixels;
    let p = uv / uv_per_band;
    // One screen pixel, in bands. Taken before any branch.
    let px = max(length(fwidth(p)) * 0.7071, 1e-4);
    let strength = clamp(control.z, 0.0, 1.0);
    if strength <= 0.0 {
        discard;
    }
    let t = control.x;
    let body = style.x > 0.5;
    let front = style.y > 0.5;
    let red = style.z > 0.5;
    let pixel = max(fwidth(uv), vec2<f32>(1e-4));
    let border = min(min(mesh.uv.x, 1.0 - mesh.uv.x), min(mesh.uv.y, 1.0 - mesh.uv.y));
    let room = smoothstep(0.0, 0.05, border);
    if red {
        if front {
            discard;
        }
        let cuts = rise(uv, pixel, t, true);
        let colour = mix(FIGHTER_RED, FIGHTER_HIGHLIGHT, cuts.y * 0.8);
        return vec4<f32>(colour, max(cuts.x, cuts.y) * room * strength * control.w * 0.74);
    }
    let q = quads(p, uv_per_band, t, px);
    let cuts = select(vec2<f32>(0.0), rise(uv, pixel, t, false) * min(0.9, style.w), body && !front);
    var white = max(q.y, cuts.y);
    if !body {
        let near_hand = hand_uv(hands.xy) / uv_per_band;
        let far_hand = hand_uv(hands.zw) / uv_per_band;
        white = max(white, max(rings(p, near_hand, t, px), rings(p, far_hand, t + 1.7, px)));
    }
    let laid = ink(max(q.x, cuts.x) * room, white * room);
    let alpha = laid.a * strength * control.w;
    if alpha < 0.004 {
        discard;
    }
    return vec4<f32>(laid.rgb, alpha);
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
