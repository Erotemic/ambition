#import ambition_sprite_fx::mesh_fragment::MeshFragment
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    // The quad is larger than the image by the reach of the look.
    var cell = (mesh.uv - vec2<f32>(0.5)) * row.grow.xy + vec2<f32>(0.5);
    let flags = u32(row.now.y);
    cell = select(cell, vec2<f32>(1.0) - cell, vec2<bool>((flags & 1u) != 0u, (flags & 2u) != 0u));
    var in: LookIn;
    in.uv = (cell - row.picture_rect.xy) / (row.picture_rect.zw - row.picture_rect.xy);
    in.color = sprite(in.uv);
    in.time = row.now.x;
    in.mirrored = f32(flags & 1u);
    in.size = row.body.xy;
    in.seed = row.body.z;
    in.amount = row.now.z;
    let drawn = look(in);
    // Mix with the plain picture while the look comes and goes.
    let a = mix(in.color.a, clamp(drawn.a, 0.0, 1.0), in.amount);
    let rgb = mix(in.color.rgb * in.color.a, drawn.rgb * clamp(drawn.a, 0.0, 1.0), in.amount) / max(a, 1e-4);
    let out = vec4<f32>(rgb, a * row.now.w);
#ifdef SRGB_OUTPUT
    return vec4<f32>(linear_to_srgb(out.rgb), out.a);
#else
    return out;
#endif
}
