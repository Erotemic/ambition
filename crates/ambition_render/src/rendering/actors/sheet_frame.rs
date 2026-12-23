use bevy::ecs::query::QueryData;
use bevy::prelude::*;
use bevy::sprite::{Anchor, SpriteImageMode};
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

impl SheetFrame<'_> {
    fn prepare(&self, mode: &SpriteImageMode) -> Option<PreparedSpriteFrame> {
        let (image, layout) = self.page?;
        let anchor = Anchor(self.anchor.unwrap_or(Vec2::ZERO));
        let mut raster = Sprite::from_atlas_image(
            image.clone(),
            TextureAtlas { layout: layout.clone(), index: self.index },
        );
        raster.image_mode = mode.clone();
        let _ = self.bind(&mut raster, None, false);
        Some(PreparedSpriteFrame { raster, anchor })
    }
}

/// The plane components of an animated sheet, when they are present.
#[derive(QueryData)]
#[query_data(mutable)]
pub struct SheetBinding {
    pub(crate) sprite: Option<&'static mut Sprite>,
    pub(crate) anchor: Option<&'static mut Anchor>,
}

impl SheetBindingItem<'_, '_> {
    pub(crate) fn rebind(
        &mut self,
        scene: &mut SheetFramePublication,
        entity: Entity,
        raster: Sprite,
        anchor: Anchor,
    ) {
        if let Some(sprite) = &mut self.sprite {
            **sprite = raster;
            if let Some(bound) = &mut self.anchor {
                bound.set_if_neq(anchor);
            }
        } else if let Ok((mut frame, _)) = scene.frames.get_mut(entity) {
            *frame = PreparedSpriteFrame { raster, anchor };
        }
    }

    pub(super) fn input<'a>(
        &'a self,
        scene: &'a SheetFramePublication<'_, '_>,
        entity: Entity,
    ) -> Option<(&'a Sprite, Option<&'a Anchor>)> {
        if let Some(sprite) = self.sprite.as_deref() {
            return Some((sprite, self.anchor.as_deref()));
        }
        let frame = scene.current(entity)?;
        Some((&frame.raster, Some(&frame.anchor)))
    }

    pub(super) fn publish(
        &mut self,
        scene: &mut SheetFramePublication,
        entity: Entity,
        frame: &SheetFrame,
        mode: &SpriteImageMode,
        select_page: bool,
    ) {
        scene.publish(entity, frame, mode, self.sprite.is_some());
        if let Some(sprite) = &mut self.sprite {
            let writes = frame.bind(
                sprite.bypass_change_detection(),
                self.anchor.as_mut().map(|anchor| anchor.bypass_change_detection()),
                select_page,
            );
            writes.mark(sprite, self.anchor.as_mut());
        }
        // ⛔ A sheet with no page of its own (a single-page prop: its image is
        // its sprite's) gives the card view the cell it just bound, so no card
        // reads the plane sprite (RV3; 125 props in 18 rooms, 2026-12-05).
        if frame.page.is_none() {
            if let Some(sprite) = self.sprite.as_deref() {
                let anchor = self.anchor.as_deref().copied().unwrap_or_default();
                scene.prepare_bound_for_cards(entity, sprite, anchor);
            }
        }
    }
}

/// Identifies a prepared frame that a sheet animator publishes.
#[derive(Component)]
pub(crate) struct SampledSheetFrame;

#[derive(bevy::ecs::system::SystemParam)]
pub struct SheetFramePublication<'w, 's> {
    commands: Commands<'w, 's>,
    frames: Query<'w, 's, (&'static mut PreparedSpriteFrame, Has<SampledSheetFrame>)>,
    #[cfg(feature = "card_view")]
    cards: Option<Res<'w, crate::rendering::card_view::CardViewSettings>>,
    #[cfg(feature = "card_view")]
    developer_tools: Option<Res<'w, ambition_dev_tools::dev_tools::DeveloperTools>>,
}

impl SheetFramePublication<'_, '_> {
    fn current(&self, entity: Entity) -> Option<&PreparedSpriteFrame> {
        self.frames.get(entity).ok().map(|(frame, _)| frame)
    }

