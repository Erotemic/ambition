use bevy::prelude::*;
use bevy::sprite::Anchor;

/// The raster and pivot selected for both views.
#[derive(Component)]
pub(crate) struct PreparedSpriteFrame {
    pub raster: Sprite,
    pub anchor: Anchor,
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
