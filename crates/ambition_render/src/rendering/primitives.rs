//! Visual marker components, scene entity registry, color/z helpers,
//! and the small `spawn_world_label` utility.

use ambition_platformer2d_core as ae;
use bevy::prelude::*;

use ambition_platformer2d_core::config::{
    world_to_bevy, WORLD_Z_BLOCK, WORLD_Z_DUMMY, WORLD_Z_PLAYER,
};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::{SessionSpawnScope, SpawnSessionScopedExt};

// Runtime-owned room lifecycle markers, re-exported so existing
// `presentation::rendering::RoomVisual` call sites still resolve. The
// canonical home is `ambition_platformer2d_shared_tangle::lifecycle`
// (content-free, so sim systems can tag visuals without importing
// presentation).
pub use ambition_platformer2d_shared_tangle::lifecycle::{
    LoadingZoneVisual, PlayerVisual, RoomScopedEntity, RoomVisual, WorldSprite,
};

/// Text placed in the world and drawn by both outputs.
#[derive(Component, Default)]
pub struct WorldText;

/// Standing-stance render size of the textured player sprite, recorded when
/// the sprite is built. The crouch squash in `sync_visuals` uses it to scale
/// the sprite vertically to the current `body_mode` height with the feet
/// planted. The anchor is normalized, so a proportional squash keeps the feet
/// aligned without re-anchoring.
///
/// HACK(crouch-sprite-row): the robot sheet has no Crouching row yet, so the
/// standing pose is squashed as a placeholder. When the generator emits real
/// Crouch, Crawl, and MorphBall rows, remove this baseline and the squash
/// branch in `sync_visuals`.
#[derive(Component, Clone, Copy, Debug)]
pub struct PlayerSpriteBaseline {
    pub standing_render: Vec2,
    pub standing_collision: Vec2,
}

#[derive(Component)]
pub struct HudText;

/// Marker for the quest-log panel. Separate from `HudText`, so the quest list
/// has its own UI surface (top-right). Updated by `update_quest_panel`.
#[derive(Component)]
pub struct QuestPanelText;

/// Marker for an encounter-driven lock-wall block visual. The encounter
/// system inserts `Block::solid` entries named `lockwall:<encounter_id>` into
/// `world.blocks` while the encounter runs. `sync_lock_wall_visuals` keeps one
/// entity per matching block (spawn on first sight, despawn on removal).
/// `block_name` is the full name, so concurrent encounters do not collide.
#[derive(Component, Clone, Debug)]
pub struct LockWallVisual {
    pub block_name: String,
    /// The middle of the wall in its room: where the sound of it is.
    pub centre: ambition_platformer2d_core::Vec2,
    /// The look the wall names, while it is drawn with the tile because that
    /// look's sheet was not loaded yet: it is drawn again with its look when
    /// the sheet comes.
    pub awaits_look: Option<String>,
}

/// Marker with an authored block visual's name, so a mid-run removal of that
/// block (the collision overlay's `removed_block_names`, for example a broken
/// brick) can find and hide its sprite. `spawn_block` tags every block
/// visual; `sync_removed_block_visuals` reconciles them against the overlay.
/// `block_name` is the authored [`Block::name`](ambition_platformer2d_core::Block),
/// the same key `removed_block_names` carries.
#[derive(Component, Clone, Debug)]
#[require(WorldSprite)]
pub struct BlockVisual {
    pub block_name: String,
    /// Durable geometry identity. `block_name` is the label the removal
    /// reconciler matches; this is what a contact names. Both are kept, as
    /// in `ae::Block`.
    pub geo_id: ambition_platformer2d_core::GeoId,
}

