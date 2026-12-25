//! Generic over-hand visuals for wielded items.
//!
//! Simulation publishes [`HostileWieldedItemsView`] rows with an open item identity
//! and world-space hand/aim facts. A game registers presentation-only
//! [`WieldedItemVisualSpec`] rows in the App-local catalog; this renderer knows
//! no provider item names or asset paths.

use std::collections::BTreeMap;

use bevy::math::Vec2;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use super::sprite_frame::PreparedSpriteFrame;

use ambition_platformer2d_core::config::{world_to_bevy, WORLD_Z_PLAYER};
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_sim_view::HostileWieldedItemsView;
use ambition_platformer2d_shared_tangle::{body::geometry::ReachesFrom, lifecycle::PresentationOf};

/// Presentation-only description of one wielded item's over-hand sprite.
#[derive(Clone, Debug, PartialEq)]
pub struct WieldedItemVisualSpec {
    pub texture_path: String,
    pub source_rect: Rect,
    pub grip_px: Vec2,
    pub width_per_wielder_height: f32,
    pub z_bias: f32,
    pub entity_name: String,
}

impl WieldedItemVisualSpec {
    pub fn validate(&self) -> Result<(), &'static str> {
        let size = self.source_rect.size();
        if self.texture_path.trim().is_empty() {
            return Err("texture_path must not be empty");
        }
        if !size.is_finite() || size.x <= 0.0 || size.y <= 0.0 {
            return Err("source_rect must have finite positive width and height");
        }
        if !self.grip_px.is_finite() {
            return Err("grip_px must be finite");
        }
        if !self.width_per_wielder_height.is_finite() || self.width_per_wielder_height <= 0.0 {
            return Err("width_per_wielder_height must be finite and positive");
        }
        // Over the hand and within the body's band, so whatever hides the
        // body (a cart's near side, a pipe) hides the item in its hand.
        if !self.z_bias.is_finite() || self.z_bias.abs() >= super::BODY_DEPTH_BAND {
            return Err("z_bias must be finite and within the body depth band");
        }
        if self.entity_name.trim().is_empty() {
            return Err("entity_name must not be empty");
        }
        Ok(())
    }
}

/// App-local provider-authored map from held-item id to presentation spec.
#[derive(Resource, Clone, Debug, Default)]
pub struct WieldedItemVisualCatalog {
    specs: BTreeMap<String, WieldedItemVisualSpec>,
    /// The ids each content provider stated ([`Self::state`]), so a
    /// provider's next statement replaces exactly its own specs.
    stated: BTreeMap<String, Vec<String>>,
}

impl WieldedItemVisualCatalog {
    pub fn get(&self, item_id: &str) -> Option<&WieldedItemVisualSpec> {
        self.specs.get(item_id)
    }

    /// State `provider`'s specs: they replace what it stated before, and an
    /// id it no longer states is withdrawn. The catalog remembers which ids
    /// are `provider`'s, so the provider keeps no list of its own. An invalid
    /// spec, or an id another provider (or a plain registration) holds, is
    /// refused and nothing changes.
    pub fn state(&mut self, provider: &str, specs: BTreeMap<String, WieldedItemVisualSpec>) -> Result<(), String> {
        let previous = self.stated.get(provider).cloned().unwrap_or_default();
        for (item_id, spec) in &specs {
            spec.validate()
                .map_err(|message| format!("invalid wielded-item visual {item_id:?}: {message}"))?;
            if self.specs.contains_key(item_id) && !previous.contains(item_id) {
                return Err(format!("wielded-item visual {item_id:?} belongs to another provider"));
            }
        }
        for item_id in &previous {
            self.specs.remove(item_id);
        }
        self.stated.insert(provider.to_string(), specs.keys().cloned().collect());
        self.specs.extend(specs);
        Ok(())
    }

    /// Whether `provider` has stated specs into this catalog.
    pub fn states(&self, provider: &str) -> bool {
        self.stated.contains_key(provider)
    }

    fn register(&mut self, item_id: String, spec: WieldedItemVisualSpec) {
        assert!(
            !item_id.trim().is_empty(),
            "wielded-item visual id is empty"
        );
        spec.validate()
            .unwrap_or_else(|message| panic!("invalid wielded-item visual {item_id:?}: {message}"));
        if let Some(existing) = self.specs.get(&item_id) {
            assert_eq!(
                existing, &spec,
                "conflicting wielded-item visual registration for {item_id:?}",
            );
            return;
        }
        self.specs.insert(item_id, spec);
    }
}

/// Composition-time registration sugar for provider-owned wielded-item art.
pub trait WieldedItemVisualAppExt {
    fn register_wielded_item_visual(
        &mut self,
        item_id: impl Into<String>,
        spec: WieldedItemVisualSpec,
    ) -> &mut Self;

    /// State a content provider's specs as the app is built
    /// ([`WieldedItemVisualCatalog::state`]). A refusal is a composition
    /// mistake, and here it panics.
    fn state_wielded_item_visuals(&mut self, provider: &str, specs: BTreeMap<String, WieldedItemVisualSpec>) -> &mut Self;
}

