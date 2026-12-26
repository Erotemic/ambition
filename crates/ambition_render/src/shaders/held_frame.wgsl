// The picture that a camera had, over the one that it has now
// (`held_frame.rs`).
#import bevy_core_pipeline::fullscreen_vertex_shader::FullscreenVertexOutput

struct HeldFrame {
    // The view in its target: the top left and the size, each from 0 to 1.
    view: vec4<f32>,
    alpha: f32,
    serial: u32,
    spare: vec2<f32>,
}

@group(0) @binding(0) var screen_texture: texture_2d<f32>;
@group(0) @binding(1) var texture_sampler: sampler;
@group(0) @binding(2) var<uniform> hold: HeldFrame;
@group(0) @binding(3) var held_texture: texture_2d<f32>;

@fragment
fn fragment(in: FullscreenVertexOutput) -> @location(0) vec4<f32> {
    let now = textureSampleLevel(screen_texture, texture_sampler, in.uv, 0.0);
    let in_view = (in.uv - hold.view.xy) / hold.view.zw;
    // Another view of the same target keeps its own picture.
    if any(in_view < vec2<f32>(0.0)) || any(in_view > vec2<f32>(1.0)) {
        return now;
    }
    return mix(now, textureSampleLevel(held_texture, texture_sampler, in.uv, 0.0), clamp(hold.alpha, 0.0, 1.0));
}