/// This visual's art, chosen by the game instead of by its kind.
///
/// A room visual resolves its art from its kind alone
/// (`block_tile_sprite(Solid) -> SolidTile`, a `Door` zone ->
/// DoorZone`), so a bonus block, a used bonus block, and a wall would share
/// one texture, and every door would be one door. `art_color` can only say
/// "no art yet" (a flat quad). The identity can also change during play (a
/// `?` block becomes a used block), which a spawn-time field on `ae::Block`
/// cannot express.
///
/// It applies to each visual that has a `BoundEntitySprite`: a block, a door.
///
/// Presentation only. Collision never reads it, like `art_color`.
#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub struct EntityArt(pub ambition_sprite_sheet::game_assets::EntitySprite);

#[derive(Component)]
#[require(WorldSprite)]
pub struct FeatureVisual {
    pub id: String,
}

/// The sheet row a prop plays instead of its idle row: the game's say, on a
/// [`PropVisual`]. A prop is otherwise idle-only (`animate_props`), which a
/// prop with a life of its own (a monitor that breaks) cannot be. Presentation
/// only, so a game derives it from its state every frame and a rewind takes the
/// look back with the state. The request plays on the sheet's own clock and
/// holds its last frame; `CharacterAnimator::clip_finished` says when.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct PropClip(pub ambition_sim_view::ClipRequest);

/// The colour a [`PropVisual`] is drawn with, in place of white: a breakable
/// that takes hits darkens toward the break. Presentation only; its owner
/// writes it from the state every frame.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct PropTint(pub Color);

/// The prepared texture mesh supplies damage presentation.
#[derive(Component, Default)]
pub struct GeneratedDamage;

/// Marker for sprites spawned from `RoomSpec.props`. Prop animation (idle row
/// tick) runs on `With<PropVisual>`, so the engine needs no feature entity for
/// the prop. `Without<PortalSprite>` leaves the gate ring and gate portal to
/// the portal systems.
#[derive(Component, Clone, Debug)]
#[require(Visibility)]
#[require(WorldSprite)]
pub struct PropVisual {
    /// LDtk iid — for debug overlay + future save-key joins.
    #[allow(dead_code)]
    pub id: String,
    /// Registry key the sprite was looked up under.
    pub kind: String,
    pub name: String,
    pub size: Vec2,
    /// The authored [`PropDraw`], kept like `size`: the sprite is rebuilt on a
    /// `GameAssets` change, and a rebuild without it would revert a world-built
    /// prop to character sizing.
    pub draw: ambition_platformer2d_world::rooms::PropDraw,
    /// The authored mirrors, carried for the same reason.
    pub flip_x: bool,
    pub flip_y: bool,
}

/// The world flags while which a prop is drawn (`PropSpec::present_when`).
/// Such a prop is spawned hidden, and [`super::world::show_props_by_their_flags`]
/// shows it.
#[derive(Component, Clone, Debug)]
pub struct PropPresence {
    pub when: ambition_platformer2d_world::placements::PresenceCondition,
    /// The prop's place along x, in the room: a signal is for the trains there.
    pub x: f32,
}

/// Distance from the play plane for a world sprite. Positive is toward the camera.
#[derive(Component, Clone, Copy, Debug)]
pub struct SpatialSceneryDepth(pub f32);

/// Tag on the portal and gate-ring visuals so `animate_characters` and
/// `animate_props` skip them. Otherwise the generic animator sets `Idle`
/// every frame and overrides the row the gate-portal systems request from
/// `ShutterPhase`. Those systems own these entities' animator request,
/// frame tick, and atlas index.
#[derive(Component, Clone, Copy, Debug)]
pub struct PortalSprite;

/// Where a block of `kind` draws. A block is the room's ground, under its
/// scenery: room art may be drawn over its walls. A hazard block hurts, so it
/// draws where a hazard feature does, over the scenery (the reason
/// [`feature_z`] gives).
pub(super) const fn block_z(kind: ae::BlockKind) -> f32 {
    match kind {
        ae::BlockKind::Hazard => feature_z(FeatureVisualKind::Hazard),
        _ => WORLD_Z_BLOCK,
    }
}

