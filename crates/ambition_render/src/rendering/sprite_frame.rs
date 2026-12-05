use bevy::ecs::query::{AnyOf, QueryData};
use bevy::ecs::system::EntityCommands;
use bevy::prelude::*;
use bevy::sprite::Anchor;

/// A sprite producer's raster and pivot for both views.
#[derive(Component)]
#[require(Transform, Visibility)]
pub struct PreparedSpriteFrame {
    pub(crate) raster: Sprite,
    pub(crate) anchor: Anchor,
}

/// Edit the raster selected by the producer and update its plane binding.
#[derive(QueryData)]
#[query_data(mutable)]
pub struct WorldSpriteRaster {
    raster: AnyOf<(&'static mut PreparedSpriteFrame, &'static mut Sprite)>,
    #[cfg(feature = "card_view")]
    sampled: Has<super::actors::SampledSheetFrame>,
}

impl WorldSpriteRasterItem<'_, '_> {
    /// A sheet keeps its finished frame when the animator has no sprite.
    pub fn accepts_cue(&self) -> bool {
        #[cfg(feature = "card_view")]
        if self.sampled {
            return self.raster.1.is_some();
        }
        true
    }

    pub fn edit(&mut self, edit: impl FnOnce(&mut Mut<Sprite>)) {
        let (frame, plane) = &mut self.raster;
        #[cfg(feature = "card_view")]
        if self.sampled {
            if let Some(plane) = plane {
                edit(plane);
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
    pub(crate) fn select<'a>(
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
    pub(crate) fn bind_changes(frame: &Mut<Self>, sprite: Option<Mut<Sprite>>, anchor: Option<Mut<Anchor>>) {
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

    /// Release the old frame when a new sheet binds.
    pub(crate) fn withdraw(entity: &mut EntityCommands) {
        entity.try_remove::<Self>();
        #[cfg(feature = "card_view")]
        entity.try_remove::<super::actors::SampledSheetFrame>();
    }
}
