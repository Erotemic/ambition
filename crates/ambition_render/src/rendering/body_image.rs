//! Read a body's current image for a material that covers its surface.

use ambition_sprite_fx::{place_anchored_quad, sprite_texture_region, TextureRegion};
use ambition_platformer2d_shared_tangle::lifecycle::PresentationOf;
use ambition_sprite_sheet::boss::BossDrawnCell;
use ambition_sprite_sheet::character::{rigged::FrameInSprite, CharacterAnimator, NO_BAKED_IMAGE};
use bevy::ecs::{query::QueryData, system::SystemParam};
use bevy::{image::TextureAtlasLayout, prelude::*, sprite::Anchor};

use super::actors::{
    rigged::{BakedFrame, RiggedLocalSample, RiggedPresentation, RiggedPresentedBy},
    SpriteOriginalState,
};
use super::PreparedSpriteFrame;

/// One body image and its position in the scene.
pub struct BodyImage {
    pub image: Handle<Image>,
    pub region: TextureRegion,
    pub size: Vec2,
    pub anchor: Vec2,
    pub transform: Transform,
    pub flip_x: bool,
    pub flip_y: bool,
    pub opacity: f32,
    pub content: FrameInSprite,
    pub(super) composed: bool,
    pub(super) mask_opacity: f32,
}

impl BodyImage {
    pub fn flip_bits(&self) -> u8 {
        u8::from(self.flip_x) | (u8::from(self.flip_y) << 1)
    }

    pub fn content_rect(&self) -> Vec4 {
        Vec4::new(self.content.min.x, self.content.min.y, self.content.max.x, self.content.max.y)
    }

    pub fn overlay_transform(&self, depth: f32) -> Transform {
        let mut transform = place_anchored_quad(&self.transform, self.anchor, self.size);
        transform.translation.z += depth;
        transform
    }
}

/// A draw that uses the body's surface and stays in its order block.
#[derive(Component)]
pub struct BodySurfaceOverlay;

impl BodySurfaceOverlay {
    /// Place the overlay with its body, including when a portal carries the body.
    pub fn for_body(body: Entity) -> impl Bundle {
        #[cfg(feature = "portal_render")]
        return (Self, PresentationOf(body), ambition_portal2d_presentation::PortalDrawnWith(body));
        #[cfg(not(feature = "portal_render"))]
        (Self, PresentationOf(body))
    }
}

/// Put a surface immediately in front of the specified part of its body.
#[cfg(feature = "card_view")]
#[derive(Component)]
pub(super) struct BodyPartSurface(pub usize);

#[cfg(not(target_os = "android"))]
pub(super) struct DirectBodyParts<'a> {
    pub place: Transform,
    parts: &'a [ambition_sprite_sheet::character::rigged::PartDraw],
    rig: &'a RiggedPresentation,
    images: &'a Assets<Image>,
}

#[cfg(not(target_os = "android"))]
impl DirectBodyParts<'_> {
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = Option<(Transform, TextureRegion, &Handle<Image>)>> {
        self.parts.iter().enumerate().map(|(index, draw)| {
            let part = self.rig.part_image(draw)?;
            let region = TextureRegion {
                rect: part.rect,
                page_size: self.images.get(part.page)?.size_f32(),
            };
            let slot = super::actors::rigged::slot_local(draw, index);
            let quad = place_anchored_quad(&slot, part.anchor, part.size);
            Some((quad, region, part.page))
        })
    }
}

/// Read the image after the rig driver. Declare composition demand before
/// the driver if the material needs one image for a body drawn from parts.
#[derive(SystemParam)]
pub struct BodyImageReader<'w, 's> {
    bodies: Query<'w, 's, BodyImageSource, Without<BodySurfaceOverlay>>,
    rigs: Query<'w, 's, (&'static RiggedLocalSample, &'static RiggedPresentation)>,
    layouts: Res<'w, Assets<TextureAtlasLayout>>,
    images: Res<'w, Assets<Image>>,
}

impl BodyImageReader<'_, '_> {
    pub fn get(&self, body: Entity) -> Option<BodyImage> {
        let body = self.bodies.get(body).ok()?;
        let rig = body.rig.and_then(|owner| self.rigs.get(owner.owner()).ok());
        body.read(rig, &self.layouts, &self.images)
    }

    /// Read the parts when the body draws directly.
    #[cfg(not(target_os = "android"))]
    pub(super) fn direct_parts(&self, body: Entity) -> Option<DirectBodyParts<'_>> {
        let body = self.bodies.get(body).ok()?;
        if body.visibility == Some(&Visibility::Hidden) || body.raster.placeholder {
            return None;
        }
        let (sample, rig) = self.rigs.get(body.rig?.owner()).ok()?;
        if rig.composed_image().is_some() {
            return None;
        }
        Some(DirectBodyParts {
            place: body.transform.mul_transform(sample.feet?),
            parts: sample.parts()?,
            rig,
            images: &self.images,
        })
    }
}

/// Read geometry for an effect that follows a body.
#[derive(QueryData)]
pub struct BodyFrameGeometry {
    pub transform: &'static Transform,
    pub(super) animator: Option<&'static CharacterAnimator>,
    boss: Option<&'static BossDrawnCell>,
    raster: BodyRasterSource,
}

