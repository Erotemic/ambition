// Draw red bands that turn about her body during a base-form strike. The Void's quads rise
// through the sprite field and lose rank. At Touched they leave her hands.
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

// Two bands of light that turn about her body, each a bright head with a long
// tail, on tilted rings. The near half of a ring is drawn by the front overlay,
// the far half by the one behind her. `p` is in bands. x = band, y = hot middle.
fn orbits(p: vec2<f32>, middle: vec2<f32>, t: f32, px: f32) -> vec2<f32> {
    var laid = vec2<f32>(0.0);
    for (var k = 0; k < 2; k++) {
        let i = f32(k);
        let way = select(-1.0, 1.0, k == 0);
        let tilt = way * (0.24 + 0.10 * sin(t * 1.7 + i * 2.0));
        let d = rotation(-tilt) * (p - middle - vec2<f32>(0.0, 2.6 * i - 1.0));
        let squash = 3.4;
        let radius = 5.6 - 0.9 * i;
        let round = length(d * vec2<f32>(1.0, squash));
        let angle = atan2(d.y * squash, d.x);
        // 0 at the head, 1 at the end of the tail.
        let back = fract(way * (t * 1.35 - angle / TAU) + 0.37 * i);
        let tail = pow(max(0.0, 1.0 - back / 0.62), 1.4) * smoothstep(0.0, 0.03, back);
        let near_half = step(0.0, d.y);
        let mine = select(1.0 - near_half, near_half, style.y > 0.5);
        // The ring is squashed, so its line is thinner at the front and back.
        let slope = mix(squash, 1.0, abs(d.x) / max(radius, 0.01));
        let off = abs(round - radius) / clamp(slope, 1.0, squash);
        let half_width = 0.34 * tail + 0.02;
        let band = (1.0 - cut(off, half_width, px)) * step(0.01, tail);
        let core = (1.0 - cut(off, half_width * 0.38, px)) * smoothstep(0.15, 0.6, tail);
        let glow = exp(-off * 2.6) * 0.30 * tail;
        laid = max(laid, vec2<f32>(max(band * (0.45 + 0.55 * tail), glow), core) * mine);
    }
    return laid;
}

// One thin tilted ring about a fist at `hand` (bands), in two short arcs. It is
// wide of the hand and faint, so the hand itself is what a player sees. The
// half nearer the viewer is drawn by the front overlay, the far half by the one
// behind her.
fn ring(p: vec2<f32>, hand: vec2<f32>, t: f32, px: f32) -> f32 {
    let d = rotation(-(0.5 + t * 0.5)) * (p - hand);
    let squash = 2.4;
    let r = length(d * vec2<f32>(1.0, squash));
    let angle = atan2(d.y * squash, d.x);
    let arc = fract(angle / TAU * 2.0 - t * 1.2);
    let near_half = step(0.0, d.y);
    let mine = select(1.0 - near_half, near_half, style.y > 0.5);
    let off = abs(r - 2.7);
    if style.z > 0.5 {
        let line = 1.0 - cut(off, 1.45 * px, px);
        return line * smoothstep(0.18, 0.85, arc) * mine;
    }
    let line = 1.0 - cut(off, 0.9 * px, px);
    return line * smoothstep(0.45, 0.95, arc) * mine * 0.6;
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
    let border = min(min(mesh.uv.x, 1.0 - mesh.uv.x), min(mesh.uv.y, 1.0 - mesh.uv.y));
    let room = smoothstep(0.0, 0.05, border);
    var rings = 0.0;
    if !body {
        let near_hand = hand_uv(hands.xy) / uv_per_band;
        let far_hand = hand_uv(hands.zw) / uv_per_band;
        rings = max(ring(p, near_hand, t, px), ring(p, far_hand, t + 1.7, px));
    }
    if red {
        var light = vec2<f32>(rings, rings * 0.7);
        if body {
            light = orbits(p, vec2<f32>(0.5, 0.56) / uv_per_band, t, px);
        }
        let colour = mix(FIGHTER_RED * 1.25, FIGHTER_HIGHLIGHT * 1.1, light.y);
        let shown = max(light.x, light.y) * room * strength * control.w * 0.9;
        if shown < 0.004 {
            discard;
        }
        return vec4<f32>(colour, shown);
    }
    let q = quads(p, uv_per_band, t, px);
    let white = max(q.y, rings);
    let laid = ink(q.x * room, white * room);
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
