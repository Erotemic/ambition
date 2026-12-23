//! Frame the visible part of a rig compositor cell.

use ambition_sprite_fx::SpriteFrameBasis;
use ambition_sprite_sheet::character::rigged::FrameInSprite;
use bevy::prelude::*;

use super::actors::rigged::{RiggedLocalSample, RiggedPresentation};

pub(super) fn composed_body_bounds(
    sample: &RiggedLocalSample,
    presentation: &RiggedPresentation,
    frame: &FrameInSprite,
) -> Option<Rect> {
    let flipbook = &presentation.pages.flipbook;
    let draws: Vec<_> = sample.parts()?.iter().filter(|draw| flipbook.in_outline(draw)).copied().collect();
    let extent = flipbook.draw_extent(&draws)?;
    let units = (frame.max - frame.min) / flipbook.frame_size.as_vec2();
    let fringe = Vec2::splat(2.0);
    let lo = (frame.min + (extent.min - fringe) * units).max(Vec2::ZERO);
    let hi = (frame.min + (extent.max + fringe) * units).min(Vec2::ONE);
    (hi - lo).cmpgt(Vec2::ZERO).all().then(|| Rect { min: lo, max: hi })
}

pub(super) fn crop(
    basis: SpriteFrameBasis,
    anchor: Vec2,
    flips: [bool; 2],
    rect: Rect,
) -> (SpriteFrameBasis, Vec2) {
    let lo = basis.uv_rect.xy();
    let span = basis.uv_rect.zw() - lo;
    let first = lo + span * rect.min;
    let last = lo + span * rect.max;
    let size = rect.size();
    let middle = rect.center() - Vec2::splat(0.5);
    let unmirror = Vec2::new(
        if flips[0] { -1.0 } else { 1.0 },
        if flips[1] { 1.0 } else { -1.0 },
    );
    let anchor = (anchor - middle * unmirror) / size;
    (SpriteFrameBasis {
        uv_rect: Vec4::new(first.x, first.y, last.x, last.y),
        size: basis.size * size,
    }, anchor)
}
