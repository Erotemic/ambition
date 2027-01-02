//! Static world-visual spawning: blocks, water/climbable regions,
//! grid lines, loading-zone overlays, and authored `RoomObject`s.
//! `spawn_room_visuals` is the entry point called once per room
//! load.

mod crowd;

use ambition_entity_catalog::prop_appearance::PropAppearance;
use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::AabbExt;
#[cfg(feature = "portal_render")]
use ambition_portal2d_presentation::PortalFixedScenery;
use ambition_sprite_fx::subdivision::TexturedMesh;
use bevy::asset::RenderAssetUsages;
use bevy::math::Vec2 as BVec2;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::sprite_render::ColorMaterial;
use super::planar_mesh::PreparedPlanarMesh;
use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};
use ambition_sprite_sheet::game_assets::{EntitySprite, ParallaxTheme};
use ambition_platformer2d_world::game_look::{Look, SceneryTint};
use ambition_sprite_sheet::prop_sheets::{PropSheets, draw_geometry as prop_sprite_geometry};

use super::label_layout::WorldLabelFamily;
use super::nameplates::DoorNameplateSource;
use super::primitives::{
    block_color, block_z, feature_color, feature_z, spawn_world_label, EntityArt, BlockVisual, FeatureVisual,
    LockWallVisual, PropVisual, RoomVisual, SpatialSceneryDepth, WorldSprite,
};
use ambition_platformer2d_core::config::{world_to_bevy, GRID_STEP, WORLD_Z_BLOCK, WORLD_Z_DUMMY, WORLD_Z_PLAYER};
use ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt,
};
use ambition_platformer2d_world::rooms::{LoadingZone, LoadingZoneActivation, PropDraw, PropSpec, ZoneWay};
use ambition_sprite_sheet::character::{
    build_character_presentation, build_character_presentation_with_render_size,
    CharacterAnimator,
};
use ambition_sprite_sheet::game_assets::{self, entity_sprite, entity_sprite_or_color, GameAssets};

/// Marks that one live room's static visuals are spawned. It is stamped with
/// its room and is a [`RoomVisual`], so it retires with the room's other
/// visuals.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PresentedRoomVisuals;

/// Give each live room its static visuals, stamped with that room.
///
/// The marker is the memo, and it is in the world: a live room with no marker
/// has no visuals. So a room opened beside another live room is drawn, a room
/// that replaces another (a crossing, a reset) is drawn again after the
/// retirement takes the old visuals, and a retirement takes only the visuals
/// of the room that retires (`InRoomInstance::leaves_with`).
pub fn present_live_room_visuals(
    mut commands: Commands,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    presented: Query<
        &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance,
        With<PresentedRoomVisuals>,
    >,
    mut assets: Option<ResMut<GameAssets>>,
    asset_server: Option<Res<AssetServer>>,
    catalog: Option<Res<ambition_asset_manager::platformer_assets::Platformer2dAssetCatalog>>,
    prop_sheets: Option<Res<PropSheets>>,
    scenery: Look<SceneryTint>,
    crowds: Look<ambition_platformer2d_world::game_look::CrowdLook>,
    drawn: Query<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance, With<crowd::PresentedCrowd>>,
    mut demand: Option<ResMut<ambition_characters::load_demand::CharacterLoadDemand>>,
    sprites: Option<Res<ambition_sprite_sheet::SpriteContent>>,
    active_session: Option<Res<ActiveSessionScope>>,
) {
    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };
    for (room, definition) in rooms.live_rooms() {
        if let Some(crowd) = crowds.stated_in(room)
            .filter(|_| !drawn.iter().any(|stamp| stamp.0 == room))
        {
            if let Some(sheet) = assets.as_ref().and_then(|a| a.characters.sheet(&crowd.profile)) {
                crowd::spawn(&mut commands, session_scope.in_room(Some(room)),
                    &rooms.rooms().spec(definition).world, crowd, sheet);
            } else if let Some(demand) = demand.as_deref_mut() {
                demand.request(&crowd.profile);
            }
        }
        if presented.iter().any(|stamp| stamp.0 == room) {
            continue;
        }
        let scope = session_scope.in_room(Some(room));
        let spec = rooms.rooms().spec(definition);
        if let (Some(assets), Some(catalog), Some(server)) = (assets.as_deref_mut(), catalog.as_deref(), asset_server.as_deref()) {
            if !spec.world.water_regions.is_empty() {
                game_assets::ensure_room_liquid_motion(assets, catalog, server, &spec.metadata, &spec.world.water_regions);
            }
            for skin in spec.door_skins().chain(spec.look_zone_terrains()).filter_map(ParallaxTheme::from_key) {
                if !assets.room_dressing.attempted(skin) {
                    assets.room_dressing.ensure_theme_loaded(catalog, server, skin);
                }
            }
        }
        spawn_room_visuals(
            &mut commands,
            scope,
            spec,
            &|zone| rooms.rooms().way_of(definition, zone),
            assets.as_deref(),
            prop_sheets.as_deref(),
            sprites.as_deref(),
            scenery.of_room(room),
        );
        commands.spawn_session_scoped(
            scope,
            (PresentedRoomVisuals, RoomVisual, Name::new("presented room visuals")),
        );
    }
}

/// Draw a body that lies in a room which did not author it: a character
/// on a journey, or one put down in another room (its occurrence row says
/// where it is). The room's own load pass draws only the placements of that
/// room, so its view would wear the unclaimed-body placeholder. The record
/// is found in the room that authored it and drawn as that room draws it,
/// in the live room of the view.
pub fn present_visiting_bodies(
    mut commands: Commands,
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    views: Res<ambition_sim_view::FeatureViewIndex>,
    drawn: Query<(&FeatureVisual, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>)>,
    assets: Option<Res<GameAssets>>,
    active_session: Option<Res<ActiveSessionScope>>,
) {
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    let known: bevy::platform::collections::HashSet<_> =
        drawn.iter().map(|(visual, room)| (room.map(|room| room.0), visual.id.as_str())).collect();
    for (id, view) in views.iter() {
        if view.kind != FeatureVisualKind::Actor || known.contains(&(view.room, id)) {
            continue;
        }
        let Some(room) = view.room else { continue };
        let Some(definition) = rooms.definition_in(room) else { continue };
        let here = rooms.rooms().spec(definition);
        if here.placements.iter().any(|record| record.id.as_str() == id) {
            continue;
        }
        let Some((record, interactable)) = rooms.rooms().rooms().iter().find_map(|home| {
            home.placements.iter().find(|record| record.id.as_str() == id).and_then(|record| match &record.schema {
                ambition_entity_catalog::placements::PlacementSchema::Interactable(interactable) => Some((record, interactable)),
                _ => None,
            })
        }) else {
            continue;
        };
        let authored = ambition_platformer2d_world::rooms::Authored {
            id: record.id.as_str().to_string(),
            name: record.name.clone(),
            aabb: ae::Aabb::new(view.pos, record.aabb.half_size()),
            payload: interactable.clone(),
        };
        spawn_authored_interactable(&mut commands, session_scope.in_room(Some(room)), &here.world, &authored, assets.as_deref());
    }
}

fn footprint_of(aabb: ae::Aabb) -> super::painted_tiles::PaintFootprint {
    let (min, size) = (aabb.center() - aabb.half_size(), aabb.half_size() * 2.0);
    super::painted_tiles::PaintFootprint::new(super::painted_tiles::FootprintShape::Rect {
        min: BVec2::new(min.x, min.y),
        size: BVec2::new(size.x, size.y),
    })
}

/// Let the paint of the room take over `visual` when `block` is plain ground:
/// one with a colour of its own or the art of a lock wall keeps its look.
fn give_footprint(commands: &mut Commands, visual: Entity, block: &ae::Block) {
    if matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay)
        && block.art_color.is_none()
        && !is_lock_wall_block(&block.name)
    {
        commands.entity(visual).insert(footprint_of(block.aabb));
    }
}

#[derive(Clone, Copy, Default)]
struct PropResponse {
    active: bool,
    control_x: Option<f32>,
}

/// A switch can work a prop across the room. An unrelated placement can
/// stand in front of a wall or a poster without making it usable.
fn responsive_props(
    room: &ambition_platformer2d_world::rooms::RoomSpec,
    sheets: &PropSheets,
    sprites: Option<&ambition_sprite_sheet::SpriteContent>,
) -> Vec<PropResponse> {
    use ambition_entity_catalog::placements::{InteractionKindSpec, PlacementSchema};
    use ambition_platformer2d_world::rooms::LoadingZonePresentation;

    let mut active = vec![PropResponse::default(); room.props.len()];
    for record in &room.placements {
        let PlacementSchema::Interactable(action) = &record.schema else { continue };
        if let Some(name) = &action.prop {
            for (i, prop) in room.props.iter().enumerate() {
                if prop.name == *name {
                    active[i].active = true;
                    let at = record.aabb.center();
                    if prop.holds(at) {
                        active[i].control_x = Some(at.x);
                    }
                }
            }
        } else if matches!(&action.kind, InteractionKindSpec::Custom(key) if key.starts_with("switch:")) {
            let at = record.aabb.center();
            if let Some(i) = room.props.iter().position(|prop|
                prop.holds(at) && sheets.control_among([prop.kind.as_str()]).is_some())
            {
                active[i].active = true;
                active[i].control_x = Some(at.x);
            }
        }
    }
    // A door, shrine or light can share its picture with a prop. Select
    // the fixture and leave the background behind it in shade.
    let doors = room.loading_zones.iter().filter(|zone| zone.activation == LoadingZoneActivation::Door
        && matches!(zone.presentation, LoadingZonePresentation::SceneArt));
    let fixtures = doors.map(|zone| zone.aabb.center())
        .chain(room.shrines.iter().map(|shrine| shrine.pos))
        .chain(room.lights.iter().map(|source| source.payload.position));
    for point in fixtures {
        if let Some((index, _)) = room.props.iter().enumerate()
            .filter(|(_, prop)| !sheets.is_backdrop(&prop.kind) && prop.holds(point))
            .min_by(|(_, a), (_, b)| (a.size.x * a.size.y).total_cmp(&(b.size.x * b.size.y)))
        {
            active[index].active = true;
        }
    }
    // A sheet can have contact points even on a copy with no action.
    // They protect the tint but do not identify a local control.
    // Use a cue where another copy of the same art is scenery. A remote
    // switch can light its target, but the target has no local control.
    if active.iter().any(|response| response.control_x.is_some()) {
        let scenery: std::collections::BTreeSet<_> = room.props.iter().zip(&active)
            .filter(|(_, response)| !response.active)
            .map(|(prop, _)| prop.kind.as_str()).collect();
        for (prop, response) in room.props.iter().zip(&mut active) {
            if !scenery.contains(prop.kind.as_str()) {
                response.control_x = None;
            }
        }
    }
    if let Some(sprites) = sprites {
        let mut contacts = std::collections::BTreeMap::new();
        for (i, prop) in room.props.iter().enumerate() {
            active[i].active |= *contacts.entry(prop.kind.as_str())
                .or_insert_with(|| sheets.has_body_contact(sprites, &prop.kind));
        }
    }
    active
}

pub fn spawn_room_visuals(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    spec: &ambition_platformer2d_world::rooms::RoomSpec,
    // Which way each of its zones goes, by zone id: a one-way door is drawn
    // as one.
    way_of: &dyn Fn(&str) -> ZoneWay,
    assets: Option<&GameAssets>,
    prop_sheets: Option<&PropSheets>,
    sprites: Option<&ambition_sprite_sheet::SpriteContent>,
    scenery: SceneryTint,
) {
    let world = &spec.world;
    commands.spawn_session_scoped(
        session_scope,
        (
            RoomGrid(world.size),
            Transform::from_xyz(0.0, 0.0, -20.0),
            Visibility::Inherited,
            RoomVisual,
            Name::new("Room grid"),
        ),
    );
    // The theme the room names: its blocks take the terrain skin of it. A
    // room with a look of its own (a `palette`) has a skin too: the look is
    // drawn over published art, so the room keeps its look with each shader
    // off.
    let theme = ambition_sprite_sheet::game_assets::ParallaxTheme::named_by_room_metadata(&spec.metadata);
    // What stands in a look zone takes the zone's theme, as the blocks do.
    let look_at = |at: ae::Vec2| {
        ambition_platformer2d_world::rooms::look_pieces(&spec.look_zones, at, at + ae::Vec2::ONE)[0].0
            .and_then(|zone| game_assets::ParallaxTheme::from_key(&spec.look_zones[zone].terrain))
            .or(theme)
    };
    // The default look of the ground is always there: the paint takes it over.
    let paint = super::painted_tiles::RoomPaintVisual::new(&spec.paint, BVec2::new(world.size.x, world.size.y));
    let painted = paint.is_some();
    if let Some(paint) = paint {
        commands.spawn_session_scoped(
            session_scope,
            (paint, Transform::default(), Visibility::default(), RoomVisual, Name::new("Painted tiles of the room")),
        );
    }
    spawn_surface_chain_visuals(commands, session_scope, world, &look_at, painted);
    if let Some(theme) = theme {
        // Where the decor of the skin must not stand: on a thing of the play.
        let rect = |aabb: &ae::Aabb| {
            let (centre, half) = (aabb.center(), aabb.half_size());
            (BVec2::new(centre.x - half.x, centre.y - half.y), BVec2::new(centre.x + half.x, centre.y + half.y))
        };
        let around = |pos: ae::Vec2| (BVec2::new(pos.x - 28.0, pos.y - 44.0), BVec2::new(pos.x + 28.0, pos.y + 44.0));
        let mut keep_out: Vec<(BVec2, BVec2)> = Vec::new();
        keep_out.extend(spec.loading_zones.iter().map(|zone| rect(&zone.aabb)));
        keep_out.extend(spec.placements.iter().map(|record| rect(&record.aabb)));
        keep_out.extend(spec.enemy_spawns.iter().map(|spawn| rect(&spawn.aabb)));
        keep_out.extend(spec.boss_spawns.iter().map(|spawn| rect(&spawn.aabb)));
        keep_out.extend(spec.props.iter().map(|prop| around(prop.pos)));
        // A prop drawn in front of bodies (an enclosure, a floor in
        // section) is the art of the ground under it: no decor stands
        // anywhere on it.
        keep_out.extend(spec.props.iter().filter(|prop| prop.draw.occludes_bodies()).map(|prop| {
            let half = BVec2::new(prop.size.x, prop.size.y) * 0.5;
            let centre = BVec2::new(prop.pos.x, prop.pos.y);
            (centre - half, centre + half)
        }));
        keep_out.extend(spec.look_zones.iter().filter(|zone| zone.bare).map(|zone| rect(&zone.aabb)));
        keep_out.extend(spec.shrines.iter().map(|shrine| around(shrine.pos)));
        keep_out.extend(spec.ground_items.iter().map(|item| around(item.pos)));
        // A block that is not ground (a hazard, an orb, a pad) is a thing of
        // the play too.
        keep_out.extend(
            world
                .blocks
                .iter()
                .filter(|block| {
                    !matches!(
                        block.kind,
                        ae::BlockKind::Solid | ae::BlockKind::OneWay | ae::BlockKind::BlinkWall { .. }
                    )
                })
                .map(|block| rect(&block.aabb)),
        );
        // The terrain of the room: where its decor must not stand, and the
        // meshes of its skin, which are its children.
        let size = BVec2::new(world.size.x, world.size.y);
        // A theme with two states lays the skin of each on the same blocks;
        // the room's look shows each one where the room is in that state.
        let looks = std::iter::once(theme).chain(spec.look_zone_terrains().into_iter().filter_map(ParallaxTheme::from_key).filter(|look| *look != theme));
        let states = looks.flat_map(|theme| {
            std::iter::once((theme, theme))
                .chain(assets.and_then(|assets| assets.room_themes.alternate(theme)).map(|laid| (theme, laid)))
        });
        let slopes = super::terrain_skin::SlopedGround {
            tops: world
                .chains
                .iter()
                .filter(|chain| chain.filled && !chain.closed && !chain.hidden)
                .flat_map(|chain| chain.points.windows(2))
                .map(|pair| (BVec2::new(pair[0].x, pair[0].y), BVec2::new(pair[1].x, pair[1].y)))
                .collect(),
            floor: world.size.y,
        };
        for (theme, laid) in states {
            commands.spawn_session_scoped(
                session_scope,
                (
                    super::terrain_skin::TerrainKeepOut(keep_out.clone()),
                    slopes.clone(),
                    super::terrain_skin::RoomTerrain::state_of(theme, laid, size).scattering(spec.metadata.visual_profile.scatter_decor),
                    Transform::default(),
                    Visibility::default(),
                    RoomVisual,
                    Name::new("Terrain of the room"),
                ),
            );
        }
    }
    for block in &world.blocks {
        if the_room_draws_the_pad(spec, block) {
            continue;
        }
        let ground = matches!(block.kind, ae::BlockKind::Solid | ae::BlockKind::OneWay);
        if theme.is_none() || !ground || spec.look_zones.is_empty() {
            let visual = spawn_block(commands, session_scope, world, block, assets, theme);
            if painted {
                give_footprint(commands, visual, block);
            }
            continue;
        }
        let (centre, half) = (block.aabb.center(), block.aabb.half_size());
        for (zone, min, max) in ambition_platformer2d_world::rooms::look_pieces(&spec.look_zones, centre - half, centre + half) {
            let look = zone
                .and_then(|zone| game_assets::ParallaxTheme::from_key(&spec.look_zones[zone].terrain))
                .or(theme);
            let mut piece = block.clone();
            piece.aabb = ae::Aabb { min: min.into(), max: max.into() };
            let visual = spawn_block(commands, session_scope, world, &piece, assets, look);
            if painted {
                give_footprint(commands, visual, &piece);
            }
        }
    }
    for region in &world.water_regions {
        let look = look_at(region.aabb.center());
        // The authored matte of the theme: the water backdrop shows it until the
        // generated art loads, and also when that art is not generated.
        let matte = look
            .zip(assets)
            .and_then(|(look, assets)| assets.room_themes.water_matte(look))
            .map_or(Color::NONE, |[red, green, blue]| Color::srgb(red, green, blue));
        spawn_water_region(commands, session_scope, world, region, look, matte);
    }
    for region in &world.climbable_regions {
        if the_room_draws_the_ladder(spec, region) {
            continue;
        }
        let ladder = spawn_climbable_region(commands, session_scope, world, region, look_at(region.aabb.center()));
        if painted {
            commands.entity(ladder).insert(footprint_of(region.aabb));
        }
    }
    for structure in &spec.structures {
        spawn_structure_piece(commands, session_scope, world, structure, look_at(structure.aabb.center()));
    }
    for zone in &spec.loading_zones {
        spawn_loading_zone(commands, session_scope, world, zone, way_of(&zone.id), assets, look_at(zone.aabb.center()));
    }
    // Per-family authored visuals. Each family carries an `Authored<T>`
    // payload; `spawn_authored_visual` builds the sprite and label.
    // Hazards come through the `placements` channel. The visual needs only the
    // footprint and the hazard sprite, so a minimal `HazardVolumeSpec` is enough.
    for record in &spec.placements {
        if let ambition_entity_catalog::placements::PlacementSchema::Hazard(hazard) = &record.schema
        {
            if let Some(look) = hazard.look.as_deref() {
                if look == ambition_entity_catalog::placements::HAZARD_LOOK_NONE {
                    // The room's props show this hazard. It keeps its claim for the room cover.
                    commands.spawn_session_scoped(
                        session_scope,
                        (FeatureVisual { id: record.id.as_str().to_string() }, RoomVisual, Name::new(record.name.clone())),
                    );
                    continue;
                }
                spawn_feature_look(
                    commands, session_scope, world, record.id.as_str(), &record.name,
                    record.aabb, FeatureVisualKind::Hazard, look,
                    game_assets::EntitySprite::HazardSpikes, assets,
                );
                continue;
            }
            let authored = ambition_platformer2d_world::rooms::Authored {
                id: record.id.as_str().to_string(),
                name: record.name.clone(),
                aabb: record.aabb,
                payload: ambition_platformer2d_world::rooms::HazardVolumeSpec::new(hazard.damage),
            };
            spawn_authored_hazard(commands, session_scope, world, &authored, assets);
        }
    }
    // Pickups come through the `placements` channel.
    for record in &spec.placements {
        if let ambition_entity_catalog::placements::PlacementSchema::Pickup(pickup) = &record.schema
        {
            // A pickup may author an animated sheet (a spinning ring). When it
            // resolves to a prop asset, bind it as a looping character sheet;
            // otherwise use the static per-kind sprite.
            let animated = pickup
                .sprite
                .as_deref()
                .and_then(|kind| assets.and_then(|a| a.characters.prop_asset_for_kind(kind)));
            if let Some(asset) = animated {
                spawn_animated_pickup(
                    commands,
                    session_scope,
                    world,
                    record.id.as_str(),
                    &record.name,
                    record.aabb,
                    asset,
                );
            } else {
                let visual = spawn_authored_basic(
                    commands,
                    session_scope,
                    world,
                    record.id.as_str(),
                    &record.name,
                    record.aabb,
                    FeatureVisualKind::Pickup,
                    Some(pickup_sprite(&pickup.kind)),
                    assets,
                );
                // An item pickup draws as its item when the item has art
                // (`draw_item_pickups_as_their_art`).
                if let ambition_platformer2d_world::rooms::PickupKind::Item { item_id } = &pickup.kind {
                    commands.entity(visual).try_insert(super::item_visuals::PickupItemArt(item_id.clone()));
                }
            }
        }
    }
    // Chests come through the `placements` channel.
    for record in &spec.placements {
        if let ambition_entity_catalog::placements::PlacementSchema::Chest(chest) = &record.schema {
            if let Some(look) = chest.look.as_deref() {
                let fallback = game_assets::chest_state_sprite(chest.opened);
                spawn_feature_look(commands, session_scope, world, record.id.as_str(), &record.name, record.aabb, FeatureVisualKind::Chest, look, fallback, assets);
                spawn_chest_label(commands, session_scope, world, record.id.as_str(), &record.name, record.aabb);
                continue;
            }
            let authored = ambition_platformer2d_world::rooms::Authored {
                id: record.id.as_str().to_string(),
                name: record.name.clone(),
                aabb: record.aabb,
                payload: chest.clone(),
            };
            spawn_authored_chest(commands, session_scope, world, &authored, assets);
        }
    }
    for enemy in &spec.enemy_spawns {
        // One actor kind: the actor sprite-upgrade fallback (keyed off
        // `is_sandbag`) picks the sandbag or enemy look.
        let kind = FeatureVisualKind::Actor;
        // ADR 0020: a mount and its rider are separate `EnemySpawn`s (linked by
        // `mounted_on`), so each renders through the single-actor path.
        spawn_authored_basic(
            commands,
            session_scope,
            world,
            &enemy.id,
            &enemy.name,
            enemy.aabb,
            kind,
            game_assets::entity_sprite_for_enemy(&enemy.payload.brain),
            assets,
        );
    }
    for boss in &spec.boss_spawns {
        spawn_authored_basic(
            commands,
            session_scope,
            world,
            &boss.id,
            &boss.name,
            boss.aabb,
            FeatureVisualKind::Actor,
            game_assets::entity_sprite_for_boss(&boss.payload.brain),
            assets,
        );
    }
    // Interactables come through the `placements` channel.
    for record in &spec.placements {
        if let ambition_entity_catalog::placements::PlacementSchema::Interactable(spec_i) =
            &record.schema
        {
            let authored = ambition_platformer2d_world::rooms::Authored {
                id: record.id.as_str().to_string(),
                name: record.name.clone(),
                aabb: record.aabb,
                payload: spec_i.clone(),
            };
            // Keep the interaction. The prop supplies the visible control.
            if matches!(&spec_i.kind, ambition_platformer2d_world::rooms::InteractionKindSpec::Custom(action) if action.starts_with("switch:"))
                && prop_sheets.is_some_and(|sheets| {
                    let at = record.aabb.center();
                    sheets.control_among(spec.props.iter().filter(|prop| prop.holds(at)).map(|prop| prop.kind.as_str())).is_some()
                })
            {
                // Claim the switch for the room cover. Only the prop has a
                // sprite so the switch state cannot replace the moving part.
                commands.spawn_session_scoped(
                    session_scope,
                    (FeatureVisual { id: authored.id }, RoomVisual, Name::new(authored.name)),
                );
                continue;
            }
            spawn_authored_interactable(commands, session_scope, world, &authored, assets);
        }
    }
    for (index, label) in spec.debug_labels.iter().enumerate() {
        // Authored signage carries no id of its own, so the identity is
        // positional. It only has to be stable within a room load and unique
        // across families — the placement pass keys on it.
        // A sign that names controls by action is written from the control
        // prompt, so it starts with every control unresolved.
        let legend = super::control_legend::ControlLegend::for_text(&label.payload.text);
        let times = super::train_times::TrainTimes::for_text(&label.payload.text, label.payload.position.x);
        let text = match (&legend, &times) {
            (Some(legend), _) => legend.unresolved_text(),
            (None, Some(times)) => times.unread(),
            (None, None) => label.payload.text.clone(),
        };
        let sign = spawn_world_label(
            commands,
            session_scope,
            world,
            format!("signage:{index}:{}", label.id),
            WorldLabelFamily::Signage,
            label.payload.position,
            &text,
            14.0,
            None,
            prop_sheets.and_then(|sheets| {
                spec.props.iter().rev()
                    .filter(|prop| prop.holds(label.payload.position))
                    .find_map(|prop| sheets.sign_ink(&prop.kind))
            }),
        );
        if let Some(legend) = legend {
            commands.entity(sign).insert(legend);
        } else if let Some(times) = times {
            commands.entity(sign).insert(times);
        }
    }
    let responses = prop_sheets.map(|sheets| responsive_props(spec, sheets, sprites));
    for (index, prop) in spec.props.iter().enumerate() {
        let response = responses.as_ref().map_or(PropResponse::default(), |rows| rows[index]);
        if let Some(x) = response.control_x {
            mark_control(commands, session_scope, world, prop, x);
        }
        let tint = (scenery != SceneryTint::default() && !response.active
            && prop_sheets.is_some_and(|sheets| sheets.takes_scenery_tint(&prop.kind))).then_some(scenery);
        spawn_room_prop(commands, session_scope, world, prop, index, assets, prop_sheets, tint);
    }
    super::spatial_scenery::spawn_room_scenery(commands, session_scope, spec, prop_sheets, scenery);
}

