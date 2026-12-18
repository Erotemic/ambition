// Fia's second aura, over the field authored in her sheets. Black quads with
// glowing white edges rise off her. Each is the unit square under
// M = R(theta) diag(s1, s2) R(phi): as it rises its rank falls. s2 goes to 0
// and it flattens to a glowing line (rank 1), then s1 goes to 0 and it
// shrinks to a point (rank 0), and it is gone, into the null space, until
// it is born again. On the void forms they stream off her whole silhouette.
// On the touched look they are
// born at her hands, and broken white rings turn about each fist (the Art
// Dimension pages). Black, white and greys; no soft fill. See `fia_aura.rs`.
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
// body's quad on each side (a part of it); w = the band's width, in pixels.
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> geometry: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var body_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var body_sampler: sampler;
// Her hands on this quad (mesh uv, y down): xy near, zw far; below 0 for a
// hand that is not drawn.
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> hands: vec4<f32>;
// x = 1: the quads stream off her whole silhouette; 0: from her hands.
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var<uniform> style: vec4<f32>;

const TAU: f32 = 6.28318530718;
// The quads, in bands: the cell each lives in, how fast it rises (bands a
// second), how long one life is (seconds), and how many cells hold one.
const CELL: f32 = 3.0;
const RISE: f32 = 1.5;
const LIFE: f32 = 2.6;
const DENSITY: f32 = 0.75;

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
    return clamp((x - edge) / max(aa, 1e-4) + 0.5, 0.0, 1.0);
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

// Whether a quad born at `birth` (bands) has a place to be born: her edge on
// the void forms, one of her hands on the touched look.
fn born_at(birth: vec2<f32>, uv_per_band: vec2<f32>, near_hand: vec2<f32>, far_hand: vec2<f32>) -> bool {
    if style.x > 0.5 {
        // About her outline, not only inside it, so most are seen as they rise.
        let at = birth * uv_per_band;
        let reach = 1.6 * uv_per_band;
        let edge_of_her = max(
            max(alpha_at(at), max(alpha_at(at + vec2<f32>(reach.x, 0.0)), alpha_at(at - vec2<f32>(reach.x, 0.0)))),
            max(alpha_at(at + vec2<f32>(0.0, reach.y)), alpha_at(at - vec2<f32>(0.0, reach.y))),
        );
        return edge_of_her >= 0.3;
    }
    return min(length(birth - near_hand), length(birth - far_hand)) < 2.2;
}

// The quads at `p` (bands, y down): x = how black (inside a quad), y = how
// white (its glowing edge).
fn quads(p: vec2<f32>, uv_per_band: vec2<f32>, t: f32, aa: f32, near_hand: vec2<f32>, far_hand: vec2<f32>) -> vec2<f32> {
    var ink = vec2<f32>(0.0);
    // The hands shed smaller quads, closer together.
    let whole = style.x > 0.5;
    let cell_size = select(1.7, CELL, whole);
    // The cells rise with the quads, so each quad stays in its cell.
    let moving = p + vec2<f32>(0.0, t * RISE);
    let home = floor(moving / cell_size);
    for (var dy = -1; dy <= 1; dy++) {
        for (var dx = -1; dx <= 1; dx++) {
            let id = home + vec2<f32>(f32(dx), f32(dy));
            let seed = hash(id);
            let life = t / LIFE + hash(id + 5.3);
            let u = fract(life);
            // A new quad each life, in a cell that holds one.
            let born = floor(life);
            // Her hands are a small place to be born: more cells hold one.
            let density = select(0.9, DENSITY, whole);
            if hash(id + born * 0.731) > density {
                continue;
            }
            let jitter = vec2<f32>(hash(id + 1.7), hash(id + 2.9)) - 0.5;
            let center = (id + 0.5 + jitter * 0.5) * cell_size - vec2<f32>(0.0, t * RISE);
            // Born at her edge: where it was at the start of this life.
            let birth = center + vec2<f32>(0.0, u * LIFE * RISE);
            if !born_at(birth, uv_per_band, near_hand, far_hand) {
                continue;
            }
            // Its singular values: it grows out of a point, keeps full rank,
            // then loses s2 (a line), then s1 (a point), then is gone.
            let size = mix(0.6, 1.2, seed) * select(0.8, 1.0, whole);
            let grow = smoothstep(0.0, 0.1, u);
            let s2 = size * mix(0.55, 1.0, hash(id + 8.1)) * grow * (1.0 - smoothstep(0.5, 0.66, u));
            let s1 = size * grow * (1.0 - smoothstep(0.68, 0.84, u));
            let theta = (seed - 0.5) * 3.0 + t * (hash(id + 3.3) - 0.5) * 1.6;
            let phi = hash(id + 4.4) * TAU;
            let m = rotation(theta) * mat2x2<f32>(s1, 0.0, 0.0, s2) * rotation(phi);
            let d = quad_distance(p, center, m);
            // Gone into the null space.
            let fade = 1.0 - smoothstep(0.86, 0.95, u);
            // The edge burns brighter as the rank falls.
            let collapse = smoothstep(0.5, 0.84, u);
            let line = 1.0 - cut(abs(d), aa * 0.6, aa);
            // The glow is outside the quad only: inside it is black.
            let glow = exp(-max(d, 0.0) / (0.12 + 0.1 * collapse)) * (0.45 + 0.55 * collapse) * cut(d, 0.0, aa);
            let inside = 1.0 - cut(d, 0.0, aa);
            ink = max(ink, vec2<f32>(inside * fade, max(line, glow) * fade));
        }
    }
    return ink;
}

