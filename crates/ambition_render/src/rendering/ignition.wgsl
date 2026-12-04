// Draw fire from the alpha of the current body frame.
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

const STEPS: i32 = 18;

fn hash(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    var f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), f.x),
        mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), f.x),
        f.y,
    );
}

fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.6 + noise(p * 2.1 + vec2<f32>(3.7, 1.3)) * 0.3 + noise(p * 4.3) * 0.1;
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

    // Look toward the body. The first sample on the body is the closest.
    let wind = down - right * edge.w;
    let reach = flow.z;
    let offset = noise(sq * 46.0 + vec2<f32>(t * 3.0, t * 5.0));
    let bend = (fbm(sq * vec2<f32>(5.0, 3.0) + vec2<f32>(t * 1.7, t * 3.1)) - 0.5) * 0.16;
    let on_body = body(s);
    var near = 2.0;
    var support = 0.0;
    if (on_body < 1.0) {
        let steps = i32(clamp(sampling.x, 1.0, f32(STEPS)));
        var previous_alpha = on_body;
        var previous_k = 0.0;
        for (var i = 1; i <= steps; i = i + 1) {
            let k = (f32(i) - offset) / f32(steps);
            let sway = sin(t * 6.0 + sq.y * 17.0 + k * 6.0) * 0.010;
            let under = s + (wind * reach + right * (sway + bend)) * k * sprite_units;
            let alpha = body(under);
            if (alpha > 0.5) {
                let crossing = clamp((0.5 - previous_alpha) / max(alpha - previous_alpha, 0.001), 0.0, 1.0);
                near = mix(previous_k, k, crossing);
                support = body(under + wind * reach * 0.12 * sprite_units);
                break;
            }
            previous_alpha = alpha;
            previous_k = k;
        }
    }
    if (near > 1.5 && on_body <= 0.0) {
        discard;
    }

    let strength = clamp(1.0 - near, 0.0, 1.0);
    let stream = fbm(sq * vec2<f32>(8.0, 5.0) + vec2<f32>(t * 2.6, t * 4.4));
    let lick = fbm(sq * vec2<f32>(19.0, 13.0) + vec2<f32>(t * 4.0, t * 7.5));
    let tongues = smoothstep(0.34, 0.76, stream * 0.61 + lick * 0.39);
    // Thin parts show a rim and short tongues. Broad parts feed longer flames.
    let tip = 0.06 + (0.16 + support * 0.43) * tongues;
    let flame = (1.0 - on_body) * (1.0 - smoothstep(tip - 0.09, tip, near))
        * mix(0.72, tongues, smoothstep(0.02, 0.22, near)) * mix(0.48, 1.0, support);
    let windward = on_body * (1.0 - body(s - wind * 0.03 * sprite_units));
    let glow = on_body * (0.075 + 0.06 * stream) * core.w;
    let rim = windward * (0.34 + 0.32 * lick) * middle.w;
    let alpha = clamp(flame * 0.88 + glow + rim, 0.0, 1.0) * frame.y;
    let hot = clamp(max(flame * (0.65 + tongues * 0.65) * pow(strength, 2.0), rim), 0.0, 1.0);
    let colour = mix(mix(edge.rgb, middle.rgb, smoothstep(0.0, 0.5, hot)), core.rgb, smoothstep(0.60, 1.0, hot));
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