/// A light ring with a dark edge stays distinct on light and dark walls.
/// Use the room plane so each view sees the same point above the control.
fn mark_control(commands: &mut Commands, scope: SessionSpawnScope, world: &ae::World, prop: &PropSpec, x: f32) {
    let at = BVec2::new(x, prop.pos.y - prop.size.y * 0.5 - 16.0);
    let ink = Color::srgb(0.08, 0.06, 0.12);
    let light = Color::srgb(1.0, 0.97, 0.86);
    for (side, color, offset) in [(16., ink, 0.), (12., light, 0.1), (6., ink, 0.2)] {
        let mut mark = commands.spawn_session_scoped(scope, (
            PreparedSpriteFrame::centered(Sprite::from_color(color, BVec2::splat(side))).with_plane(),
            WorldSprite,
            Transform::from_translation(world_to_bevy(world, at, WORLD_Z_PLAYER + 1.0 + offset))
                .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
            RoomVisual,
            Name::new("Point of use"),
        ));
        if let Some(condition) = &prop.present_when {
            mark.insert((super::primitives::PropPresence { when: condition.clone(), x }, Visibility::Hidden));
        }
    }
}

/// Render size and anchor for a prop's sprite, by the kind of thing it is.
///
/// Scenery scales the frame so the sheet's art lands on the collider, which
/// leaves only the crop's transparent margin. Built world takes the box exactly,
/// centred, because a feet anchor would slide a block off its surface.
/// How Bevy draws a column that tiles in a box `size`: the cap at the top,
/// the end at the bottom, and whole tiles between them
/// ([`ambition_sprite_sheet::character::ColumnSlices::fill`]).
///
/// The slicer cuts the atlas rect of the frame in three rows. Its corners
/// have no width, so its top and bottom sides are the cap and the end, and
/// its centre is the tile.
pub(crate) fn column_image_mode(
    slices: ambition_sprite_sheet::character::ColumnSlices,
    size: BVec2,
) -> bevy::sprite::SpriteImageMode {
    use bevy::sprite::{BorderRect, SliceScaleMode, SpriteImageMode, TextureSlicer};
    let fill = slices.fill(size);
    // The slicer tiles the centre across also, by the same scale. A tile as
    // wide as the box is one column. In a box too short for a whole tile the
    // scale is less than the width asks for, and a tile would repeat across:
    // there the one tile is stretched.
    let one_column = slices.rect.x * fill.tile_scale + 1e-3 >= size.x;
    SpriteImageMode::Sliced(TextureSlicer {
        border: BorderRect {
            min_inset: BVec2::new(0.0, slices.cap),
            max_inset: BVec2::new(0.0, slices.end),
        },
        center_scale_mode: if one_column {
            // A little more than the scale, so that a rounding of the last
            // tile does not leave a row for one more.
            SliceScaleMode::Tile { stretch_value: fill.tile_scale * (1.0 + 1e-5) }
        } else {
            SliceScaleMode::Stretch
        },
        sides_scale_mode: SliceScaleMode::Stretch,
        max_corner_scale: fill.scale,
    })
}

/// Build the sprite, anchor and animator for a prop sheet at its collision size.
///
/// A sheet that is a column that tiles (a rope) fills the box, whatever the
/// prop is: the box gives the column its length.
pub(crate) fn prop_sprite_bundle(
    draw: PropDraw,
    [flip_x, flip_y]: [bool; 2],
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
    collision: BVec2,
) -> (Sprite, Anchor, CharacterAnimator) {
    let (render_size, anchor) = prop_sprite_geometry(draw, &asset.spec, collision);
    let (mut sprite, mut anchor, mut animator) =
        build_character_presentation_with_render_size(asset, render_size, anchor);
    if let Some(slices) = asset.spec.column_slices() {
        sprite.custom_size = Some(collision);
        sprite.image_mode = column_image_mode(slices, collision);
        (sprite.flip_x, sprite.flip_y) = (flip_x, flip_y);
        // The box is the quad: no frame sizes it again.
        animator.keeps_its_quad = true;
        return (sprite, Anchor::CENTER, animator);
    }
    // A prop that fills its box is a piece of built world, and the next piece
    // touches it. It samples inside its frame, so its edge row is opaque and
    // the pieces show no line between them (`CharacterAnimator::sample_rect`).
    if draw.fills_box() {
        animator.samples_inside_frame = true;
        sprite.rect = animator.sample_rect();
    }
    // Which way the prop points is authored data, not a second sheet.
    (sprite.flip_x, sprite.flip_y) = (flip_x, flip_y);
    anchor.0 *= super::actors::sprite_mirror(&sprite);
    (sprite, anchor, animator)
}

/// The horizontal part of a frame sampled by one piece of a repeating prop.
#[derive(Component, Clone, Copy)]
pub(crate) struct PropTile(pub BVec2);

impl PropTile {
    pub(crate) fn fit(self, bundle: &mut (Sprite, Anchor, CharacterAnimator), size: BVec2) {
        let (sprite, anchor, animator) = bundle;
        animator.crop_frame_x(self.0);
        animator.keeps_its_quad = true;
        sprite.rect = animator.sample_rect();
        sprite.custom_size = Some(size);
        sprite.image_mode = bevy::sprite::SpriteImageMode::Auto;
        *anchor = Anchor::CENTER;
    }
}

/// Where the scenery of a room draws: behind the actors of the playable plane
/// (`feature_z(Actor)`) and over the limb trail (`WORLD_Z_DUMMY + 0.5`). The
/// room's scenery draws in the order the room lists it, the first furthest
/// back, so two pieces that overlap (a house before an aqueduct) always draw
/// the same way round.
pub(super) const SCENERY_Z_BACK: f32 = WORLD_Z_DUMMY + 0.55;
pub(super) const SCENERY_Z_FRONT: f32 = WORLD_Z_DUMMY + 0.95;
/// The z step between pieces of scenery listed one after the other.
pub(super) const SCENERY_Z_STEP: f32 = 1.0 / 4096.0;
/// A prop over the backdrop plane's bodies (`PropOver::BackdropBodies`):
/// above every body of `DepthPlane::BEHIND` (its layer and its ties) and
/// under the playable plane's.
const OVER_BACKDROP_BODIES_Z: f32 = super::primitives::feature_z(ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor)
    - super::primitives::DEPTH_PLANE_Z_STEP
    + super::primitives::OCCURRENCE_SPAN
    + 0.02;
const OVER_BACKDROP_BODIES_Z_FRONT: f32 = OVER_BACKDROP_BODIES_Z + 0.1;
const _: () = assert!(OVER_BACKDROP_BODIES_Z_FRONT < super::primitives::feature_z(ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor));
/// A prop over the room's actors (`PropOver::Actors`): above an actor and the
/// things drawn on it, under the haze and the player.
const OVER_ACTORS_Z: f32 =
    super::primitives::feature_z(ambition_platformer2d_shared_tangle::feature_kind::FeatureVisualKind::Actor) + super::BODY_DEPTH_BAND;
const OVER_ACTORS_Z_FRONT: f32 = OVER_ACTORS_Z + 1.0;
const _: () = assert!(OVER_ACTORS_Z_FRONT < WORLD_Z_PLAYER - 1.0);
#[cfg(test)]
pub(super) fn over_actors_z() -> f32 {
    OVER_ACTORS_Z
}

/// Whether `z` is the place of a prop that hides some of the bodies and not all
/// ([`prop_depth`]): the card view orders it between them.
#[cfg(feature = "card_view")]
pub(super) fn is_between_bodies(z: f32) -> bool {
    (OVER_ACTORS_Z..=OVER_ACTORS_Z_FRONT).contains(&z) || (OVER_BACKDROP_BODIES_Z..=OVER_BACKDROP_BODIES_Z_FRONT).contains(&z)
}
/// Where a backdrop prop (a wall of the room, `AuthoredPropSheet::backdrop`)
/// draws: behind the room's blocks and its back motes (`WORLD_Z_BLOCK - 1`
/// and further), and the water backdrop (`WATER_BACKDROP_Z`), in front of
/// the parallax (-18 through -15). In the room's order, as scenery.
const BACKDROP_Z_BACK: f32 = super::spatial_scenery::BACK_CARD_FRONT + 0.5;
const BACKDROP_Z_FRONT: f32 = WATER_BACKDROP_Z - 0.5;
/// Where a climbable draws: in front of all the scenery, behind the actors
/// (`feature_z(Actor)`, `WORLD_Z_DUMMY + 5.0`).
pub(super) const CLIMBABLE_Z: f32 = SCENERY_Z_FRONT + 0.02;
/// Where a door (and every other loading zone) draws: in front of all the
/// scenery, behind climbables and the cast (Jon, 2026-10-30: "make sure all
/// doors have a visible sprite for them"). Doors drew in the block band, under
/// the scenery, so a room whose art is drawn over its walls hid its doors.
pub(super) const DOOR_Z: f32 = SCENERY_Z_FRONT + 0.01;

/// The [`super::vessel_order::DrawTie`] occurrence of the props placed at an
/// authored depth. Scenery cards use occurrence 0.
const AUTHORED_DEPTH_PROPS: u64 = 1;

/// Spawn the visual entity for one [`PropSpec`], the `index`th the room
/// lists. Falls back to a coloured rectangle when the prop's `kind` is
/// unknown or its asset has not loaded.
///
/// Always inserts `RoomVisual` (so the room swap despawns it) and
/// `PropVisual { id, kind, name, size }` (for the prop-anim tick, debug
/// overlays, and per-name presentation systems). Render does not insert the
/// sim's `FeatureName`.
pub fn spawn_room_prop(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    prop: &PropSpec,
    index: usize,
    assets: Option<&GameAssets>,
    prop_sheets: Option<&PropSheets>,
    tint: Option<SceneryTint>,
) {
    let depth = prop_depth(&prop.kind, prop.draw, prop.draw_order.map_or(index, |index| index as usize), prop_sheets);
    let mut spawn = |x: f32, width: f32, tile: Option<PropTile>| {
        let center = if prop.rotation_radians == 0.0 {
            ae::Vec2::new(x, prop.pos.y)
        } else {
            prop.pos + ae::Vec2::from_angle(prop.rotation_radians) * (x - prop.pos.x)
        };
        let translation = world_to_bevy(world, center, depth);
        let visual = spawn_prop_visual(commands, session_scope, prop, translation, width, tile, assets, prop_sheets);
        if let Some(SceneryTint(r, g, b)) = tint {
            commands.entity(visual).insert(super::primitives::PropTint(Color::srgb(r, g, b)));
        }
        if let Some(condition) = &prop.present_when {
            commands.entity(visual).insert((super::primitives::PropPresence { when: condition.clone(), x }, Visibility::Hidden));
        }
        // An authored depth places the card directly in the spatial renderers;
        // the 2D path keeps its legacy draw-order transform. Props at one
        // authored depth keep the room's order through their `DrawTie`: a
        // classification term in the paint key is below the float precision
        // of a deep card.
        if let Some(card_depth) = prop.scenery_depth {
            let ordinal = u32::try_from(prop.draw_order.map_or(index, |index| index as usize)).unwrap_or(u32::MAX);
            commands.entity(visual).insert((
                SpatialSceneryDepth(card_depth),
                super::vessel_order::DrawTie { occurrence: AUTHORED_DEPTH_PROPS, ordinal },
            ));
        }
        #[cfg(feature = "portal_render")]
        commands.entity(visual).insert(PortalFixedScenery);
        #[cfg(not(feature = "portal_render"))]
        let _ = visual;
    };
    if let Some(period) = prop_sheets.and_then(|sheets| sheets.repeat_width(&prop.kind)) {
        let half_width = prop.size.x * 0.5;
        let pieces = super::terrain_skin::anchored_pieces(prop.pos.x - half_width, prop.pos.x + half_width, period);
        for (left, right, offset) in pieces {
            let width = right - left;
            let span = BVec2::new(offset / period, ((offset + width) / period).min(1.0));
            spawn(left + width * 0.5, width, Some(PropTile(span)));
        }
    } else {
        spawn(prop.pos.x, prop.size.x, None);
    }
}

/// Where a prop that the room's list does not have yet draws: over the others of its sort.
pub fn added_prop_z(kind: &str, sheets: Option<&PropSheets>) -> f32 {
    prop_depth(kind, PropDraw::Decoration, 4096, sheets)
}

pub(super) fn prop_depth(look: &str, draw: PropDraw, index: usize, sheets: Option<&PropSheets>) -> f32 {
    use ambition_sprite_sheet::prop_sheets::PropOver;
    let offset = SCENERY_Z_STEP * index as f32;
    let over = sheets.map_or(PropOver::Nothing, |sheets| sheets.over(look));
    if draw.occludes_bodies() || over == PropOver::Cast {
        WORLD_Z_PLAYER + super::BODY_DEPTH_BAND + offset
    } else if over == PropOver::Actors {
        (OVER_ACTORS_Z + offset).min(OVER_ACTORS_Z_FRONT)
    } else if over == PropOver::BackdropBodies {
        (OVER_BACKDROP_BODIES_Z + offset).min(OVER_BACKDROP_BODIES_Z_FRONT)
    } else if sheets.is_some_and(|sheets| sheets.is_backdrop(look)) {
        (BACKDROP_Z_BACK + offset).min(BACKDROP_Z_FRONT)
    } else {
        (SCENERY_Z_BACK + offset).min(SCENERY_Z_FRONT)
    }
}

pub(super) fn prop_fallback(size: BVec2) -> Sprite {
    Sprite::from_color(Color::srgba(0.55, 0.45, 0.85, 0.55), size)
}

/// Show each prop that has a condition while the world's flags, and the trains
/// at the prop ([`super::train_times`]), hold it.
pub fn show_props_by_their_flags(
    answers: Query<(&ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
                    &ambition_platformer2d_world::placements::RoomPresence)>,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    rooms: Query<&ambition_platformer2d_world::collision::MovingPlatformSet>,
    mut props: Query<(&super::primitives::PropPresence, Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>, &mut Visibility)>,
) {
    for (presence, room, mut visibility) in &mut props {
        use ambition_platformer2d_world::placements::PresenceFact;
        let shown = presence.when.evaluate(|fact| match fact {
            PresenceFact::Flag(flag) => super::train_times::train_flag(flag, presence.x, rooms.iter())
                .unwrap_or_else(|| save.as_ref().is_some_and(|save| save.data().flag(flag))),
            PresenceFact::Home(_) => room.is_some_and(|at| answers.iter()
                .any(|(instance, memo)| *instance == at.0 && memo.0.get(fact) == Some(&true))),
        });
        visibility.set_if_neq(if shown { Visibility::Inherited } else { Visibility::Hidden });
    }
}

fn spawn_prop_visual(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    prop: &PropSpec,
    translation: Vec3,
    width: f32,
    tile: Option<PropTile>,
    assets: Option<&GameAssets>,
    sheets: Option<&PropSheets>,
) -> Entity {
    let size = BVec2::new(width, prop.size.y);
    let mut entity = commands.spawn_session_scoped(
        scope,
        (
            Transform::from_translation(translation).with_rotation(Quat::from_rotation_z(-prop.rotation_radians)),
            Name::new(format!("Prop: {}", prop.name)),
            RoomVisual,
            PropVisual {
                id: prop.id.clone(),
                kind: prop.kind.clone(),
                name: prop.name.clone(),
                size,
                draw: prop.draw,
                flip_x: prop.flip_x,
                flip_y: prop.flip_y,
            },
        ),
    );
    if let (Some(room), Some(art)) = (scope.room(), sheets.and_then(|s| s.chalk(&prop.kind))) {
        entity.with_child((
            super::rain::chalk::Picture::new(art, size),
            // The first frame can have no water on the glass.
            bevy::camera::primitives::Aabb::from_min_max((size * -0.5).extend(-0.01), (size * 0.5).extend(0.01)),
            ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance(room),
            Transform::from_xyz(0.0, 0.0, 0.02),
            Visibility::Inherited,
            Name::new("Chalk on a surface"),
        ));
    }
    if let Some(tile) = tile {
        entity.insert(tile);
    }
    if let Some(asset) = assets.and_then(|assets| assets.characters.props.get(&prop.kind)) {
        let mut bundle = prop_sprite_bundle(prop.draw, [prop.flip_x, prop.flip_y], asset, size);
        if let Some(tile) = tile {
            tile.fit(&mut bundle, size);
        }
        entity.insert(bundle);
    } else if !sheets.is_some_and(|sheets| sheets.contains(&prop.kind) || sheets.is_presented_elsewhere(&prop.kind)) {
        entity.insert(PreparedSpriteFrame::centered(prop_fallback(size)).with_plane());
    }
    // A sheet can arrive after the wind first moves the prop.
    {
        let sways = sheets.map_or(0.0, |sheets| sheets.sways(&prop.kind));
        if sways > 0.0 {
            let still = Transform::from_translation(translation).with_rotation(Quat::from_rotation_z(-prop.rotation_radians));
            entity.insert(super::wind::SwayingProp { still, blown_to: still.translation, height: prop.size.y, sways });
        }
    }
    if let Some(light) = sheets.and_then(|sheets| sheets.light(&prop.kind)) {
        use ambition_platformer2d_shared_tangle::gameplay_presentation::CastsLight;
        let (mut x, mut y) = (light.at.0 - 0.5, 0.5 - light.at.1);
        if prop.flip_x { x = -x }
        if prop.flip_y { y = -y }
        // A child: it goes out when the prop is hidden or taken away.
        entity.with_child((
            Transform::from_xyz(x * size.x, y * size.y, 0.0),
            Visibility::Inherited,
            CastsLight { radius: light.radius, intensity: light.intensity, color: light.color },
        ));
    }
    entity.id()
}

#[derive(Component)]
pub struct FeaturePropPlacement {
    pub appearance: PropAppearance,
    pub depth: f32,
}

