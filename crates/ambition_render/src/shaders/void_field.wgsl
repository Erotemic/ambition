// The field of the void: the picture loses its colour, and a part of its
// light, near each void thing. See `void_field.rs`.
//
// A whole-screen pass, because an overlay can not read the picture under it.
//
// A source with a rend also tears the picture (`VoidRend`): about it the
// picture slides in narrow columns, white streaks run up them, blocks of it
// shift and go black, and its grey goes to ink. Every mark is the picture
// moved or toned; a core about the source's middle is left whole.

#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;

struct VoidFieldSettings {
    // x = the number of sources, y = view width over view height,
    // z = how much light the void takes at its middle (0 to 1),
    // w = the number of wards.
    control: vec4<f32>,
    // For each source: x, y = its middle in the view (0 to 1, y down);
    // z = its radius, in view heights; w = its strength (0 to 1).
    sources: array<vec4<f32>, 8>,
    // For each ward, as for a source. A ward gives the picture its colour
    // back: where it is, the void takes nothing.
    wards: array<vec4<f32>, 4>,
    // The view of the camera in its target: x, y = its top left, z, w = its
    // size, each as a part of the target. This pass draws on the whole
    // target, and the sources are in the view.
    // For each source, in the order of `sources`: x = its rend (0 to 1);
    // y, z = the half size of the core it leaves whole, in its radii.
    rends: array<vec4<f32>, 8>,
    // x = seconds.
    clock: vec4<f32>,
    view: vec4<f32>,
}

@group(0) @binding(2) var<uniform> settings: VoidFieldSettings;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// The rend of the strongest tearing source at `at`: how torn this pixel is,
// how far (in view units) the picture is read from instead, its tone
// (paper: a light grey; some columns are darker), how far a streak takes it
// to white, and whether it is in a loose block (goes black).
struct Rend {
    torn: f32,
    moved: f32,
    shift: vec2<f32>,
    dark: f32,
    streak: f32,
    shard: f32,
}

