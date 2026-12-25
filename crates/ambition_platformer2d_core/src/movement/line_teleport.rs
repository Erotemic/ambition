//! Destination query for authored line teleports. Native blink resolves a
//! swept body ([`super::swept_blink_arrival`]).
//!
//! It is the core's: a cast and an overlap test against the collision world.
//! A held blink and the kernel's aimed teleport both ask it.

use crate as ae;
use crate::AabbExt;

/// Resolve a blink destination over `world`: teleport up to `distance` along the
/// unit `dir`, stopping a body-half (`half`, measured in the blink direction)
/// short of the first solid so the body never embeds, with a safety net that
/// falls back to `from` if the landing box would still overlap a solid.
///
/// How far a landing box may reach into a solid and still not embed, in
/// pixels. f32 rounding puts a face that touches a solid one step past it, and
/// a step is 1.5e-5 at 128 and 2.4e-4 at 4000: far below any real embedding,
/// and well above the rounding of any room's coordinates.
const EMBED_TOLERANCE: f32 = 0.01;

pub fn blink_target(
    world: &ae::World,
    from: ae::Vec2,
    dir: ae::Vec2,
    distance: f32,
    half: ae::Vec2,
) -> ae::Vec2 {
    // The pull-back uses the body's extent in the blink direction (half-height
    // for a vertical blink), or a diagonal blink embeds.
    let margin = (half.x * dir.x.abs() + half.y * dir.y.abs()) + 2.0;
    // A block turned by a portal is a solid outline, not a block.
    let reach = distance + margin;
    let wall = ae::cast::raycast_solids_far(world, from, dir, reach, false).map(|(far, ..)| far);
    let outline = ae::solid_lines::first_outline_hit(world, from, dir.normalize_or_zero(), reach);
    let mut target = match wall.into_iter().chain(outline).min_by(f32::total_cmp) {
        Some(far) => from + dir.normalize_or_zero() * far - dir * margin,
        None => from + dir * distance,
    };
    // Safety net: the center ray can miss a wall the body's width would clip
    // (corners, grazing). If the landing box still overlaps a solid, stay at
    // the start. Less [`EMBED_TOLERANCE`]: a body exactly as tall as its
    // corridor (48 in `blink_run`'s 48) touches floor and ceiling, and f32
    // rounding puts its faces a step into them.
    let tolerance = ae::Vec2::splat(EMBED_TOLERANCE);
    let landing = ae::Aabb::new(target, (half - tolerance).max(ae::Vec2::ZERO));
    let embeds = world.blocks.iter().any(|b| {
        ae::collision_semantics::is_full_collision_surface(b.kind) && landing.strict_intersects(b.aabb)
    });
    if embeds || ae::solid_lines::in_solid_line(world, landing) {
        target = from;
    }
    target
}

#[cfg(test)]
mod tests;