pub(super) fn spawn_feature_prop(
    commands: &mut Commands,
    scope: SessionSpawnScope,
    world: &ae::World,
    fact: &ambition_sim_view::DynamicFeatureFact,
    appearance: &PropAppearance,
    assets: Option<&GameAssets>,
    sheets: Option<&PropSheets>,
) -> Entity {
    let depth = prop_depth(&appearance.look, appearance.draw, appearance.order as usize, sheets);
    let prop = PropSpec {
        id: fact.id.clone(),
        name: fact.label.clone(),
        kind: appearance.look.clone(),
        pos: fact.pos + BVec2::from_array(appearance.center_offset),
        rotation_radians: appearance.turn,
        size: BVec2::from_array(appearance.size),
        flip_x: appearance.flip_x,
        flip_y: appearance.flip_y,
        draw: appearance.draw,
        draw_order: Some(appearance.order),
        scenery_depth: None, present_when: None,
    };
    let translation = world_to_bevy(world, prop.pos, depth);
    // A dynamic prop has no placement in the room manifest.
    if let Some(assets) = assets {
        assets.characters.prop_asset_for_kind(&prop.kind);
    }
    let entity = spawn_prop_visual(commands, scope, &prop, translation, prop.size.x, None, assets, sheets);
    commands.entity(entity).insert((
        FeatureVisual { id: fact.id.clone() },
        FeaturePropPlacement { appearance: appearance.clone(), depth },
    ));
    entity
}

/// Backdrop depth: after all regular parallax (-18 through -15), before
/// collision/world surfaces (0). It is not a camera or overlay layer.
const WATER_BACKDROP_Z: f32 = -8.0;

/// Keep attached parts on one physical plane. Their paint order can differ.
#[derive(Component, Clone, Copy)]
#[cfg_attr(feature = "portal_render", require(PortalFixedScenery = PortalFixedScenery))]
pub(super) enum FixturePlane {
    Water,
    Deck,
}

/// The parts of a water region that show water, as `(min, max)` rectangles from
/// left to right. Solid ground that starts at or above the waterline hides the
/// water it fills: a bank a player walks on is stone, not a pane of water.
///
/// Ground that starts below the waterline is a bed, and the water covers it. A
/// block with no colour of its own (a reef rock) is drawn by a prop with another
/// outline, and the water covers that too.
/// This is presentation only. The region a body swims in does not change.
fn open_water<'a>(region: &ae::WaterRegion, blocks: impl IntoIterator<Item = &'a ae::Block>) -> Vec<(ae::Vec2, ae::Vec2)> {
    let (min, max) = (region.aabb.center() - region.aabb.half_size(), region.aabb.center() + region.aabb.half_size());
    let solids: Vec<(ae::Vec2, ae::Vec2)> = blocks
        .into_iter()
        .filter(|block| matches!(block.kind, ae::BlockKind::Solid) && block.art_color.is_none_or(|[.., alpha]| alpha > 0.0))
        .map(|block| {
            let (centre, half) = (block.aabb.center(), block.aabb.half_size());
            (centre - half, centre + half)
        })
        .filter(|(lo, hi)| lo.x < max.x && hi.x > min.x && lo.y < max.y && hi.y > min.y)
        .collect();
    let mut edges = vec![min.x, max.x];
    edges.extend(solids.iter().flat_map(|(lo, hi)| [lo.x.max(min.x), hi.x.min(max.x)]));
    edges.sort_by(f32::total_cmp);
    edges.dedup();
    let mut open: Vec<(ae::Vec2, ae::Vec2)> = Vec::new();
    for pair in edges.windows(2) {
        let middle = (pair[0] + pair[1]) * 0.5;
        // Go down through the ground that is stacked from the waterline.
        let mut top = min.y;
        while let Some((_, hi)) = solids
            .iter()
            .find(|(lo, hi)| lo.x < middle && hi.x > middle && lo.y <= top && hi.y > top)
        {
            top = hi.y;
        }
        if top >= max.y {
            continue;
        }
        match open.last_mut() {
            Some((lo, hi)) if hi.x == pair[0] && lo.y == top => hi.x = pair[1],
            _ => open.push((ae::Vec2::new(pair[0], top), ae::Vec2::new(pair[1], max.y))),
        }
    }
    open
}

/// Render a water region in its room's coordinates.
///
/// The optional theme backplate is bounded by the real water volume. It draws
/// over camera-relative scenery but behind terrain and characters. The water
/// tint and surface strip retain their independent opacity and depth.
fn spawn_water_region(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    region: &ae::WaterRegion,
    // The theme the room names, if its water takes the art of the theme
    // (`terrain_skin::dress_themed_fixtures`).
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
    // The colour of the backdrop before its art loads (`RoomThemes::water_matte`).
    matte: Color,
) {
    use super::terrain_skin::{ThemedFixture, ThemedFixtureKind};
    let region_min = region.aabb.center() - region.aabb.half_size();
    let size = region.aabb.half_size() * 2.0;
    let render = BVec2::new(size.x, size.y);
    // The themed backdrop is a world-space scene, not another parallax panel.
    // A split view, a merged view, and a portal capture see the same boundary.
    // Other themes can publish their own backdrop without changing this path.
    if let Some(theme) = theme {
        commands.spawn_session_scoped(
            session_scope,
            (
                super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(matte, render)).with_plane(),
                Transform::from_translation(world_to_bevy(
                    world,
                    region.aabb.center(),
                    WATER_BACKDROP_Z,
                )),
                ThemedFixture {
                    theme,
                    kind: ThemedFixtureKind::WaterBackdrop,
                    min: BVec2::new(region_min.x, region_min.y),
                    size: render,
                },
                Name::new("Water backdrop"),
                // It ends where the water ends. Farther back, the perspective
                // draws it smaller and the scene shows between it and the bed.
                FixturePlane::Water,
                WorldSprite,
                RoomVisual,
            ),
        );
    }
    for (min, max) in open_water(region, &world.blocks) {
        // Water under a bank has no surface.
        let surface = min.y <= region_min.y;
        spawn_open_water(commands, session_scope, world, region.kind, theme, (min, max), surface);
    }
}

/// Draw one rectangle of water: its body, and its surface line if it has one.
fn spawn_open_water(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    water: ae::WaterKind,
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
    (region_min, region_max): (ae::Vec2, ae::Vec2),
    surface: bool,
) {
    use super::terrain_skin::{ThemedFixture, ThemedFixtureKind};
    let fixture = |kind: ThemedFixtureKind, min: ae::Vec2, size: BVec2| {
        theme.map(|theme| ThemedFixture { theme, kind, min: BVec2::new(min.x, min.y), size })
    };
    let centre = (region_min + region_max) * 0.5;
    let size = region_max - region_min;
    let render = BVec2::new(size.x, size.y);
    // Clear water and its surface stay behind swimmers. A bright
    // layer over a small swimmer looks like a continuous hit flash.
    let (body_color, body_z) = match water {
        ae::WaterKind::Clear => (Color::srgba(0.24, 0.72, 0.88, 0.32), WORLD_Z_DUMMY - 0.2),
        ae::WaterKind::Murky => (Color::srgba(0.10, 0.20, 0.18, 0.88), WORLD_Z_PLAYER + 5.0),
    };
    let mut body = commands.spawn_session_scoped(
        session_scope,
        (
            super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(body_color, render)).with_plane(),
            Transform::from_translation(world_to_bevy(world, centre, body_z)),
            Name::new(format!("Water body ({:?})", water)),
            FixturePlane::Water,
            WorldSprite,
            RoomVisual,
        ),
    );
    let body_kind = match water {
        ae::WaterKind::Clear => ThemedFixtureKind::WaterClear,
        ae::WaterKind::Murky => ThemedFixtureKind::WaterMurky,
    };
    if let Some(fixture) = fixture(body_kind, region_min, render) {
        body.insert(fixture);
    }

    if !surface {
        return;
    }
    // Draw the clear-water highlight behind swimmers. Murky water keeps its
    // highlight in front of the opaque volume.
    let (strip_color, strip_z) = match water {
        ae::WaterKind::Clear => (Color::srgba(0.82, 0.95, 1.0, 0.85), WORLD_Z_DUMMY - 0.1),
        ae::WaterKind::Murky => (Color::srgba(0.55, 0.78, 0.62, 0.95), WORLD_Z_PLAYER + 6.0),
    };
    let strip_h = 4.0;
    let strip_size = BVec2::new(size.x, strip_h);
    let strip_center = ae::Vec2::new(centre.x, region_min.y + strip_h * 0.5);
    let mut strip = commands.spawn_session_scoped(
        session_scope,
        (
            super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(strip_color, strip_size)).with_plane(),
            Transform::from_translation(world_to_bevy(world, strip_center, strip_z)),
            Name::new(format!("Water surface ({:?})", water)),
            FixturePlane::Water,
            WorldSprite,
            RoomVisual,
        ),
    );
    let surface_kind = ThemedFixtureKind::WaterSurface {
        murky: matches!(water, ae::WaterKind::Murky),
        depth: render.y,
    };
    if let Some(fixture) = fixture(surface_kind, region_min, strip_size) {
        strip.insert(fixture);
    }
}

#[cfg(test)]
mod water_backdrop_tests {
    use super::*;
    use super::super::terrain_skin::{ThemedFixture, ThemedFixtureKind};

    /// A bank at the waterline and a stack of two blocks hide their water, a
    /// bed below the waterline does not, and a shelf leaves the water under it.
    #[test]
    fn water_is_not_drawn_over_the_ground_that_stands_in_it() {
        let v = ae::Vec2::new;
        let water = ae::WaterRegion::new(
            ae::aabb_from_min_size(v(0.0, 100.0), v(1000.0, 60.0)),
            ae::WaterKind::Clear,
            Default::default(),
        );
        assert_eq!(open_water(&water, &[]), vec![(v(0.0, 100.0), v(1000.0, 160.0))]);
        let mut rock = ae::Block::solid("rock drawn by a prop", v(400.0, 50.0), v(80.0, 150.0));
        rock.art_color = Some([0.0; 4]);
        assert_eq!(open_water(&water, &[rock]), vec![(v(0.0, 100.0), v(1000.0, 160.0))]);
        let blocks = [
            ae::Block::solid("bank", v(-50.0, 100.0), v(250.0, 200.0)),
            ae::Block::solid("bed", v(300.0, 140.0), v(100.0, 60.0)),
            ae::Block::solid("shelf", v(600.0, 90.0), v(100.0, 30.0)),
            ae::Block::solid("wall top", v(900.0, 0.0), v(100.0, 130.0)),
            ae::Block::solid("wall foot", v(900.0, 130.0), v(100.0, 70.0)),
        ];
        assert_eq!(
            open_water(&water, &blocks),
            vec![
                (v(200.0, 100.0), v(600.0, 160.0)),
                (v(600.0, 120.0), v(700.0, 160.0)),
                (v(700.0, 100.0), v(900.0, 160.0)),
            ]
        );
    }

    #[test]
    fn clear_water_leaves_swimmers_visible_and_murky_water_covers_them() {
        for kind in [ae::WaterKind::Clear, ae::WaterKind::Murky] {
            let mut app = App::new();
            app.add_systems(Startup, move |mut commands: Commands| {
                let size = ae::Vec2::new(240.0, 120.0);
                let room = ae::World::new("brook", size, ae::Vec2::ZERO, Vec::new());
                spawn_open_water(
                    &mut commands, SessionSpawnScope::UNSCOPED, &room, kind, None,
                    (ae::Vec2::ZERO, size), true,
                );
            });
            app.update();
            let mut planes = app.world_mut().query_filtered::<&Transform, With<FixturePlane>>();
            let depths: Vec<_> = planes.iter(app.world()).map(|t| t.translation.z).collect();
            assert_eq!(depths.len(), 2);
            for z in depths {
                match kind {
                    ae::WaterKind::Clear => assert!(z < WORLD_Z_DUMMY),
                    ae::WaterKind::Murky => assert!(z > WORLD_Z_PLAYER),
                }
            }
        }
    }

    /// The port's water matte is AUTHORED (`room_themes.json`), so the port
    /// water has its colour also when the generated backdrop art is absent.
    #[test]
    fn port_water_owns_a_world_aligned_backdrop_between_parallax_and_play() {
        let themes = ambition_sprite_sheet::baked_sheet_rons::SheetTexts::from_libraries(
            &ambition_sprite_sheet::test_support::shared_libraries(),
        )
        .expect("the shared library reads, also without its generated content")
        .room_themes;
        let port = ambition_sprite_sheet::game_assets::ParallaxTheme::new("pirate_port");
        let [red, green, blue] = themes.water_matte(port).expect("the port authors its water matte");
        let matte = Color::srgb(red, green, blue);
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.add_systems(Update, move |mut commands: Commands| {
            let room = ae::World::new(
                "port_docks",
                ae::Vec2::new(2816.0, 960.0),
                ae::Vec2::ZERO,
                Vec::new(),
            );
            let water = ae::WaterRegion::new(
                ae::aabb_from_min_size(
                    ae::Vec2::new(0.0, 784.0),
                    ae::Vec2::new(2816.0, 144.0),
                ),
                ae::WaterKind::Clear,
                Default::default(),
            );
            spawn_water_region(
                &mut commands,
                SessionSpawnScope::UNSCOPED,
                &room,
                &water,
                Some(port),
                matte,
            );
        });
        app.update();

        let mut query = app.world_mut().query::<(&Name, &Sprite, &Transform, &ThemedFixture)>();
        let backdrops: Vec<_> = query
            .iter(app.world())
            .filter(|(name, _, _, _)| name.as_str() == "Water backdrop")
            .collect();
        assert_eq!(backdrops.len(), 1);
        let (_, sprite, transform, fixture) = backdrops[0];
        assert_eq!(sprite.custom_size, Some(BVec2::new(2816.0, 144.0)));
        assert_eq!(sprite.color, Color::srgb(0.12, 0.36, 0.44));
        assert_eq!(fixture.kind, ThemedFixtureKind::WaterBackdrop);
        assert_eq!(fixture.min, BVec2::new(0.0, 784.0));
        // A world-space waterline at y=784 in a 960-high room.
        assert_eq!(transform.translation, Vec3::new(0.0, -376.0, WATER_BACKDROP_Z));
        assert!(WATER_BACKDROP_Z > -15.0 && WATER_BACKDROP_Z < WORLD_Z_BLOCK);
    }
}

/// If the room's own art draws this ladder: a narrow card or prop on the play
/// plane that stands on the region along nearly all of its height. The engine
/// then draws no ladder over it.
fn the_room_draws_the_ladder(spec: &ambition_platformer2d_world::rooms::RoomSpec, region: &ae::ClimbableRegion) -> bool {
    use ambition_platformer2d_world::rooms::SceneryPlane;
    if region.kind != ae::ClimbableKind::Ladder {
        return false;
    }
    let (centre, half) = (region.aabb.center(), region.aabb.half_size());
    let is_the_ladder = |at: ae::Vec2, size: ae::Vec2| {
        let shared = (at.y + size.y * 0.5).min(centre.y + half.y) - (at.y - size.y * 0.5).max(centre.y - half.y);
        (at.x - centre.x).abs() <= half.x * 0.5 && size.x <= half.x * 8.0 && shared >= half.y * 2.0 * 0.85
    };
    spec.scenery
        .iter()
        .any(|card| card.plane == SceneryPlane::Xy && card.depth.abs() < 1.0 && is_the_ladder(card.min + card.size * 0.5, card.size))
        || spec.props.iter().any(|prop| is_the_ladder(prop.pos, prop.size))
}

/// If the room's own art draws this rebound pad: a prop that holds all of the
/// pad's box and is at most five times as wide. The engine then draws no pad
/// over it.
fn the_room_draws_the_pad(spec: &ambition_platformer2d_world::rooms::RoomSpec, block: &ae::Block) -> bool {
    if !matches!(block.kind, ae::BlockKind::Rebound { .. }) {
        return false;
    }
    let (centre, half) = (block.aabb.center(), block.aabb.half_size());
    spec.props.iter().any(|prop| {
        let reach = prop.size * 0.5 - half;
        let off = (prop.pos - centre).abs();
        prop.size.x <= half.x * 10.0 && off.x <= reach.x + 0.5 && off.y <= reach.y + 0.5
    })
}

/// Render a single `ClimbableRegion` as a tinted overlay quad with rung
/// stripes. Placeholder until ladder/vine/wall art exists. Each kind has its
/// own tint so the player can tell what they touch.
fn spawn_climbable_region(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    region: &ae::ClimbableRegion,
    // The theme the room names, if its ladders take the art of the theme
    // (`terrain_skin::dress_themed_fixtures`).
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
) -> Entity {
    let size = region.aabb.half_size() * 2.0;
    let render = BVec2::new(size.x, size.y);
    // Over the room's scenery (a ladder up a wall of the room's art is seen
    // on it, not hidden behind it), under every body: the player climbs in
    // front of it.
    let body_z = CLIMBABLE_Z;
    let (body_color, rung_color) = match region.kind {
        // Brown ladder with darker rung accents.
        ae::ClimbableKind::Ladder => (
            Color::srgba(0.76, 0.52, 0.28, 0.90),
            Color::srgba(0.45, 0.30, 0.15, 1.0),
        ),
        // Green vine with yellow-green leaf accents.
        ae::ClimbableKind::Vine => (
            Color::srgba(0.37, 0.64, 0.32, 0.85),
            Color::srgba(0.65, 0.85, 0.40, 1.0),
        ),
        // Tan/sand climbable wall, no rung accents.
        ae::ClimbableKind::Wall => (
            Color::srgba(0.61, 0.48, 0.29, 0.80),
            Color::srgba(0.45, 0.35, 0.20, 0.0), // alpha=0 = no rungs
        ),
    };
    let mut body = commands.spawn_session_scoped(
        session_scope,
        (
            super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(body_color, render)).with_plane(),
            Transform::from_translation(world_to_bevy(world, region.aabb.center(), body_z)),
            Name::new(format!("Climbable body ({:?})", region.kind)),
            WorldSprite,
            RoomVisual,
        ),
    );
    if let (Some(theme), ae::ClimbableKind::Ladder) = (theme, region.kind) {
        let min = region.aabb.center() - region.aabb.half_size();
        body.insert(super::terrain_skin::ThemedFixture {
            theme,
            kind: super::terrain_skin::ThemedFixtureKind::Ladder,
            min: BVec2::new(min.x, min.y),
            size: render,
        });
    }

    // Rung stripes every 16 px on y. Skipped for Wall (rung alpha 0). They
    // are children of the body: the art of a theme takes the place of the
    // body and of its rungs.
    if rung_color.alpha() > 0.0 {
        let rung_h = 3.0;
        let rung_size = BVec2::new(size.x, rung_h);
        let centre_y = region.aabb.center().y;
        let (top, bottom) = (region.aabb.top(), region.aabb.bottom());
        let label = format!("Climbable rung ({:?})", region.kind);
        body.with_children(|parent| {
            let mut y = top + 8.0;
            while y < bottom - 4.0 {
                parent.spawn((
                    super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(rung_color, rung_size)).with_plane(),
                    // Room y is down and the y of a child is up.
                    Transform::from_xyz(0.0, centre_y - y, 0.5),
                    Name::new(label.clone()),
                    WorldSprite,
                ));
                y += 16.0;
            }
        });
    }
    body.id()
}

/// Where the posts, beams and railings of a built structure draw: behind the
/// room's blocks, so a deck lies on the top of its posts, and in front of
/// the earth under a chain (`WORLD_Z_BLOCK - 0.5`).
const STRUCTURE_Z: f32 = WORLD_Z_BLOCK - 0.25;
/// Where the rest of a built structure draws: its posts under their decks,
/// its braces and railings. In front of all the scenery, as a door and a
/// moving platform, because a structure carries the player: a house front
/// or a wall picture must not hide what the player stands on.
const STRUCTURE_FRONT_Z: f32 = SCENERY_Z_FRONT + 0.005;
/// The size of a cell of the `Structure` layer.
const STRUCTURE_CELL: f32 = 16.0;

/// Draw one piece of a built structure (a post, a beam, a railing). It is a
/// flat colour until the art of the room's theme takes its place
/// (`terrain_skin::dress_themed_fixtures`).
///
/// A post starts behind the walk it holds up, so a skin's deck meets it:
/// that part draws behind the room's blocks (`STRUCTURE_Z`). The rest draws
/// in front of the scenery (`STRUCTURE_FRONT_Z`).
fn spawn_structure_piece(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    piece: &ambition_platformer2d_world::rooms::StructurePiece,
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
) {
    use ambition_platformer2d_world::rooms::StructureKind;
    let (center, half) = (piece.aabb.center(), piece.aabb.half_size());
    let (top, bottom) = (center.y - half.y, center.y + half.y);
    let split = match piece.kind {
        StructureKind::Post => under_its_walk(world, center.x - half.x, center.x + half.x, top).min(bottom),
        StructureKind::Beam | StructureKind::Rail => top,
    };
    for (y0, y1, z) in [(top, split, STRUCTURE_Z), (split, bottom, STRUCTURE_FRONT_Z)] {
        if y1 - y0 > 0.5 {
            spawn_structure_part(commands, session_scope, world, piece.kind, center.x - half.x, y0, half.x * 2.0, y1 - y0, z, theme);
        }
    }
}

/// The y under the walk a post at `x0..x1` that starts at `top` holds up:
/// the bottom of each block it starts in, or of the cell a slope crosses at
/// its top. `top` when it starts in neither.
fn under_its_walk(world: &ae::World, x0: f32, x1: f32, top: f32) -> f32 {
    let mut y = top;
    loop {
        let below = world
            .blocks
            .iter()
            .filter(|block| {
                let (c, h) = (block.aabb.center(), block.aabb.half_size());
                c.x - h.x < x1 && x0 < c.x + h.x && c.y - h.y <= y + 0.5 && y < c.y + h.y
            })
            .map(|block| block.aabb.center().y + block.aabb.half_size().y)
            .fold(y, f32::max);
        if below <= y {
            break;
        }
        y = below;
    }
    let mid = (x0 + x1) * 0.5;
    for chain in world.chains.iter() {
        for pair in chain.points.windows(2) {
            let (a, b) = if pair[0].x <= pair[1].x { (pair[0], pair[1]) } else { (pair[1], pair[0]) };
            if b.x - a.x > 0.0 && a.x <= mid && mid <= b.x {
                let at = a.y + (b.y - a.y) * (mid - a.x) / (b.x - a.x);
                if top - 0.5 <= at && at < top + STRUCTURE_CELL {
                    y = y.max(((at / STRUCTURE_CELL).floor() + 1.0) * STRUCTURE_CELL);
                }
            }
        }
    }
    y
}

