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

const STEPS: i32 = 18;
const SHEET_CELLS: vec2<f32> = vec2<f32>(12.0, 3.0);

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
    if (on_body < 0.5) {
        let steps = i32(clamp(sampling.x, 1.0, f32(STEPS)));
        var previous_alpha = on_body;
        for (var i = 1; i <= steps; i = i + 1) {
            let k = f32(i) / f32(steps);
            let under = s + wind * reach * k * sprite_units;
            let alpha = body(under);
            if (alpha > 0.5) {
                let cross = clamp((0.5 - previous_alpha) / max(alpha - previous_alpha, 0.001), 0.0, 1.0);
                near = (f32(i - 1) + cross) / f32(steps);
                break;
            }
            previous_alpha = alpha;
        }
    }
    if (near > 1.0 && on_body <= 0.0) {
        discard;
    }

    // Follow the same slant as the alpha search. The base stays on the body.
    let across = sq.x - edge.w * min(near, 1.0) * reach;
    let width = max(reach * 0.74, 0.10);
    let spire = tongue(across / width + 0.21, near, t, 0.0);
    let lick = tongue(across / (width * 0.82) + 0.56, near * 1.39, t * 0.88, 1.0);
    let art = max(spire, lick);
    let outer = max(art.r, max(art.g, art.b));
    let hot = max(art.g, art.b);
    let flame_coverage = outer * (1.0 - on_body);
    let flame = (edge.rgb * (outer - hot) + middle.rgb * (hot - art.b) + core.rgb * art.b)
        * (1.0 - on_body);
    let rim = on_body * (1.0 - body(s - wind * 0.028 * sprite_units)) * middle.w * 0.26;
    let glow = on_body * core.w * 0.095;
    let slot = across / (width * 1.6);
    let age = fract(t * 1.45 + floor(slot) * 0.618);
    let ember_at = vec2<f32>(0.44 + sin(age * 5.8) * 0.1, 0.54 + age * 0.43);
    let ember_dist = abs(vec2<f32>(fract(slot), near) - ember_at);
    let ember = (1.0 - smoothstep(0.06, 0.13, ember_dist.x * 0.95 + ember_dist.y * 1.8))
        * (1.0 - age) * (1.0 - on_body) * clamp(sampling.w, 0.0, 1.0);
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
