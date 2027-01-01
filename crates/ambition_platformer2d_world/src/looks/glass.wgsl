// A body of glass: almost clear, with facets that move in the light.
// params: 0, how much of the body stays.

const TAU: f32 = 6.28318530718;

fn look(in: LookIn) -> vec4<f32> {
    let base = in.color;
    let t = in.time;
    // The aspect of the picture, so that the facets do not become long strips.
    let p = in.uv * vec2<f32>(12.0 * in.size.x / max(in.size.y, 1.0), 12.0);
    let lattice = p + vec2<f32>(0.18 * sin(p.y * 1.7 + t), 0.10 * sin(p.x * 2.1 - t * 0.8));
    let a = lattice.x + 0.5 * lattice.y;
    let b = lattice.y;
    let c = a - b;
    let f = fract(vec3<f32>(a, b, c));
    let d = min(f, vec3<f32>(1.0) - f);
    let seam = 1.0 - smoothstep(0.015, 0.065, min(d.x, min(d.y, d.z)));
    let tile = hash(vec2<f32>(floor(a) + 0.5 * step(0.5, fract(c)), floor(b)));
    let sweep = pow(0.5 + 0.5 * sin(TAU * (in.uv.x * 1.3 + in.uv.y * 0.7) - 2.8 * t + tile * 1.3), 8.0);
    let glint = 0.18 + 0.82 * sweep;
    let film = vec3<f32>(0.5) + 0.5 * cos(vec3<f32>(TAU * (tile + in.uv.y * 0.7) - t * 1.8) + vec3<f32>(0.0, 2.094, 4.188));
    // A rim that catches light inside the shape.
    let px = vec2<f32>(1.0) / max(in.size, vec2<f32>(1.0));
    let neighbor = min(min(sprite(in.uv + vec2<f32>(px.x, 0.0)).a, sprite(in.uv - vec2<f32>(px.x, 0.0)).a),
                       min(sprite(in.uv + vec2<f32>(0.0, px.y)).a, sprite(in.uv - vec2<f32>(0.0, px.y)).a));
    let rim = clamp(base.a - neighbor, 0.0, 1.0);
    // A soft wave while it comes or goes.
    let wave = (in.uv.y - (1.0 - in.amount)) / 0.10;
    let transition = sin(3.14159265 * in.amount) * exp(-wave * wave);
    let light = clamp(0.20 + 0.58 * seam * glint + 0.28 * rim + 0.22 * transition, 0.0, 1.0);
    let glass = mix(vec3<f32>(0.27, 0.23, 0.40), vec3<f32>(0.48, 0.55, 0.78), tile * 0.7);
    let iridescence = mix(glass, film * 0.65 + vec3<f32>(0.30), light);
    let colour = mix(iridescence, vec3<f32>(0.90, 0.96, 1.0), clamp(seam * sweep * 0.45 + transition * 0.35, 0.0, 1.0));
    let facets = clamp(0.028 + 0.065 * tile + 0.21 * seam * glint + 0.12 * rim + 0.33 * transition, 0.0, 0.6);
    // The facets over what stays of the body.
    let alpha = facets + param(0) * (1.0 - facets);
    return vec4<f32>((colour * facets + base.rgb * param(0) * (1.0 - facets)) / alpha, base.a * alpha);
}
