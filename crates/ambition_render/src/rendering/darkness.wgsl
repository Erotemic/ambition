// Each light removes a portion of the darkness around it.
#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::lamps::{Lamps, MAX_LAMPS, light_of}
#import bevy_render::color_operations::srgb_to_linear
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

// Keep this equal to MASK_CORE in darkness.rs.
const MASK_CORE: f32 = 0.20;

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> veil: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> lamps: Lamps;

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    var dark = 1.0;
    for (var n = 0u; n < min(lamps.count, MAX_LAMPS); n++) {
        dark *= 1.0 - light_of(lamps.at[n], lamps.beam[n], mesh.world_position.xy, MASK_CORE);
    }
    let alpha = 1.0 - pow(1.0 - clamp(veil.w * dark, 0.0, 1.0), 2.2);
    var shade = srgb_to_linear(veil.rgb);
#ifdef SRGB_OUTPUT
    shade = linear_to_srgb(shade);
#endif
    return vec4(shade, alpha);
}