    pub(crate) fn plain_frame(&mut self, entity: Entity) -> Option<Mut<'_, PreparedSpriteFrame>> {
        let (frame, animated) = self.frames.get_mut(entity).ok()?;
        (!animated).then_some(frame)
    }

    pub(crate) fn plane_enabled(&self) -> bool {
        #[cfg(feature = "card_view")]
        return self.cards.as_ref().is_none_or(|cards| !cards.mode.replaces_plane())
            || self.developer_tools.as_ref().is_some_and(|tools| tools.debug_art_mode == ambition_dev_tools::dev_tools::DebugArtMode::Placeholder);
        #[cfg(not(feature = "card_view"))]
        true
    }

    pub(super) fn seed_frame(&mut self, entity: Entity, frame: PreparedSpriteFrame) {
        let plane_enabled = self.plane_enabled();
        let mut entity = self.commands.entity(entity);
        entity.try_remove::<SampledSheetFrame>();
        if plane_enabled {
            entity.try_insert(frame.with_plane());
        } else {
            entity.try_remove::<(Sprite, Anchor)>().try_insert(frame);
        }
    }

    pub(super) fn restore_plain_binding(&mut self, entity: Entity) {
        if !self.plane_enabled() {
            return;
        }
        if let Ok((frame, false)) = self.frames.get(entity) {
            let binding = (frame.raster.clone(), frame.anchor);
            self.commands.entity(entity).try_insert(binding);
        }
    }

    fn publish(&mut self, entity: Entity, frame: &SheetFrame, mode: &SpriteImageMode, has_plane: bool) {
        #[cfg(feature = "card_view")]
        let cards = self.cards.as_ref().is_some_and(|cards| cards.mode != crate::rendering::card_view::CardViewMode::Plane);
        #[cfg(not(feature = "card_view"))]
        let cards = false;

        let mut bound = has_plane;
        if self.plane_enabled() && !has_plane {
            if let Some(frame) = frame.prepare(mode) {
                self.commands.entity(entity).try_insert((frame.raster, frame.anchor));
                bound = true;
            }
        }
        if cards {
            self.prepare_for_cards(entity, frame, mode);
        } else if bound && self.frames.contains(entity) {
            self.commands.entity(entity).try_remove::<(PreparedSpriteFrame, SampledSheetFrame)>();
        }
    }

    /// The cell a plane sprite draws, as the card view's prepared frame.
    fn prepare_bound_for_cards(&mut self, entity: Entity, sprite: &Sprite, anchor: Anchor) {
        #[cfg(feature = "card_view")]
        let cards = self.cards.as_ref().is_some_and(|cards| cards.mode != crate::rendering::card_view::CardViewMode::Plane);
        #[cfg(not(feature = "card_view"))]
        let cards = false;
        if !cards {
            return;
        }
        let same = |raster: &Sprite| {
            raster.image == sprite.image && raster.rect == sprite.rect && raster.custom_size == sprite.custom_size
                && raster.flip_x == sprite.flip_x && raster.flip_y == sprite.flip_y && raster.color == sprite.color
                && raster.texture_atlas.as_ref().map(|atlas| (atlas.layout.id(), atlas.index))
                    == sprite.texture_atlas.as_ref().map(|atlas| (atlas.layout.id(), atlas.index))
        };
        match self.frames.get_mut(entity) {
            Ok((mut prepared, true)) => {
                if !same(&prepared.raster) || prepared.anchor != anchor {
                    *prepared = PreparedSpriteFrame { raster: sprite.clone(), anchor };
                }
            }
            Ok((_, false)) => {}
            Err(_) => {
                self.commands.entity(entity).try_insert((PreparedSpriteFrame { raster: sprite.clone(), anchor }, SampledSheetFrame));
            }
        }
    }