pub fn block_color(kind: ae::BlockKind) -> Color {
    match kind {
        ae::BlockKind::Solid => Color::srgba(0.25, 0.28, 0.36, 1.0),
        ae::BlockKind::BlinkWall {
            tier: ae::BlinkWallTier::Soft,
        } => Color::srgba(0.32, 0.20, 0.72, 0.88),
        ae::BlockKind::BlinkWall {
            tier: ae::BlinkWallTier::Hard,
        } => Color::srgba(0.52, 0.14, 0.80, 0.96),
        ae::BlockKind::OneWay => Color::srgba(0.36, 0.43, 0.62, 0.92),
        // Fully transparent: a barrier is an object that draws itself (a crate
        // has its own sprite), so its block has no fill.
        ae::BlockKind::Barrier => Color::srgba(0.0, 0.0, 0.0, 0.0),
        // Fully transparent: this is the in-game fill, and a tinted hidden
        // block would reveal its secret. A game that wants it seen once found
        // changes its art (Mary-O swaps to the spent tile).
        ae::BlockKind::BonkOnly => Color::srgba(0.0, 0.0, 0.0, 0.0),
        ae::BlockKind::Hazard => Color::srgba(0.96, 0.18, 0.26, 0.92),
        ae::BlockKind::PogoOrb => Color::srgba(0.30, 0.95, 0.64, 0.95),
        ae::BlockKind::Rebound { .. } => Color::srgba(1.0, 0.60, 0.20, 0.95),
    }
}

/// The portal band (a portal's line and label, then the exit slices of the
/// bodies in it) is over all of a room's art and under the play drawn on it.
#[cfg(feature = "portal_render")]
const _: () = {
    use ambition_portal2d_presentation::{PORTAL_EXIT_COPY_TOP, PORTAL_FRAME_Z};
    assert!(PORTAL_FRAME_Z > super::door_lock_visuals::DOOR_LOCK_Z, "room art hides a portal's line");
    assert!(PORTAL_FRAME_Z > feature_z(FeatureVisualKind::Breakable), "a breakable hides a portal's line");
    assert!(PORTAL_EXIT_COPY_TOP < feature_z(FeatureVisualKind::Hazard), "a portal's line is over the play");
};

/// Switch on-colour (green: encounter cleared). Used instead of
/// `feature_color` when `FeatureView::switch_on` is true.
pub fn switch_on_color() -> Color {
    Color::srgba(0.20, 0.90, 0.30, 1.0)
}

/// Where a feature of `kind` draws. Every kind draws over the room's
/// scenery (`world::SCENERY_Z_FRONT`), its doors and its climbables: room art
/// drawn across the play hid the scullery's rolling pin, and would hide a
/// breakable wall, which is collision (Jon, 2026-12-21). A hazard or a
/// breakable still draws under the switches, chests, pickups and actors.
pub(super) const fn feature_z(kind: FeatureVisualKind) -> f32 {
    match kind {
        FeatureVisualKind::Hazard => WORLD_Z_DUMMY + 1.5,
        // Its debris draws 0.2 under it, still over the scenery.
        FeatureVisualKind::Breakable => WORLD_Z_DUMMY + 1.25,
        FeatureVisualKind::Pickup => WORLD_Z_DUMMY + 4.0,
        FeatureVisualKind::Chest => WORLD_Z_DUMMY + 3.0,
        FeatureVisualKind::Switch => WORLD_Z_DUMMY + 2.0,
        // One z for every actor in a plane. Draw order between actors comes
        // from a real signal, the body's depth plane (`feature_z_in_plane`),
        // not the visual kind. In front of the room's furniture: a ninja or a
        // dog that stands at a chest, a switch or a pickup is seen in front of
        // it (Jon 2026-11-12).
        FeatureVisualKind::Actor => WORLD_Z_DUMMY + 5.0,
    }
}