// A hand on this quad (mesh uv) in bands; far away when it is not drawn.
fn hand_in_bands(mesh_uv: vec2<f32>, uv_per_band: vec2<f32>) -> vec2<f32> {
    if mesh_uv.x < 0.0 {
        return vec2<f32>(-1e4);
    }
    let quad = (mesh_uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    let uv = frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
    return uv / uv_per_band;
}

// Two tilted rings about a fist at `hand` (bands), turning, each broken into
// arcs: a thin white line with a little glow.
fn rings(p: vec2<f32>, hand: vec2<f32>, t: f32, aa: f32) -> f32 {
    var light = 0.0;
    for (var k = 0; k < 2; k++) {
        let tilt = 0.6 + f32(k) * 1.9 + t * (0.4 + 0.3 * f32(k));
        let d = rotation(-tilt) * (p - hand);
        let squash = vec2<f32>(1.0, 2.6 - 0.8 * f32(k));
        let r = length(d * squash);
        let radius = 2.0 + 0.6 * f32(k);
        let angle = atan2(d.y * squash.y, d.x);
        let arcs = step(0.35, fract(angle / TAU * 3.0 - t * (1.3 + 0.5 * f32(k))));
        let line = 1.0 - cut(abs(r - radius), 0.09, aa);
        let glow = exp(-abs(r - radius) / 0.25) * 0.6;
        light = max(light, max(line, glow) * arcs);
    }
    return light;
}

fn shade(mesh: MeshFragment) -> vec4<f32> {
    let strength = clamp(control.z, 0.0, 1.0);
    if strength <= 0.0 {
        discard;
    }
    // This quad is larger than the body's: back to the body's quad, then to
    // the frame.
    let quad = (mesh.uv - 0.5) * (1.0 + 2.0 * geometry.z) + 0.5;
    let uv = frame_in_sprite::frame_uv(quad, frame_rect, frame_in_sprite::flip_axes(control.y));
    let t = control.x;
    let pixels = max(geometry.xy, vec2<f32>(1.0));
    let band = max(geometry.w, 1.0);
    let uv_per_band = band / pixels;
    // A hard edge about an image pixel and a half wide, in bands.
    let aa = 1.5 / band;
    let p = uv / uv_per_band;
    // Her hands in bands; far off when not drawn.
    let near_hand = hand_in_bands(hands.xy, uv_per_band);
    let far_hand = hand_in_bands(hands.zw, uv_per_band);
    // The rising quads.
    let q = quads(p, uv_per_band, t, aa, near_hand, far_hand);
    // On the touched look, broken white rings turn about each fist.
    let ring = select(max(rings(p, near_hand, t, aa), rings(p, far_hand, t + 1.7, aa)), 0.0, style.x > 0.5);
    // The quads fade before this quad's border, so none is cut off.
    let border = min(min(mesh.uv.x, 1.0 - mesh.uv.x), min(mesh.uv.y, 1.0 - mesh.uv.y));
    let room = smoothstep(0.0, 0.06, border);
    let black = q.x * room;
    let white = max(q.y, ring) * room;
    var tone = 0.02;
    var cover = black * 0.95;
    tone = mix(tone, 1.0, white);
    cover = max(cover, white);
    let alpha = cover * strength * control.w;
    if alpha < 0.004 {
        discard;
    }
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