fn rend_at(at: vec2<f32>) -> Rend {
    var best = Rend(0.0, 0.0, vec2<f32>(0.0), 0.0, 0.0, 0.0);
    let t = settings.clock.x;
    let count = i32(settings.control.x);
    for (var index = 0; index < count; index++) {
        let rend = settings.rends[index];
        if rend.x <= 0.0 {
            continue;
        }
        let source = settings.sources[index];
        let radius = max(source.z, 0.0001);
        // In radii of the source: x right, y up. Its columns go with it.
        let rel = (at - source.xy) * vec2<f32>(settings.control.y, -1.0) / radius;
        // Columns, each with its own length, speed and jitter: the rain of
        // the void. Their ends are ragged, so the field has no rim.
        let width = 0.03;
        let column = floor(rel.x / width);
        let seed = hash(vec2<f32>(column, 3.1));
        let length_of = mix(0.45, 1.0, hash(vec2<f32>(column, 19.0)));
        // A tall field, as a body is tall; a core about the body left whole.
        let reach = length(rel * vec2<f32>(1.0, 0.6));
        let core = length(rel / max(rend.yz, vec2<f32>(0.01)));
        let outside = smoothstep(1.0, 1.4, core);
        let field = rend.x * (1.0 - smoothstep(length_of * 0.55, length_of, reach));
        // The core is not moved; it is toned with the rest when w says so.
        let torn = field * max(outside, rend.w);
        if torn <= best.torn {
            continue;
        }
        let speed = mix(0.5, 1.6, hash(vec2<f32>(column, 7.7)));
        let tick = floor(t * mix(4.0, 9.0, seed) + seed * 13.0);
        let jitter = (hash(vec2<f32>(column, tick)) - 0.5) * 0.07 * step(0.6, seed);
        let run = fract(t * speed - rel.y * 0.8 + seed * 5.0);
        let head = smoothstep(0.0, 0.02, run) * (1.0 - smoothstep(0.02, 0.35, run));
        let streak = head * step(0.55, hash(vec2<f32>(column, 11.0)));
        let dark = step(0.72, hash(vec2<f32>(column, 23.0)));
        // Blocks: a few shift sideways and go black, and change a few times
        // each second, as shards of the picture that come loose.
        let cell = floor(rel / vec2<f32>(0.09, 0.05));
        let beat = floor(t * 3.0 + hash(cell) * 4.0);
        let loose = step(0.94, hash(cell + vec2<f32>(beat * 1.7, beat * 0.3)));
        let slide = vec2<f32>((hash(cell + beat) - 0.5) * 0.08 * loose, jitter);
        // Back to view units (y down).
        best = Rend(torn, field * outside, slide * radius * vec2<f32>(1.0 / settings.control.y, -1.0), dark, streak, loose);
    }
    return best;
}

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    // Where this pixel is in the view of the camera. A pixel of the target
    // that is not in the view is not of this camera.
    let at = (in.uv - settings.view.xy) / max(settings.view.zw, vec2<f32>(0.0001));
    if at.x < 0.0 || at.y < 0.0 || at.x > 1.0 || at.y > 1.0 {
        return textureSample(screen_texture, texture_sampler, in.uv);
    }
    let rend = rend_at(at);
    // The picture is read from where the rend moved it, kept in the view.
    let source_at = clamp(at + rend.shift * rend.moved, vec2<f32>(0.0), vec2<f32>(1.0));
    let colour = textureSample(screen_texture, texture_sampler, settings.view.xy + source_at * settings.view.zw);
    var field = 0.0;
    let count = i32(settings.control.x);
    for (var index = 0; index < count; index++) {
        let source = settings.sources[index];
        // In view heights, so a field is round on a wide view.
        let offset = (at - source.xy) * vec2<f32>(settings.control.y, 1.0);
        var near = 1.0 - smoothstep(0.25, 1.0, length(offset) / max(source.z, 0.0001));
        // A tearing source keeps its own core: the thing has its own colours.
        let rend = settings.rends[index];
        if rend.x > 0.0 && rend.w < 0.5 {
            let rel = offset * vec2<f32>(1.0, -1.0) / max(source.z, 0.0001);
            near *= smoothstep(1.0, 1.5, length(rel / max(rend.yz, vec2<f32>(0.01))));
        }
        field = max(field, near * source.w);
    }
    var ward = 0.0;
    let ward_count = i32(settings.control.w);
    for (var index = 0; index < ward_count; index++) {
        let source = settings.wards[index];
        let offset = (at - source.xy) * vec2<f32>(settings.control.y, 1.0);
        let near = 1.0 - smoothstep(0.45, 1.0, length(offset) / max(source.z, 0.0001));
        ward = max(ward, near * source.w);
    }
    field = field * (1.0 - ward);
    // The grey of a colour as an eye sees it. The values are read as the
    // camera stores them: a grey of display values is the grey a player sees.
    let grey = dot(colour.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let drained = mix(colour.rgb, vec3<f32>(grey), field);
    var out = drained * (1.0 - settings.control.z * field);
    // The rend: ink (the grey pulled to black and white), the streaks to
    // white, and a loose block to black. The field and the ward still rule.
    let torn = rend.torn * (1.0 - ward);
    // Paper: the picture as light ink, so a black void body reads on it.
    let ink = smoothstep(0.08, 0.5, grey);
    var tone = mix(0.5, 0.88, ink) * mix(1.0, 0.42, rend.dark);
    tone = mix(tone, 1.0, rend.streak * 0.9);
    tone = mix(tone, 0.03, rend.shard * rend.moved / max(rend.torn, 0.0001));
    // The dark stays dark, so a black body in the field still reads.
    tone = mix(0.02, tone, smoothstep(0.015, 0.06, grey));
    out = mix(out, vec3<f32>(tone), torn * 0.85);
    return vec4<f32>(out, colour.a);
}