/// How far back a dead body is drawn from a living one: under the chests and
/// the pickups, over the switches. A boss's chest falls where the boss first
/// stood, and one that dies there lay over its own reward.
pub(super) const CORPSE_DEPTH: f32 =
    feature_z(FeatureVisualKind::Chest) - feature_z(FeatureVisualKind::Actor) - OCCURRENCE_SPAN - OCCURRENCE_DEPTH_STEP;

/// How far one depth plane steps a body's z. A plane behind the playable one
/// (`ae::DepthPlane::BEHIND`, the giant gnu) draws under every actor in it (the
/// scholar on its shoulders, its own fists) and still over the limb trail
/// (`WORLD_Z_DUMMY + 0.5`), so a fist's trail comes out from behind the body.
pub(super) const DEPTH_PLANE_Z_STEP: f32 = 0.4;

/// How far apart two bodies of one layer are drawn: more than a body's own
/// parts spread over (`SLOT_DEPTH_STEP` a part), so two overlapping bodies
/// at one z are two order blocks and their parts never interleave.
pub(super) const OCCURRENCE_DEPTH_STEP: f32 = 0.01;
/// How many such steps a layer has. The span stays inside a depth plane, and
/// a body's flash (+1.5) still stays under an enclosure (`BODY_DEPTH_BAND`).
const OCCURRENCE_TIES: u64 = 16;
/// Reserve a block above ordinary bodies and their riders for a captive.
const CAPTIVE_TIE: u64 = OCCURRENCE_TIES + 1;
/// The most a tie raises a body. An overlay drawn over every body of a layer
/// (the bubble shield) is drawn above this.
pub(crate) const OCCURRENCE_SPAN: f32 = (CAPTIVE_TIE + 2) as f32 * OCCURRENCE_DEPTH_STEP;
const _: () = assert!(2.0 * OCCURRENCE_SPAN < DEPTH_PLANE_Z_STEP);
const _: () = assert!(1.5 + OCCURRENCE_SPAN < super::BODY_DEPTH_BAND);

/// Place a body in a depth band from its published order block.
pub(super) fn order_block_tie(order: ambition_sim_view::OrderBlock) -> f32 {
    let tie = if order.captive { CAPTIVE_TIE } else { order.body.unwrap_or_default() % OCCURRENCE_TIES };
    (tie + u64::from(order.seat)) as f32 * OCCURRENCE_DEPTH_STEP
}

/// A feature's z: its kind's layer, stepped back by its depth plane.
pub(super) fn feature_z_in_plane(kind: FeatureVisualKind, plane: ae::DepthPlane) -> f32 {
    feature_z(kind) + DEPTH_PLANE_Z_STEP * f32::from(plane.0)
}

/// Placeholder rectangle colour for a feature with no bound sprite. For an
/// actor the tint changes with the fighting state (`fighting` = engaged): a
/// fighting actor reads warmer. `fighting` is ignored for other kinds.
pub(super) fn feature_color(kind: FeatureVisualKind, fighting: bool, flash: bool) -> Color {
    if flash {
        return Color::srgba(1.0, 1.0, 1.0, 1.0);
    }
    match kind {
        FeatureVisualKind::Hazard => Color::srgba(0.98, 0.12, 0.22, 0.94),
        FeatureVisualKind::Actor => {
            if fighting {
                Color::srgba(0.93, 0.34, 0.28, 0.96)
            } else {
                Color::srgba(0.42, 0.78, 1.0, 0.96)
            }
        }
        FeatureVisualKind::Breakable => Color::srgba(0.62, 0.42, 0.24, 0.96),
        FeatureVisualKind::Chest => Color::srgba(1.0, 0.74, 0.22, 0.96),
        FeatureVisualKind::Pickup => Color::srgba(0.42, 1.0, 0.74, 0.96),
        // Default off-state colour for switches (red: encounter armed).
        // `sync_visuals` applies the on-state colour from
        // `FeatureView::switch_on`.
        FeatureVisualKind::Switch => Color::srgba(0.95, 0.18, 0.18, 1.0),
    }
}