#[allow(clippy::too_many_arguments)]
fn spawn_structure_part(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    kind: ambition_platformer2d_world::rooms::StructureKind,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    z: f32,
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
) {
    use super::terrain_skin::ThemedFixtureKind;
    use ambition_platformer2d_world::rooms::StructureKind;
    let render = BVec2::new(width, height);
    let (colour, fixture) = match kind {
        StructureKind::Post => (Color::srgb(0.36, 0.26, 0.18), ThemedFixtureKind::StructurePost),
        StructureKind::Beam => (Color::srgb(0.42, 0.31, 0.21), ThemedFixtureKind::StructureBeam),
        StructureKind::Rail => (Color::srgba(0.48, 0.36, 0.24, 0.85), ThemedFixtureKind::StructureRail),
    };
    let center = ae::Vec2::new(x + width * 0.5, y + height * 0.5);
    let mut body = commands.spawn_session_scoped(
        session_scope,
        (
            super::sprite_frame::PreparedSpriteFrame::centered(Sprite::from_color(colour, render)).with_plane(),
            Transform::from_translation(world_to_bevy(world, center, z)),
            Name::new(format!("Structure ({kind:?})")),
            FixturePlane::Deck,
            WorldSprite,
            RoomVisual,
        ),
    );
    if let Some(theme) = theme {
        body.insert(super::terrain_skin::ThemedFixture { theme, kind: fixture, min: BVec2::new(x, y), size: render });
    }
}

/// Draw the simulation's rideable surface chains: the earth under each, and
/// each segment as a thin strip turned along it.
///
/// Generic room presentation: any game that authors a chain gets this visual.
/// In a room that names a `theme`, the earth and the strips take the skin of
/// the theme (`chain_skin`).
pub fn spawn_surface_chain_visuals(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    // The theme at a place of the room (`LookZoneSpec`).
    look_at: &dyn Fn(ae::Vec2) -> Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
    // Whether the room has paint, which can take over its slopes.
    painted: bool,
) {
    use super::painted_tiles::{FootprintShape, PaintFootprint};
    let line_of = |chain: &ae::SurfaceChain| {
        let mut points: Vec<BVec2> = chain.points.iter().map(|at| BVec2::new(at.x, at.y)).collect();
        if chain.closed {
            points.extend(points.first().copied());
        }
        PaintFootprint::new(FootprintShape::Line(points))
    };
    use super::chain_skin::{ChainEarth, ChainTurf, TurfFace, FAR_LANE_DIM};
    const THICKNESS: f32 = 8.0;

    // A hidden chain is drawn by the room's art, not here.
    let drawn = || world.chains.iter().filter(|chain| !chain.hidden);
    let theme_of = |chain: &ae::SurfaceChain| chain.points.get(chain.points.len() / 2).and_then(|at| look_at(*at));
    for chain in drawn().filter(|chain| chain.filled && !chain.closed) {
        let earth = commands.spawn_session_scoped(
            session_scope,
            (
                ChainEarth::under(world, &chain.points, theme_of(chain)),
                Transform::from_xyz(0.0, 0.0, WORLD_Z_BLOCK - 0.5),
                Visibility::Visible,
                Name::new(format!("Filled ground: {}", chain.name)),
                RoomVisual,
            ),
        ).id();
        if painted {
            commands.entity(earth).insert(line_of(chain));
        }
    }

    for chain in drawn().filter(|chain| !chain.earth.is_empty()) {
        let earth = commands.spawn_session_scoped(
            session_scope,
            (
                ChainEarth::painted(world, &chain.earth, theme_of(chain)),
                Transform::from_xyz(0.0, 0.0, WORLD_Z_BLOCK - 0.5),
                Visibility::Visible,
                Name::new(format!("Painted earth: {}", chain.name)),
                RoomVisual,
            ),
        ).id();
        if painted {
            commands.entity(earth).insert(line_of(chain));
        }
    }

    // Track in the air (a loop, the ramp into it) has depth lanes and no earth
    // of its own: it is drawn as a band of earth on the side a body does not
    // ride, one band for each lane, at the depth of the lane.
    for chain in drawn().filter(|chain| !chain.depth_lanes.is_empty() && chain.earth.is_empty() && !chain.filled)
    {
        let count = chain.segment_count();
        if count == 0 {
            continue;
        }
        let normal = |segment: usize| {
            let n = chain.normal(segment);
            BVec2::new(n.x, n.y)
        };
        // The way out of the earth at a vertex: between the normals of the
        // two segments that meet at it.
        let out_at = |vertex: usize| {
            let before = if vertex > 0 {
                Some(vertex - 1)
            } else {
                chain.closed.then(|| count - 1)
            };
            let after = if vertex < count { Some(vertex) } else { chain.closed.then_some(0) };
            (before.map_or(BVec2::ZERO, normal) + after.map_or(BVec2::ZERO, normal))
                .try_normalize()
                .unwrap_or(BVec2::NEG_Y)
        };
        let mut lanes: Vec<i8> = (0..count).map(|segment| chain.segment_depth(segment)).collect();
        lanes.sort_unstable();
        lanes.dedup();
        for lane in lanes {
            let segments: Vec<[(BVec2, BVec2); 2]> = (0..count)
                .filter(|segment| chain.segment_depth(*segment) == lane)
                .map(|segment| {
                    let (a, b) = chain.segment(segment);
                    let end = if chain.closed { (segment + 1) % count } else { segment + 1 };
                    [(BVec2::new(a.x, a.y), out_at(segment)), (BVec2::new(b.x, b.y), out_at(end))]
                })
                .collect();
            let (z, dim) = if lane < 0 {
                (WORLD_Z_BLOCK + 0.5, FAR_LANE_DIM)
            } else if lane > 0 {
                (WORLD_Z_PLAYER + 0.3, 1.0)
            } else {
                (WORLD_Z_BLOCK + 1.5, 1.0)
            };
            commands.spawn_session_scoped(
                session_scope,
                (
                    ChainEarth::band(world, &segments, theme_of(chain), dim),
                    Transform::from_xyz(0.0, 0.0, z),
                    Visibility::Visible,
                    Name::new(format!("Track earth: {} lane {}", chain.name, lane)),
                    RoomVisual,
                ),
            );
        }
    }

    for chain in drawn() {
        // How far along the chain the segment starts: the cap of a skin goes
        // on along the whole chain.
        let mut along = 0.0;
        for segment_index in 0..chain.segment_count() {
            let depth = chain.segment_depth(segment_index);
            let (z, color) = if depth < 0 {
                (WORLD_Z_BLOCK + 1.0, Color::srgba(0.12, 0.50, 0.60, 0.78))
            } else if depth > 0 {
                (WORLD_Z_PLAYER + 0.8, Color::srgba(0.08, 0.38, 0.46, 0.98))
            } else {
                (WORLD_Z_BLOCK + 2.0, Color::srgba(0.22, 0.88, 0.96, 0.92))
            };
            let (a_world, b_world) = chain.segment(segment_index);
            let a = world_to_bevy(world, a_world, z);
            let b = world_to_bevy(world, b_world, z);
            let delta = b.truncate() - a.truncate();
            let length = delta.length();
            if length <= f32::EPSILON {
                continue;
            }
            // Turned along the segment, the strip's own up is the side a body
            // rides (`SurfaceChain::normal`).
            let mut strip = commands.spawn_session_scoped(
                session_scope,
                (
                    PreparedSpriteFrame::centered(
                        Sprite::from_color(color, BVec2::new(length, THICKNESS)),
                    ).with_plane(),
                    WorldSprite,
                    Transform::from_translation((a + b) * 0.5)
                        .with_rotation(Quat::from_rotation_z(delta.y.atan2(delta.x))),
                    Name::new(format!(
                        "Surface: {} segment {} depth {}",
                        chain.name, segment_index, depth
                    )),
                    RoomVisual,
                ),
            );
            if let Some(theme) = theme_of(chain) {
                let normal = chain.normal(segment_index);
                let face = TurfFace::of(BVec2::new(normal.x, normal.y));
                strip.insert(ChainTurf { theme, along, length, lane: depth, face });
            }
            // A lane in the air is no ground that the map can paint.
            if painted && depth == 0 {
                strip.insert(line_of(chain));
            }
            along += length;
        }
    }
}

#[derive(Component)]
pub(crate) struct RoomGrid(BVec2);

type OpenRoomGrid = (With<RoomGrid>, Without<PreparedPlanarMesh<ColorMaterial>>);

pub(crate) fn has_open_room_grid(grids: Query<(), OpenRoomGrid>) -> bool {
    !grids.is_empty()
}

pub(crate) fn build_room_grids(
    mut commands: Commands,
    grids: Query<(Entity, &RoomGrid), OpenRoomGrid>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<ColorMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        return;
    };
    for (entity, grid) in &grids {
        commands.entity(entity).try_insert(PreparedPlanarMesh {
            mesh: meshes.add(room_grid_mesh(grid.0)),
            material: materials.add(ColorMaterial::from_color(Color::srgba(0.12, 0.15, 0.22, 0.28))),
        });
    }
}

fn room_grid_mesh(size: BVec2) -> Mesh {
    let mut mesh = TexturedMesh::default();
    let mut strip = |world_center: BVec2, span: BVec2| {
        let center = ae::config::world_size_to_bevy(size, world_center, 0.0).truncate();
        let min = center - span * 0.5;
        let max = center + span * 0.5;
        let corners = [min, BVec2::new(max.x, min.y), max, BVec2::new(min.x, max.y)];
        mesh.append(
            &corners.map(|point| point.as_dvec2()),
            |point| point.as_vec2().extend(0.0),
            |_| Vec2::ZERO,
        );
    };
    let mut x = 0.0;
    while x <= size.x {
        strip(BVec2::new(x, size.y * 0.5), BVec2::new(1.0, size.y));
        x += GRID_STEP;
    }
    let mut y = 0.0;
    while y <= size.y {
        strip(BVec2::new(size.x * 0.5, y), BVec2::new(size.x, 1.0));
        y += GRID_STEP;
    }
    mesh.mesh(RenderAssetUsages::default(), false)
}

/// The side of one tile of a tiled block, in world units: the size of the
/// tile art at full resolution, one pixel to a unit.
const BLOCK_TILE_UNITS: f32 = 32.0;

/// The side of one tile of a block of `render` size, in world units:
/// [`BLOCK_TILE_UNITS`], or a whole multiple of it that keeps the count of
/// tiles on an axis under `MAX_TILES_PER_AXIS` (the sprite slicer warns over
/// that; a 3072 by 3328 floor would be 9984 tiles).
fn tiled_block_tile_units(render: BVec2) -> f32 {
    const MAX_TILES_PER_AXIS: f32 = 32.0;
    let tiles = (render.x.max(render.y) / BLOCK_TILE_UNITS).max(1.0);
    BLOCK_TILE_UNITS * (tiles / MAX_TILES_PER_AXIS).max(1.0).ceil()
}

/// A block that repeats its tile, and the side of one tile in world units.
///
/// `SpriteImageMode::Tiled` sizes a tile as `texture px * stretch_value`, so
/// the stretch that gives this side depends on the texture. The texture of a
/// lower quality tier is smaller (16 px at half, 8 px at quarter), and with a
/// stretch chosen for the 32 px one a `?` block drew four or sixteen `?`.
/// [`fit_tiled_block_tiles`] sets the stretch from the image that is bound.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct TiledBlockTile {
    pub tile_units: f32,
}

impl TiledBlockTile {
    /// The stretch that draws a tile of this side from a texture `texture_px`
    /// wide.
    pub fn stretch_for(self, texture_px: u32) -> f32 {
        self.tile_units / (texture_px.max(1) as f32)
    }
}

/// Keep each tiled block's tile at its world size for the image it has now:
/// at spawn, when the image arrives, and when a quality change or
/// [`EntityArt`] binds another.
///
/// It reads each tiled block on each frame and writes only one whose stretch
/// is wrong, so a settled room marks no sprite changed. A skinned block draws
/// nothing itself (`terrain_skin`), and its pieces have their own scale. A
/// skinned block with [`EntityArt`] draws its art in its own sprite, so its
/// tile is fitted as on any other block. If it is not fitted, a 64 px themed
/// brick keeps the stretch of the 32 px kind tile and shows one quarter of
/// its picture.
pub fn fit_tiled_block_tiles(
    images: Res<Assets<Image>>,
    mut blocks: Query<
        (&TiledBlockTile, WorldSpriteRaster),
        Or<(Without<super::terrain_skin::TerrainSkinned>, With<EntityArt>)>,
    >,
) {
    for (tile, mut raster) in &mut blocks {
        raster.edit(|sprite| {
            let Some(image) = images.get(&sprite.image) else {
                return;
            };
            let want = tile.stretch_for(image.width());
            let bevy::sprite::SpriteImageMode::Tiled { tile_x, tile_y, stretch_value } = sprite.image_mode
            else {
                return;
            };
            if (stretch_value - want).abs() > f32::EPSILON {
                sprite.image_mode =
                    bevy::sprite::SpriteImageMode::Tiled { tile_x, tile_y, stretch_value: want };
            }
        });
    }
}

/// Marker for spawned single-image entity sprites whose `Handle<Image>` is
/// rebound when `GameAssets` is rebuilt for a quality change. It rebinds the
/// handle only, and keeps size, image mode, tint, visibility and entity
/// identity. Do not despawn and respawn instead.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundEntitySprite {
    // `pub(crate)`: `apply_entity_art` rewrites this when a game names its own
    // art for a block. The asset-reload refresher reads it back.
    pub(crate) key: game_assets::EntitySprite,
}

impl BoundEntitySprite {
    fn new(key: game_assets::EntitySprite) -> Self {
        Self { key }
    }
}

fn entity_image<'a>(
    assets: &'a GameAssets,
    key: game_assets::EntitySprite,
    surface: Option<&super::terrain_skin::TerrainSurface>,
) -> Option<&'a Handle<Image>> {
    let themed = match key {
        game_assets::EntitySprite::BrickBlockTile => surface.and_then(|surface| {
            assets.room_dressing.get(surface.theme, game_assets::RoomDressingPart::BreakableBrick)
        }),
        _ => None,
    };
    themed.or_else(|| assets.entities.get(key))
}

/// Apply game-authored [`EntityArt`] over the kind-derived presentation of a
/// block or a door.
///
/// Update `BoundEntitySprite` with the raster so asset reloads keep the
/// resolved binding. Blocks without authored art keep their kind texture.
/// Clear the placeholder tint when named art takes over: `Sprite::color`
/// multiplies the image.
pub fn apply_entity_art(
    mut commands: Commands,
    assets: Option<Res<GameAssets>>,
    mut blocks: Query<
        (
            Entity,
            &EntityArt,
            Option<&super::terrain_skin::TerrainSurface>,
            Option<&mut BoundEntitySprite>,
            Option<&TiledBlockTile>,
            WorldSpriteRaster,
        ),
        Or<(Changed<EntityArt>, Added<BoundEntitySprite>)>,
    >,
) {
    let Some(assets) = assets else {
        return;
    };
    for (entity, EntityArt(art), surface, bound, tile, mut raster) in &mut blocks {
        match bound {
            Some(mut bound) => {
                if bound.key != *art {
                    bound.key = *art;
                }
            }
            // `try_insert`: a block visual is room-scoped, so a room transition
            // can despawn it before the command flush, and `insert` would panic.
            // See `deferred_write_safety`. `flinch_struck_blocks` does the same.
            None => {
                commands
                    .entity(entity)
                    .try_insert(BoundEntitySprite::new(*art));
            }
        }
        // Warn on a missing handle. A per-block override means somebody asked
        // for specific art, so its absence must be reported, not silent.
        let Some(handle) = entity_image(&assets, *art, surface) else {
            warn!(
                "EntityArt names {art:?}, which is not in `GameAssets.entities` — \
                 the block keeps its BlockKind's texture. The sprite is declared \
                 but its image never reached this composition's catalog."
            );
            continue;
        };
        raster.edit(|sprite| {
            if sprite.image != *handle {
                sprite.image = handle.clone();
            }
            // An override on a skinned block restores the block's tiling.
            if let Some(tile) = tile {
                if !matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Tiled { .. }) {
                    sprite.image_mode = bevy::sprite::SpriteImageMode::Tiled {
                        tile_x: true,
                        tile_y: true,
                        stretch_value: tile.stretch_for(BLOCK_TILE_UNITS as u32),
                    };
                }
            }
            if sprite.color != Color::WHITE {
                sprite.color = Color::WHITE;
            }
        });
    }
}

pub fn refresh_entity_sprite_handles_on_game_assets_change(
    assets: Option<Res<GameAssets>>,
    mut sprites: Query<
        (&BoundEntitySprite, Option<&super::terrain_skin::TerrainSurface>, WorldSpriteRaster),
        (
            Without<CharacterAnimator>,
            Without<ambition_sprite_sheet::boss::BossAnimator>,
        ),
    >,
) {
    let Some(assets) = assets else {
        return;
    };
    if !assets.is_changed() {
        return;
    }
    for (bound, surface, mut raster) in &mut sprites {
        if let Some(handle) = entity_image(&assets, bound.key, surface) {
            raster.edit(|sprite| {
                if sprite.image != *handle {
                    sprite.image = handle.clone();
                }
            });
        }
    }
}

pub fn spawn_block(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    block: &ae::Block,
    assets: Option<&GameAssets>,
    // The theme the room of the block names, if it names one
    // (`terrain_skin`).
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
) -> Entity {
    let size = block.aabb.half_size() * 2.0;
    let render = BVec2::new(size.x, size.y);
    // Tiled surfaces repeat the kind's tile at native scale so visible edges
    // match collision edges. Point objects may use prop art. Missing art falls
    // back to a coloured quad. `EntityArt` can replace the default later.
    let tile_key = game_assets::block_tile_sprite(block.kind);
    let is_tiled_surface = tile_key.is_some();
    let tile = TiledBlockTile { tile_units: tiled_block_tile_units(render) };
    let sprite_key = tile_key.or_else(|| game_assets::point_block_sprite(block.kind));
    // An authored placeholder colour wins over every art path at spawn: the
    // shape has no sprite yet. Read it before the art lookup so no texture is
    // bound, and `refresh_entity_sprite_handles_on_game_assets_change` cannot
    // paint over it on an asset reload. `apply_entity_art` creates a binding
    // when a game names art for this block.
    let placeholder = block
        .art_color
        .map(|c| Sprite::from_color(Color::srgba(c[0], c[1], c[2], c[3]), render));
    let sprite_key = if placeholder.is_some() {
        None
    } else {
        sprite_key
    };
    let sprite = if let Some(flat) = placeholder {
        flat
    } else if is_tiled_surface {
        let tile_handle = assets
            .and_then(|a| sprite_key.and_then(|key| a.entities.get(key)))
            .cloned();
        match tile_handle {
            Some(image) => Sprite {
                image,
                custom_size: Some(render),
                image_mode: bevy::sprite::SpriteImageMode::Tiled {
                    tile_x: true,
                    tile_y: true,
                    // For the full-resolution tile, until the image is
                    // here to say its size (`fit_tiled_block_tiles`).
                    stretch_value: tile.stretch_for(BLOCK_TILE_UNITS as u32),
                },
                ..Default::default()
            },
            None => Sprite::from_color(block_color(block.kind), render),
        }
    } else {
        match assets {
            Some(a) => entity_sprite_or_color(a, sprite_key, render, block_color(block.kind)),
            None => Sprite::from_color(block_color(block.kind), render),
        }
    };
    let mut entity = commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame::centered(sprite).with_plane(),
            Transform::from_translation(world_to_bevy(world, block.aabb.center(), block_z(block.kind))),
            Name::new(format!("Block: {}", block.name)),
            // The authored name lets a mid-run overlay subtraction (a broken
            // brick) hide this sprite; see `sync_removed_block_visuals`.
            BlockVisual {
                block_name: block.name.clone(),
                // The durable identity: a bonk arrives as
                // `ContactSource::Block { id, .. }` and has no name.
                geo_id: block.id.clone(),
            },
            RoomVisual,
        ),
    );
    if let Some(key) = sprite_key {
        entity.insert(BoundEntitySprite::new(key));
    }
    if is_tiled_surface && block.art_color.is_none() {
        entity.insert(tile);
    }
    // A block that draws the tile of its kind can take the skin of its room.
    // A placeholder colour is authored and a lock wall has its own art.
    let surface_kind = match block.kind {
        ae::BlockKind::Solid => Some(super::terrain_skin::TerrainSurfaceKind::Solid),
        ae::BlockKind::OneWay => Some(super::terrain_skin::TerrainSurfaceKind::OneWay),
        ae::BlockKind::BlinkWall { tier: ae::BlinkWallTier::Soft } => {
            Some(super::terrain_skin::TerrainSurfaceKind::BlinkSoft)
        }
        ae::BlockKind::BlinkWall { tier: ae::BlinkWallTier::Hard } => {
            Some(super::terrain_skin::TerrainSurfaceKind::BlinkHard)
        }
        ae::BlockKind::Hazard => Some(super::terrain_skin::TerrainSurfaceKind::Hazard),
        _ => None,
    };
    if let (Some(theme), Some(kind), None, false) =
        (theme, surface_kind, block.art_color, is_lock_wall_block(&block.name))
    {
        let min = block.aabb.center() - block.aabb.half_size();
        entity.insert(super::terrain_skin::TerrainSurface {
            theme,
            kind,
            min: BVec2::new(min.x, min.y),
            size: render,
        });
    }
    entity.id()
}

/// Width-to-height aspect of the authored `door_zone.png` (published with
/// `ground = true`, so its bottom edge is the door's feet). A door keeps this
/// aspect instead of stretching to the trigger box. The published texture is
/// 126 x 242 px. Keep in sync with the door drawers in the sprite renderer
/// (`targets/props/entities.py`): all doors have one shape and one size.
pub const DOOR_SPRITE_ASPECT: f32 = 126.0 / 242.0;

