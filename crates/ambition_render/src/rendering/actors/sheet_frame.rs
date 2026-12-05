use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};
#[cfg(feature = "card_view")]
use super::super::sprite_frame::PreparedSpriteFrame;

/// The sampled sheet cell and its local quad, before either output draws it.
pub(super) struct SheetFrame<'a> {
    pub page: Option<(&'a Handle<Image>, &'a Handle<TextureAtlasLayout>)>,
    pub index: usize,
    pub crop: Option<Rect>,
    pub size: Option<Vec2>,
    pub anchor: Option<Vec2>,
    pub flip_x: bool,
    pub flip_y: bool,
    pub color: Color,
}

impl SheetFrame<'_> {
    /// Bind the cell to the plane sprite. The owner of a single-page sprite
    /// can keep its existing binding while a rig or a preview draws on it.
    pub(super) fn bind(
        &self,
        sprite: &mut Sprite,
        anchor: Option<&mut Anchor>,
        select_page: bool,
    ) -> super::FrameWrites {
        let mut writes = super::FrameWrites::default();
        if let (true, Some((image, layout))) = (select_page, self.page) {
            if sprite.image != *image {
                sprite.image = image.clone();
                writes.sprite = true;
            }
            if let Some(atlas) = sprite.texture_atlas.as_mut() {
                if atlas.layout != *layout {
                    atlas.layout = layout.clone();
                    writes.sprite = true;
                }
            }
        }
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            if atlas.index != self.index {
                atlas.index = self.index;
                writes.sprite = true;
            }
        }
        if sprite.rect != self.crop || sprite.color != self.color || sprite.flip_x != self.flip_x
            || sprite.flip_y != self.flip_y || sprite.custom_size != self.size
        {
            sprite.rect = self.crop;
            sprite.color = self.color;
            sprite.flip_x = self.flip_x;
            sprite.flip_y = self.flip_y;
            sprite.custom_size = self.size;
            writes.sprite = true;
        }
        if let (Some(quad_anchor), Some(anchor)) = (self.anchor, anchor) {
            if anchor.0 != quad_anchor {
                anchor.0 = quad_anchor;
                writes.anchor = true;
            }
        }
        writes
    }
}

/// Identifies a sample that the card view releases when its outputs stop.
#[cfg(feature = "card_view")]
#[derive(Component)]
pub(crate) struct SampledSheetFrame;

#[derive(bevy::ecs::system::SystemParam)]
pub struct SheetFramePublication<'w, 's> {
    commands: Commands<'w, 's>,
    #[cfg(feature = "card_view")]
    frames: Query<'w, 's, &'static mut PreparedSpriteFrame, With<SampledSheetFrame>>,
    #[cfg(feature = "card_view")]
    cards: Option<Res<'w, crate::rendering::card_view::CardViewSettings>>,
}

impl SheetFramePublication<'_, '_> {
    pub(super) fn prepare(&mut self, entity: Entity, frame: &SheetFrame, mode: &SpriteImageMode) {
        #[cfg(not(feature = "card_view"))]
        let _ = (&self.commands, entity, frame, mode);

        #[cfg(feature = "card_view")]
        {
            use crate::rendering::card_view::CardViewMode;
            if self.cards.as_ref().is_none_or(|cards| cards.mode == CardViewMode::Plane) {
                return;
            }
            let Some((image, layout)) = frame.page else { return };
            let anchor = Anchor(frame.anchor.unwrap_or(Vec2::ZERO));
            if let Ok(mut prepared) = self.frames.get_mut(entity) {
                // Set only changed fields. A paused frame keeps the same handles.
                let sample = prepared.bypass_change_detection();
                let mut writes = frame.bind(&mut sample.raster, Some(&mut sample.anchor), true);
                if sample.raster.image_mode != *mode {
                    sample.raster.image_mode = mode.clone();
                    writes.sprite = true;
                }
                if writes.sprite || writes.anchor {
                    prepared.set_changed();
                }
                return;
            }
            let mut raster = Sprite::from_atlas_image(
                image.clone(),
                TextureAtlas { layout: layout.clone(), index: frame.index },
            );
            raster.image_mode = mode.clone();
            let _ = frame.bind(&mut raster, None, false);
            self.commands.entity(entity).try_insert((
                PreparedSpriteFrame { raster, anchor },
                SampledSheetFrame,
            ));
        }
    }

    pub(in crate::rendering) fn tint(&mut self, entity: Entity, apply: impl FnOnce(Color) -> Color) {
        #[cfg(not(feature = "card_view"))]
        let _ = (entity, apply);

        #[cfg(feature = "card_view")]
        if let Ok(mut prepared) = self.frames.get_mut(entity) {
            let color = apply(prepared.raster.color);
            if prepared.raster.color != color {
                prepared.raster.color = color;
            }
        }
    }
}
