shader_type spatial;
render_mode unshaded, cull_disabled, depth_draw_never;
uniform sampler2D art : source_color, filter_linear, repeat_enable;
uniform vec2 repeats = vec2(1.0);
uniform vec4 clip = vec4(0.0, 0.0, 1.0, 1.0);
uniform vec4 tint : source_color = vec4(1.0);
uniform vec4 fog : source_color = vec4(0.0);
uniform float fog_distance = 1.0;
uniform bool flipped = false;
uniform float opacity = 1.0;
varying float world_z;

void vertex() {
    world_z = (MODEL_MATRIX * vec4(VERTEX, 1.0)).z;
}

void fragment() {
    if (any(lessThan(UV, clip.xy)) || any(greaterThan(UV, clip.zw))) discard;
    vec2 uv = vec2(flipped ? 1.0 - UV.x : UV.x, UV.y);
    vec4 texel = texture(art, uv * repeats);
    if (texel.a < 0.004) discard;
    ALBEDO = mix(texel.rgb * tint.rgb, fog.rgb, clamp(-world_z / fog_distance, 0.0, fog.a));
    ALPHA = texel.a * opacity;
}