/// What a zone that cannot be gone through both ways says over itself, in the
/// colour it is tinted: a one-way door must be unmistakable before the body
/// commits to it (Jon, 2026-11-09: "EXTREMELY clear that it is one way").
pub fn one_way_sign(way: ZoneWay) -> Option<(&'static str, Color)> {
    match way {
        ZoneWay::BothWays => None,
        ZoneWay::OutOnly => Some(("ONE WAY: NO RETURN", Color::srgb(1.0, 0.34, 0.26))),
        ZoneWay::InOnly => Some(("NO EXIT", Color::srgb(0.62, 0.62, 0.66))),
    }
}

/// The side of one cell of the mark of a way out, in world units: one cell
/// of the collision grid, and the usual depth of an edge exit.
pub const EXIT_CELL_UNITS: f32 = 16.0;
/// The width of the published `edge_exit.png`, until the image is here to say
/// its size ([`fit_tiled_block_tiles`]).
const EXIT_CELL_PX: u32 = 128;

/// Draw a block that is not in the room's list, as [`spawn_room_visuals`]
/// draws one that is: in the look of the place where it stands.
pub fn spawn_added_block(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    spec: &ambition_platformer2d_world::rooms::RoomSpec,
    block: &ae::Block,
    assets: Option<&GameAssets>,
) -> Entity {
    let centre = block.aabb.center();
    let theme = ambition_platformer2d_world::rooms::look_pieces(&spec.look_zones, centre, centre + ae::Vec2::ONE)[0].0
        .and_then(|zone| game_assets::ParallaxTheme::from_key(&spec.look_zones[zone].terrain))
        .or_else(|| game_assets::ParallaxTheme::named_by_room_metadata(&spec.metadata));
    spawn_block(commands, session_scope, &spec.world, block, assets, theme)
}

/// The turn that points the exit cell (drawn pointing right) out of the room,
/// and the size the turned mark is laid at: its first axis goes out through
/// the opening and its second goes along it. A tall zone is a way out to the
/// left or the right, a wide one is a way up or down, each to the nearer side.
pub fn exit_mark(zone: ae::Aabb, room: ae::Vec2) -> (f32, BVec2) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (size, center) = (zone.half_size() * 2.0, zone.center());
    if size.y >= size.x {
        (if center.x * 2.0 < room.x { PI } else { 0.0 }, BVec2::new(size.x, size.y))
    } else {
        (if center.y * 2.0 < room.y { FRAC_PI_2 } else { -FRAC_PI_2 }, BVec2::new(size.y, size.x))
    }
}

/// The part of an edge exit that its mark is laid on: one cell deep, along the
/// edge a body crosses to go out. A deep zone (the air under a bridge) is
/// marked where it starts, and is not filled.
fn exit_line(zone: ae::Aabb, room: ae::Vec2) -> ae::Aabb {
    let (half, center) = (zone.half_size(), zone.center());
    let along_x = half.y >= half.x;
    let (depth, at, room) = if along_x { (half.x, center.x, room.x) } else { (half.y, center.y, room.y) };
    let line = depth.min(EXIT_CELL_UNITS * 0.5);
    // Toward the inside of the room, away from the side it goes out at.
    let inward = if at * 2.0 < room { depth - line } else { line - depth };
    if along_x {
        ae::Aabb::new(center + ae::Vec2::new(inward, 0.0), ae::Vec2::new(line, half.y))
    } else {
        ae::Aabb::new(center + ae::Vec2::new(0.0, inward), ae::Vec2::new(half.x, line))
    }
}

/// A zone drawn as a way that cannot be gone through both ways
/// ([`one_way_sign`]).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct OneWayZone(pub ZoneWay);

pub fn spawn_loading_zone(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    zone: &LoadingZone,
    way: ZoneWay,
    assets: Option<&GameAssets>,
    // The theme the room names, if its doors take the door of the theme
    // (`terrain_skin::dress_themed_doors`).
    theme: Option<ambition_sprite_sheet::game_assets::ParallaxTheme>,
) {
    let size = zone.aabb.half_size() * 2.0;
    let edge_exit = zone.activation == LoadingZoneActivation::EdgeExit;
    let bounds = edge_exit.then(|| {
        let size = BVec2::new(world.size.x, world.size.y);
        Rect::from_center_size(BVec2::ZERO, (size - BVec2::splat(16.0)).max(BVec2::ONE))
    });
    let ceiling_exit = edge_exit && size.x >= size.y && zone.aabb.top() <= 1.0;
    let label_position = |gap| {
        let offset = zone.aabb.half_size().y + gap;
        zone.aabb.center() + ae::Vec2::new(0.0, if ceiling_exit { offset } else { -offset })
    };
    // Also over a zone whose picture the scene draws: a way with no return is
    // never a surprise. A place to arrive at says so only over a door drawn
    // here. A gate's zone has no authored exit, and its dial leads through it;
    // the foot of a train or a lift is no door at all.
    let one_way = one_way_sign(way).filter(|_| way != ZoneWay::InOnly || zone.shows_marker());
    if let Some((warning, _)) = one_way {
        let sign = spawn_world_label(
            commands,
            session_scope,
            world,
            format!("fixture:zone_way:{}", zone.id),
            WorldLabelFamily::Fixture,
            label_position(52.0),
            warning,
            20.0,
            bounds,
            None,
        );
        // Named as the zone's picture is, so a gate shut across the exit hides
        // both (`sync_lock_wall_visuals`).
        commands.entity(sign).insert(crate::rendering::primitives::LoadingZoneVisual { id: zone.id.clone() });
    }
    if !zone.shows_marker() { return; }
    let fallback_color = match zone.activation {
        LoadingZoneActivation::EdgeExit => Color::srgba(0.20, 0.95, 1.0, 0.22),
        LoadingZoneActivation::Door => Color::srgba(1.0, 0.72, 0.18, 0.46),
        // Walk-through portal: green, to differ from edge exits.
        LoadingZoneActivation::Walk => Color::srgba(0.40, 1.00, 0.55, 0.30),
    };
    // A `Door` is a standing prop: a bottom-centre anchor plants its feet on
    // the floor face of the trigger box, and it keeps its authored aspect.
    // An edge-exit or walk zone is an opening of any length: one cell of its
    // mark is repeated over it and turned to the way out ([`exit_mark`]).
    let grounded = matches!(zone.activation, LoadingZoneActivation::Door);
    let marked = if edge_exit { exit_line(zone.aabb, world.size) } else { zone.aabb };
    let (turn, _) = exit_mark(zone.aabb, world.size);
    let (_, laid) = exit_mark(marked, world.size);
    let (render, sprite_pos, anchor) = if grounded {
        let height = size.y;
        let width = height * DOOR_SPRITE_ASPECT;
        // Bottom-centre of the box in world space (y-down, so +half_y is the floor).
        let foot = zone.aabb.center() + ae::Vec2::new(0.0, zone.aabb.half_size().y);
        (BVec2::new(width, height), foot, Anchor::BOTTOM_CENTER)
    } else {
        (laid, marked.center(), Anchor::CENTER)
    };
    let sprite_key = match zone.activation {
        LoadingZoneActivation::Door => EntitySprite::DoorZone,
        // A walk zone uses the mark of an edge exit: each fires on overlap,
        // with no prompt.
        LoadingZoneActivation::EdgeExit | LoadingZoneActivation::Walk => EntitySprite::EdgeExit,
    };
    let mut sprite = match assets {
        Some(a) => entity_sprite(a, sprite_key, render, fallback_color),
        None => Sprite::from_color(fallback_color, render),
    };
    if let Some((_, tint)) = one_way {
        sprite.color = tint;
    }
    let cell = TiledBlockTile { tile_units: EXIT_CELL_UNITS };
    let mut transform = Transform::from_translation(world_to_bevy(world, sprite_pos, DOOR_Z));
    if !grounded {
        transform.rotation = Quat::from_rotation_z(turn);
        if sprite.image != Handle::default() {
            sprite.image_mode = bevy::sprite::SpriteImageMode::Tiled {
                tile_x: true,
                tile_y: true,
                stretch_value: cell.stretch_for(EXIT_CELL_PX),
            };
        }
    }
    let mut visual = commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame { raster: sprite, anchor }.with_plane(),
            transform,
            Name::new(format!("Loading zone: {}", zone.name)),
            WorldSprite,
            crate::rendering::primitives::LoadingZoneVisual {
                id: zone.id.clone(),
            },
            RoomVisual,
            BoundEntitySprite::new(sprite_key),
        ),
    );
    if !grounded {
        visual.insert(cell);
    }
    let theme = zone.door_skin().and_then(game_assets::ParallaxTheme::from_key).or(theme);
    if let (LoadingZoneActivation::Door, Some(theme)) = (zone.activation, theme) {
        visual.insert(super::terrain_skin::ThemedDoor(theme));
    }
    if grounded && zone.shows_label() {
        let label = match one_way {
            Some((warning, _)) => format!("{} ({warning})", zone.name),
            None => zone.name.clone(),
        };
        visual.insert(DoorNameplateSource::new(zone.id.clone(), label, zone.aabb));
    }
    if one_way.is_some() {
        visual.insert(OneWayZone(way));
    }
    if !grounded && zone.shows_label() {
        spawn_world_label(
            commands,
            session_scope,
            world,
            format!("fixture:zone:{}", zone.id),
            WorldLabelFamily::Fixture,
            label_position(18.0),
            &zone.name,
            13.0,
            bounds,
            None,
        );
    }
}

/// Common spawn body for an authored entity with a sprite and no label.
/// Hazards, pickups, breakables, enemies and bosses differ only in `kind` and
/// the `EntitySprite` the asset bank resolves.
fn spawn_authored_basic(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    id: &str,
    name: &str,
    aabb: ae::Aabb,
    kind: FeatureVisualKind,
    entity_key: Option<game_assets::EntitySprite>,
    assets: Option<&GameAssets>,
) -> Entity {
    let size = aabb.half_size() * 2.0;
    let render = BVec2::new(size.x, size.y);
    // Initial placeholder colour only; `sync_visuals` repaints from
    // `FeatureView::fighting` on the next frame.
    let sprite = match assets {
        Some(a) => entity_sprite_or_color(a, entity_key, render, feature_color(kind, false, false)),
        None => Sprite::from_color(feature_color(kind, false, false), render),
    };
    let mut entity = commands.spawn_session_scoped(
        session_scope,
        (
            PreparedSpriteFrame::centered(sprite).with_plane(),
            Transform::from_translation(world_to_bevy(world, aabb.center(), feature_z(kind))),
            Name::new(format!("Room entity: {}", name)),
            FeatureVisual { id: id.to_string() },
            RoomVisual,
        ),
    );
    if let Some(key) = entity_key {
        entity.insert(BoundEntitySprite::new(key));
    }
    entity.id()
}

/// Spawn a breakable, chest or hazard that names a look: the prop sheet `look`
/// fills its box, as a lock wall's look does. It is a [`FeatureVisual`], so
/// `sync_visuals` places it, hides it when it breaks and tints it
/// ([`PropTint`]) as it takes hits (a chest has no health, so it stays
/// white); and a [`PropVisual`], so the prop sheet binds when it is loaded and
/// again after a quality change. Until the sheet loads it is `fallback`, the
/// generic sprite of its kind.
#[allow(clippy::too_many_arguments)]
pub(super) fn spawn_feature_look(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    id: &str,
    name: &str,
    aabb: ae::Aabb,
    kind: FeatureVisualKind,
    look: &str,
    fallback_sprite: game_assets::EntitySprite,
    assets: Option<&GameAssets>,
) -> Entity {
    let size = aabb.half_size() * 2.0;
    let render = BVec2::new(size.x, size.y);
    let mut entity = commands.spawn_session_scoped(
        session_scope,
        (
            Transform::from_translation(world_to_bevy(world, aabb.center(), feature_z(kind))),
            Name::new(format!("Room entity: {}", name)),
            FeatureVisual { id: id.to_string() },
            PropVisual {
                id: id.to_string(),
                kind: look.to_string(),
                name: name.to_owned(),
                size: render,
                draw: PropDraw::Structure,
                flip_x: false,
                flip_y: false,
            },
            super::primitives::PropTint(Color::WHITE),
            RoomVisual,
        ),
    );
    match assets.and_then(|a| a.characters.prop_asset_for_kind(look)) {
        Some(asset) => {
            entity.insert(prop_sprite_bundle(PropDraw::Structure, [false; 2], asset, render));
        }
        None => {
            let fallback = feature_color(kind, false, false);
            let sprite = match assets {
                Some(a) => entity_sprite_or_color(a, Some(fallback_sprite), render, fallback),
                None => Sprite::from_color(fallback, render),
            };
            entity.insert(PreparedSpriteFrame::centered(sprite).with_plane());
        }
    }
    entity.id()
}

/// Spawn a pickup whose visual is an animated character sheet (a spinning ring).
/// It is an ordinary [`FeatureVisual`]: `sync_visuals` positions it and hides it
/// on collection. It also carries a [`CharacterAnimator`], so
/// `animate_feature_sprites` plays its looping `idle` row. It floats, so it is
/// centre-anchored.
fn spawn_animated_pickup(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    id: &str,
    name: &str,
    aabb: ae::Aabb,
    asset: &ambition_sprite_sheet::character::CharacterSpriteAsset,
) {
    let size = aabb.half_size() * 2.0;
    let collision = BVec2::new(size.x, size.y);
    let (sprite, anchor, animator) =
        build_character_presentation(asset, collision, Anchor::CENTER);
    commands.spawn_session_scoped(
        session_scope,
        (
            sprite,
            anchor,
            animator,
            Transform::from_translation(world_to_bevy(
                world,
                aabb.center(),
                feature_z(FeatureVisualKind::Pickup),
            )),
            Name::new(format!("Pickup sprite: {name}")),
            FeatureVisual { id: id.to_string() },
            RoomVisual,
        ),
    );
}

fn spawn_authored_hazard(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::HazardVolumeSpec,
    >,
    assets: Option<&GameAssets>,
) {
    spawn_authored_basic(
        commands,
        session_scope,
        world,
        &authored.id,
        &authored.name,
        authored.aabb,
        FeatureVisualKind::Hazard,
        game_assets::entity_sprite_for_hazard(),
        assets,
    );
}

fn spawn_authored_chest(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::ChestSpec,
    >,
    assets: Option<&GameAssets>,
) {
    spawn_authored_basic(
        commands,
        session_scope,
        world,
        &authored.id,
        &authored.name,
        authored.aabb,
        FeatureVisualKind::Chest,
        Some(EntitySprite::ChestClosed),
        assets,
    );
    spawn_chest_label(commands, session_scope, world, &authored.id, &authored.name, authored.aabb);
}

/// The picture of an authored pickup. A story flag and a custom kind have the
/// ability look until they have their own art.
fn pickup_sprite(kind: &ambition_platformer2d_world::rooms::PickupKind) -> EntitySprite {
    use ambition_platformer2d_world::rooms::PickupKind;
    match kind {
        PickupKind::Health { .. } => EntitySprite::PickupHealth,
        PickupKind::Currency { .. } => EntitySprite::PickupCurrency,
        _ => EntitySprite::PickupAbility,
    }
}

/// A chest's name, over its box.
fn spawn_chest_label(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    id: &str,
    name: &str,
    aabb: ae::Aabb,
) {
    let half_h = aabb.half_size().y;
    spawn_world_label(
        commands,
        session_scope,
        world,
        format!("fixture:chest:{id}"),
        WorldLabelFamily::Fixture,
        aabb.center() + ae::Vec2::new(0.0, -half_h - 22.0),
        name,
        14.0,
        None,
        None,
    );
}

fn spawn_authored_interactable(
    commands: &mut Commands,
    session_scope: SessionSpawnScope,
    world: &ae::World,
    authored: &ambition_platformer2d_world::rooms::Authored<
        ambition_platformer2d_world::rooms::InteractableSpec,
    >,
    assets: Option<&GameAssets>,
) {
    let interactable = &authored.payload;
    let (kind, sprite) = if matches!(
        interactable.kind,
        ambition_platformer2d_world::rooms::InteractionKindSpec::Npc { .. }
    ) {
        (FeatureVisualKind::Actor, Some(EntitySprite::NpcTerminal))
    } else if matches!(&interactable.kind, ambition_platformer2d_world::rooms::InteractionKindSpec::Custom(s) if s.starts_with("switch:"))
    {
        (FeatureVisualKind::Switch, None)
    } else {
        return;
    };
    spawn_authored_basic(
        commands,
        session_scope,
        world,
        &authored.id,
        &authored.name,
        authored.aabb,
        kind,
        sprite,
        assets,
    );
    // The nameplate system renders NPC labels. This path spawns only
    // sprites/full/features, so map labels, chest labels and zone labels stay separate.
}

/// Block-name prefixes that `sync_lock_wall_visuals` draws with the
/// `LockWallTile` sprite: encounter lock walls, flag-gated lock walls and
/// scripted mechanism doors.
const LOCK_WALL_BLOCK_PREFIXES: &[&str] = &["lockwall:", "gated_lock:", "mechanism_door:"];

fn is_lock_wall_block(name: &str) -> bool {
    LOCK_WALL_BLOCK_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// How many runs of [`sync_lock_wall_visuals`] a live room must be the same
/// room before a wall of it that opens or shuts is heard: about half a
/// second. The walls of a room are made in its first runs, and the walls of
/// the room before it go in them.
const LOCK_WALL_QUIET_FRAMES: u32 = 30;

/// A lock wall is drawn over the room's scenery and under the cast: it is
/// built world that shuts an opening, and what lies in the opening behind it
/// (the rubble of a breach) shows only when it opens.
const LOCK_WALL_Z: f32 = SCENERY_Z_FRONT + 0.02;

/// The authored `look` of the lock wall that the gate solid `block_name` is:
/// the prop sheet that draws it (a door, a gate).
///
/// A gated wall is named by its own id. An encounter's wall is named by its
/// encounter, and it is the room's wall that authors no gate.
fn lock_wall_look<'a>(
    spec: &'a ambition_platformer2d_world::rooms::RoomSpec,
    block_name: &str,
) -> Option<&'a str> {
    let wall = match block_name.strip_prefix("gated_lock:") {
        Some(id) => spec.lock_walls.iter().find(|wall| wall.gated_by.is_some() && wall.id.trim() == id),
        None => spec.lock_walls.iter().find(|wall| wall.gated_by.is_none()),
    };
    wall.and_then(|wall| wall.look.as_deref())
}

/// The marker of an exit that [`sync_lock_wall_visuals`] hid: the only ones
/// that it shows again, as others hide markers for their own reasons.
#[derive(Component)]
pub struct ShutByGate;

