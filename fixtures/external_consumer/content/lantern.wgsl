// A light that breathes in the middle of the body.
// params: 0, breaths in a second. colors: 0, the light.
fn look(in: LookIn) -> vec4<f32> {
    let near = 1.0 - smoothstep(0.0, 0.6, distance(in.uv, vec2<f32>(0.5, 0.45)));
    let breath = 0.6 + 0.4 * sin((in.time + in.seed) * param(0) * 6.283);
    return vec4<f32>(in.color.rgb + row_color(0).rgb * near * breath, in.color.a);
}
