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
// The width of a tongue against its height, and how far the fire falls away
// from its middle to its ends.
@group(#{MATERIAL_BIND_GROUP}) @binding(12) var<uniform> shape: vec4<f32>;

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

fn shade(in: MeshFragment) -> vec4<f32> {
    let t = flow.w;
    let down = flow.xy;
    let right = vec2<f32>(down.y, -down.x) * sampling.z;
    let aspect = frame.x;
    let sprite_units = vec2<f32>(1.0 / aspect, 1.0);
    let s = bounds.xy + in.uv * bounds.zw;
    let pixel = (s - 0.5) / sprite_units;
    let sq = vec2<f32>(dot(pixel, right), dot(pixel, down)) + vec2<f32>(aspect, 1.0) * 0.5;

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
    let width = max(reach * shape.x, 0.10);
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
    if (shape.y > 0.0) {
        let half_span = 0.5 * (abs(right.x) * aspect + abs(right.y));
        let root = sq.x - aspect * 0.5 - edge.w * min(height, 1.0) * reach;
        let out = clamp(abs(root) / half_span, 0.0, 1.0);
        height = height / max(1.0 - shape.y * out * out, 0.05);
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