/// Reconcile `LockWallVisual` entities against the lock-wall gate solids in
/// the per-frame collision overlay. Spawn a sprite for each new lock wall;
/// despawn a visual whose block is gone (encounter cleared or failed, flag
/// unlocked).
///
/// The walls live in [`FeatureEcsWorldOverlay::gate_solids`], not the authored
/// `RoomGeometry` base. Read the base only for the world-to-screen frame.
/// Without this system a lock wall collides but is invisible. `LockWallTile`
/// keeps it distinct from ordinary walls.
///
/// A gated wall that opens or shuts while its room is live is heard: a lock
/// that opens, a gate that falls. A wall that stands when its room becomes
/// live makes no sound, and a wall that goes with its room makes none.
///
/// The room that a body enters can take the live room of the room it left.
/// So "the room was live already" is not asked of the live room alone: a room
/// is heard after it has been the same room (the same root, the same
/// geometry) for [`LOCK_WALL_QUIET_FRAMES`] runs of this system. Each door of
/// a room that had just become live fell with a sound, all at one time
/// (Jon, 2026-10-12).
pub fn sync_lock_wall_visuals(
    mut commands: Commands,
    mut sfx: Option<ambition_sfx::SfxWriter>,
    // Each live room: its root, the name of its geometry, and for how many
    // runs it has been that room.
    mut settled: Local<
        bevy::platform::collections::HashMap<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance, (Entity, String, u32)>,
    >,
    active_session: Option<Res<ActiveSessionScope>>,
    // Every live room's walls, each drawn in its own room and stamped with
    // it. A sole-room read did not run while two rooms were live.
    rooms: Query<
        (
            Entity,
            &ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance,
            &ambition_platformer2d_core::RoomGeometry,
            &ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay,
        ),
        With<ambition_platformer2d_shared_tangle::lifecycle::RoomInstanceRoot>,
    >,
    assets: Option<Res<GameAssets>>,
    // The authored walls of each live room, for the look a wall names.
    // Absent: a world with no room set, where each wall is the tile.
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    existing: Query<(
        Entity,
        &LockWallVisual,
        Option<&ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance>,
        Option<&CharacterAnimator>,
    )>,
    // The markers of the exits, for a gate that stands in one.
    mut exits: Query<
        (
            Entity,
            &super::primitives::LoadingZoneVisual,
            &ambition_platformer2d_shared_tangle::lifecycle::InRoomInstance,
            &mut Visibility,
            Has<ShutByGate>,
        ),
        Without<LockWallVisual>,
    >,
) {
    use bevy::math::Vec2 as BVec2;

    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        return;
    };

    // An exit with a gate shut across it does not say "this way": its marker
    // showed through the bars. A gate that opens gives the marker back.
    for (entity, exit, room, mut visibility, was_shut) in &mut exits {
        let gates = rooms.iter().find(|(_, live, ..)| **live == room.0).map(|(.., overlay)| &overlay.gate_solids);
        let shut = gates.filter(|gates| !gates.is_empty()).is_some_and(|gates| {
            let zone = specs.as_ref().and_then(|specs| {
                let (_, definition) = specs.live_rooms().find(|(live, _)| *live == room.0)?;
                specs.rooms().spec(definition).loading_zones.iter().find(|zone| zone.id == exit.id)
            });
            let gates: Vec<_> = gates.iter().map(|gate| gate.aabb).collect();
            zone.is_some_and(|zone| {
                zone.activation != LoadingZoneActivation::Door
                    && ambition_platformer2d_world::rooms::open_beside_gates(zone.aabb, &gates).is_none()
            })
        });
        match (shut, was_shut) {
            (true, _) => {
                visibility.set_if_neq(Visibility::Hidden);
                if !was_shut { commands.entity(entity).try_insert(ShutByGate); }
            }
            (false, true) => {
                *visibility = Visibility::Inherited;
                commands.entity(entity).try_remove::<ShutByGate>();
            }
            (false, false) => {}
        }
    }

    // Index existing visuals by (live room, block name) to diff in linear
    // time. Two live rooms can hold a wall with one name (two instances of
    // one room).
    type Key = (Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, String);
    let mut existing_by_name: bevy::platform::collections::HashMap<Key, (Entity, ae::Vec2, bool)> = bevy::platform::collections::HashMap::new();
    // A wall drawn with the tile while its look's sheet loaded is drawn
    // again with its look once the sheet is there: a room built before the
    // sheet came (a body put straight into it) kept the tile for good.
    let mut redrawn: bevy::platform::collections::HashSet<Key> = bevy::platform::collections::HashSet::new();
    for (entity, visual, room, animator) in &existing {
        let key = (room.map(|room| room.0), visual.block_name.clone());
        let look_came = visual
            .awaits_look
            .as_deref()
            .is_some_and(|look| assets.as_deref().is_some_and(|assets| assets.characters.prop_asset_for_kind(look).is_some()));
        if look_came {
            commands.entity(entity).try_despawn();
            redrawn.insert(key);
            continue;
        }
        // A look whose sheet has a `break` row crumbles when it opens.
        let crumbles = animator.is_some_and(|animator| animator.spec.clip_slot([LOCK_WALL_BREAK_ROW]).is_some());
        existing_by_name.insert(key, (entity, visual.centre, crumbles));
    }
    // Count the runs each live room has been the same room. A room that is
    // new, or that took the place of another, starts again from none.
    let mut heard_rooms = bevy::platform::collections::HashSet::new();
    let mut now = bevy::platform::collections::HashMap::new();
    for (root, room, world, _) in &rooms {
        let runs = match settled.get(room) {
            Some((was_root, was_name, runs)) if *was_root == root && *was_name == world.0.name => runs + 1,
            _ => 0,
        };
        if runs >= LOCK_WALL_QUIET_FRAMES {
            heard_rooms.insert(*room);
        }
        now.insert(*room, (root, world.0.name.clone(), runs));
    }
    *settled = now;
    // A wall is heard in its own live room.
    let mut heard = |room: Option<ambition_platformer2d_shared_tangle::lifecycle::LiveRoomInstance>, id: ambition_sfx::SfxId, pos: ae::Vec2| {
        if let Some(sfx) = sfx.as_mut() {
            sfx.in_space(ambition_vfx::sfx_space(room)).write(ambition_sfx::SfxMessage::Play { id, emitter: (pos).into() });
        }
    };

    // Pass 1: spawn a visual for each lock-wall block without one. Mark
    // consumed keys so pass 2 keeps them.
    let mut consumed: bevy::platform::collections::HashSet<Key> = bevy::platform::collections::HashSet::new();
    let blocks = rooms.iter().flat_map(|(_, room, world, overlay)| {
        overlay.gate_solids.iter().map(move |block| (*room, world, block))
    });
    for (room, world, block) in blocks {
        if !is_lock_wall_block(&block.name) {
            continue;
        }
        let key = (Some(room), block.name.clone());
        if existing_by_name.contains_key(&key) {
            consumed.insert(key);
            continue;
        }
        // A gate that shuts in a room that was live already is heard; one
        // drawn again with its look is not a gate that shuts.
        let shuts = !redrawn.contains(&key) && heard_rooms.contains(&room);
        if block.name.starts_with("gated_lock:") && shuts {
            heard(Some(room), ambition_sfx::ids::WORLD_GATE_FALL, block.aabb.center());
        }
        let size = block.aabb.half_size() * 2.0;
        let render = BVec2::new(size.x, size.y);
        // A wall that names a look is drawn with that sheet, which fills the
        // box of the wall. A look with no sheet loaded draws the tile.
        let look_kind = specs.as_ref().and_then(|specs| {
            let (_, definition) = specs.live_rooms().find(|(live, _)| *live == room)?;
            lock_wall_look(specs.rooms().spec(definition), &block.name)
        });
        let look = look_kind.and_then(|kind| assets.as_deref()?.characters.prop_asset_for_kind(kind));
        if let Some(asset) = look {
            let (raster, anchor, animator) = prop_sprite_bundle(PropDraw::Structure, [false; 2], asset, render);
            let mut wall = commands.spawn_session_scoped(
                session_scope.in_room(Some(room)),
                (
                    PreparedSpriteFrame { raster, anchor }.with_plane(),
                    animator,
                    Transform::from_translation(world_to_bevy(&world.0, block.aabb.center(), LOCK_WALL_Z)),
                    Name::new(format!("LockWall: {}", block.name)),
                    WorldSprite,
                    LockWallVisual {
                        block_name: block.name.clone(),
                        centre: block.aabb.center(),
                        awaits_look: None,
                    },
                    RoomVisual,
                ),
            );
            if shuts {
                wall.insert(LockWallSlide::shuts());
            }
            consumed.insert(key);
            continue;
        }
        // Bright purple fallback, distinct from the solid-block fallback, so a
        // missing tile is obvious.
        let fallback = Color::srgba(0.65, 0.20, 0.85, 0.92);
        let sprite = match assets.as_deref() {
            Some(a) => entity_sprite_or_color(
                a,
                Some(game_assets::EntitySprite::LockWallTile),
                render,
                fallback,
            ),
            None => Sprite::from_color(Color::NONE, render),
        };
        let mut wall = commands.spawn_session_scoped(
            session_scope.in_room(Some(room)),
            (
                PreparedSpriteFrame::centered(sprite).with_plane(),
                Transform::from_translation(world_to_bevy(
                    &world.0,
                    block.aabb.center(),
                    LOCK_WALL_Z,
                )),
                Name::new(format!("LockWall: {}", block.name)),
                WorldSprite,
                LockWallVisual {
                    block_name: block.name.clone(),
                    centre: block.aabb.center(),
                    awaits_look: look_kind.map(str::to_owned),
                },
                BoundEntitySprite::new(game_assets::EntitySprite::LockWallTile),
                RoomVisual,
            ),
        );
        if shuts {
            wall.insert(LockWallSlide::shuts());
        }
        consumed.insert(key);
    }

    // Pass 2: despawn visuals whose gate solid is gone.
    for (key, (entity, centre, crumbles)) in &existing_by_name {
        if !consumed.contains(key) {
            // A wall that opens in a room that stays live is seen to open: its
            // look decides how. One with a `break` row crumbles (its row plays
            // out, and then its picture goes): the way is open from the row's
            // first frame, which draws it broken. Any other goes up into its
            // lintel. A gate is heard also. A wall that goes with its room
            // goes at once.
            if key.0.is_some_and(|room| heard_rooms.contains(&room)) {
                if *crumbles {
                    heard(key.0, ambition_sfx::ids::WORLD_ROCK_BREAK, *centre);
                    heard(key.0, ambition_sfx::ids::WORLD_SECRET_REVEAL, *centre);
                    commands.entity(*entity).remove::<LockWallVisual>().insert(LockWallCrumble);
                    continue;
                }
                if key.1.starts_with("gated_lock:") {
                    heard(key.0, ambition_sfx::ids::WORLD_LOCK_OPEN, *centre);
                }
                commands.entity(*entity).remove::<LockWallVisual>().insert(LockWallSlide::opens());
                continue;
            }
            commands.entity(*entity).try_despawn();
        }
    }
}

/// The row of a lock wall's look that it plays when it opens, if its sheet
/// has one: it breaks apart, and what is left goes with the row's last frame.
pub const LOCK_WALL_BREAK_ROW: &str = "break";

/// A lock wall whose look crumbles as it opens ([`LOCK_WALL_BREAK_ROW`]).
#[derive(Component, Clone, Debug)]
pub struct LockWallCrumble;

/// Play out the `break` row of each lock wall that crumbles, then take its
/// picture away: the breach the room draws behind it is what is left.
pub fn crumble_lock_wall_visuals(
    mut commands: Commands,
    time: Res<Time>,
    mut walls: Query<(Entity, super::actors::SheetBinding, &mut CharacterAnimator), With<LockWallCrumble>>,
    mut scene: super::actors::SheetFramePublication,
) {
    for (entity, mut binding, mut animator) in &mut walls {
        animator.request_clip([LOCK_WALL_BREAK_ROW], ambition_sprite_sheet::character::CharacterAnim::Idle);
        super::actors::advance_bound_sheet(
            entity,
            &mut binding,
            &mut scene,
            &mut animator,
            time.delta_secs(),
            false,
        );
        if animator.clip_finished() {
            commands.entity(entity).try_despawn();
        }
    }
}

/// A lock wall whose picture slides: up into its lintel when it opens, down
/// out of it when it shuts.
///
/// The wall of the simulation opens and shuts at once: this is the picture
/// only. A body can go under a door that is still on its way up.
#[derive(Component, Clone, Debug)]
pub struct LockWallSlide {
    /// The picture goes up, and goes when it is all the way up. `false`: it
    /// comes down, and stays.
    opens: bool,
    elapsed: f32,
    /// The picture as it is when the wall is shut: its size, where it is,
    /// and the part of its image it shows. Read on the first run.
    shut: Option<(BVec2, f32, Option<Rect>)>,
}

impl LockWallSlide {
    fn opens() -> Self {
        Self { opens: true, elapsed: 0.0, shut: None }
    }

    fn shuts() -> Self {
        Self { opens: false, elapsed: 0.0, shut: None }
    }

    /// How long a wall of `height` world units takes: a tall one takes
    /// longer, and a gate comes down faster than it goes up.
    fn seconds(&self, height: f32) -> f32 {
        let up = (0.30 + height / 640.0).clamp(0.35, 0.9);
        if self.opens { up } else { up * 0.45 }
    }
}

/// Slide each lock wall that opens or shuts ([`LockWallSlide`]).
///
/// The picture is cut at the lintel: a door that is part of the way up shows
/// its lower part, in the upper part of its opening. A picture that is a
/// column that tiles (a grille) is not cut: it gets shorter, so its foot goes
/// up and its head stays.
pub fn slide_lock_wall_visuals(
    mut commands: Commands,
    time: Res<Time>,
    mut walls: Query<(Entity, &mut LockWallSlide, WorldSpriteRaster, &mut Transform)>,
) {
    for (entity, mut slide, mut raster, mut transform) in &mut walls {
        raster.edit(|sprite| {
            let (size, y, rect) = *slide.shut.get_or_insert_with(|| {
                // Keep the frame fixed while the wall moves.
                commands.entity(entity).remove::<CharacterAnimator>();
                (sprite.custom_size.unwrap_or(BVec2::ONE), transform.translation.y, sprite.rect)
            });
            slide.elapsed += time.delta_secs();
            let t = (slide.elapsed / slide.seconds(size.y)).clamp(0.0, 1.0);
            let eased = t * t * (3.0 - 2.0 * t);
            let up = if slide.opens { eased } else { 1.0 - eased };
            if t >= 1.0 {
                if slide.opens {
                    commands.entity(entity).try_despawn();
                    return;
                }
                commands.entity(entity).remove::<LockWallSlide>();
            }
            sprite.custom_size = Some(BVec2::new(size.x, (size.y * (1.0 - up)).max(0.01)));
            transform.translation.y = y + size.y * up * 0.5;
            let tiles = matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Sliced(_));
            if let (Some(rect), false) = (rect, tiles) {
                sprite.rect = Some(Rect { min: BVec2::new(rect.min.x, rect.min.y + rect.height() * up), max: rect.max });
            }
        });
    }
}

/// A struck block flinches; the collision box does not move.
///
/// The offset lives only on the visual's transform. Moving the block would
/// lift or push bodies and give rollback an animation to rewind. The geometry
/// is authoritative and static.
///
/// The flinch is against gravity, from the acceleration frame, so a block in a
/// flipped room flinches the way that room means.
pub fn flinch_struck_blocks(
    mut commands: Commands,
    mut struck: MessageReader<ambition_platformer2d_shared_tangle::block_nudge::BlockStruck>,
    time: Res<bevy::time::Time>,
    gravity: Option<Res<ambition_platformer2d_shared_tangle::gravity::GravityField>>,
    blocks: Query<(Entity, &BlockVisual)>,
    mut flinching: Query<(Entity, &mut Transform, &mut BlockFlinch, &BlockVisual)>,
) {
    for message in struck.read() {
        // A re-strike resets the clock and keeps the home. A fresh
        // `BlockFlinch` would have a `None` home, and the pass below would fill
        // it from the displaced position, so the block would drift away from
        // its collider on each hit.
        let mut restruck = false;
        for (_, _, mut flinch, visual) in &mut flinching {
            if visual.geo_id == message.id {
                flinch.elapsed = 0.0;
                restruck = true;
            }
        }
        if restruck {
            continue;
        }
        for (entity, visual) in &blocks {
            if visual.geo_id == message.id {
                commands.entity(entity).try_insert(BlockFlinch {
                    elapsed: 0.0,
                    home: None,
                });
            }
        }
    }

    let down = gravity
        .map(|g| g.gravity_accel(1.0))
        .unwrap_or(ambition_platformer2d_core::Vec2::new(0.0, 1.0));
    let rise = -down.normalize_or(ambition_platformer2d_core::Vec2::new(0.0, 1.0));
    for (entity, mut transform, mut flinch, _) in &mut flinching {
        // Capture the home on the first frame, not at insert, so a second
        // strike does not record the flinched position as home.
        let home = *flinch.home.get_or_insert(transform.translation);
        flinch.elapsed += time.delta_secs();
        let f = ambition_platformer2d_shared_tangle::block_nudge::nudge_fraction(flinch.elapsed);
        if flinch.elapsed >= ambition_platformer2d_shared_tangle::block_nudge::NUDGE_SECONDS {
            transform.translation = home;
            commands.entity(entity).remove::<BlockFlinch>();
            continue;
        }
        let offset = f * ambition_platformer2d_shared_tangle::block_nudge::NUDGE_RISE_PX;
        // World to Bevy: y is flipped, so convert the rise the same way the
        // spawn did.
        transform.translation = home + Vec3::new(rise.x * offset, -rise.y * offset, 0.0);
    }
}

/// Run condition of [`flinch_struck_blocks`]: a block was struck, or one is
/// still flinching (the flinch plays out over frames with no new strike).
pub fn a_block_is_struck_or_flinching(
    struck: Option<Res<bevy::ecs::message::Messages<ambition_platformer2d_shared_tangle::block_nudge::BlockStruck>>>,
    flinching: Query<(), With<BlockFlinch>>,
) -> bool {
    // A peek, not a read (`ambition_platformer2d_core::a_message_waits`).
    struck.is_some_and(|struck| !struck.is_empty()) || !flinching.is_empty()
}

/// A block visual mid-flinch. Presentation only; never rewound.
#[derive(Component, Debug)]
pub struct BlockFlinch {
    elapsed: f32,
    /// Where the quad sits at rest, captured on the first frame of the flinch.
    home: Option<Vec3>,
}

/// A block visual hidden because its block is not in the room now, with what to
/// give back: its visibility, and its place in the room's terrain skin, which
/// draws the block apart from its own quad.
#[derive(Component)]
pub struct RemovedBlockVisual {
    visibility: Visibility,
    surface: Option<super::terrain_skin::TerrainSurface>,
}

/// Run condition of [`sync_removed_block_visuals`]: a live room's overlay
/// names a removed block, or a visual is hidden for one.
pub fn a_room_has_removed_blocks(
    overlays: Query<&ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay>,
    hidden: Query<(), With<RemovedBlockVisual>>,
) -> bool {
    !hidden.is_empty() || overlays.iter().any(|overlay| !overlay.removed_block_names.is_empty())
}

