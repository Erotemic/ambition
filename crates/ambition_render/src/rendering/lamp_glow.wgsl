// The glow of a lit window at night (`daylight.rs`): light ADDED about each
// lamp's source, so its glass shines brighter than its paint, as a lit
// window does in the dark. The veil under it can only darken. `glow.x` is
// how dark the hour is (none by day). Each lamp has a square of the mesh: its
// UV is the way from the lamp in sizes of the glow, and its colour the light.

#import ambition_sprite_fx::mesh_fragment::MeshFragment
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> glow: vec4<f32>;

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    var part = 0.0;
    if mesh.color.a < 0.0 {
        // The shaft of a beam (`glow_mesh`).
        let half = mix(-mesh.color.a, 1.0, mesh.uv.x);
        let fade = 1.0 - mesh.uv.x;
        part = (1.0 - smoothstep(0.0, 1.0, abs(mesh.uv.y) / half)) * fade * fade;
    } else {
        let d = length(mesh.uv);
        if d >= 3.0 {
            discard;
        }
        part = exp(-d * d);
    }
    var color = vec4(mesh.color.rgb * part * glow.x, 1.0);
#ifdef SRGB_OUTPUT
    color = vec4(linear_to_srgb(color.rgb), 1.0);
#endif
    return color;
}