impl BodyFrameGeometryItem<'_, '_> {
    /// Get the local size of the standing frame, before trim or atlas padding.
    pub fn standing_size(&self) -> Option<Vec2> {
        self.standing_quad().map(|(size, _)| size)
    }

    pub(super) fn standing_quad(&self) -> Option<(Vec2, Vec2)> {
        if let Some(basis) = self.animator.and_then(|animator| animator.render_basis) {
            return Some((basis.render_size, basis.feet_anchor));
        }
        if let Some(quad) = self.boss.and_then(|boss| boss.quad) {
            return Some((quad.size, quad.anchor));
        }
        let (sprite, anchor) = self.raster.select()?;
        Some((sprite.custom_size?, anchor.map_or(Vec2::ZERO, |anchor| anchor.0)))
    }

    /// The standing body in the root's own frame (y up, before the root's
    /// scale): its middle, and its height.
    pub fn standing_body(&self) -> Option<(Vec2, f32)> {
        let (size, anchor) = self.standing_quad()?;
        let Some((animator, basis)) = self.animator.and_then(|animator| Some((animator, animator.render_basis?))) else {
            return Some((-anchor * size, size.y));
        };
        let Some(body) = animator.spec.posed_body_geometry(ambition_sprite_sheet::character::CharacterAnim::Idle, 1.0) else {
            return Some((-basis.feet_anchor * basis.render_size, basis.render_size.y));
        };
        let scale = basis.render_size / body.render;
        let offset = Vec2::new(-body.sprite_offset.x, body.sprite_offset.y) * scale;
        let mut middle = -basis.feet_anchor * basis.render_size + offset;
        middle.x *= if self.mirrors_x() { -1.0 } else { 1.0 };
        Some((middle, body.collision.y * scale.y))
    }

    pub fn mirrors_x(&self) -> bool {
        self.boss.and_then(|boss| boss.quad).map(|quad| quad.flips[0])
            .or_else(|| self.animator.and_then(CharacterAnimator::mirrors_authored_facing))
            .unwrap_or_else(|| self.raster.select().is_some_and(|(sprite, _)| sprite.flip_x))
    }
}

#[derive(QueryData)]
pub(super) struct BodyRasterSource {
    prepared: Option<&'static PreparedSpriteFrame>,
    sprite: Option<&'static Sprite>,
    anchor: Option<&'static Anchor>,
    placeholder: Has<SpriteOriginalState>,
}

impl BodyRasterSourceItem<'_, '_> {
    pub(super) fn select(&self) -> Option<(&Sprite, Option<&Anchor>)> {
        PreparedSpriteFrame::select(self.prepared, self.sprite, self.anchor, self.placeholder)
    }

    pub(super) fn prepared(&self) -> Option<&PreparedSpriteFrame> {
        self.prepared.filter(|_| !self.placeholder)
    }
}

#[derive(QueryData)]
pub(super) struct BodyImageSource {
    pub transform: &'static Transform,
    raster: BodyRasterSource,
    pub visibility: Option<&'static Visibility>,
    pub rig: Option<&'static RiggedPresentedBy>,
}

/// Match entities that supply a body image.
pub type WithBodyImageSource = Or<(
    With<PreparedSpriteFrame>,
    With<Sprite>,
    With<RiggedPresentedBy>,
)>;

impl BodyImageSourceItem<'_, '_> {
    pub(super) fn read(
        &self,
        rig: Option<(&RiggedLocalSample, &RiggedPresentation)>,
        layouts: &Assets<TextureAtlasLayout>,
        images: &Assets<Image>,
    ) -> Option<BodyImage> {
        if self.visibility == Some(&Visibility::Hidden) {
            return None;
        }
        if let Some((sample, rig)) = rig.filter(|_| !self.raster.placeholder) {
            let (frame, content, composed) = if let Some((frame, content)) = rig.composed_image() {
                (frame, *content, true)
            } else {
                (sample.baked.as_ref()?, FrameInSprite::WHOLE, false)
            };
            let BakedFrame { image, rect, size, anchor, flip_x, flip_y } = frame;
            return Some(BodyImage {
                image: image.clone(),
                region: TextureRegion { rect: *rect, page_size: images.get(image)?.size_f32() },
                size: *size,
                anchor: *anchor,
                transform: *self.transform,
                flip_x: *flip_x,
                flip_y: *flip_y,
                opacity: sample.body_color.alpha,
                content,
                composed,
                mask_opacity: if composed { sample.frame_opacity } else { 1.0 },
            });
        }
        let (sprite, anchor) = self.raster.select()?;
        if sprite.image == NO_BAKED_IMAGE {
            return None;
        }
        let page_size = images.get(&sprite.image).map(|image| image.size_f32());
        let region = sprite_texture_region(sprite, Some(layouts), page_size)?;
        Some(BodyImage {
            image: sprite.image.clone(),
            region,
            size: sprite.custom_size.unwrap_or_else(|| region.rect.size()),
            anchor: anchor.map_or(Vec2::ZERO, |anchor| anchor.0),
            transform: *self.transform,
            flip_x: sprite.flip_x,
            flip_y: sprite.flip_y,
            opacity: sprite.color.alpha(),
            content: FrameInSprite::WHOLE,
            composed: false,
            mask_opacity: 1.0,
        })
    }
}