/// Hide the sprite of any authored block the collision overlay subtracts
/// this frame (`removed_block_names`). The overlay already drops the block from
/// collision (`apply_overlay_subtractions`); this removes it from the drawn
/// world, without editing the authored
/// [`RoomGeometry`](ambition_platformer2d_core::RoomGeometry) base.
///
/// A block that is back in the room (a rewind undid the break) is shown again.
/// Generic over the block name, so it serves every game.
///
/// # A name in both lists is a replacement
///
/// A contributor that changes what an authored block is states it as a
/// subtraction by name plus an addition with the same name, box and `GeoId`
/// (Mary-O's `contribute_discovered_hidden_blocks_to_overlay` promotes a
/// struck `BonkOnly` to a `Solid`). So a subtracted name that the same overlay
/// re-adds is skipped. `rebuild_feature_ecs_world_overlay` refills both lists
/// together, so there is no ordering hazard.
///
/// Do not draw everything in `overlay.blocks`. Most of it is engine collision
/// volumes (pogo targets, breakable ghosts) with `GeoId::anon()` and synthetic
/// names that never appear in `removed_block_names`. Only the intersection of
/// the two lists means "replaced".
///
/// Each block visual reads the overlay of its own live room (its stamp, or
/// the sole live room), so a brick broken in one live room does not take the
/// same-named brick of another (view half, cut V2j).
pub fn sync_removed_block_visuals(
    mut commands: Commands,
    overlays: ambition_platformer2d_shared_tangle::lifecycle::LiveRoomOf<
        ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay,
    >,
    mut blocks: Query<(
        Entity,
        &BlockVisual,
        &mut Visibility,
        Option<&super::terrain_skin::TerrainSurface>,
        Option<&RemovedBlockVisual>,
    )>,
) {
    for (entity, visual, mut visibility, surface, hidden) in &mut blocks {
        // A block whose live room cannot be told, or whose room has no
        // overlay, keeps its visual.
        let Some(overlay) = overlays.of(entity) else {
            continue;
        };
        // The replacement half: see the header.
        let removed = overlay.removed_block_names.contains(&visual.block_name)
            && !overlay.blocks.iter().any(|block| block.name == visual.block_name);
        match hidden {
            None if removed => {
                commands.entity(entity)
                    .insert(RemovedBlockVisual { visibility: *visibility, surface: surface.cloned() })
                    .remove::<super::terrain_skin::TerrainSurface>();
                *visibility = Visibility::Hidden;
            }
            Some(before) if !removed => {
                *visibility = before.visibility;
                let mut block = commands.entity(entity);
                block.remove::<RemovedBlockVisual>();
                if let Some(surface) = before.surface.clone() {
                    block.insert(surface);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod flinch_tests {
    use super::*;

    /// A struck block rises and settles home over the frames after the
    /// strike, with no strike message on them: the pass runs while a flinch
    /// plays, not only on the frame of the strike.
    #[test]
    fn a_struck_block_flinches_and_settles_home() {
        let mut app = App::new();
        app.add_plugins(bevy::MinimalPlugins);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(16)));
        app.add_message::<ambition_platformer2d_shared_tangle::block_nudge::BlockStruck>();
        app.add_systems(Update, flinch_struck_blocks.run_if(a_block_is_struck_or_flinching));
        let id = ambition_platformer2d_core::GeoId::anon();
        let block = app
            .world_mut()
            .spawn((BlockVisual { block_name: "brick".into(), geo_id: id.clone() }, Transform::default()))
            .id();
        app.update();
        app.world_mut().write_message(ambition_platformer2d_shared_tangle::block_nudge::BlockStruck::new(id));
        app.update();
        let frames = (ambition_platformer2d_shared_tangle::block_nudge::NUDGE_SECONDS / 0.016) as usize + 8;
        let mut rose = false;
        for _ in 0..frames {
            app.update();
            rose |= app.world().get::<Transform>(block).unwrap().translation != Vec3::ZERO;
        }
        assert!(rose, "the struck block never rose");
        assert!(app.world().get::<BlockFlinch>(block).is_none(), "the flinch never finished");
        assert_eq!(app.world().get::<Transform>(block).unwrap().translation, Vec3::ZERO, "the block did not settle home");
    }
}

#[cfg(test)]
mod tiled_block_tile_tests {
    use super::*;

    /// A `?` block is 32 units and its tile is 32 px at full quality, 16 px at
    /// half and 8 px at quarter. At each, the block is one tile.
    #[test]
    fn a_tile_keeps_its_world_size_at_each_texture_tier() {
        for texture_px in [32_u32, 16, 8] {
            let mut app = App::new();
            app.add_plugins(bevy::asset::AssetPlugin::default());
            app.init_asset::<Image>();
            app.add_systems(Update, fit_tiled_block_tiles);
            let image = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_fill(
                bevy::render::render_resource::Extent3d {
                    width: texture_px,
                    height: texture_px,
                    depth_or_array_layers: 1,
                },
                bevy::render::render_resource::TextureDimension::D2,
                &[0, 0, 0, 255],
                bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
                bevy::asset::RenderAssetUsages::default(),
            ));
            let render = BVec2::splat(32.0);
            let tile = TiledBlockTile { tile_units: tiled_block_tile_units(render) };
            let block = app
                .world_mut()
                .spawn((
                    tile,
                    Sprite {
                        image,
                        custom_size: Some(render),
                        image_mode: bevy::sprite::SpriteImageMode::Tiled {
                            tile_x: true,
                            tile_y: true,
                            stretch_value: tile.stretch_for(BLOCK_TILE_UNITS as u32),
                        },
                        ..Default::default()
                    },
                ))
                .id();
            app.update();
            let sprite = app.world().entity(block).get::<Sprite>().expect("the block's sprite");
            let bevy::sprite::SpriteImageMode::Tiled { stretch_value, .. } = sprite.image_mode else {
                panic!("the block stopped tiling");
            };
            assert_eq!(
                texture_px as f32 * stretch_value,
                32.0,
                "a {texture_px} px tile must still be 32 units on a side"
            );
        }
    }

    /// The cap on the count of tiles is a whole multiple of the tile, so a
    /// large floor keeps whole tiles.
    #[test]
    fn a_large_surface_takes_a_whole_multiple_of_the_tile() {
        assert_eq!(tiled_block_tile_units(BVec2::new(32.0, 32.0)), 32.0);
        assert_eq!(tiled_block_tile_units(BVec2::new(1024.0, 64.0)), 32.0);
        assert_eq!(tiled_block_tile_units(BVec2::new(3072.0, 3328.0)), 128.0);
    }
}

#[cfg(test)]
mod lock_wall_visual_tests {
    use super::*;
    use ambition_platformer2d_core::RoomGeometry;
    use ambition_platformer2d_shared_tangle::feature_overlay::FeatureEcsWorldOverlay;

    fn room() -> RoomGeometry {
        RoomGeometry(ae::World::new(
            "test",
            ae::Vec2::new(800.0, 600.0),
            ae::Vec2::new(50.0, 50.0),
            Vec::new(),
        ))
    }

    fn gate_wall() -> ae::Block {
        ae::Block::solid(
            "lockwall:goblin_encounter",
            ae::Vec2::new(300.0, 300.0),
            ae::Vec2::new(16.0, 100.0),
        )
    }

    #[test]
    fn a_sliding_lock_wall_keeps_its_crop_without_a_plane_sprite() {
        let mut app = App::new();
        app.init_resource::<Time>().add_systems(Update, slide_lock_wall_visuals);
        let raster = Sprite {
            custom_size: Some(Vec2::new(40.0, 100.0)),
            rect: Some(Rect::new(0.0, 0.0, 40.0, 100.0)),
            ..default()
        };
        let wall = app.world_mut().spawn((
            LockWallSlide::opens(),
            PreparedSpriteFrame::centered(raster).with_plane(),
        )).id();
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(100));
        app.update();
        let clipped = app.world().get::<PreparedSpriteFrame>(wall).unwrap().raster.rect.unwrap();
        assert!(clipped.min.y > 0.0);
        assert_eq!(app.world().get::<Sprite>(wall).unwrap().rect, Some(clipped));

        app.world_mut().entity_mut(wall).remove::<Sprite>();
        app.update();
        let frame = app.world().get::<PreparedSpriteFrame>(wall).unwrap();
        let crop = frame.raster.rect.unwrap();
        assert!(crop.min.y > clipped.min.y);
        assert_eq!(crop.max, clipped.max);
        let y = app.world().get::<Transform>(wall).unwrap().translation.y;
        assert!((y + frame.raster.custom_size.unwrap().y * 0.5 - 50.0).abs() < 1e-5);
    }

    #[cfg(feature = "card_view")]
    #[test]
    fn a_crumbling_lock_wall_finishes_without_a_plane_sprite() {
        use crate::rendering::card_view::{CardViewMode, CardViewSettings};
        use ambition_sprite_sheet::character::{
            try_load_spec_for_target, CharacterSpriteAsset, CharacterSpritePage, SheetTuning,
        };

        let content = ambition_sprite_sheet::test_support::shared_sprites();
        let asset = CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec: try_load_spec_for_target(&content, "castle_cracked_wall", &SheetTuning::default()).unwrap(),
            pages: vec![CharacterSpritePage { texture: Handle::default(), layout: Handle::default() }],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let (raster, anchor, animator) = prop_sprite_bundle(PropDraw::Structure, [false; 2], &asset, Vec2::new(48.0, 96.0));
        let mut app = App::new();
        app.init_resource::<Time>()
            .insert_resource(CardViewSettings::for_game(CardViewMode::SideOn))
            .add_systems(Update, crumble_lock_wall_visuals);
        let wall = app.world_mut().spawn((LockWallCrumble, animator, PreparedSpriteFrame { raster, anchor })).id();
        let mut indices = bevy::platform::collections::HashSet::new();
        for _ in 0..240 {
            app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
            app.update();
            let world = app.world();
            let Some(frame) = world.get::<PreparedSpriteFrame>(wall) else { break };
            assert!(world.get::<Sprite>(wall).is_none());
            indices.insert(frame.raster.texture_atlas.as_ref().unwrap().index);
        }
        assert!(indices.len() > 1);
        assert!(app.world().get_entity(wall).is_err());
    }

    fn lock_wall_names(app: &mut App) -> Vec<String> {
        let mut q = app.world_mut().query::<&LockWallVisual>();
        let mut names: Vec<String> = q.iter(app.world()).map(|v| v.block_name.clone()).collect();
        names.sort();
        names
    }

    /// The sounds this system wrote, by cue id.
    fn heard(app: &mut App) -> Vec<ambition_sfx::SfxId> {
        app.world_mut()
            .resource_mut::<bevy::ecs::message::Messages<ambition_sfx::OwnedSfxMessage>>()
            .drain()
            .filter_map(|message| match message.request {
                ambition_sfx::SfxMessage::Play { id, .. } => Some(id),
                _ => None,
            })
            .collect()
    }

    /// A door that opens in a room is heard, and so is one that shuts. The
    /// doors a room has when a body enters it are not heard, and the doors
    /// of the room it left are not: the next room takes the live room of the
    /// room before it, and each of its doors fell with a sound at one time.
    #[test]
    fn a_door_is_heard_when_it_opens_and_not_when_its_room_is_entered() {
        let door = || ae::Block::solid("gated_lock:nave_door", ae::Vec2::new(300.0, 300.0), ae::Vec2::new(32.0, 128.0));
        let mut app = App::new();
        app.add_message::<ambition_sfx::OwnedSfxMessage>();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), room());
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            FeatureEcsWorldOverlay { gate_solids: vec![door()], ..Default::default() },
        );
        app.add_systems(Update, sync_lock_wall_visuals);
        let overlay = |app: &mut App, solids: Vec<ae::Block>| {
            ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<FeatureEcsWorldOverlay>(app.world_mut())
                .expect("the live room has a collision overlay")
                .gate_solids = solids;
        };

        // The room is entered with its door shut.
        for _ in 0..LOCK_WALL_QUIET_FRAMES + 5 {
            app.update();
        }
        assert!(heard(&mut app).is_empty(), "a door that stands when its room is entered makes no sound");

        // The door opens, then it shuts again.
        overlay(&mut app, Vec::new());
        app.update();
        assert_eq!(heard(&mut app), vec![ambition_sfx::ids::WORLD_LOCK_OPEN], "a door that opens is heard one time");
        overlay(&mut app, vec![door()]);
        app.update();
        assert_eq!(heard(&mut app), vec![ambition_sfx::ids::WORLD_GATE_FALL], "a door that shuts is heard one time");

        // The body goes to the next room, which takes this live room: the
        // door of the room it left goes, and the doors of the next room come.
        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<RoomGeometry>(app.world_mut())
            .expect("the live room has its geometry")
            .0
            .name = "the next room".into();
        overlay(&mut app, vec![ae::Block::solid("gated_lock:next_door", ae::Vec2::new(500.0, 300.0), ae::Vec2::new(32.0, 128.0))]);
        for _ in 0..5 {
            app.update();
        }
        assert!(heard(&mut app).is_empty(), "the doors of a room that is entered make no sound");
    }

    /// The reconcile reads the overlay's `gate_solids`, not the authored base:
    /// a gate solid spawns a `LockWallVisual`, and dropping it from the overlay
    /// despawns the visual.
    #[test]
    fn lock_wall_visual_tracks_overlay_gate_solids() {
        let mut app = App::new();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(
            app.world_mut(),
            room(),
        );
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay {
            gate_solids: vec![gate_wall()],
            ..Default::default()
        });
        app.add_systems(Update, sync_lock_wall_visuals);

        app.update();
        assert_eq!(
            lock_wall_names(&mut app),
            vec!["lockwall:goblin_encounter".to_string()],
            "a gate solid spawns its LockWallVisual"
        );

        // The contributor stops deriving the wall, so the visual despawns.
        ambition_platformer2d_shared_tangle::lifecycle::sole_live_room_component_mut::<FeatureEcsWorldOverlay>(app.world_mut()).expect("the live room has a collision overlay")
            .gate_solids
            .clear();
        app.update();
        assert!(
            lock_wall_names(&mut app).is_empty(),
            "dropping the gate solid despawns the LockWallVisual"
        );
    }

    /// View half, cut V2d: each live room draws its own lock walls. Two live
    /// rooms of different sizes hold a wall with one name (two instances of
    /// one room do). Each wall is drawn once, stamped with its room, and
    /// placed by its room's flip. When one room's wall drops, only that
    /// room's visual goes. Before V2d this road read the sole live room and
    /// drew no wall while two rooms were live.
    #[test]
    fn each_live_room_draws_its_own_lock_walls() {
        use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
        let geometry = |w: f32, h: f32| {
            ae::RoomGeometry(ae::World::new("lock room", ae::Vec2::new(w, h), ae::Vec2::new(16.0, 16.0), Vec::new()))
        };
        let walls = || FeatureEcsWorldOverlay {
            gate_solids: vec![gate_wall()],
            ..Default::default()
        };
        let second = LiveRoomInstance::ACTIVATION.next();
        let mut app = App::new();
        let first_root =
            ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), geometry(800.0, 600.0));
        app.world_mut().entity_mut(first_root).insert(walls());
        let second_root =
            ambition_platformer2d_shared_tangle::lifecycle::spawn_live_room(app.world_mut(), second, geometry(400.0, 300.0));
        app.world_mut().entity_mut(second_root).insert(walls());
        app.add_systems(Update, sync_lock_wall_visuals);
        let drawn = |app: &mut App| {
            let mut drawn: Vec<(LiveRoomInstance, bevy::math::Vec2)> = app
                .world_mut()
                .query_filtered::<(&InRoomInstance, &Transform), With<LockWallVisual>>()
                .iter(app.world())
                .map(|(room, transform)| (room.0, transform.translation.truncate()))
                .collect();
            drawn.sort_by_key(|(room, _)| *room);
            drawn
        };
        // The wall's centre is (308, 350).
        let flip = |w: f32, h: f32| bevy::math::Vec2::new(308.0 - w * 0.5, h * 0.5 - 350.0);
        app.update();
        app.update();
        assert_eq!(
            drawn(&mut app),
            vec![(LiveRoomInstance::ACTIVATION, flip(800.0, 600.0)), (second, flip(400.0, 300.0))],
            "a live room's lock wall was not drawn once, in its own room"
        );
        app.world_mut()
            .get_mut::<FeatureEcsWorldOverlay>(second_root)
            .expect("the second room's overlay")
            .gate_solids
            .clear();
        app.update();
        assert_eq!(
            drawn(&mut app),
            vec![(LiveRoomInstance::ACTIVATION, flip(800.0, 600.0))],
            "a wall that dropped in one room took the other room's visual, or kept its own"
        );
    }

    fn shown(app: &App, visual: Entity) -> bool {
        app.world().get::<Visibility>(visual).is_some_and(|visibility| *visibility != Visibility::Hidden)
    }

    /// The removed-block reconcile hides exactly the block visuals the
    /// overlay subtracts this frame, and shows one that is back (a rewind undid the
    /// break) with its place in the terrain skin.
    #[test]
    fn only_subtracted_blocks_are_hidden_and_they_come_back() {
        use crate::rendering::terrain_skin::{TerrainSurface, TerrainSurfaceKind};
        let mut app = App::new();
        let skin = TerrainSurface {
            theme: ambition_sprite_sheet::game_assets::ParallaxTheme::from_key("cave").expect("a theme"),
            kind: TerrainSurfaceKind::Solid, min: BVec2::ZERO, size: BVec2::splat(16.0),
        };
        let brick = app
            .world_mut()
            .spawn((BlockVisual {
                block_name: "brick_1".to_string(),
                geo_id: ambition_platformer2d_core::GeoId::anon(),
            }, Visibility::Inherited, skin))
            .id();
        let ground = app
            .world_mut()
            .spawn((BlockVisual {
                block_name: "ground_open_teach".to_string(),
                geo_id: ambition_platformer2d_core::GeoId::anon(),
            }, Visibility::Inherited))
            .id();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay {
            removed_block_names: vec!["brick_1".to_string()],
            ..Default::default()
        });
        app.add_systems(Update, sync_removed_block_visuals);

        app.update();
        assert!(
            !shown(&app, brick),
            "the subtracted brick's visual is hidden"
        );
        assert!(
            shown(&app, ground),
            "an un-subtracted block's visual is left standing"
        );
        assert!(app.world().get::<TerrainSurface>(brick).is_none(), "the skin of the room draws it no more");
        let mut overlays = app.world_mut().query::<&mut FeatureEcsWorldOverlay>();
        overlays.single_mut(app.world_mut()).unwrap().removed_block_names.clear();
        app.update();
        assert!(shown(&app, brick), "a brick that is back is drawn again");
        assert_eq!(app.world().get::<TerrainSurface>(brick), Some(&skin));
    }

    /// A name in both overlay lists is a replacement, and the visual survives.
    ///
    /// Also: an added block under a different name (like every engine pogo or
    /// breakable volume) must not rescue an ordinary removal.
    #[test]
    fn a_replaced_block_keeps_its_visual_while_a_removed_one_does_not() {
        let mut app = App::new();
        let promoted = app
            .world_mut()
            .spawn((BlockVisual {
                block_name: "maryo_block:Hidden:AlwaysCoin:1".to_string(),
                geo_id: ambition_platformer2d_core::GeoId::anon(),
            }, Visibility::Inherited))
            .id();
        let broken = app
            .world_mut()
            .spawn((BlockVisual {
                block_name: "brick_1".to_string(),
                geo_id: ambition_platformer2d_core::GeoId::anon(),
            }, Visibility::Inherited))
            .id();
        ambition_platformer2d_shared_tangle::lifecycle::insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay {
            removed_block_names: vec![
                "maryo_block:Hidden:AlwaysCoin:1".to_string(),
                "brick_1".to_string(),
            ],
            blocks: vec![
                // The replacement: same name as the subtraction above.
                ae::Block::solid(
                    "maryo_block:Hidden:AlwaysCoin:1",
                    ae::Vec2::new(100.0, 100.0),
                    ae::Vec2::new(16.0, 16.0),
                ),
                // The poison: an unrelated overlay block, shaped like an engine
                // pogo volume.
                ae::Block::solid(
                    "ecs-pogo-target 7 0",
                    ae::Vec2::new(400.0, 200.0),
                    ae::Vec2::new(16.0, 16.0),
                ),
            ],
            ..Default::default()
        });
        app.add_systems(Update, sync_removed_block_visuals);

        app.update();
        assert!(
            shown(&app, promoted),
            "a block the same overlay is RE-ADDING was replaced, not removed — its \
             visual is what the replacement wants dressed (queue D69)",
        );
        assert!(
            !shown(&app, broken),
            "an ordinary subtraction still hides: an added block under another \
             name does not rescue it",
        );
    }

    /// Each block visual reads its own live room's overlay (view half, cut
    /// V2j). Two live instances of one room, each with a brick of the same
    /// name: the brick broken in the second instance loses its visual, and
    /// the same brick in the first instance keeps it. Before, the reconcile
    /// read the sole live room, so while two rooms were live no broken brick
    /// lost its visual.
    #[test]
    fn a_brick_broken_in_one_live_room_keeps_the_same_brick_of_another() {
        use ambition_platformer2d_shared_tangle::lifecycle::{
            insert_live_room_component, spawn_live_room, InRoomInstance, LiveRoomInstance,
        };
        let mut app = App::new();
        insert_live_room_component(app.world_mut(), FeatureEcsWorldOverlay::default());
        let second = LiveRoomInstance::ACTIVATION.next();
        spawn_live_room(
            app.world_mut(),
            second,
            FeatureEcsWorldOverlay {
                removed_block_names: vec!["brick_1".to_string()],
                ..Default::default()
            },
        );
        let brick = |room| {
            (
                BlockVisual {
                    block_name: "brick_1".to_string(),
                    geo_id: ambition_platformer2d_core::GeoId::anon(),
                },
                InRoomInstance(room),
                Visibility::Inherited,
            )
        };
        let kept = app.world_mut().spawn(brick(LiveRoomInstance::ACTIVATION)).id();
        let broken = app.world_mut().spawn(brick(second)).id();
        app.add_systems(Update, sync_removed_block_visuals);
        app.update();
        assert!(!shown(&app, broken), "the brick broken in the second room kept its visual");
        assert!(shown(&app, kept), "the first room's brick lost its visual to the second room's break");
    }

    /// With no live room overlay (a minimal app), the reconcile is a graceful
    /// no-op rather than a panic — it never hides a block on its own.
    #[test]
    fn removed_block_visual_is_inert_without_an_overlay() {
        let mut app = App::new();
        let brick = app
            .world_mut()
            .spawn((BlockVisual {
                block_name: "brick_1".to_string(),
                geo_id: ambition_platformer2d_core::GeoId::anon(),
            }, Visibility::Inherited))
            .id();
        app.add_systems(Update, sync_removed_block_visuals);
        app.update();
        assert!(
            shown(&app, brick),
            "no overlay ⇒ nothing is subtracted"
        );
    }
}

#[cfg(test)]
mod prop_geometry_tests {
    use super::*;
    use ambition_sprite_sheet::character::sheets::{try_load_spec_for_target, SheetTuning};

    #[test]
    fn a_remote_control_keeps_its_own_picture_bright() {
        use ambition_entity_catalog::placements::{InteractableSpec, InteractionKindSpec, PlacementSchema};
        use ambition_platformer2d_world::{placements::PlacementRecord, rooms::RoomSpec};
        let mut room = RoomSpec::new("store", ae::World::new("store", BVec2::splat(500.0), BVec2::ZERO, vec![]));
        let prop = |name: &str, x| PropSpec {
            id: name.into(), name: name.into(), kind: "bell".into(),
            pos: BVec2::new(x, 50.0), size: BVec2::splat(30.0),
            rotation_radians: 0.0, flip_x: false, flip_y: false, draw: PropDraw::Decoration,
            draw_order: None, scenery_depth: None, present_when: None,
        };
        room.props = vec![prop("on display", 20.0), prop("service", 180.0)];
        let mut switch = InteractableSpec::new("Ring", InteractionKindSpec::Custom("switch:call".into()));
        switch.prop = Some("service".into());
        room.placements.push(PlacementRecord::new("call", PlacementSchema::Interactable(switch),
            ae::Aabb::new(room.props[0].pos, BVec2::splat(10.0))));
        let responses = responsive_props(&room, &PropSheets::default(), None);
        assert!(!responses[0].active && responses[1].active);
        assert!(responses.iter().all(|response| response.control_x.is_none()));
        room.placements[0].aabb = ae::Aabb::new(room.props[1].pos, BVec2::splat(10.0));
        let responses = responsive_props(&room, &PropSheets::default(), None);
        assert_eq!(responses[1].control_x, Some(room.props[1].pos.x));
    }

    /// A prop drawn upside down is the mirror of the prop drawn upright (the
    /// head of a pipe that hangs from a ceiling). The pipe-head sheet is
    /// trimmed: its art starts two rows under the top of its frame.
    ///
    /// Measured before: the flip turned the picture inside its trimmed rect
    /// and left the rect where it was, so the head's art stood two rows off
    /// the shaft it joins (Jon, 2026-10-08: a gap above the bottom cap).
    #[test]
    fn a_prop_drawn_upside_down_is_the_mirror_of_the_upright_prop() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::character::{CharacterSpriteAsset, CharacterSpritePage};
        let spec = try_load_spec_for_target(&sprite_content, "super_mary_o_pipe_top", &SheetTuning::new(1.0, 0))
            .expect("the pipe-head sheet is baked into the manifest");
        let asset = CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec,
            pages: vec![CharacterSpritePage { texture: Handle::default(), layout: Handle::default() }],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let authored = BVec2::new(64.0, 32.0);
        // `(top, bottom)` of the drawn art about the middle of its box, +y up.
        let drawn = |flip_y: bool| {
            let (mut sprite, mut anchor, mut animator) = prop_sprite_bundle(PropDraw::Enclosure, [false, flip_y], &asset, authored);
            assert_eq!(sprite.flip_y, flip_y);
            let built_anchor = anchor;
            super::super::actors::draw_held_frame(&mut sprite, &mut animator, &mut anchor, false);
            assert_eq!(anchor, built_anchor, "a frame update keeps the mirrored trim");
            let size = sprite.custom_size.expect("a sized sprite");
            let middle = -anchor.0.y * size.y;
            (middle + size.y * 0.5, middle - size.y * 0.5)
        };
        let (top, bottom) = drawn(false);
        assert!(top < authored.y * 0.5 - 1.0, "premise: the upright art starts under the top of its box ({top})");
        assert!((bottom + authored.y * 0.5).abs() < 0.01, "premise: the upright art stands on the bottom of its box ({bottom})");

