// The light of the time of day (`daylight.rs`): what the world under it is
// multiplied by. The material's blend multiplies it into the target, so a
// shadow stays a shadow and night darkens rather than fogs.
//
// Where the town's lamps reach (High and Ultra), the world is multiplied by
// the lamps' colour instead, as much as they light there, and never darker
// than the hour.

#import ambition_sprite_fx::mesh_fragment::MeshFragment
#import ambition_render::lamps::{Lamps, MAX_LAMPS, light_of}
#ifdef SRGB_OUTPUT
#import bevy_render::color_operations::linear_to_srgb
#endif

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> light: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var<uniform> lamps: Lamps;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var reach: texture_2d<f32>;

@fragment
fn fragment(mesh: MeshFragment) -> @location(0) vec4<f32> {
    let p = mesh.world_position.xy;
    var dark = 1.0;
    var lit = 0.0;
    var tint = vec3(0.0);
    // The same of the lamps that stand in the room.
    var still_dark = 1.0;
    var still_lit = 0.0;
    var still_tint = vec3(0.0);
    let still = lamps.count - lamps.carried;
    for (var n = 0u; n < min(lamps.count, MAX_LAMPS); n++) {
        let given = light_of(lamps.at[n], u32(lamps.color[n].w), n, reach, p, 0.0);
        if given > 0.0 {
            dark *= 1.0 - given;
            lit += given;
            tint += lamps.color[n].rgb * given;
            if n < still {
                still_dark = dark;
                still_lit = lit;
                still_tint = tint;
            }
        }
    }
    var m = light.rgb;
    if lit > 0.0 {
        m = max(m, mix(m, tint / lit, 1.0 - dark));
    }
    // The sheet behind the world: with the veil over it, the far things have
    // the light that they have with no lamp carried.
    if light.w < 0.5 {
        var far = light.rgb;
        if still_lit > 0.0 {
            far = max(far, mix(far, still_tint / still_lit, 1.0 - still_dark));
        }
        m = min(far / max(m, vec3(1e-4)), vec3(1.0));
    }
    var color = vec4(m, 1.0);
#ifdef SRGB_OUTPUT
    color = vec4(linear_to_srgb(color.rgb), 1.0);
#endif
    return color;
}
