// Attach the flame sprites to the alpha edge of the current body frame.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> uv_rect: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> bounds: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var<uniform> frame: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var<uniform> flow: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var<uniform> edge: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var<uniform> middle: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var<uniform> core: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(7) var body_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(8) var body_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(9) var<uniform> sampling: vec4<f32>;

@group(#{MATERIAL_BIND_GROUP}) @binding(10) var flame_sprites: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(11) var flame_sampler: sampler;
// [0]: the width of a tongue against its height, how far the fire falls away
// from its middle to its ends, how far across its bed it has caught, and 1 for
// a candle or 2 for an aura. [1], for a fire bed: the heat of its coals, its smoke, the height
// of its authored flames (0: not a bed), and its level.
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var<uniform> shape: array<vec4<f32>, 2>;

const STEPS: i32 = 18;
// `flame_tongues.png`: 16 frames across, 3 shapes down.
const SHEET_CELLS: vec2<f32> = vec2<f32>(16.0, 3.0);
// Halvings that place the body's edge between two search steps.
const REFINE: i32 = 4;
// The flame's footing is averaged over this share of a tongue to each side.
const HEIGHT_WINDOW: f32 = 0.3;
// A neighbour that meets no body counts as this far, so a flame lowers toward
// the end of its surface.
const MISS: f32 = 1.3;

fn flame_cell(point: vec2<f32>, cell: vec2<f32>) -> vec3<f32> {
    let texel = 0.5 / vec2<f32>(textureDimensions(flame_sprites));
    let cell_lo = cell / SHEET_CELLS + texel;
    let cell_hi = (cell + 1.0) / SHEET_CELLS - texel;
    return textureSampleLevel(flame_sprites, flame_sampler, mix(cell_lo, cell_hi, point), 0.0).rgb;
}

fn tongue(across: f32, height: f32, time: f32, seed: f32) -> vec3<f32> {
    let tile = floor(across);
    let row = ((tile + seed) % 3.0 + 3.0) % 3.0;
    let phase = fract(time * (1.35 + row * 0.21) + tile * 0.381 + seed * 0.23);
    let animation = phase * SHEET_CELLS.x;
    let reach = 0.77 + 0.23 * fract(tile * 0.618 + seed * 0.41);
    let uv = vec2<f32>(fract(across), clamp(0.98 - height / reach, 0.0, 1.0));
    let cell = floor(animation);
    let next = (cell + 1.0) % SHEET_CELLS.x;
    return mix(flame_cell(uv, vec2<f32>(cell, row)),
               flame_cell(uv, vec2<f32>(next, row)), fract(animation));
}

// Stay in the selected atlas cell when the sampler filters its edge.
fn body(point: vec2<f32>) -> f32 {
    if (any(point < vec2<f32>(0.0)) || any(point > vec2<f32>(1.0))) {
        return 0.0;
    }
    let sprite_uv = select(point, vec2<f32>(1.0) - point, frame.zw > vec2<f32>(0.5));
    let half_texel = min(0.5 / vec2<f32>(textureDimensions(body_texture)), (uv_rect.zw - uv_rect.xy) * 0.5);
    let uv = clamp(mix(uv_rect.xy, uv_rect.zw, sprite_uv), uv_rect.xy + half_texel, uv_rect.zw - half_texel);
    return min(1.0, textureSampleLevel(body_texture, body_sampler, uv, 0.0).a / sampling.y);
}

// One texel of the body's frame, in frame units.
fn body_texel() -> vec2<f32> {
    return 1.0 / max((uv_rect.zw - uv_rect.xy) * vec2<f32>(textureDimensions(body_texture)), vec2<f32>(1.0));
}

// The body's alpha softened over about a texel. A sprite's edge is nearly
// hard, so without this the edge falls on whole search steps and the flame's
// outline steps with it.
fn body_soft(point: vec2<f32>) -> f32 {
    let h = body_texel() * 0.5;
    return 0.25 * (body(point + vec2<f32>(h.x, h.y)) + body(point + vec2<f32>(-h.x, h.y))
        + body(point + vec2<f32>(h.x, -h.y)) + body(point + vec2<f32>(-h.x, -h.y)));
}

// How far along `span` the body begins from `point`, 0 to 1, or 2 if it
// does not within `span`: whole steps, then halvings to the edge.
fn edge_along(point: vec2<f32>, span: vec2<f32>, steps: i32) -> f32 {
    if (body(point) > 0.5) {
        return 0.0;
    }
    for (var i = 1; i <= steps; i = i + 1) {
        let k = f32(i) / f32(steps);
        if (body(point + span * k) > 0.5) {
            var lo = f32(i - 1) / f32(steps);
            var hi = k;
            for (var j = 0; j < REFINE; j = j + 1) {
                let mid = 0.5 * (lo + hi);
                if (body(point + span * mid) > 0.5) {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return 0.5 * (lo + hi);
        }
    }
    return 2.0;
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// The height of a bed's fire at `u` across it (-1 to 1), against its reach.
fn bed_envelope(u: f32) -> f32 {
    let caught = smoothstep(0.0, 0.35, shape[0].z * 1.4 - abs(u));
    return caught * (1.0 - shape[0].y * u * u) * step(abs(u), 1.0);
}

// One row of tongues on a bed. Each tongue takes its height from the place it
// stands, so none is cut where the bed ends or where the fire has not caught.
// `foot` is how far the fire reaches down among what burns, below 0.
fn bed_tongues(side: f32, elev: f32, foot: f32, width: f32, offset: f32, half_span: f32, seed: f32, t: f32) -> vec3<f32> {
    let across = side / width + offset;
    let tile = floor(across);
    let stand = (tile + 0.5 - offset) * width / half_span;
    let beat = 0.86 + 0.10 * sin(t * (2.3 + fract(tile * 0.37 + seed * 0.71)) + tile * 2.4)
        + 0.06 * sin(t * 6.1 + tile * 1.3 + seed);
    // The end tongues lean on the last of the bed and stay inside it.
    let room = 1.0 - smoothstep(0.80, 1.06, abs(stand) + 0.42 * width / half_span);
    let tall = bed_envelope(stand) * beat * room;
    if (tall < 0.05) {
        return vec3<f32>(0.0);
    }
    let height = elev / tall;
    if (elev < foot || height > 1.0) {
        return vec3<f32>(0.0);
    }
    return tongue(across, max(height, 0.0), t, seed);
}

// A teardrop of flame: `k` 1 is its outside, less is inside it.
fn teardrop(side: f32, h: f32, k: f32) -> f32 {
    let lift = (h - 0.04) / k;
    if (lift < 0.0 || lift > 1.0) {
        return 0.0;
    }
    let wide = 0.62 * k * shape[0].x * sqrt(lift + 0.03) * pow(1.0 - lift, 0.75);
    return smoothstep(0.0, 0.055, wide - abs(side));
}

// `top` over `under`: straight colour, and coverage in w.
fn over(under: vec4<f32>, top: vec4<f32>) -> vec4<f32> {
    let a = top.a + under.a * (1.0 - top.a);
    return vec4<f32>((top.rgb * top.a + under.rgb * under.a * (1.0 - top.a)) / max(a, 0.0001), a);
}

// A fire on a level bed: coals, flames, sparks, and smoke when it goes out.
// `pixel` is the place from the middle of the bed, in bed heights.
fn bed_fire(pixel: vec2<f32>, down: vec2<f32>, right: vec2<f32>, aspect: f32, t: f32) -> vec4<f32> {
    let full = shape[1].z;
    let level = shape[1].w;
    let heat = shape[1].x;
    let reach = flow.z;
    let elev = -dot(pixel, down) - 0.5 * (abs(down.y) + abs(down.x) * aspect);
    let half_span = 0.5 * (abs(right.x) * aspect + abs(right.y));
    let rise = elev / full;
    // The air of the fire: it leans with the wind, and wavers more as it rises.
    let waver = (sin(rise * 4.6 - t * 3.7) * 0.045 + sin(rise * 9.0 - t * 6.3 + 1.0) * 0.018) * full * max(rise, 0.0);
    let side = dot(pixel, right) - edge.w * elev + waver;
    let u = side / half_span;
    var out = vec4<f32>(0.0);

    if (shape[0].w > 0.5) {
        if (reach > 0.0005) {
            let h = elev / reach;
            let x = side / reach;
            let outer = teardrop(x, h, 1.0);
            let hot = teardrop(x, h, 0.76);
            let heart = teardrop(x, h, 0.46);
            var rgb = mix(edge.rgb, middle.rgb, 0.55);
            rgb = mix(rgb, middle.rgb, hot);
            rgb = mix(rgb, core.rgb, heart);
            out = vec4<f32>(rgb, outer * smoothstep(0.0, 0.10, h) * 0.95);
        }
        // The wick's ember, a moment after the flame.
        let wick = 1.0 - smoothstep(0.03, 0.075, length(vec2<f32>(side, elev - full * 0.03)) / full);
        out = over(out, vec4<f32>(middle.rgb, wick * heat * (1.0 - min(level * 3.0, 1.0))));
    } else {
        // Coals glow in the cracks of what burns, and pulse as they breathe.
        let grain = noise(vec2<f32>(side, elev * 1.6) / full * 13.0);
        let breath = 0.75 + 0.25 * sin(t * 1.9 + side / full * 9.0 + grain * 4.0);
        let bed = smoothstep(-1.15, -0.55, elev) * (1.0 - smoothstep(0.0, 0.12 * full, elev))
            * (1.0 - smoothstep(0.55, 1.05, abs(u)));
        let glow = smoothstep(0.42, 0.78, grain) * breath * bed * heat;
        out = vec4<f32>(mix(edge.rgb, middle.rgb, clamp(glow * 1.5, 0.0, 1.0)), clamp(glow * 0.9, 0.0, 1.0));

        if (reach > 0.0005) {
            let width = full * shape[0].x * mix(0.55, 1.0, clamp(level, 0.0, 1.0));
            let h = elev / reach;
            // A young flame sits on the logs; a grown one reaches down among them.
            let foot = -(0.06 + 0.50 * noise(vec2<f32>(side / full * 9.0, 4.0))) * smoothstep(0.1, 0.7, reach / full) / reach;
            // A tall dark row behind, the fire, and quick licks before it.
            let back = bed_tongues(side, h * 0.80, foot, width * 1.22, 0.37, half_span, 2.0, t * 0.74);
            let main = max(bed_tongues(side, h, foot, width, 0.5, half_span, 0.0, t),
                           bed_tongues(side, h * 1.24, foot, width * 0.83, 0.08, half_span, 1.0, t * 1.08));
            let lick = bed_tongues(side, h * 1.95, foot, width * 0.56, 0.29, half_span, 2.0, t * 1.37);
            // The body of the fire joins the feet of its tongues. Its top is
            // ragged and climbs, so it reads as flame and not as a mound.
            let x = side / full;
            let climb = noise(vec2<f32>(x * 8.5, rise * 2.2 - t * 2.7)) * 0.65
                + noise(vec2<f32>(x * 17.0 + 3.0, rise * 4.0 - t * 4.4)) * 0.35;
            let peaks = smoothstep(0.22, 0.80, climb);
            let mass = bed_envelope(u) * sqrt(max(1.0 - u * u, 0.0));
            let stands = smoothstep(0.05, 0.3, mass) * smoothstep(foot - 0.03, foot + 0.03, h);
            let fill = smoothstep(0.0, 0.07, mass * (0.13 + 0.40 * peaks) - h) * stands;
            let heart = smoothstep(0.0, 0.06, mass * (0.03 + 0.24 * peaks * peaks) - h) * stands;
            let behind = max(back.r, max(back.g, back.b));
            out = over(out, vec4<f32>(mix(edge.rgb, middle.rgb, back.g * 0.55), behind * 0.82));
            let art = max(main, lick);
            let hot = max(max(art.g, art.b), fill);
            let white = max(art.b, heart);
            let outer = max(art.r, hot);
            // A roaring fire is whiter; a low one keeps to its reds.
            let glare = clamp((level - 1.0) * 0.35, 0.0, 0.35);
            var rgb = mix(edge.rgb, mix(middle.rgb, core.rgb, glare), hot / max(outer, 0.001));
            rgb = mix(rgb, core.rgb, white * smoothstep(0.1, 0.6, level));
            out = over(out, vec4<f32>(rgb, outer));
        }
    }

    // Smoke, once the flames sink.
    if (shape[1].y > 0.01 && rise > 0.0) {
        let p = vec2<f32>(side / full, rise);
        let column = select(half_span / full * 0.55, 0.07, shape[0].w > 0.5);
        let drift = sin(p.y * 3.1 - t * 1.3) * 0.12 * p.y;
        let wide = column + 0.30 * p.y;
        let body = 1.0 - smoothstep(0.35, 1.0, abs(p.x + drift) / wide);
        let q = vec2<f32>((p.x + drift) * 3.4, p.y * 2.7 - t * 0.95);
        let curl = noise(q) * 0.62 + noise(q * 2.3 + 7.0) * 0.38;
        let puff = smoothstep(0.34, 0.56, curl * (0.55 + 0.45 * body)) * body;
        let fade = smoothstep(0.0, 0.18, p.y) * (1.0 - smoothstep(0.75, 1.6, p.y));
        let grey = mix(vec3<f32>(0.16, 0.15, 0.17), vec3<f32>(0.34, 0.33, 0.36), curl);
        out = over(out, vec4<f32>(grey, puff * fade * 0.62 * min(shape[1].y * 1.4, 1.0)));
    }

    // Sparks go up past the tips and burn out.
    let sparks = clamp(sampling.w, 0.0, 2.0) * min(level, 2.0);
    if (sparks > 0.01) {
        for (var i = 0; i < 9; i = i + 1) {
            let n = f32(i);
            let turn = t * (0.42 + 0.23 * fract(n * 0.618)) + n * 0.377;
            let age = fract(turn);
            let toss = hash(vec2<f32>(n + 1.0, floor(turn) + 3.0));
            if (toss > sparks * 0.62) {
                continue;
            }
            let root_x = (fract(toss * 17.3) - 0.5) * 1.5 * half_span * shape[0].z;
            let at = vec2<f32>(root_x + sin(age * 7.0 + n * 2.1) * 0.10 * full * age, (0.1 + age * 1.28) * reach);
            let size = full * 0.026 * (1.0 - 0.55 * age);
            let d = length((vec2<f32>(side - waver, elev) - at) * vec2<f32>(1.0, 0.72));
            let spark = (1.0 - smoothstep(size * 0.55, size, d)) * (1.0 - age * age);
            out = over(out, vec4<f32>(mix(core.rgb, middle.rgb, age), spark));
        }
    }
    return vec4<f32>(out.rgb, clamp(out.a, 0.0, 1.0) * frame.y);
}

// The reach that the aura's sizes below are given for.
const AURA_REACH: f32 = 0.55;
// Distance from the body is measured short upward and long downward, so one
// width makes tall points over the head and next to nothing under the feet.
const AURA_UP: f32 = 0.42;
const AURA_DOWN: f32 = 4.0;
// How far out the body is looked for, in that measure, and how many ways.
const AURA_FAR: f32 = 0.42;
const AURA_RAYS: i32 = 20;

fn aura_distance(s: vec2<f32>, down: vec2<f32>, right: vec2<f32>, units: vec2<f32>, far: f32) -> f32 {
    let steps = i32(clamp(sampling.x, 1.0, 12.0));
    var nearest = 9.0;
    for (var i = 0; i < AURA_RAYS; i = i + 1) {
        let turn = f32(i) / f32(AURA_RAYS) * 6.2831853;
        // A body below the pixel is what the points over it stand on.
        let along = cos(turn) * far;
        let way = right * sin(turn) * far + down * select(along / AURA_DOWN, along / AURA_UP, along > 0.0);
        let k = edge_along(s, way * units, steps);
        if (k <= 1.0) {
            nearest = min(nearest, k * far);
        }
    }
    return nearest;
}

// One layer of licks: 1 at the body, 0 at the edge, less outside it. The
// field of the licks climbs, and is sheared by the distance, so a lick bends
// upward as it leaves the body.
fn aura_layer(side: f32, height: f32, d: f32, t: f32, seed: f32, size: f32, quick: f32) -> f32 {
    let v = height - 2.1 * d;
    let x = side * (1.0 + 0.35 * clamp(height, 0.0, 1.4))
        + 0.030 * sin(v * 8.0 - t * 6.0 * quick + seed) * clamp(d * 9.0, 0.0, 1.0);
    let fine = 0.5 / max(shape[0].x, 0.2);
    let broad = noise(vec2<f32>(x * 9.0 * fine + 5.0 + seed, v * 4.6 - t * 3.4 * quick + seed));
    let small = noise(vec2<f32>(x * 21.0 * fine + 11.0 - seed, v * 9.5 - t * 5.8 * quick));
    let lick = smoothstep(0.22, 0.80, broad * 0.68 + small * 0.32);
    let middle_out = side / 0.17;
    let over_middle = exp(-middle_out * middle_out);
    let over_head = smoothstep(0.62, 1.25, height);
    let stand = 0.55 + 0.45 * smoothstep(-0.02, 0.30, height);
    let width = ((0.055 + 0.120 * lick) * stand * (1.0 - 0.45 * over_head)
        + over_head * over_middle * (0.085 + 0.135 * lick)) * size;
    return 1.0 - d / width;
}

// Power round the whole body: a dim layer behind, a bright one with a thin
// hard edge, light close to the skin, and streaks that race up it all.
fn aura(s: vec2<f32>, pixel: vec2<f32>, down: vec2<f32>, right: vec2<f32>, units: vec2<f32>, t: f32) -> vec4<f32> {
    let scale = max(flow.z, 0.001) / AURA_REACH;
    let side = dot(pixel, right);
    // From the feet: 0, and 1 at the top of the body.
    let height = 0.5 - dot(pixel, down);
    let streak = smoothstep(0.58, 0.88, noise(vec2<f32>(side * 26.0 + 3.0, height * 2.2 - t * 8.0)));
    if (body(s) > 0.5) {
        return vec4<f32>(core.rgb, clamp(core.w * (0.07 + 0.20 * streak), 0.0, 1.0) * frame.y);
    }
    let d = aura_distance(s, down, right, units, AURA_FAR * scale) / scale;
    if (d > AURA_FAR) {
        discard;
    }
    let front = aura_layer(side, height, d, t, 0.0, 1.0, 1.0);
    let back = aura_layer(side, height, d, t, 7.3, 1.28, 0.8);
    let cover = smoothstep(0.0, 0.07, front);
    let inside = smoothstep(0.10, 0.30, front);
    let close = smoothstep(0.38, 0.95, front);
    let race = streak * inside;
    let rgb = mix(mix(edge.rgb, middle.rgb, inside), core.rgb, clamp(close * 0.9 + race * 0.5, 0.0, 1.0));
    let alpha = clamp(cover * (mix(0.95, 0.66, inside) + 0.18 * close + 0.14 * race), 0.0, 1.0);
    // The halo is gone at the last of the reach, so the quad has no edge.
    let halo = exp(-d / 0.10) * 0.16 * (1.0 - smoothstep(0.24, AURA_FAR, d));
    let under = 1.0 - (1.0 - smoothstep(0.0, 0.16, back) * 0.42) * (1.0 - halo);
    let out = over(vec4<f32>(edge.rgb, under), vec4<f32>(rgb, alpha));
    return vec4<f32>(out.rgb, clamp(out.a, 0.0, 1.0) * frame.y);
}

fn shade(in: MeshFragment) -> vec4<f32> {
    let t = flow.w;
    let down = flow.xy;
    let right = vec2<f32>(down.y, -down.x) * sampling.z;
    let aspect = frame.x;
    let sprite_units = vec2<f32>(1.0 / aspect, 1.0);
    let s = bounds.xy + in.uv * bounds.zw;
    let pixel = (s - 0.5) / sprite_units;
    let sq = vec2<f32>(dot(pixel, right), dot(pixel, down)) + vec2<f32>(aspect, 1.0) * 0.5;

    if (shape[1].z > 0.0) {
        let fire = bed_fire(pixel, down, right, aspect, t);
        if (fire.a <= 0.002) {
            discard;
        }
        return fire;
    }

    if (shape[0].w > 1.5) {
        return aura(s, pixel, down, right, sprite_units, t);
    }

    let wind = down - right * edge.w;
    let reach = max(flow.z, 0.001);
    let on_body = body(s);
    var near = 2.0;
    // How squarely the surface the flame stands on faces the way it rises:
    // 1 on a top, 0 on a wall. A flame beside a leg stands on the hoof far
    // below it, and without this it drew a streak up the leg.
    var facing = 1.0;
    if (on_body < 0.5) {
        let steps = i32(clamp(sampling.x, 1.0, f32(STEPS)));
        for (var i = 1; i <= steps; i = i + 1) {
            let k = f32(i) / f32(steps);
            if (body(s + wind * reach * k * sprite_units) > 0.5) {
                // The edge lies between this step and the last: halve to it.
                var lo = f32(i - 1) / f32(steps);
                var hi = k;
                for (var j = 0; j < REFINE; j = j + 1) {
                    let mid = 0.5 * (lo + hi);
                    if (body_soft(s + wind * reach * mid * sprite_units) > 0.5) {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                near = 0.5 * (lo + hi);
                let foot = s + wind * reach * near * sprite_units;
                let d = body_texel() * 1.5;
                // The alpha rises into the body; its gradient, in the square
                // frame the wind is given in, points inward.
                let inward = vec2<f32>(body(foot + vec2<f32>(d.x, 0.0)) - body(foot - vec2<f32>(d.x, 0.0)),
                                       body(foot + vec2<f32>(0.0, d.y)) - body(foot - vec2<f32>(0.0, d.y)))
                    * sprite_units / d;
                if (length(inward) > 0.0001) {
                    facing = dot(normalize(inward), normalize(wind));
                }
                break;
            }
        }
    }
    // The flame stands on the silhouette averaged across part of a tongue.
    // One column alone jumped wherever the silhouette steps (an ear before
    // the head) and cut the tongue's picture with a straight edge, and a
    // narrow peak drew a sliver. The average changes smoothly, so a step
    // becomes a slope, a peak settles to its neighbours, and a flame lowers
    // toward its surface's end. A column with no surface of its own carries
    // none: beside a tail it borrowed a neighbour's and scattered flecks.
    let width = max(reach * shape[0].x, 0.10);
    let looks = min(i32(clamp(sampling.x, 1.0, f32(STEPS))), 8);
    let span = wind * reach * sprite_units;
    let beside = right * width * HEIGHT_WINDOW * sprite_units;
    var height = min(near, MISS);
    var footing = select(0.0, 1.0, near <= 1.0);
    for (var i = 0; i < 4; i = i + 1) {
        let offset = (f32(i) - 1.5) / 1.5;
        let there = edge_along(s + beside * offset, span, looks);
        height = height + min(there, MISS);
        footing = footing + select(0.0, 1.0, there <= 1.0);
    }
    height = height / 5.0;
    if (shape[0].y > 0.0) {
        let half_span = 0.5 * (abs(right.x) * aspect + abs(right.y));
        let root = sq.x - aspect * 0.5 - edge.w * min(height, 1.0) * reach;
        let out = clamp(abs(root) / half_span, 0.0, 1.0);
        height = height / max(1.0 - shape[0].y * out * out, 0.05);
    }
    if ((near > 1.0 || height > 1.0) && on_body <= 0.0) {
        discard;
    }
    // A surface narrower than the window (a tail's tip) showed only scraps of
    // tongue tips: fade the flame by how much of its window stands on body.
    let standing = smoothstep(0.08, 0.5, facing) * smoothstep(0.45, 0.85, footing / 5.0);
    // Under an overhang (the belly over a hoof, the tail over a leg) the body
    // shelters the flame: a tongue there rose into the body and was cut off
    // at the column where the foot ended.
    var sheltered = 0.0;
    if (height <= 1.0) {
        for (var i = 1; i <= looks; i = i + 1) {
            let k = f32(i) / f32(looks);
            if (body(s - wind * reach * k * sprite_units) > 0.5) {
                sheltered = 1.0 - smoothstep(0.75, 1.0, k);
                break;
            }
        }
    }
    let standing_free = standing * (1.0 - sheltered);

    // Follow the same slant as the alpha search. The base stays on the body.
    let across = sq.x - edge.w * min(height, 1.0) * reach;
    let spire = tongue(across / width + 0.21, height, t, 0.0);
    let lick = tongue(across / (width * 0.82) + 0.56, height * 1.39, t * 0.88, 1.0);
    let art = max(spire, lick);
    let outer = max(art.r, max(art.g, art.b));
    let hot = max(art.g, art.b);
    let flame_coverage = outer * (1.0 - on_body) * standing_free;
    let flame = (edge.rgb * (outer - hot) + middle.rgb * (hot - art.b) + core.rgb * art.b)
        * (1.0 - on_body) * standing_free;
    let rim = on_body * (1.0 - body(s - wind * 0.028 * sprite_units)) * middle.w * 0.26;
    let glow = on_body * core.w * 0.095;
    let slot = across / (width * 1.6);
    let age = fract(t * 1.45 + floor(slot) * 0.618);
    let ember_at = vec2<f32>(0.44 + sin(age * 5.8) * 0.1, 0.54 + age * 0.43);
    let ember_dist = abs(vec2<f32>(fract(slot), height) - ember_at);
    let ember = (1.0 - smoothstep(0.06, 0.13, ember_dist.x * 0.95 + ember_dist.y * 1.8))
        * (1.0 - age) * (1.0 - on_body) * standing_free * clamp(sampling.w, 0.0, 2.0);
    let coverage = flame_coverage + rim + glow + ember;
    let colour = (flame + middle.rgb * rim + core.rgb * (glow + ember)) / max(coverage, 0.001);
    let alpha = clamp(coverage, 0.0, 1.0) * frame.y * smoothstep(0.0, 0.095, reach);
    return vec4<f32>(colour, alpha);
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
