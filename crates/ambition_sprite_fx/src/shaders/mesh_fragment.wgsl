#define_import_path ambition_sprite_fx::mesh_fragment

#import bevy_render::view::View
#import bevy_render::globals::Globals

// These inputs match the Bevy mesh vertex outputs. Only the color location
// differs. The 3D vertex stage supplies UVs when the mesh has that attribute.
struct MeshFragment {
    @builtin(position) position: vec4<f32>,
    @location(0) world_position: vec4<f32>,
#ifdef AMBITION_CARD_MESH
#ifdef VERTEX_UVS_A
    @location(2) uv: vec2<f32>,
#endif
#ifdef VERTEX_COLORS
    @location(5) color: vec4<f32>,
#endif
#else
    @location(2) uv: vec2<f32>,
#ifdef VERTEX_COLORS
    @location(4) color: vec4<f32>,
#endif
#endif
}

@group(0) @binding(0) var<uniform> view: View;
// The 2D and 3D view layouts bind Globals at different locations.
#ifdef AMBITION_CARD_MESH
@group(0) @binding(11) var<uniform> globals: Globals;
#else
@group(0) @binding(1) var<uniform> globals: Globals;
#endif

fn camera_on_play_plane() -> vec2<f32> {
#ifdef AMBITION_CARD_MESH
    let back = view.world_from_view[2].xyz;
    let position = view.world_position;
    return position.xy - back.xy * (position.z / back.z);
#else
    return view.world_position.xy;
#endif
}

/// The point of the play plane on the line of sight through the world point
/// `w`. A 2D view looks straight at the plane, so the point is under `w`. An
/// orthographic card view looks along its back axis, and a perspective card
/// view looks from its eye.
fn play_plane_under(w: vec3<f32>) -> vec2<f32> {
#ifdef AMBITION_CARD_MESH
    var sight = view.world_from_view[2].xyz;
    if view.clip_from_view[3][3] != 1.0 {
        sight = view.world_position - w;
    }
    return w.xy - sight.xy * (w.z / sight.z);
#else
    return w.xy;
#endif
}

/// What the view shows of the play plane, in world units, along the axes of
/// the view. A perspective view shows its extent at unit distance times the
/// distance of the plane along its axis.
fn visible_on_play_plane() -> vec2<f32> {
    let extent = vec2<f32>(2.0 / view.clip_from_view[0][0], 2.0 / abs(view.clip_from_view[1][1]));
#ifdef AMBITION_CARD_MESH
    if view.clip_from_view[3][3] != 1.0 {
        return extent * distance(view.world_position, vec3<f32>(camera_on_play_plane(), 0.0));
    }
#endif
    return extent;
}
