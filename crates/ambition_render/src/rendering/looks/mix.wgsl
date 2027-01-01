// The effects of a `mix`, in order. Operations: `LookEffect::encoded`.

const TAU: f32 = 6.28318530718;
const LUMA: vec3<f32> = vec3<f32>(0.299, 0.587, 0.114);

// What is beside the picture, up to `reach` world units away: 1 at the shape.
fn halo(uv: vec2<f32>, reach: vec2<f32>, soft: bool) -> f32 {
    // A soft light needs more samples, or its steps show.
    let rings = select(2, 6, soft);
    let turns = select(12, 16, soft);
    var most = 0.0;
    var sum = 0.0;
    var whole = 0.0;
    for (var ring = 1; ring <= rings; ring++) {
        let out = f32(ring) / f32(rings);
        let weight = 1.1 - out;
        for (var step = 0; step < turns; step++) {
            let turn = TAU * (f32(step) + 0.38 * f32(ring)) / f32(turns);
            let there = sprite(uv + vec2<f32>(cos(turn), sin(turn)) * reach * out).a;
            most = max(most, there);
            sum += there * weight;
            whole += weight;
        }
    }
    return select(most, smoothstep(0.0, 0.6, sum / whole), soft);
}

// Put `light` under the picture.
fn under(c: vec4<f32>, light: vec3<f32>, alpha: f32) -> vec4<f32> {
    let more = alpha * (1.0 - c.a);
    let a = c.a + more;
    return vec4<f32>((c.rgb * c.a + light * more) / max(a, 1e-4), a);
}

fn look(in: LookIn) -> vec4<f32> {
    let count = i32(row.body.w);
    var uv = in.uv;
    for (var i = 0; i < count; i++) {
        let e = row.effects[i];
        if i32(e.x) == 9 {
            uv.x += sin(TAU * (uv.y * 1.5 + in.time * e.z + in.seed)) * e.y / in.size.x;
        }
    }
    var c = sprite(uv);
    for (var i = 0; i < count; i++) {
        let e = row.effects[i];
        let ink = row.colors[i];
        switch i32(e.x) {
            case 1: { c = c * ink; }
            case 2: {
                // Turn about the grey axis: white and black stay.
                let k = vec3<f32>(0.57735027);
                let turn = radians(e.y);
                let turned = c.rgb * cos(turn) + cross(k, c.rgb) * sin(turn) + k * dot(k, c.rgb) * (1.0 - cos(turn));
                c = vec4<f32>(clamp(turned, vec3<f32>(0.0), vec3<f32>(1.0)), c.a);
            }
            case 3: { c = vec4<f32>(clamp(mix(vec3<f32>(dot(c.rgb, LUMA)), c.rgb, e.y), vec3<f32>(0.0), vec3<f32>(1.0)), c.a); }
            case 4: { c = vec4<f32>(ink.rgb, c.a * ink.a); }
            case 5: { c.a *= e.y; }
            case 6: { c = under(c, ink.rgb, halo(uv, e.y / in.size, false) * ink.a); }
            case 7: {
                let pulse = select(1.0, 0.7 + 0.3 * sin(TAU * in.time * e.z), e.z > 0.0);
                c = under(c, ink.rgb, halo(uv, e.y / in.size, true) * ink.a * pulse);
            }
            case 8: {
                let grain = 0.75 * noise(uv * in.size / 4.0 + in.seed * 61.0) + 0.25 * noise(uv * in.size / 1.5);
                let left = grain - e.y * 1.05;
                let edge = (1.0 - smoothstep(0.0, 0.08, left)) * step(0.001, e.y);
                c = vec4<f32>(mix(c.rgb, ink.rgb, edge * ink.a), c.a * step(0.0, left));
            }
            case 10: { c = vec4<f32>(mix(c.rgb, ink.rgb, ink.a * (0.5 - 0.5 * cos(TAU * in.time * e.y))), c.a); }
            case 11: {
                // A shade keeps its brightness: only the direction of the colour counts.
                let old = pow(e.yzw, vec3<f32>(2.2));
                let shade = dot(c.rgb, old) / max(dot(old, old), 1e-4);
                let away = length(c.rgb - old * shade) / max(length(c.rgb), 1e-3);
                let like = 1.0 - smoothstep(ink.a * 0.7, ink.a + 1e-3, away);
                c = vec4<f32>(mix(c.rgb, clamp(ink.rgb * shade, vec3<f32>(0.0), vec3<f32>(1.0)), like), c.a);
            }
            default: {}
        }
    }
    return c;
}
