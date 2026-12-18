// Fia's second aura, over the field authored in her sheets. Black quads with
// glowing white edges stream off her, outward and up. Each is the unit square
// under M = R(theta) diag(s1, s2) R(phi): as it flies its rank falls. s2 goes
// to 0 and it flattens to a glowing line (rank 1), held a moment; then s1
// goes to 0 and it shrinks to a point (rank 0), which flashes; and it is
// gone, into the null space, until it is born again. On the void forms they
// are born on her body; on the touched look at her hands, where broken white
// rings also turn about each fist (the Art Dimension pages). Two overlays
// draw it: one behind her and a sparse one in front. Line widths are in
// screen pixels, so the edges hold at any zoom. See `fia_aura.rs`.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::frame_in_sprite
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
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> style: vec4<f32>;

const TAU: f32 = 6.28318530718;
// Quads alive at once, at most (a slot whose birth misses her is empty).
const SLOTS: i32 = 30;
// The part of the quads drawn in front of her.
const FRONT: f32 = 0.25;

fn alpha_at(uv: vec2<f32>) -> f32 {
    let flips = frame_in_sprite::flip_axes(control.y);
    let bounded = frame_in_sprite::on_quad(uv, frame_rect, flips);
    let q = frame_in_sprite::mirror_uv(frame_in_sprite::quad_uv(bounded, frame_rect, flips), flips);
    let texel = textureSampleLevel(body_texture, body_sampler, mix(uv_rect.xy, uv_rect.zw, q), 0.0);
    let lo = step(vec2<f32>(0.0), uv);
    let hi = step(uv, vec2<f32>(1.0));
    return texel.a * lo.x * lo.y * hi.x * hi.y;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// A hard edge `aa` wide: `x` crosses `edge`.
fn cut(x: f32, edge: f32, aa: f32) -> f32 {
    return clamp((x - edge) / max(aa, 1e-5) + 0.5, 0.0, 1.0);
}

fn rotation(angle: f32) -> mat2x2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return mat2x2<f32>(c, s, -s, c);
}

// One edge of a polygon's signed distance (after Inigo Quilez's sdPolygon):
// the nearest squared distance so far, and the inside sign. A degenerate
// polygon (a segment, a point) is still measured right.
fn polygon_edge(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, d: ptr<function, f32>, s: ptr<function, f32>) {
    let e = b - a;
    let w = p - a;
    let k = w - e * clamp(dot(w, e) / max(dot(e, e), 1e-8), 0.0, 1.0);
    *d = min(*d, dot(k, k));
    // Each test on its own: `x < y, z > w` reads as a template.
    let above = p.y >= a.y;
    let below = (p.y < b.y);
    let left = (e.x * w.y > e.y * w.x);
    let c = vec3<bool>(above, below, left);
    if all(c) || !any(c) {
        *s = -*s;
    }
}

// Signed distance to the image of the unit square under `m`, about `c`.
fn quad_distance(p: vec2<f32>, c: vec2<f32>, m: mat2x2<f32>) -> f32 {
    let v0 = c + m * vec2<f32>(-1.0, -1.0);
    let v1 = c + m * vec2<f32>(1.0, -1.0);
    let v2 = c + m * vec2<f32>(1.0, 1.0);
    let v3 = c + m * vec2<f32>(-1.0, 1.0);
    var d = dot(p - v0, p - v0);
    var s = 1.0;
    polygon_edge(p, v0, v3, &d, &s);
    polygon_edge(p, v1, v0, &d, &s);
    polygon_edge(p, v2, v1, &d, &s);
    polygon_edge(p, v3, v2, &d, &s);
    return s * sqrt(d);
}