    fn prepare_for_cards(&mut self, entity: Entity, frame: &SheetFrame, mode: &SpriteImageMode) {
        if frame.page.is_none() {
            return;
        }
        if let Ok((mut prepared, true)) = self.frames.get_mut(entity) {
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
        } else if let Some(prepared) = frame.prepare(mode) {
            self.commands.entity(entity).try_insert((prepared, SampledSheetFrame));
        }
    }
}

#[cfg(all(test, feature = "card_view"))]
mod tests {
    use super::*;
    use crate::rendering::card_view::{CardViewMode, CardViewSettings};

    /// ⛔ A sheet with no page of its own (a single-page prop) gives a card
    /// view the cell its plane sprite draws, so the card reads no plane sprite.
    #[test]
    fn a_page_less_sheet_prepares_its_bound_cell_for_the_cards() {
        let mut app = App::new();
        let mut sprite = Sprite::from_color(Color::WHITE, Vec2::splat(12.0));
        sprite.flip_x = true;
        let entity = app.world_mut().spawn(sprite.clone()).id();
        app.insert_resource(CardViewSettings::for_game(CardViewMode::SideOn));
        app.add_systems(Update, move |mut scene: SheetFramePublication, sprites: Query<&Sprite>| {
            let sprite = sprites.get(entity).unwrap().clone();
            scene.prepare_bound_for_cards(entity, &sprite, Anchor::BOTTOM_CENTER);
        });
        app.update();
        let frame = app.world().get::<PreparedSpriteFrame>(entity).expect("a prepared frame for the cards");
        assert_eq!(frame.raster.custom_size, Some(Vec2::splat(12.0)));
        assert!(frame.raster.flip_x);
        assert_eq!(frame.anchor, Anchor::BOTTOM_CENTER);
        assert!(app.world().get::<SampledSheetFrame>(entity).is_some());

        // The plane view prepares nothing.
        let other = app.world_mut().spawn(sprite).id();
        app.insert_resource(CardViewSettings::for_game(CardViewMode::Plane));
        app.add_systems(Update, move |mut scene: SheetFramePublication, sprites: Query<&Sprite>| {
            let sprite = sprites.get(other).unwrap().clone();
            scene.prepare_bound_for_cards(other, &sprite, Anchor::CENTER);
        });
        app.update();
        assert!(app.world().get::<PreparedSpriteFrame>(other).is_none());
    }

    #[test]
    fn changing_to_the_plane_releases_the_prepared_sheet_frame() {
        let mut app = App::new();
        let entity = app.world_mut().spawn(PreparedSpriteFrame::colored(Color::BLACK, Vec2::ONE)).id();
        app.add_systems(Update, move |mut scene: SheetFramePublication| {
            let image = Handle::default();
            let layout = Handle::default();
            let frame = SheetFrame {
                page: Some((&image, &layout)),
                index: 0,
                crop: None,
                size: Some(Vec2::splat(16.0)),
                anchor: Some(Vec2::ZERO),
                flip_x: false,
                flip_y: false,
                color: Color::WHITE,
            };
            scene.publish(entity, &frame, &SpriteImageMode::Auto, true);
        });

        app.insert_resource(CardViewSettings::for_game(CardViewMode::Plane));
        app.update();
        assert!(app.world().get::<PreparedSpriteFrame>(entity).is_none());

        app.insert_resource(CardViewSettings::for_game(CardViewMode::SideOn));
        app.update();
        let frame = app.world().get::<PreparedSpriteFrame>(entity).unwrap();
        assert_eq!(frame.raster.custom_size, Some(Vec2::splat(16.0)));

        app.insert_resource(CardViewSettings::for_game(CardViewMode::Plane));
        app.update();
        assert!(app.world().get::<PreparedSpriteFrame>(entity).is_none());
        assert!(app.world().get::<SampledSheetFrame>(entity).is_none());
    }
}
