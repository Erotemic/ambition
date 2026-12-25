//! Read the exact frame and pivot of one part in the current pose.

use ambition_sprite_fx::sprite_frame_basis;
use bevy::{image::TextureAtlasLayout, prelude::*};

use super::actors::rigged::{part_local_transform, RiggedLocalSample, RiggedPresentation};
use super::ignition::{IgnitionSample, SourceFrame};

pub(super) fn one_part(
    root: &Transform,
    sample: &RiggedLocalSample,
    rig: &RiggedPresentation,
    track: Option<usize>,
    layouts: &Assets<TextureAtlasLayout>,
    images: &Assets<Image>,
) -> Option<SourceFrame> {
    let (draw, image, _) = sample
        .parts()?
        .iter()
        .filter(|draw| match track {
            Some(track) => draw.track.map(usize::from) == Some(track),
            None => rig.pages.flipbook.in_outline(draw),
        })
        .filter_map(|draw| {
            let image = rig.part_image(draw)?;
            let size = image.size * draw.scale.abs();
            let coverage = size.x * size.y * draw.opacity();
            (coverage > 0.0).then_some((draw, image, coverage))
        })
        .max_by(|(_, _, a), (_, _, b)| a.total_cmp(b))?;
    let sprite = Sprite {
        image: image.page.clone(),
        rect: Some(image.rect),
        custom_size: Some(image.size),
        ..default()
    };
    Some(SourceFrame {
        sample: IgnitionSample::Part,
        basis: sprite_frame_basis(&sprite, layouts, images)?,
        anchor: image.anchor,
        transform: root
            .mul_transform(sample.feet?)
            .mul_transform(part_local_transform(draw, 0.0)),
        opacity: sample.direct_body_color().alpha * draw.opacity(),
        mask_opacity: 1.0,
        image: sprite.image,
        flip_x: false,
        flip_y: false,
    })
}
