// Stone with seams of light that move up the body.
// params: 0, cells across the body; 1, the width of a seam. colors: 0, the light.
fn look(in: LookIn) -> vec4<f32> {
    let grey = dot(in.color.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let stone = mix(vec3<f32>(grey), vec3<f32>(0.30, 0.34, 0.38), 0.45);
    let place = in.uv * vec2<f32>(in.size.x / max(in.size.y, 1.0), 1.0) * param(0);
    let seam = 1.0 - smoothstep(0.0, param(1), abs(noise(place + in.seed * 37.0) - 0.5));
    let wave = 0.35 + 0.65 * (0.5 + 0.5 * sin(in.uv.y * 9.0 + in.time * 2.5));
    let light = row_color(0);
    return vec4<f32>(stone + light.rgb * seam * wave * light.a, in.color.a);
}
