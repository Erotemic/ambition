#define_import_path ambition_content::void_quads

// The void's quad, shared by Fia's aura (`fia_envelope.wgsl`) and her trails
// (`body_trail.wgsl`): a black quad with a glowing white edge that loses
// rank. It is the unit square under M = R(theta) diag(s1, s2) R(phi). It
// grows out of a point and keeps full rank; then s2 falls to 0 and it is a
// glowing line, held a moment (rank 1); then s1 falls and it is a white
// point that flashes (rank 0); and it is gone, into the null space. Line
// widths are in screen pixels, so its edges hold at any zoom.

const TAU: f32 = 6.28318530718;
const FIGHTER_RED: vec3<f32> = vec3<f32>(0.68, 0.10, 0.075);
const FIGHTER_HIGHLIGHT: vec3<f32> = vec3<f32>(1.0, 0.49, 0.34);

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

// What one quad lays on the pixel at `p`: x = black (inside it, and a dark
// hairline outside its edge, so it reads on a light wall), y = white (its
// edge, its glow, its point). `center` and `size` (its half size) are in the
// units of `p`; `px` is one screen pixel in those units; `u` is how far
// through its life it is (0 to 1); `age` is its age in seconds (it turns);
// `key` is its own seed.
fn rank_quad(p: vec2<f32>, center: vec2<f32>, size: f32, key: vec2<f32>, u: f32, age: f32, px: f32) -> vec2<f32> {
    // Too far to touch this pixel: its glow is a few pixels at most.
    if length(p - center) > size * 1.5 + 8.0 * px {
        return vec2<f32>(0.0);
    }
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
    // The edge is two pixels wide, thinner on a small quad, so a small one is
    // still a black quad and not a white ring.
    let line = clamp(size / px * 0.12, 0.5, 1.1) * px;
    let edge = 1.0 - cut(abs(d), line, px);
    // A tight glow, a pixel or two: the comic's edges are hard.
    let glow = exp(-max(d - line, 0.0) / (1.4 * px)) * (0.25 + 0.45 * collapse) * cut(d, 0.0, px);
    // The point: a hard white dot that swells a little, then goes.
    let point = (1.0 - cut(length(p - center), (1.5 + 1.5 * flash) * px, px)) * flash;
    let inside = 1.0 - cut(d, 0.0, px);
    let hairline = cut(d, line, px) * (1.0 - cut(d, line + 1.2 * px, px)) * (1.0 - collapse);
    return vec2<f32>(max(inside, hairline * 0.8), max(edge, max(glow, point))) * gone;
}

// Black and white laid by the quads, as a colour and alpha: white over black.
fn ink(black: f32, white: f32) -> vec4<f32> {
    let w = clamp(white, 0.0, 1.0);
    let b = clamp(black, 0.0, 1.0) * (1.0 - w);
    let cover = w + b;
    return vec4<f32>(vec3<f32>(mix(0.03, 1.0, w / max(cover, 1e-4))), cover);
}