// A hand on this quad (mesh uv) as a frame uv; far away when not drawn.
fn hand_uv(mesh_uv: vec2<f32>) -> vec2<f32> {
    if mesh_uv.x < 0.0 {
        return vec2<f32>(-100.0);
    }
    let quad = (mesh_uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    return frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
}

// What the quads lay on a pixel: x = black (inside a quad, and a dark
// hairline outside its edge so it reads on a light wall), y = white (its
// edge and glow). `p` is in bands, y down; `px` is one screen pixel in bands.
fn quads(p: vec2<f32>, uv_per_band: vec2<f32>, t: f32, px: f32) -> vec2<f32> {
    var ink = vec2<f32>(0.0);
    let whole = style.x > 0.5;
    let front = style.y > 0.5;
    let near_hand = hand_uv(hands.xy);
    let far_hand = hand_uv(hands.zw);
    for (var k = 0; k < SLOTS; k++) {
        let slot = f32(k);
        let length_of_life = mix(1.5, 2.3, hash(vec2<f32>(slot, 1.3)));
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
        // The hands' are smaller; those in front of her are smaller still, so
        // they never hide her.
        let size = mix(0.9, 1.7, hash(key + 5.3)) * select(0.75, 1.0, whole) * select(1.0, 0.55, front) * (1.0 - 0.3 * u);
        // Too far to touch this pixel: its glow is a few pixels at most.
        if length(p - center) > size * 1.5 + 10.0 * px {
            continue;
        }
        // Its singular values: it grows out of a point and keeps full rank;
        // then s2 falls (a line, held); then s1 falls (a point, a flash).
        let grow = smoothstep(0.0, 0.1, u);
        let s2 = size * mix(0.5, 1.0, hash(key + 6.7)) * grow * (1.0 - smoothstep(0.44, 0.56, u));
        let s1 = size * grow * (1.0 - smoothstep(0.7, 0.8, u));
        let theta = hash(key + 7.9) * TAU + age * (hash(key + 8.3) - 0.5) * 2.4;
        let phi = hash(key + 9.1) * TAU;
        let m = rotation(theta) * mat2x2<f32>(s1, 0.0, 0.0, s2) * rotation(phi);
        let d = quad_distance(p, center, m);
        let gone = 1.0 - smoothstep(0.88, 0.95, u);
        // The edge burns brighter as the rank falls; the point flashes.
        let collapse = smoothstep(0.44, 0.8, u);
        let flash = smoothstep(0.76, 0.82, u) * (1.0 - smoothstep(0.84, 0.93, u));
        let edge = 1.0 - cut(abs(d), 1.1 * px, px);
        // A tight glow, a pixel or two: the comic's edges are hard.
        let glow = exp(-max(d - 1.1 * px, 0.0) / (1.4 * px)) * (0.25 + 0.45 * collapse) * cut(d, 0.0, px);
        // The point: a hard white dot that swells a little, then goes.
        let point = (1.0 - cut(length(p - center), (1.5 + 1.5 * flash) * px, px)) * flash;
        let inside = 1.0 - cut(d, 0.0, px);
        let hairline = cut(d, 1.1 * px, px) * (1.0 - cut(d, 2.3 * px, px)) * (1.0 - collapse);
        ink = max(ink, vec2<f32>(max(inside, hairline * 0.8), max(edge, max(glow, point))) * gone);
    }
    return ink;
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
    let q = quads(p, uv_per_band, t, px);
    var white = q.y;
    if style.x < 0.5 {
        let near_hand = hand_uv(hands.xy) / uv_per_band;
        let far_hand = hand_uv(hands.zw) / uv_per_band;
        white = max(white, max(rings(p, near_hand, t, px), rings(p, far_hand, t + 1.7, px)));
    }
    // Nothing reaches the border of this quad, so none is cut off.
    let border = min(min(mesh.uv.x, 1.0 - mesh.uv.x), min(mesh.uv.y, 1.0 - mesh.uv.y));
    let room = smoothstep(0.0, 0.05, border);
    let w = clamp(white, 0.0, 1.0) * room;
    let b = q.x * room * (1.0 - w);
    let cover = w + b;
    let alpha = cover * strength * control.w;
    if alpha < 0.004 {
        discard;
    }
    let tone = mix(0.03, 1.0, w / max(cover, 1e-4));
    return vec4<f32>(vec3<f32>(tone), alpha);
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