/// Colour of a static world label at full opacity. The placement pass
/// ([`super::label_layout`]) is the only writer of the rendered `TextColor`
/// and needs the unfaded value to fade from.
pub(super) const WORLD_LABEL_COLOR: Color = Color::srgba(0.86, 0.94, 1.0, 0.94);

/// A static label has the dark edge of a nameplate: pale words on a pale sky or
/// wall cannot be read without it. A room look replaces the whole style.
const WORLD_LABEL_STYLE: super::label_layout::WorldLabelStyle =
    super::label_layout::WorldLabelStyle::outlined(WORLD_LABEL_COLOR, Color::srgba(0.0, 0.0, 0.0, 0.72), 0.9);

/// Spawn one static world-space label.
///
/// `owner_id` must be unique across every label family: the placement pass
/// keys its layout by it. Callers prefix static labels (`signage:`,
/// `fixture:`) so they never collide with a nameplate's bare feature or zone
/// id.
pub(super) fn spawn_world_label(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    owner_id: impl Into<String>,
    family: super::label_layout::WorldLabelFamily,
    pos: ae::Vec2,
    text: &str,
    font_size: f32,
    bounds: Option<Rect>,
    ink: Option<ambition_sprite_sheet::prop_sheets::SignInk>,
) -> Entity {
    use ambition_sprite_sheet::prop_sheets::SignInk;
    use super::label_layout::WorldLabelStyle;
    let style = match ink {
        Some(SignInk::Chalk) => WorldLabelStyle::plain(Color::srgb(0.91, 0.94, 0.88)),
        Some(SignInk::DarkPaint) => WorldLabelStyle::plain(Color::srgb(0.14, 0.09, 0.06)),
        Some(SignInk::LightPaint) => WorldLabelStyle::plain(Color::srgb(1.0, 0.94, 0.76)),
        None => WORLD_LABEL_STYLE,
    };
    let z = match family {
        // Sign text is above the board face and below an actor that walks in front of it.
        super::label_layout::WorldLabelFamily::Signage => super::world::SCENERY_Z_FRONT + 0.05,
        _ => WORLD_Z_PLAYER + 8.0,
    };
    let anchor = world_to_bevy(world, pos, z);
    let mut label = super::label_layout::WorldLabel::new(owner_id, family, anchor)
        .with_style(style);
    label.bounds = bounds;
    commands.spawn_session_scoped(
        session_scope,
        (
            Text2d::new(text.to_string()),
            TextFont {
                font_size: FontSize::Px(font_size),
                ..default()
            },
            TextColor(style.text),
            Transform::from_translation(anchor),
            Name::new(format!("World label: {text}")),
            RoomVisual,
            label,
            // Room load has no view in scope, so this label is spawned unkeyed
            // and the per-view mirror (`per_view`) gives it to the lowest view
            // that frames its room and copies it to the others. In a one-view
            // game this is the only entity.
            super::label_layout::StaticWorldLabel,
        ),
    )
    .id()
}


#[cfg(test)]
mod actor_band_tests {
    use super::*;
    use crate::rendering::label_layout::{WorldLabel, WorldLabelFamily};

    #[test]
    fn authored_sign_text_draws_between_scenery_and_actors() {
        let mut app = App::new();
        app.add_systems(Startup, |mut commands: Commands| {
            let room = ae::World::new("lane", ae::Vec2::splat(1024.0), ae::Vec2::ZERO, Vec::new());
            spawn_world_label(
                &mut commands,
                SessionSpawnScope::UNSCOPED,
                &room,
                "survey station",
                WorldLabelFamily::Signage,
                ae::Vec2::splat(64.0),
                "MIND THE TRIPOD",
                14.0,
                None,
                None,
            );
        });
        app.update();

        let world = app.world_mut();
        let mut labels = world.query::<(&WorldLabel, &Transform)>();
        let (label, transform) = labels.single(world).unwrap();
        let sign_z = transform.translation.z;
        assert_eq!(sign_z, label.anchor.z);
        assert!(sign_z > crate::rendering::world::SCENERY_Z_FRONT);
        assert!(sign_z < feature_z_in_plane(FeatureVisualKind::Actor, ae::DepthPlane::PLAYABLE));
    }