        let (flipped_top, flipped_bottom) = drawn(true);
        assert!(
            (flipped_top + bottom).abs() < 0.01 && (flipped_bottom + top).abs() < 0.01,
            "upside down the art spans {flipped_bottom}..{flipped_top}; the mirror of {bottom}..{top} is {}..{}",
            -top,
            -bottom
        );
    }

    /// A piece of built world samples inside its frame, so its edge row is
    /// opaque and the pieces of a pipe show no line between them.
    ///
    /// Measured before, in a capture of the first pipe of 1-1 at 1280x720:
    /// a line across the shaft where its first tile starts, with the tiles
    /// overlapped by 2 px. The edge row of a tile was filtered against the
    /// transparent padding of its atlas, and drawn part transparent and
    /// darker (Jon, 2026-10-08: "many seams in the pipe parts").
    #[test]
    fn a_prop_that_fills_its_box_samples_inside_its_frame() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::character::{CharacterSpriteAsset, CharacterSpritePage};
        let asset = |target: &str| CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec: try_load_spec_for_target(&sprite_content, target, &SheetTuning::new(1.0, 0))
                .expect("the pipe sheets are baked into the manifest"),
            pages: vec![CharacterSpritePage { texture: Handle::default(), layout: Handle::default() }],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        };
        let authored = BVec2::new(64.0, 32.0);
        // The shaft's frame is 53 x 32 texels and the head's is 61 x 30
        // (their published sheet records).
        for (target, texels) in [
            ("super_mary_o_pipe_body", BVec2::new(53.0, 32.0)),
            ("super_mary_o_pipe_top", BVec2::new(61.0, 30.0)),
        ] {
            let asset = asset(target);
            for draw in [PropDraw::Structure, PropDraw::Enclosure] {
                let (sprite, _, animator) = prop_sprite_bundle(draw, [false; 2], &asset, authored);
                assert!(animator.samples_inside_frame, "{target} as {draw:?}");
                assert_eq!(
                    sprite.rect,
                    Some(Rect::new(0.5, 0.5, texels.x - 0.5, texels.y - 0.5)),
                    "{target} as {draw:?} samples half a texel inside its frame"
                );
            }
            // Scenery is sized like a character and touches nothing.
            let (sprite, _, animator) = prop_sprite_bundle(PropDraw::Decoration, [false; 2], &asset, authored);
            assert!(!animator.samples_inside_frame && sprite.rect.is_none(), "{target} as scenery");
        }
    }

    /// A prop sheet with no rig and no pages, as the tests here build it.
    fn baked_prop_asset(sprite_content: &ambition_sprite_sheet::SpriteContent, target: &str) -> ambition_sprite_sheet::character::CharacterSpriteAsset {
        use ambition_sprite_sheet::character::{CharacterSpriteAsset, CharacterSpritePage};
        CharacterSpriteAsset {
            texture: Handle::default(),
            layout: Handle::default(),
            spec: try_load_spec_for_target(&sprite_content, target, &SheetTuning::new(1.0, 0))
                .unwrap_or_else(|| panic!("the sheet `{target}` is baked into the manifest")),
            pages: vec![CharacterSpritePage { texture: Handle::default(), layout: Handle::default() }],
            requested_tier: Default::default(),
            resolved_tier: Default::default(),
            rigged: None,
        }
    }

    /// What to run when a rope arm is red on a machine that has the rope
    /// sheet of an older renderer. Published sheets are not tracked: each
    /// checkout draws its own.
    const PUBLISH_THE_ROPE: &str =
        "the published rope sheet states no column tile: run `./scripts/regen/sprites.sh --target cut_rope_rope`";

    /// `(top, bottom)` of the quad a prop is drawn at, about the middle of
    /// its box, +y up.
    fn drawn_span(sprite: &Sprite, anchor: &Anchor) -> (f32, f32) {
        let size = sprite.custom_size.expect("a sized sprite");
        let middle = -anchor.0.y * size.y;
        (middle + size.y * 0.5, middle - size.y * 0.5)
    }

    /// The rope of the cut-the-rope arena hangs from the top of its box to
    /// the bottom, for a box of any height: the map gives the rope its
    /// length.
    ///
    /// Measured before (Jon, 2026-10-09: "the rope is disconnected from the
    /// ceiling"): the frame was fitted to the box as one picture. The box is
    /// 8 x 160 and the art was 20 x 192 texels, so the width set the scale
    /// (0.4), and the rope was drawn 76.8 high from the bottom of its box. Its
    /// top was 83.2 under the ceiling.
    #[test]
    fn a_rope_is_drawn_from_the_top_of_its_box_to_the_bottom() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let asset = baked_prop_asset(&sprite_content, "cut_rope_rope");
        assert!(asset.spec.column_slices().is_some(), "{PUBLISH_THE_ROPE}");
        // The box the arena authors, a short one, a long one and a wide one.
        for authored in [
            BVec2::new(8.0, 160.0),
            BVec2::new(8.0, 48.0),
            BVec2::new(8.0, 700.0),
            BVec2::new(16.0, 320.0),
        ] {
            let (sprite, anchor, _) = prop_sprite_bundle(PropDraw::Decoration, [false; 2], &asset, authored);
            let (top, bottom) = drawn_span(&sprite, &anchor);
            assert!(
                (top - authored.y * 0.5).abs() < 0.01 && (bottom + authored.y * 0.5).abs() < 0.01,
                "in a box of {authored:?} the rope is drawn from {top} to {bottom} about the middle \
                 of its box; the box is from {} to {}",
                authored.y * 0.5,
                -authored.y * 0.5
            );
            assert!(
                (sprite.custom_size.expect("a sized sprite").x - authored.x).abs() < 0.01,
                "the rope is as wide as its box: {:?} in {authored:?}",
                sprite.custom_size
            );
        }
    }

    /// The rope is its tie at the top of the box, its knot at the bottom, and
    /// whole tiles of braid between them, in one column. These are the
    /// slices Bevy draws for the sprite.
    #[test]
    fn a_rope_is_its_cap_then_whole_tiles_then_its_end() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use bevy::sprite::SpriteImageMode;
        let asset = baked_prop_asset(&sprite_content, "cut_rope_rope");
        let slices = asset.spec.column_slices().expect(PUBLISH_THE_ROPE);
        assert!(
            slices.cap > 1.0 && slices.end > 1.0 && (slices.cap + slices.tile + slices.end - slices.rect.y).abs() < 1e-3,
            "premise: the rope has a cap, a tile and an end, and they are its rect: {slices:?}"
        );
        let rect = Rect::from_corners(BVec2::ZERO, slices.rect);
        for (authored, at_least) in [
            (BVec2::new(8.0, 160.0), 10),
            (BVec2::new(8.0, 700.0), 60),
            (BVec2::new(16.0, 320.0), 10),
            // A box that holds the cap, the end and less than two tiles.
            (BVec2::new(8.0, 40.0), 1),
        ] {
            let (sprite, _, animator) = prop_sprite_bundle(PropDraw::Decoration, [false; 2], &asset, authored);
            assert!(animator.keeps_its_quad, "a frame may size the rope's quad again");
            let SpriteImageMode::Sliced(slicer) = &sprite.image_mode else {
                panic!("the rope is not drawn in slices: {:?}", sprite.image_mode);
            };
            // Slices that have an area, from the top of the box down.
            let mut drawn: Vec<_> = slicer
                .compute_slices(rect, sprite.custom_size)
                .into_iter()
                .filter(|slice| slice.draw_size.x > 1e-3 && slice.draw_size.y > 1e-3)
                .collect();
            drawn.sort_by(|a, b| b.offset.y.total_cmp(&a.offset.y));
            let fill = slices.fill(authored);
            assert!(fill.tiles as usize >= at_least, "{authored:?} holds {} tiles", fill.tiles);
            assert_eq!(
                drawn.len(),
                fill.tiles as usize + 2,
                "in {authored:?}: the cap, {} tiles and the end. A slice more is a tile cut short \
                 or a second column: {drawn:#?}",
                fill.tiles
            );
            // Each slice is as wide as the box, and they stack with no gap
            // from the top of the box to its bottom.
            let mut edge = authored.y * 0.5;
            for slice in &drawn {
                assert!((slice.draw_size.x - authored.x).abs() < 1e-3, "in {authored:?} a slice is not as wide as the box: {slice:?}");
                let top = slice.offset.y + slice.draw_size.y * 0.5;
                assert!((top - edge).abs() < 1e-2, "in {authored:?} a slice starts at {top}, and the one above ended at {edge}");
                edge = top - slice.draw_size.y;
            }
            assert!((edge + authored.y * 0.5).abs() < 1e-2, "in {authored:?} the slices end at {edge}");
            // The first is the cap, the last is the end, and each one between
            // is the whole tile.
            let (cap, end) = (&drawn[0], &drawn[drawn.len() - 1]);
            assert!(
                cap.texture_rect.min.y.abs() < 1e-3 && (cap.texture_rect.max.y - slices.cap).abs() < 1e-3,
                "the first slice is not the cap: {cap:?}"
            );
            assert!(
                (end.texture_rect.min.y - (slices.rect.y - slices.end)).abs() < 1e-3
                    && (end.texture_rect.max.y - slices.rect.y).abs() < 1e-3,
                "the last slice is not the end: {end:?}"
            );
            // (The last tile gives up the little that
            // `column_image_mode` adds to each tile: under 0.02 of a texel.)
            for tile in &drawn[1..drawn.len() - 1] {
                assert!(
                    (tile.texture_rect.min.y - slices.cap).abs() < 1e-3
                        && (tile.texture_rect.max.y - (slices.cap + slices.tile)).abs() < 0.02,
                    "in {authored:?} a tile is cut: it shows rows {}..{} of {}..{}",
                    tile.texture_rect.min.y,
                    tile.texture_rect.max.y,
                    slices.cap,
                    slices.cap + slices.tile
                );
            }
            // The braid keeps its shape: a tile is not more than one tile's
            // share taller than it is wide for.
            assert!(
                fill.tile_scale >= fill.scale - 1e-4 && fill.tile_scale <= fill.scale * (1.0 + 1.0 / fill.tiles as f32) + 1e-4,
                "in {authored:?} a tile is drawn at {} for a width scale of {}",
                fill.tile_scale,
                fill.scale
            );
        }
    }

    /// The prop tick draws the rope's frame each frame. It leaves the quad
    /// that fills the box: a frame's trimmed rect does not size the rope
    /// again.
    #[test]
    fn the_frame_tick_does_not_size_a_rope_again() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let asset = baked_prop_asset(&sprite_content, "cut_rope_rope");
        assert!(asset.spec.column_slices().is_some(), "{PUBLISH_THE_ROPE}");
        let authored = BVec2::new(8.0, 160.0);
        let (mut sprite, mut anchor, mut animator) = prop_sprite_bundle(PropDraw::Decoration, [false; 2], &asset, authored);
        // What `animate_props` does with a prop each frame.
        crate::rendering::actors::draw_held_frame(&mut sprite, &mut animator, &mut anchor, false);
        assert_eq!(
            (sprite.custom_size, anchor),
            (Some(authored), Anchor::CENTER),
            "after one frame the rope does not fill its box"
        );
        assert!(matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Sliced(_)));
    }

    /// A reduced copy of the rope sheet has the same cap, tile and end, as
    /// parts of its own smaller rect, and each boundary is on a whole texel.
    #[test]
    fn each_quality_tier_of_the_rope_has_the_same_parts() {

    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        use ambition_sprite_sheet::character::sheets::try_load_spec_for_target_scaled;
        use ambition_sprite_sheet::character::TextureResolutionScale as Scale;
        let full = baked_prop_asset(&sprite_content, "cut_rope_rope").spec.column_slices().expect(PUBLISH_THE_ROPE);
        let parts = |slices: ambition_sprite_sheet::character::ColumnSlices| {
            [slices.cap / slices.rect.y, slices.tile / slices.rect.y, slices.end / slices.rect.y]
        };
        let mut reduced = 0;
        for scale in [Scale::Half, Scale::Quarter, Scale::Potato] {
            let Some(spec) = try_load_spec_for_target_scaled(&sprite_content, "cut_rope_rope", &SheetTuning::new(1.0, 0), scale) else {
                continue;
            };
            reduced += 1;
            let slices = spec.column_slices().unwrap_or_else(|| panic!("the {scale:?} copy of the rope declares no column tile"));
            assert!(slices.rect.y < full.rect.y, "premise: the {scale:?} copy is smaller: {slices:?}");
            for (part, (here, there)) in parts(slices).into_iter().zip(parts(full)).enumerate() {
                assert!((here - there).abs() < 1e-4, "{scale:?}: part {part} is {here} of the rect; the full sheet has {there}");
            }
            for rows in [slices.cap, slices.tile, slices.end] {
                assert!((rows - rows.round()).abs() < 1e-3, "{scale:?}: a boundary is inside a texel: {slices:?}");
            }
        }
        assert!(reduced > 0, "no reduced copy of the rope sheet is baked, so this arm compared nothing");
    }

    /// A sheet that declares no column tile is one picture, as before.
    #[test]
    fn a_sheet_with_no_column_tile_is_one_picture() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        for target in ["cut_rope_anvil", "super_mary_o_pipe_top"] {
            let asset = baked_prop_asset(&sprite_content, target);
            assert_eq!(asset.spec.column_slices(), None, "{target}");
            let (sprite, _, animator) = prop_sprite_bundle(PropDraw::Decoration, [false; 2], &asset, BVec2::new(64.0, 32.0));
            assert!(
                matches!(sprite.image_mode, bevy::sprite::SpriteImageMode::Auto) && !animator.keeps_its_quad,
                "{target} is drawn in slices"
            );
        }
    }

    /// A pipe's art must match the surface a body stands on.
    ///
    /// Sizing pipe pieces like a character (art overflowing the collider on a
    /// feet anchor) drew the lip a tile above the standing surface. This reads
    /// the real baked pipe-head sheet, so it fails if the sheet's frame
    /// geometry drifts from the authored box.
    #[test]
    fn a_structure_props_art_exactly_fills_the_collider_a_body_stands_on() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let spec = try_load_spec_for_target(&sprite_content, "super_mary_o_pipe_top", &SheetTuning::new(1.0, 0))
            .expect("the pipe-head sheet is baked into the manifest");
        // What level 1-1 authors for one pipe piece: two tiles wide, one tall.
        let authored = BVec2::new(64.0, 32.0);

        let (size, anchor) = prop_sprite_geometry(PropDraw::Structure, &spec, authored);
        assert_eq!(
            size, authored,
            "built world is drawn at exactly its authored box, or its surfaces are \
             not where bodies stand on them"
        );
        assert_eq!(
            anchor,
            Anchor::CENTER,
            "and centred on that box — a feet anchor would slide it off the block"
        );

        // The bbox-quad route leaves only the crop's transparent margin (4.9%
        // here). Built world keeps its own path for the anchor and exactness.
        let (decoration, decoration_anchor) =
            prop_sprite_geometry(PropDraw::Decoration, &spec, authored);
        assert!(
            decoration.x > authored.x && decoration.y > authored.y,
            "character sizing draws the whole FRAME, so it is still larger than the \
             box by the crop's transparent margin ({decoration:?} vs {authored:?})"
        );
        assert_ne!(
            decoration_anchor,
            Anchor::CENTER,
            "character sizing hangs the quad off a feet anchor, which slides a pipe \
             head off the block a body stands on however well the quad is sized"
        );
    }
}

#[cfg(test)]
mod door_z_tests {
    use super::*;

    /// A door draws over every piece of a room's scenery and under the cast,
    /// so a room whose art covers its walls still shows its doors (Jon,
    /// 2026-10-30: "make sure all doors have a visible sprite").
    #[test]
    fn a_door_draws_over_the_scenery_and_under_the_cast() {
        assert!(DOOR_Z > SCENERY_Z_FRONT, "a door under the scenery is hidden by a room's art");
        assert!(DOOR_Z < super::super::primitives::feature_z(FeatureVisualKind::Actor), "a door over the cast hides who walks through it");
    }
}

#[cfg(test)]
mod themed_brick_tests {
    use super::*;
    use super::super::terrain_skin::{TerrainSurface, TerrainSurfaceKind};
    use game_assets::{EntitySprite, ParallaxTheme, RoomDressingPart};

    #[test]
    fn brick_art_uses_each_rooms_theme_and_keeps_it_after_asset_refresh() {
        let mut app = App::new();
        app.add_systems(Update, (apply_entity_art, refresh_entity_sprite_handles_on_game_assets_change).chain());
        let mut assets = GameAssets::default();
        let mut images = Assets::<Image>::default();
        let themes = [ParallaxTheme::new("starlight"), ParallaxTheme::new("starless")];
        let handles = themes.map(|theme| {
            let image = images.add(Image::default());
            assets.room_dressing.insert(theme, RoomDressingPart::BreakableBrick, image.clone());
            image
        });
        app.insert_resource(assets);
        let bricks = themes.map(|theme| app.world_mut().spawn((
            EntityArt(EntitySprite::BrickBlockTile),
            PreparedSpriteFrame::centered(Sprite::sized(Vec2::splat(32.0))),
            TerrainSurface { theme, kind: TerrainSurfaceKind::Solid, min: Vec2::ZERO, size: Vec2::splat(32.0) },
        )).id());
        app.update();
        for (brick, expected) in bricks.iter().zip(&handles) {
            let frame = app.world().get::<PreparedSpriteFrame>(*brick).unwrap();
            assert_eq!(&frame.raster.image, expected);
        }
        let replacement = themes.map(|theme| {
            let image = images.add(Image::default());
            app.world_mut().resource_mut::<GameAssets>().room_dressing.insert(theme, RoomDressingPart::BreakableBrick, image.clone());
            image
        });
        app.update();
        for (brick, expected) in bricks.into_iter().zip(replacement) {
            let frame = app.world().get::<PreparedSpriteFrame>(brick).unwrap();
            assert_eq!(frame.raster.image, expected);
        }
    }
}

#[cfg(test)]
mod zone_presentation_tests {
    use super::super::primitives::LoadingZoneVisual;
    use super::*;
    use ambition_platformer2d_shared_tangle::lifecycle::{InRoomInstance, LiveRoomInstance};
    use ambition_platformer2d_world::rooms::LoadingZonePresentation;

    /// An opening of any length is drawn with whole cells that point out of
    /// the room, never one picture pulled over the box.
    #[test]
    fn the_mark_of_a_way_out_points_out_and_lies_along_the_opening() {
        let room = ae::Vec2::new(640.0, 480.0);
        let mark = |x: f32, y: f32, w: f32, h: f32| {
            let zone = ae::Aabb::new(ae::Vec2::new(x + w / 2.0, y + h / 2.0), ae::Vec2::new(w / 2.0, h / 2.0));
            let (turn, laid) = exit_mark(zone, room);
            // Bevy's y goes up: a way up is (0, 1).
            let out = Quat::from_rotation_z(turn) * Vec3::X;
            ((out.x.round(), out.y.round()), (laid.x, laid.y))
        };
        assert_eq!(mark(624.0, 0.0, 16.0, 352.0), ((1.0, 0.0), (16.0, 352.0)));
        assert_eq!(mark(0.0, 0.0, 16.0, 352.0), ((-1.0, 0.0), (16.0, 352.0)));
        assert_eq!(mark(200.0, 0.0, 160.0, 16.0), ((0.0, 1.0), (16.0, 160.0)));
        assert_eq!(mark(200.0, 464.0, 160.0, 16.0), ((0.0, -1.0), (16.0, 160.0)));
    }

    /// An exit is marked by one line where a body crosses into it: the ordinary
    /// one is that line, and a deep one is not filled.
    #[test]
    fn an_exit_is_marked_by_one_line_at_its_inner_edge() {
        let room = ae::Vec2::new(2400.0, 1536.0);
        let zone = |min: (f32, f32), size: (f32, f32)| ae::aabb_from_min_size(ae::Vec2::new(min.0, min.1), ae::Vec2::new(size.0, size.1));
        let c = EXIT_CELL_UNITS;
        for (authored, line) in [
            (zone((16.0, 1152.0), (2368.0, 384.0)), zone((16.0, 1152.0), (2368.0, c))),
            (zone((0.0, 0.0), (2400.0, 64.0)), zone((0.0, 64.0 - c), (2400.0, c))),
            (zone((0.0, 200.0), (32.0, 300.0)), zone((32.0 - c, 200.0), (c, 300.0))),
            (zone((2368.0, 200.0), (32.0, 300.0)), zone((2368.0, 200.0), (c, 300.0))),
            (zone((2400.0 - c, 200.0), (c, 300.0)), zone((2400.0 - c, 200.0), (c, 300.0))),
        ] {
            assert_eq!(exit_line(authored, room), line, "{authored:?}");
        }
    }

    #[test]
    fn equal_zone_ids_in_different_rooms_keep_their_authored_presentation() {
        let mut ecs = World::new();
        let room = ae::World::new("room", ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new());
        let mut zone = LoadingZone {
            id: "shared_door".into(), name: "door".into(),
            activation: LoadingZoneActivation::Door,
            aabb: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(16.0)),
            presentation: LoadingZonePresentation::SceneArt,
        };
        let hidden_room = LiveRoomInstance::ACTIVATION;
        let visible_room = hidden_room.next();
        let scene_label_room = visible_room.next();
        spawn_loading_zone(&mut ecs.commands(), SessionSpawnScope::UNSCOPED.in_room(Some(hidden_room)), &room, &zone, ZoneWay::BothWays, None, None);
        zone.presentation = LoadingZonePresentation::Default;
        spawn_loading_zone(&mut ecs.commands(), SessionSpawnScope::UNSCOPED.in_room(Some(visible_room)), &room, &zone, ZoneWay::BothWays, None, None);
        zone.presentation = LoadingZonePresentation::SceneLabel;
        spawn_loading_zone(&mut ecs.commands(), SessionSpawnScope::UNSCOPED.in_room(Some(scene_label_room)), &room, &zone, ZoneWay::BothWays, None, None);
        zone.id = "secret_way".into();
        assert!(zone.is_secret());
        spawn_loading_zone(&mut ecs.commands(), SessionSpawnScope::UNSCOPED.in_room(Some(visible_room)), &room, &zone, ZoneWay::BothWays, None, None);
        ecs.flush();
        let mut visuals = ecs.query::<(&LoadingZoneVisual, &Sprite, &InRoomInstance, Option<&DoorNameplateSource>)>();
        let mut label_by_room: Vec<_> = visuals
            .iter(&ecs)
            .map(|(visual, _, room, label)| {
                assert_eq!(visual.id, "shared_door");
                (room.0, label.is_some())
            })
            .collect();
        label_by_room.sort_unstable();
        assert_eq!(label_by_room, [(visible_room, true), (scene_label_room, false)]);
    }

    /// A way out with no return says so in any presentation. A place to
    /// arrive at says so only over a drawn door: a dialed gate has no
    /// authored exit, and it does lead somewhere.
    #[test]
    fn only_a_drawn_door_says_that_it_is_no_exit() {
        let room = ae::World::new("room", ae::Vec2::splat(1000.0), ae::Vec2::ZERO, Vec::new());
        let signs = |presentation: LoadingZonePresentation, way: ZoneWay| {
            let mut ecs = World::new();
            let zone = LoadingZone {
                id: "gate".into(), name: "the gate".into(),
                activation: LoadingZoneActivation::Door,
                aabb: ae::Aabb::new(ae::Vec2::ZERO, ae::Vec2::splat(16.0)),
                presentation,
            };
            spawn_loading_zone(&mut ecs.commands(), SessionSpawnScope::UNSCOPED, &room, &zone, way, None, None);
            ecs.flush();
            let warning = one_way_sign(way).expect("a one-way zone").0;
            ecs.query::<&Text2d>().iter(&ecs).filter(|text| text.0 == warning).count()
        };
        assert_eq!(signs(LoadingZonePresentation::SceneArt, ZoneWay::InOnly), 0);
        assert_eq!(signs(LoadingZonePresentation::SceneLabel, ZoneWay::InOnly), 1);
        assert_eq!(signs(LoadingZonePresentation::SceneArt, ZoneWay::OutOnly), 1);
    }
}