impl WieldedItemVisualAppExt for App {
    fn register_wielded_item_visual(
        &mut self,
        item_id: impl Into<String>,
        spec: WieldedItemVisualSpec,
    ) -> &mut Self {
        self.init_resource::<WieldedItemVisualCatalog>();
        self.world_mut()
            .resource_mut::<WieldedItemVisualCatalog>()
            .register(item_id.into(), spec);
        self
    }

    fn state_wielded_item_visuals(&mut self, provider: &str, specs: BTreeMap<String, WieldedItemVisualSpec>) -> &mut Self {
        self.init_resource::<WieldedItemVisualCatalog>();
        if let Err(problem) = self.world_mut().resource_mut::<WieldedItemVisualCatalog>().state(provider, specs) {
            panic!("`{provider}`'s wielded item art: {problem}");
        }
        self
    }
}

#[derive(Component)]
pub struct WieldedItemVisual;

/// Which wielded item a drawn overlay shows: its holder, its live room and its
/// item. An overlay is updated in place while its key stays the same.
type DrawnKey = (
    ambition_sim_view::ItemHolder,
    ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
    String,
);

/// Keep the provider-authored wielded-item overlays equal to the sim read model.
///
/// An overlay whose holder, room and item stay the same is updated in place;
/// one whose row is gone is despawned. Despawning and spawning every overlay
/// every frame gave the same picture and two archetype moves per overlay per
/// frame (perf_probe, hub).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sync_wielded_item_visuals(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    // Each drawable is placed by the geometry of its own live room.
    rooms: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_core::RoomGeometry,
    >,
    active_session: Option<Res<ActiveSessionScope>>,
    catalog: Res<WieldedItemVisualCatalog>,
    wielded_items: Res<HostileWieldedItemsView>,
    // The hand of the pose each wielder draws (`posed_hand`).
    hands: super::posed_hand::PosedHands,
    mut existing: Query<
        (Entity, &mut PreparedSpriteFrame, &mut Sprite, &mut Anchor, &mut Transform, &mut ReachesFrom, Option<&mut super::posed_hand::HeldArtOf>),
        With<WieldedItemVisual>,
    >,
    mut textures: Local<BTreeMap<String, Handle<Image>>>,
    mut drawn: Local<Vec<(DrawnKey, Entity)>>,
) {
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        for (entity, ..) in &existing {
            commands.entity(entity).despawn();
        }
        drawn.clear();
        return;
    };
    let mut kept: Vec<(DrawnKey, Entity)> = Vec::new();

    for fact in &wielded_items.0 {
        let Some(spec) = catalog.get(&fact.item_id) else {
            continue;
        };
        // A wielder whose live room cannot be told is not drawn.
        let Some((room, world)) = fact.room.and_then(|room| Some((room, rooms.in_room(room)?))) else {
            continue;
        };
        let texture = textures
            .entry(spec.texture_path.clone())
            .or_insert_with(|| {
                ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content),
                    &asset_server,
                    "held-item",
                    spec.texture_path.clone(),
                )
            })
            .clone();
        let frame_size = spec.source_rect.size();
        let anchor_x_norm = (spec.grip_px.x - frame_size.x * 0.5) / frame_size.x;
        // Image pixels grow downward while Bevy anchor Y grows upward.
        let mut anchor_y_norm = -(spec.grip_px.y - frame_size.y * 0.5) / frame_size.y;

        let width = spec.width_per_wielder_height * fact.wielder_height;
        let render_size = Vec2::new(width, width * frame_size.y / frame_size.x);
        let hand_world = fact.support.as_ref().map_or(fact.hand_world, |support| support.geometry.anchor);
        let mut bevy_angle = dy_world_to_bevy_angle(
            fact.aim_world.x - hand_world.x,
            fact.aim_world.y - hand_world.y,
        );
        // Over the hand that holds it, wherever its body is drawn (a body
        // seated in a cart is drawn under the cart's near side, and the item
        // in its hand with it), also when the item is placed by its support.
        // A holder with no posed hand holds it at its own depth.
        let hand_z = hands
            .of(&fact.holder)
            .map(|posed| posed.z)
            .or_else(|| hands.root_z(&fact.holder))
            .unwrap_or(WORLD_Z_PLAYER);
        let mut translation = world_to_bevy(&world.0, hand_world, hand_z + spec.z_bias);

        let mut sprite = Sprite::from_image(texture);
        sprite.custom_size = Some(render_size);
        sprite.rect = Some(spec.source_rect.clone());
        // Keep the grip below the barrel when the gun points the other way.
        sprite.flip_y = fact.ranged && fact.aim_mirrored;
        // The art's own hand, in the frame that is drawn: the item is in it.
        // An item that fires still points at its target; one that does not
        // turns as the hand part turns, so a swing is the wielder's own row.
        if let Some(posed) = fact.support.is_none().then(|| hands.of(&fact.holder)).flatten() {
            translation.x = posed.at.x;
            translation.y = posed.at.y;
            if !fact.ranged {
                bevy_angle = posed.angle();
                // A mirrored body holds the mirror image of the item.
                sprite.flip_y = posed.mirrored;
            }
        }
        if sprite.flip_y {
            anchor_y_norm = -anchor_y_norm;
        }

        let frame = PreparedSpriteFrame {
            raster: sprite,
            anchor: Anchor(Vec2::new(anchor_x_norm, anchor_y_norm)),
        };
        let transform = Transform {
            translation,
            rotation: Quat::from_rotation_z(bevy_angle),
            scale: Vec3::ONE,
        };
        let art_root = super::posed_hand::HeldArtOf(hands.root(&fact.holder));
        let key: DrawnKey = (fact.holder.clone(), room, fact.item_id.clone());
        let reused = drawn
            .iter()
            .position(|(drawn_key, _)| *drawn_key == key)
            .map(|at| drawn.swap_remove(at).1)
            .filter(|entity| existing.contains(*entity));
        if let Some(entity) = reused {
            if let Ok((_, mut drawn, mut sprite, mut anchor, mut drawn_transform, mut root, art_of)) = existing.get_mut(entity) {
                root.set_if_neq(ReachesFrom(fact.pos));
                match art_of {
                    Some(mut art_of) => {
                        art_of.set_if_neq(art_root);
                    }
                    None => {
                        commands.entity(entity).insert(art_root);
                    }
                }
                // Write only a change: each write marks the component changed.
                if drawn.raster.image != frame.raster.image
                    || drawn.raster.custom_size != frame.raster.custom_size
                    || drawn.raster.rect != frame.raster.rect
                    || drawn.raster.flip_y != frame.raster.flip_y
                {
                    *sprite = frame.raster.clone();
                    drawn.raster = frame.raster;
                }
                if drawn.anchor != frame.anchor {
                    drawn.anchor = frame.anchor;
                    *anchor = drawn.anchor;
                }
                if *drawn_transform != transform {
                    *drawn_transform = transform;
                }
            }
            kept.push((key, entity));
            continue;
        }
        let entity = commands
            .spawn_session_scoped(
                session_scope.in_room(Some(room)),
                (frame.with_plane(), transform, ReachesFrom(fact.pos), PresentationOf(fact.holder.body), art_root, WieldedItemVisual, Name::new(spec.entity_name.clone())),
            )
            .id();
        kept.push((key, entity));
    }
    // Every overlay that no row kept: its row is gone, or a second row had the
    // same key.
    for (entity, ..) in &existing {
        if !kept.iter().any(|(_, kept_entity)| *kept_entity == entity) {
            commands.entity(entity).despawn();
        }
    }
    *drawn = kept;
}

