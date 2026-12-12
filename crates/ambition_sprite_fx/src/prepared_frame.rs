//! The selected sprite frame an entity draws: its raster and pivot, which the
//! plane draw and the mesh draw both read.

use bevy::prelude::*;
use bevy::sprite::Anchor;

/// The raster and pivot that the world renderers share.
#[derive(Component, Clone)]
#[require(Transform, Visibility)]
pub struct PreparedSpriteFrame {
    pub raster: Sprite,
    pub anchor: Anchor,
}

impl PreparedSpriteFrame {
    pub fn centered(raster: Sprite) -> Self {
        Self { raster, anchor: Anchor::CENTER }
    }

    pub fn colored(color: Color, size: Vec2) -> Self {
        Self::centered(Sprite::from_color(color, size))
    }

    /// Supply the selected frame and its plane draw.
    pub fn with_plane(self) -> (Self, Sprite, Anchor) {
        let sprite = self.raster.clone();
        let anchor = self.anchor;
        (self, sprite, anchor)
    }

    /// Use the plane raster while a placeholder replaces the selected art.
    pub fn select<'a>(
        prepared: Option<&'a Self>,
        plane: Option<&'a Sprite>,
        plane_anchor: Option<&'a Anchor>,
        placeholder: bool,
    ) -> Option<(&'a Sprite, Option<&'a Anchor>)> {
        prepared.filter(|_| !placeholder)
            .map(|frame| (&frame.raster, Some(&frame.anchor)))
            .or_else(|| plane.map(|sprite| (sprite, plane_anchor)))
    }

    /// Supply the new raster and pivot to an existing plane draw.
    pub fn bind_changes(frame: &Mut<Self>, sprite: Option<Mut<Sprite>>, anchor: Option<Mut<Anchor>>) {
        if !frame.is_changed() {
            return;
        }
        if let Some(mut sprite) = sprite {
            *sprite = frame.raster.clone();
        }
        if let Some(mut anchor) = anchor {
            anchor.set_if_neq(frame.anchor);
        }
    }
}