    /// Every feature kind stays inside the z band its offset names.
    ///
    /// `feature_z` adds an offset to a datum: `WORLD_Z_DUMMY + 4.0` for a
    /// pickup. An offset of 10.0 or more would draw above the whole actor band.
    ///
    /// The match is exhaustive on purpose: a new `FeatureVisualKind` fails to
    /// compile here (E0004) until someone places it in a band.
    #[test]
    fn every_feature_kind_stays_inside_the_band_its_offset_names() {
        let dummy = ambition_platformer2d_core::config::WORLD_Z_DUMMY;
        let player = ambition_platformer2d_core::config::WORLD_Z_PLAYER;

        for kind in [
            FeatureVisualKind::Actor,
            FeatureVisualKind::Hazard,
            FeatureVisualKind::Breakable,
            FeatureVisualKind::Chest,
            FeatureVisualKind::Pickup,
            FeatureVisualKind::Switch,
        ] {
            // No `_` arm: a new kind is a compile error until it is placed.
            let (band_name, floor, ceiling) = match kind {
                FeatureVisualKind::Hazard
                | FeatureVisualKind::Breakable
                | FeatureVisualKind::Actor
                | FeatureVisualKind::Chest
                | FeatureVisualKind::Pickup
                | FeatureVisualKind::Switch => ("the DUMMY band", dummy, player),
            };
            let z = feature_z(kind);
            assert!(
                z >= floor && z < ceiling,
                "{kind:?} draws at {z}, outside {band_name} [{floor}, {ceiling}). \
                 An offset that overruns its band puts the kind in the NEXT one, \
                 where it draws over things it should sit behind — and the line \
                 that does it looks as reasonable as every other arm of `feature_z`."
            );
        }
    }

    /// A feature is play: the room's art never hides it. Scenery drawn across
    /// the play hid the scullery's rolling pin (2026-12-21), and a breakable
    /// under it is collision nobody can see. Every kind, and the debris a
    /// breakable throws (0.2 under it), draws over the scenery, its doors,
    /// its climbables and its door locks.
    #[test]
    fn every_feature_kind_draws_over_the_rooms_scenery() {
        let lock = crate::rendering::door_lock_visuals::DOOR_LOCK_Z;
        for kind in [
            FeatureVisualKind::Actor,
            FeatureVisualKind::Hazard,
            FeatureVisualKind::Breakable,
            FeatureVisualKind::Chest,
            FeatureVisualKind::Pickup,
            FeatureVisualKind::Switch,
        ] {
            let z = feature_z(kind);
            assert!(z - 0.2 > lock, "{kind:?} draws at {z}: the room's scenery (to {lock}) hides it");
        }
        let spikes = block_z(ae::BlockKind::Hazard);
        assert!(spikes > lock, "a hazard block draws at {spikes}: the room's scenery (to {lock}) hides it");
        assert!(block_z(ae::BlockKind::Solid) < crate::rendering::world::SCENERY_Z_FRONT);
    }

    #[test]
    fn every_actor_draws_strictly_above_the_shared_world_datum() {
        let datum = ambition_platformer2d_core::config::WORLD_Z_DUMMY;
        let actor = feature_z(FeatureVisualKind::Actor);
        assert!(
            actor > datum,
            "the actor draw z ({actor}) is not above WORLD_Z_DUMMY ({datum})"
        );
    }
}