/// Convert world-space aim deltas (+Y down) to a Bevy Z rotation (+Y up).
fn dy_world_to_bevy_angle(dx_world: f32, dy_world: f32) -> f32 {
    (-dy_world).atan2(dx_world)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(path: &str) -> WieldedItemVisualSpec {
        WieldedItemVisualSpec {
            texture_path: path.into(),
            source_rect: Rect::from_corners(Vec2::new(10.0, 20.0), Vec2::new(40.0, 30.0)),
            grip_px: Vec2::new(5.0, 6.0),
            width_per_wielder_height: 0.75,
            z_bias: 0.5,
            entity_name: "Test wielded item".into(),
        }
    }

    #[test]
    fn catalog_accepts_identical_registration_and_rejects_conflicts() {
        let mut app = App::new();
        app.register_wielded_item_visual("wand", spec("sprites/full/wand.png"));
        app.register_wielded_item_visual("wand", spec("sprites/full/wand.png"));
        assert_eq!(
            app.world()
                .resource::<WieldedItemVisualCatalog>()
                .get("wand")
                .expect("registered visual")
                .texture_path,
            "sprites/full/wand.png",
        );
    }

    #[test]
    #[should_panic(expected = "conflicting wielded-item visual registration")]
    fn catalog_rejects_conflicting_registration() {
        let mut app = App::new();
        app.register_wielded_item_visual("wand", spec("sprites/full/wand.png"));
        app.register_wielded_item_visual("wand", spec("sprites/full/other.png"));
    }

    #[test]
    #[should_panic(expected = "width_per_wielder_height must be finite and positive")]
    fn catalog_rejects_non_finite_geometry() {
        let mut invalid = spec("sprites/full/wand.png");
        invalid.width_per_wielder_height = f32::NAN;
        let mut app = App::new();
        app.register_wielded_item_visual("wand", invalid);
    }

    #[test]
    fn aim_along_positive_x_is_zero_angle() {
        let angle = dy_world_to_bevy_angle(1.0, 0.0);
        assert!(angle.abs() < 1.0e-6, "got {angle}");
    }

    #[test]
    fn aim_along_negative_y_world_is_quarter_turn_up_in_bevy() {
        let angle = dy_world_to_bevy_angle(0.0, -1.0);
        assert!(
            (angle - std::f32::consts::FRAC_PI_2).abs() < 1.0e-5,
            "got {angle}",
        );
    }
}
