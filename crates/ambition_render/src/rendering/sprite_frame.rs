pub use ambition_sprite_fx::PreparedSpriteFrame;
use bevy::ecs::query::{AnyOf, QueryData};
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;

/// Edit the raster selected by the producer and update its plane binding.
#[derive(QueryData)]
#[query_data(mutable)]
pub struct WorldSpriteRaster {
    raster: AnyOf<(&'static mut PreparedSpriteFrame, &'static mut Sprite)>,
    #[cfg(feature = "card_view")]
    sampled: Has<super::actors::SampledSheetFrame>,
}

impl WorldSpriteRasterItem<'_, '_> {
    pub fn edit(&mut self, edit: impl FnOnce(&mut Mut<Sprite>)) {
        let (frame, plane) = &mut self.raster;
        #[cfg(feature = "card_view")]
        if self.sampled {
            if let Some(plane) = plane {
                edit(plane);
                // The animator gives the frame its cell and its size. It does
                // not draw a picture that holds still again, so the colour
                // goes to the frame here.
                if let Some(frame) = frame.as_mut().filter(|frame| frame.raster.color != plane.color) {
                    frame.raster.color = plane.color;
                }
            }
            return;
        }
        if let Some(frame) = frame {
            let mut raster = frame.reborrow().map_unchanged(|frame| &mut frame.raster);
            edit(&mut raster);
            if raster.is_changed() {
                if let Some(plane) = plane {
                    **plane = raster.clone();
                }
            }
        } else if let Some(plane) = plane {
            edit(plane);
        }
    }

    pub fn set_size(&mut self, size: Vec2) {
        self.edit(|sprite| {
            if sprite.custom_size != Some(size) {
                sprite.custom_size = Some(size);
            }
        });
    }

    pub fn set_size_and_color(&mut self, size: Vec2, color: Color) {
        self.edit(|sprite| {
            if sprite.custom_size != Some(size) || sprite.color != color {
                sprite.custom_size = Some(size);
                sprite.color = color;
            }
        });
    }

    /// Apply a cue to each draw with its own base color.
    pub fn tint(&mut self, tint: impl Fn(Color) -> Color) {
        if let Some(frame) = &mut self.raster.0 {
            let color = tint(frame.raster.color);
            if frame.raster.color != color {
                frame.raster.color = color;
            }
        }
        if let Some(plane) = &mut self.raster.1 {
            let color = tint(plane.color);
            if plane.color != color {
                plane.color = color;
            }
        }
    }
}

/// Release the old frame when a new sheet binds.
pub(super) fn withdraw_prepared_frame(entity: &mut EntityCommands) {
    entity.try_remove::<PreparedSpriteFrame>();
    #[cfg(feature = "card_view")]
    entity.try_remove::<super::actors::SampledSheetFrame>();
}
