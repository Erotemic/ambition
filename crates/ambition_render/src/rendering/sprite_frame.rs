use bevy::ecs::query::{AnyOf, QueryData};
use bevy::prelude::*;
use bevy::sprite::Anchor;

/// The raster and pivot selected for both views.
#[derive(Component)]
#[require(Transform, Visibility)]
pub(crate) struct PreparedSpriteFrame {
    pub raster: Sprite,
    pub anchor: Anchor,
}

/// Edit the raster selected by the producer and update its plane binding.
#[derive(QueryData)]
#[query_data(mutable)]
pub struct WorldSpriteRaster {
    raster: AnyOf<(&'static mut PreparedSpriteFrame, &'static mut Sprite)>,
}

impl WorldSpriteRasterItem<'_, '_> {
    pub fn edit(&mut self, edit: impl FnOnce(&mut Mut<Sprite>)) {
        let (frame, plane) = &mut self.raster;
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
}

impl PreparedSpriteFrame {
    pub fn centered(raster: Sprite) -> Self {
        Self { raster, anchor: Anchor::CENTER }
    }

    pub fn with_plane(self) -> (Self, Sprite, Anchor) {
        let sprite = self.raster.clone();
        let anchor = self.anchor;
        (self, sprite, anchor)
    }
}
