#define_import_path ambition_render::frame_in_sprite

// The rectangle of the body frame in its image. Image coordinates start at
// the top left. A rectangle can have a margin inside a compositor cell.

fn flip_axes(bits: f32) -> vec2<bool> {
    let flags = u32(bits);
    return vec2<bool>((flags & 1u) != 0u, (flags & 2u) != 0u);
}

fn mirror_uv(uv: vec2<f32>, flips: vec2<bool>) -> vec2<f32> {
    return select(uv, vec2<f32>(1.0) - uv, flips);
}

// The frame's corner on the quad (mesh uv), mirrored with the image.
fn frame_min(frame_rect: vec4<f32>, flips: vec2<bool>) -> vec2<f32> {
    return select(frame_rect.xy, vec2<f32>(1.0) - frame_rect.zw, flips);
}

fn frame_size(frame_rect: vec4<f32>) -> vec2<f32> {
    return max(frame_rect.zw - frame_rect.xy, vec2<f32>(1e-4));
}

// The frame coordinate of a point of the quad.
fn frame_uv(quad_uv: vec2<f32>, frame_rect: vec4<f32>, flips: vec2<bool>) -> vec2<f32> {
    return (quad_uv - frame_min(frame_rect, flips)) / frame_size(frame_rect);
}

// The point of the quad at a frame coordinate, kept on the quad.
fn quad_uv(frame_uv: vec2<f32>, frame_rect: vec4<f32>, flips: vec2<bool>) -> vec2<f32> {
    let at = frame_min(frame_rect, flips) + frame_uv * frame_size(frame_rect);
    return clamp(at, vec2<f32>(0.0), vec2<f32>(1.0));
}

// A frame coordinate kept on the quad.
fn on_quad(frame_uv: vec2<f32>, frame_rect: vec4<f32>, flips: vec2<bool>) -> vec2<f32> {
    let lo = -frame_min(frame_rect, flips) / frame_size(frame_rect);
    let hi = (vec2<f32>(1.0) - frame_min(frame_rect, flips)) / frame_size(frame_rect);
    return clamp(frame_uv, lo, hi);
}
