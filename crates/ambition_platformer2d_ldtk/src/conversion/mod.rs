//! LDtk → Ambition runtime conversion.
//!
//! Builds the typed [`ambition_platformer2d_world::rooms::RoomSet`] graph from a
//! validated [`super::project::LdtkProject`]. Each entity goes through the
//! [`LdtkEntityConverter`] registry (ADR 0009). The engine registers the standard
//! vocabulary (`Solid`, `LoadingZone`, `Portal`, `GravityZone`, `EnemySpawn`, …).
//! A game adds converters at plugin-build time with
//! [`install_ldtk_entity_converters`]; the loader knows no content identifier.
//! IntGrid → block / water / climbable emission is also here.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ambition_platformer2d_core as ae;

use super::fields::{
    field_bool, field_entity_ref, field_f32, field_i32, field_string, field_text,
    loading_zone_id, parse_boss_brain, parse_debug_label_kind, parse_enemy_brain,
    parse_optional_path, parse_path_mode, parse_pickup_kind, parse_points,
};
use super::intgrid::{
    emit_climbable_regions_from_intgrid, emit_structure_pieces_from_intgrid, emit_collision_blocks_from_intgrid,
    emit_water_regions_from_intgrid,
};
use super::project::{LdtkEntityInstance, LdtkLevel, LdtkProject};
use super::surfaces::{
    compile_surface, parse_surface_spec, SurfaceCompiled, SURFACE_LIKE_IDENTIFIERS,
};
use ambition_platformer2d_world::rooms::{
    CameraClampMode, CameraZoneSpec, KinematicPathSpec, LoadingZone, LoadingZoneActivation,
    PropSpec, RoomLink, RoomSet, RoomSources, RoomSpec,
};

mod prop_grounding;
pub use prop_grounding::PropGrounding;

impl LdtkProject {
    /// Build the sandbox runtime room set from LDtk.
    ///
    /// LDtk does not go through a RON world manifest. This builds `RoomSpec`,
    /// `ae::World`, loading zones, and graph links directly.
    pub fn to_room_set(
        &self,
        manifest: &ambition_platformer2d_world::world_manifest::WorldManifest,
        vocabulary: &LdtkVocabulary,
    ) -> Result<RoomSet, Vec<String>> {
        // The caller's WorldManifest names where play starts and which baked
        // `ron-room` docs join the graph.
        self.build_room_set(&manifest.entry_room, &manifest.ron_rooms, vocabulary, RoomSources::default())
    }

    /// [`Self::to_room_set`] with the game's room sources: the rooms the game
    /// resolves from their address, which a door of this project may lead to.
    pub fn to_room_set_with_sources(
        &self,
        manifest: &ambition_platformer2d_world::world_manifest::WorldManifest,
        vocabulary: &LdtkVocabulary,
        sources: RoomSources,
    ) -> Result<RoomSet, Vec<String>> {
        self.build_room_set(&manifest.entry_room, &manifest.ron_rooms, vocabulary, sources)
    }

    /// Convert a self-contained project (a game crate's own embedded world file).
    /// Play starts in `entry_room`. No manifest auxiliary rooms are added, so no
    /// `WorldManifest` is needed.
    pub fn to_room_set_with_entry(
        &self,
        entry_room: &str,
        vocabulary: &LdtkVocabulary,
    ) -> Result<RoomSet, Vec<String>> {
        self.build_room_set(entry_room, &[], vocabulary, RoomSources::default())
    }

    /// The rooms and the links that [`Self::to_room_set`] builds its set from,
    /// before the set drops a link that does not resolve.
    ///
    /// A caller that holds the complete game reads these to judge each link
    /// with `ambition_platformer2d_world::rooms::unresolved_links`. It reads
    /// what the runtime builds, not the LDtk fields a second time.
    pub fn to_room_parts(
        &self,
        manifest: &ambition_platformer2d_world::world_manifest::WorldManifest,
        vocabulary: &LdtkVocabulary,
    ) -> Result<(Vec<RoomSpec>, Vec<RoomLink>), Vec<String>> {
        self.build_room_parts(&manifest.entry_room, &manifest.ron_rooms, vocabulary)
            .map(|(_, rooms, links)| (rooms, links))
    }

    fn build_room_set(
        &self,
        entry_room: &str,
        ron_rooms: &[ambition_platformer2d_world::ron_room::RonRoomSource],
        vocabulary: &LdtkVocabulary,
        sources: RoomSources,
    ) -> Result<RoomSet, Vec<String>> {
        let (start_room, rooms, links) = self.build_room_parts(entry_room, ron_rooms, vocabulary)?;
        // `start_room` already resolves against the composed areas. This refusal
        // is for the empty project, where the fallback has no room to use.
        RoomSet::try_from_parts_with_sources(start_room, rooms, links, sources).map_err(|why| vec![why.to_string()])
    }

    /// The start room, the rooms and the links of this project, with the baked
    /// `ron-room` docs of `ron_rooms`.
    fn build_room_parts(
        &self,
        entry_room: &str,
        ron_rooms: &[ambition_platformer2d_world::ron_room::RonRoomSource],
        vocabulary: &LdtkVocabulary,
    ) -> Result<(String, Vec<RoomSpec>, Vec<RoomLink>), Vec<String>> {
        let report = self.validate(vocabulary);
        if !report.is_ok() {
            return Err(report.errors);
        }

        let mut area_levels: BTreeMap<String, Vec<&LdtkLevel>> = BTreeMap::new();
        for level in &self.levels {
            area_levels
                .entry(level.active_area())
                .or_default()
                .push(level);
        }

        // A project without the named entry area (synthetic fixtures, partial
        // checkouts) starts in its first composed area.
        let start_room = if area_levels.contains_key(entry_room) {
            entry_room.to_string()
        } else {
            area_levels
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| entry_room.to_string())
        };

        let mut links = self.collect_room_links();
        let mut rooms = Vec::new();
        for (area_id, levels) in area_levels {
            rooms.push(self.compose_runtime_area(&area_id, &levels, vocabulary)?);
        }
        // Baked `ron-room` docs: rooms that enter the graph as serialized IR.
        for doc in ambition_platformer2d_world::ron_room::load_ron_rooms(ron_rooms)? {
            links.extend(doc.links);
            rooms.push(doc.spec);
        }
        Ok((start_room, rooms, links))
    }

    /// The room links that the `LoadingZone` entities of this project author.
    pub(crate) fn collect_room_links(&self) -> Vec<RoomLink> {
        let mut links = Vec::new();
        for level in &self.levels {
            let from_room = level.active_area();
            for entity in level.all_entity_instances() {
                if entity.identifier != "LoadingZone" {
                    continue;
                }
                // `field_text`, the rule that `validate` judges a target by: a
                // blank target is no target, and a target is its trimmed value.
                let Some(target_room) = field_text(entity, "target_room") else {
                    continue;
                };
                let Some(target_zone) = field_text(entity, "target_zone") else {
                    continue;
                };
                links.push(RoomLink {
                    from_room: from_room.clone(),
                    from_zone: loading_zone_id(entity),
                    to_room: target_room,
                    to_zone: target_zone,
                    bidirectional: field_bool(entity, "bidirectional").unwrap_or(false),
                });
            }
        }
        links
    }

    fn compose_runtime_area(
        &self,
        area_id: &str,
        levels: &[&LdtkLevel],
        vocabulary: &LdtkVocabulary,
    ) -> Result<RoomSpec, Vec<String>> {
        let mut errors = Vec::new();
        let min_x = levels.iter().map(|level| level.world_x).min().unwrap_or(0) as f32;
        let min_y = levels.iter().map(|level| level.world_y).min().unwrap_or(0) as f32;
        let max_x = levels
            .iter()
            .map(|level| level.world_x + level.px_wid)
            .max()
            .unwrap_or(0) as f32;
        let max_y = levels
            .iter()
            .map(|level| level.world_y + level.px_hei)
            .max()
            .unwrap_or(0) as f32;
        let mut spawn = None;
        let mut blocks = Vec::new();
        let mut loading_zones = Vec::new();
        let mut water_regions = Vec::new();
        let mut climbable_regions = Vec::new();
        let mut cabins = Vec::new();
        let mut moving_platforms: Vec<ambition_platformer2d_world::platforms::MovingPlatformSpec> =
            Vec::new();
        let mut camera_zones: Vec<CameraZoneSpec> = Vec::new();
        let mut look_zones: Vec<ambition_platformer2d_world::rooms::LookZoneSpec> = Vec::new();
        let mut kinematic_paths: Vec<KinematicPathSpec> = Vec::new();
        let mut props: Vec<PropSpec> = Vec::new();
        let mut scenery: Vec<ambition_platformer2d_world::rooms::SceneryCardSpec> = Vec::new();
        let mut grounded_props = Vec::new();
        let mut prop_order = 0_u32;
        let mut structures = Vec::new();
        let mut ground_items: Vec<ambition_platformer2d_world::rooms::GroundItemSpec> = Vec::new();
        let mut shrines: Vec<ambition_platformer2d_world::rooms::ShrineSpec> = Vec::new();
        let mut gravity_zones: Vec<ambition_platformer2d_world::rooms::GravityZoneSpec> =
            Vec::new();
        let mut enemy_spawns: Vec<
            ambition_platformer2d_world::rooms::Authored<
                ambition_platformer2d_world::rooms::EnemySpawnSpec,
            >,
        > = Vec::new();
        let mut boss_spawns: Vec<
            ambition_platformer2d_world::rooms::Authored<
                ambition_platformer2d_world::rooms::BossSpawnSpec,
            >,
        > = Vec::new();
        let mut debug_labels: Vec<
            ambition_platformer2d_world::rooms::Authored<
                ambition_platformer2d_world::debug_label::DebugLabel,
            >,
        > = Vec::new();
        let mut sounds = Vec::new();
        let mut lights: Vec<
            ambition_platformer2d_world::rooms::Authored<ambition_platformer2d_world::light_source::LightSource>,
        > = Vec::new();
        let mut mount_links: Vec<(String, String)> = Vec::new();
        let mut chains: Vec<ae::SurfaceChain> = Vec::new();
        let mut loop_attachments: Vec<LoopAttachment> = Vec::new();
        let mut placements: Vec<ambition_platformer2d_world::placements::PlacementRecord> =
            Vec::new();
        let mut encounter_triggers: Vec<ambition_platformer2d_world::rooms::EncounterTriggerSpec> =
            Vec::new();
        let mut lock_walls: Vec<ambition_platformer2d_world::rooms::EncounterLockWallSpec> =
            Vec::new();
        let mut switch_commands: Vec<ambition_platformer2d_world::rooms::SwitchCommandSpec> =
            Vec::new();
        let mut cutscene_triggers: Vec<ambition_platformer2d_world::rooms::CutsceneTriggerSpec> =
            Vec::new();
        let mut metadata = ambition_platformer2d_world::rooms::RoomMetadata {
            map_origin: Some([min_x as i32, min_y as i32]),
            ..Default::default()
        };
        // Index before conversion: a `path_ref` can name a path authored later in
        // the file, or in a sibling level of the same active area.
        let kinematic_path_ids = kinematic_path_ids_by_iid(levels);
        let boss_placement_ids = boss_placement_ids_by_iid(levels);
        for level in levels {
            // First non-empty wins, in LDtk file order, when an active area spans
            // multiple levels.
            metadata.merge(level.level_metadata());
            // AMBITION_REVIEW(spatial): LDtk world coordinates become active-area-local
            // Ambition coordinates here. Wall openings, edge exits, arrivals, and camera
            // bounds depend on this convention.
            let offset = ae::Vec2::new(level.world_x as f32 - min_x, level.world_y as f32 - min_y);
            if level.ambition_layer().is_none() {
                errors.push(format!(
                    "level '{}' missing Ambition layer",
                    level.identifier
                ));
                continue;
            }
            // The level's block colour (`block_color`, a string such as
            // `#332B47`): the blocks this level authors are drawn in it, unless an
            // entity gave a block a colour of its own. A cavern cut from one stone
            // says so in data.
            let level_blocks_from = blocks.len();
            let block_color = match level.field_string("block_color").map(|text| text.trim().to_string()) {
                None => None,
                Some(text) if text.is_empty() => None,
                Some(text) => match parse_block_color(&text) {
                    Some(color) => Some(color),
                    None => {
                        errors.push(format!(
                            "level '{}' authors block_color `{text}`, which is not a colour \
                             (#RRGGBB or #RRGGBBAA)",
                            level.identifier
                        ));
                        None
                    }
                },
            };
            // The level's enemy ZONE policy: when its enemies come back, for every
            // `EnemySpawn` in it that does not author its own `respawn`. One switch
            // for the zone instead of one per placement, lowered here onto the
            // placements so `placement_respawn` stays the only resolution.
            let zone_respawn = match level.field_string("enemy_respawn").map(|text| text.trim().to_string()) {
                None => None,
                Some(text) if text.is_empty() => None,
                Some(text) => match entity_converters::parse_respawn_policy(&text) {
                    Some(policy) => Some(policy),
                    None => {
                        errors.push(format!(
                            "level '{}' authors enemy_respawn `{text}`, which is not one of \
                             DeadStaysDead / OnRoomReenter / OnRest / InPlace(seconds)",
                            level.identifier
                        ));
                        None
                    }
                },
            };
            // Read every Entities layer, not only `"Ambition"`, so a side layer such as
            // `"AmbitionCameras"` is also read.
            for entity in level.all_entity_instances() {
                match entity_to_runtime(entity, offset, vocabulary, &kinematic_path_ids) {
                    Ok(mut emission) => {
                        if let Some(policy) = zone_respawn {
                            for spawn in &mut emission.enemy_spawns {
                                spawn.payload.respawn.get_or_insert(policy);
                            }
                        }
                        if emission.ignored {
                            continue;
                        }
                        if let Some(value) = emission.spawn {
                            spawn = Some(value);
                        }
                        blocks.extend(emission.blocks);
                        loading_zones.extend(emission.zones);
                        water_regions.extend(emission.water_regions);
                        cabins.extend(emission.cabins);
                        moving_platforms.extend(emission.moving_platforms);
                        camera_zones.extend(emission.camera_zones);
                        look_zones.extend(emission.look_zones);
                        kinematic_paths.extend(emission.kinematic_paths);
                        scenery.extend(emission.scenery);
                        for mut prop in emission.props {
                            if let Some(grounding) = emission.prop_grounding.take() {
                                grounded_props.push((props.len(), grounding));
                            }
                            if prop_order as usize != props.len() {
                                prop.draw_order = Some(prop_order);
                            }
                            props.push(prop);
                            prop_order += 1;
                        }
                        for placement in &mut emission.placements {
                            use ambition_entity_catalog::placements::PlacementSchema;
                            if let PlacementSchema::Breakable(spec) = &mut placement.schema {
                                if let Some(appearance) = &mut spec.appearance {
                                    appearance.order = prop_order;
                                    prop_order += 1;
                                }
                            }
                        }
                        ground_items.extend(emission.ground_items);
                        shrines.extend(emission.shrines);
                        gravity_zones.extend(emission.gravity_zones);
                        enemy_spawns.extend(emission.enemy_spawns);
                        boss_spawns.extend(emission.boss_spawns);
                        debug_labels.extend(emission.debug_labels);
                        lights.extend(emission.lights);
                        sounds.extend(emission.sounds);
                        mount_links.extend(emission.mount_links);
                        chains.extend(emission.chains);
                        loop_attachments.extend(emission.loop_attachments);
                        placements.extend(emission.placements);
                        encounter_triggers.extend(emission.encounter_triggers);
                        lock_walls.extend(emission.lock_walls);
                        switch_commands.extend(emission.switch_commands);
                        cutscene_triggers.extend(emission.cutscene_triggers);
                    }
                    // Name the level, not the iid: the author opens the level to fix it.
                    Err(error) => errors.push(format!(
                        "level '{}' {} {}: {error}",
                        level.identifier, entity.identifier, entity.iid
                    )),
                }
            }

            // IntGrid `Collision` layer: greedy-merge runs of same-value cells into
            // rectangles. Per-cell blocks make every 16px boundary a snag point for the
            // sweep (path_forward step D).
            if let Some(layer) = level.collision_layer() {
                let geo_layer_key = format!("{}/{}", level.identifier, layer.identifier);
                match emit_collision_blocks_from_intgrid(layer, offset, &geo_layer_key) {
                    Ok(layer_blocks) => blocks.extend(layer_blocks),
                    Err(message) => {
                        errors.push(format!("level '{}' Collision: {message}", level.identifier))
                    }
                }
            }

            if let Some(color) = block_color {
                for block in &mut blocks[level_blocks_from..] {
                    block.art_color.get_or_insert(color);
                }
            }

            // IntGrid `Terrain` layer: painted ground and slopes, traced into
            // rideable surface chains (`terrain.rs`).
            // `Track` paints the same way; only its floors lower (a road you can
            // jump up through).
            let painted = [
                (level.terrain_layer(), super::terrain::emit_terrain_from_intgrid as fn(_, _, &str) -> _),
                (level.track_layer(), super::terrain::emit_track_from_intgrid),
            ];
            for (layer, emit) in painted {
                let Some(layer) = layer else { continue };
                let layer_key = format!("{}/{}", level.identifier, layer.identifier);
                match emit(layer, offset, &layer_key) {
                    Ok(emission) => chains.extend(emission.chains),
                    Err(message) => errors.push(format!(
                        "level '{}' {}: {message}",
                        level.identifier, layer.identifier
                    )),
                }
            }

            // IntGrid `Water` layer: each cell becomes a swimmable region. Entity
            // `WaterVolume` also fills `World::water_regions`.
            if let Some(layer) = level.water_layer() {
                match emit_water_regions_from_intgrid(layer, offset) {
                    Ok(layer_regions) => water_regions.extend(layer_regions),
                    Err(message) => {
                        errors.push(format!("level '{}' Water: {message}", level.identifier))
                    }
                }
            }

            // IntGrid `Climbable` layer: each cell becomes a ladder /
            // vine / climbable wall region.
            if let Some(layer) = level.climbable_layer() {
                match emit_climbable_regions_from_intgrid(layer, offset) {
                    Ok(layer_regions) => climbable_regions.extend(layer_regions),
                    Err(message) => {
                        errors.push(format!("level '{}' Climbable: {message}", level.identifier))
                    }
                }
            }

            // IntGrid `Structure` layer: the posts, beams and railings the
            // room draws, which no body touches.
            if let Some(layer) = level.structure_layer() {
                match emit_structure_pieces_from_intgrid(layer, offset) {
                    Ok(pieces) => structures.extend(pieces),
                    Err(message) => {
                        errors.push(format!("level '{}' Structure: {message}", level.identifier))
                    }
                }
            }
        }

        let paint = super::paint::room_paint(area_id, levels, [min_x as i32, min_y as i32], &mut errors);

        if !errors.is_empty() {
            return Err(errors);
        }

        // With each block of the area known: an authored portal is on the
        // face of the wall it is drawn on.
        #[cfg(feature = "portal_ldtk")]
        entity_converters::settle_portals_on_faces(&mut placements, &blocks, &chains);

        // A successor names its predecessor by iid; it waits on that
        // placement's id. A ref to anything but a BossSpawn of this area is
        // refused: the successor would sleep for ever.
        for boss in &mut boss_spawns {
            let Some(iid) = &mut boss.payload.wakes_after else { continue };
            match boss_placement_ids.get(iid) {
                Some(predecessor) => *iid = predecessor.clone(),
                None => errors.push(format!(
                    "area '{area_id}' BossSpawn `{}`: `wakes_after` references entity `{iid}`, which is not a \
                     BossSpawn in this active area",
                    boss.id
                )),
            }
        }

        // A boss fights beside an enemy of this area: its ref names that
        // EnemySpawn, whose placement id is its iid.
        for boss in &boss_spawns {
            let Some(partner) = &boss.payload.fights_beside else { continue };
            if !enemy_spawns.iter().any(|enemy| &enemy.id == partner) {
                errors.push(format!(
                    "area '{area_id}' BossSpawn `{}`: `fights_beside` references entity `{partner}`, which is not \
                     an EnemySpawn of this active area",
                    boss.id
                ));
            }
        }

        errors.extend(
            entity_converters::settle_riders(&mut placements, &moving_platforms)
                .into_iter()
                .map(|problem| format!("area '{area_id}' NpcSpawn {problem}")),
        );
        errors.extend(
            entity_converters::switches_without_their_prop(&placements, &props)
                .into_iter()
                .map(|problem| format!("area '{area_id}' Switch {problem}")),
        );
        let mut cabin_ids = std::collections::HashSet::new();
        for cabin in &mut cabins {
            if !cabin_ids.insert(&cabin.id) {
                errors.push(format!("area '{area_id}' has two cabins named '{}'", cabin.id));
            }
            if let Some(id) = &cabin.rides {
                if let Some(car) = moving_platforms.iter().find(|p| &p.id == id) {
                    use ae::AabbExt as _;
                    cabin.bounds = cabin.bounds.translated(-car.start_pos);
                } else {
                    errors.push(format!("area '{area_id}' cabin '{}' rides missing platform '{id}'", cabin.id));
                }
            }
        }
        let mut resolved_moving_platforms = Vec::new();
        for platform in moving_platforms {
            match platform.resolve(&kinematic_paths) {
                Ok(platform) => resolved_moving_platforms.push(platform),
                Err(error) => errors.push(error),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }

        let mut world = ae::World::new(
                format!("Ambition: {}", area_id.replace('_', " ")),
                ae::Vec2::new(max_x - min_x, max_y - min_y),
                spawn.unwrap_or_else(|| ae::Vec2::new(96.0, 96.0)),
                blocks,
            )
            .with_water_regions(water_regions)
            .with_climbable_regions(climbable_regions)
            .with_chains(chains)
            // The room's out-of-bounds margins, forwarded in one call so that a new
            // axis cannot be added to the metadata and not forwarded. Absent, the engine
            // defaults apply.
            .with_edge_margins(
                metadata.fall_out_margin.map(|px| px as f32),
                metadata.side_out_margin.map(|px| px as f32),
                metadata.rise_out_margin.map(|px| px as f32),
            );
        // Attached loops go last: each names a floor chain any entity may have
        // authored, and attaching may split that floor.
        for attachment in &loop_attachments {
            let floor = if attachment.floor == super::terrain::TERRAIN_FLOOR {
                // A box drawn flush on the floor is on it, however smoothing
                // nudged the floor: a quarter cell of slack.
                let bottom = attachment.center.y + attachment.radius;
                match painted_floor_under(&world, attachment.center.x, bottom - 4.0) {
                    Some(name) => name,
                    None => {
                        errors.push(format!(
                            "area '{area_id}' SurfaceLoop `{}`: attach_to \"terrain\" but no \
                             painted floor lies under x={}",
                            attachment.name, attachment.center.x
                        ));
                        continue;
                    }
                }
            } else {
                attachment.floor.clone()
            };
            if let Err(error) = world.attach_loop(
                &attachment.name,
                &floor,
                attachment.ramp_start_x,
                attachment.center,
                attachment.radius,
                attachment.overpass_end_x,
                attachment.runout_end_x,
            ) {
                errors.push(format!("area '{area_id}' SurfaceLoop: {error}"));
            }
        }
        for (index, grounding) in grounded_props {
            let prop = &mut props[index];
            if let Err(error) = grounding.fit(prop, &world) {
                errors.push(format!("area '{area_id}' Prop `{}` ({}): {error}", prop.name, prop.id));
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }

        Ok(RoomSpec {
            id: area_id.to_string(),
            world,
            loading_zones,
            metadata,
            camera_zones,
            look_zones,
            kinematic_paths,
            cabins,
            moving_platforms: resolved_moving_platforms,
            props,
            scenery,
            structures,
            ground_items,
            shrines,
            gravity_zones,
            enemy_spawns,
            boss_spawns,
            debug_labels,
            lights,
            sounds,
            mount_links,
            placements,
            encounter_triggers,
            lock_walls,
            switch_commands,
            cutscene_triggers,
            paint,
            object_scripts: self.objects.scripts.iter().filter(|(area, _)| area == area_id).map(|(_, script)| script.clone()).collect(),
        })
    }

    pub(super) fn area_has_player_start(&self, area: &str) -> bool {
        self.levels.iter().any(|level| {
            level.active_area() == area
                && level
                    .all_entity_instances()
                    .any(|entity| entity.identifier == "PlayerStart")
        })
    }
}

/// A `SurfaceLoop` authored with `attach_to`: resolved into
/// `ae::World::attach_loop` after the room's chains are assembled, because the
/// floor it names may be authored by another entity (or in another level).
#[derive(Clone, Debug, PartialEq)]
pub struct LoopAttachment {
    pub name: String,
    pub floor: String,
    /// The loop's circle (world space), from the entity's box. With
    /// `floor == "terrain"` the loop attaches to the nearest painted floor
    /// below its BOTTOM: a big circle can reach up past other ground (the
    /// darkness vault's loop rises through the vault roof), and the floor it
    /// stands on is under it, not under its centre.
    pub center: ae::Vec2,
    pub ramp_start_x: f32,
    pub radius: f32,
    pub overpass_end_x: f32,
    pub runout_end_x: f32,
}

/// Aggregated runtime emission for one LDtk entity instance.
///
/// One entity can compile into many emissions (for example a `Surface` gives a
/// `Block` plus a breakable entity). Each family has its own Vec so the room
/// composer can route it into its own `RoomSpec` field.
#[derive(Clone, Debug, Default)]
pub struct RoomEmission {
    pub spawn: Option<ae::Vec2>,
    pub blocks: Vec<ae::Block>,
    pub zones: Vec<LoadingZone>,
    pub water_regions: Vec<ae::WaterRegion>,
    pub cabins: Vec<ambition_platformer2d_world::cabins::Cabin>,
    /// LDtk-authored moving platforms. `MovingPlatform` emits one; most emit zero.
    pub moving_platforms: Vec<ambition_platformer2d_world::platforms::MovingPlatformSpec>,
    pub camera_zones: Vec<CameraZoneSpec>,
    /// A `LookZone`'s rectangle and theme.
    pub look_zones: Vec<ambition_platformer2d_world::rooms::LookZoneSpec>,
    pub kinematic_paths: Vec<KinematicPathSpec>,
    /// Decorative props. `Prop` emits one; most emit zero. Render-only; see
    /// [`PropSpec`].
    pub props: Vec<PropSpec>,
    /// Spatial scenery cards. `SceneryCard` emits one. Render-only; see
    /// [`ambition_platformer2d_world::rooms::SceneryCardSpec`].
    pub scenery: Vec<ambition_platformer2d_world::rooms::SceneryCardSpec>,
    /// A base placement for the first prop emitted by this entity.
    pub prop_grounding: Option<PropGrounding>,
    /// LDtk-authored ground held-items emitted by this entity. Most emit
    /// zero; `GroundItem` and `PortalGunSpawn` emit one. See
    /// [`ambition_platformer2d_world::rooms::GroundItemSpec`].
    pub ground_items: Vec<ambition_platformer2d_world::rooms::GroundItemSpec>,
    /// LDtk-authored heal/save shrines. Most emit zero; `ShrineSpawn` emits one.
    pub shrines: Vec<ambition_platformer2d_world::rooms::ShrineSpec>,
    /// LDtk-authored localized-gravity zones. Most emit zero; `GravityZone` emits
    /// one. See [`ambition_platformer2d_world::rooms::GravityZoneSpec`].
    pub gravity_zones: Vec<ambition_platformer2d_world::rooms::GravityZoneSpec>,
    // Per-family authored entity emissions. Interactables use `placements`.
    pub enemy_spawns: Vec<
        ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
    >,
    pub boss_spawns: Vec<
        ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::BossSpawnSpec,
        >,
    >,
    pub debug_labels: Vec<
        ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::debug_label::DebugLabel,
        >,
    >,
    pub sounds: Vec<ambition_platformer2d_world::rooms::Authored<ambition_platformer2d_world::sound_source::SoundSource>>,
    /// Lamps (`LightSource`): what a dark room's light map draws.
    pub lights: Vec<
        ambition_platformer2d_world::rooms::Authored<ambition_platformer2d_world::light_source::LightSource>,
    >,
    /// ADR 0020 mount links: `(rider_id, mount_id)` pairs from a rider
    /// `EnemySpawn` with a `mounted_on` entity-ref. Resolved into a
    /// `RidingOn`/`MountSlot` link after both actors spawn (`FeatureId` match).
    pub mount_links: Vec<(String, String)>,
    /// Rideable surface chains (momentum-locomotion geometry). `SurfaceChain`
    /// emits one; generated-geometry converters (for example `SurfaceLoop`) can
    /// emit many. Folded into `World::chains`. Collision applies only to
    /// surface-momentum bodies.
    pub chains: Vec<ae::SurfaceChain>,
    /// Loops to attach to a named floor chain once every chain of the room is
    /// known. `SurfaceLoop` with `attach_to` emits one.
    pub loop_attachments: Vec<LoopAttachment>,
    /// Authored placement records (the [W-b] schema-over-record channel). A
    /// converter can emit both its typed family and the record. A record has no
    /// effect until an interpreter is registered for its kind.
    pub placements: Vec<ambition_platformer2d_world::placements::PlacementRecord>,
    /// An authored encounter's trigger volume. At most one per area.
    /// See [`ambition_platformer2d_world:rooms:EncounterTriggerSpec`].
    pub encounter_triggers: Vec<ambition_platformer2d_world::rooms::EncounterTriggerSpec>,
    /// An authored encounter's lock wall. At most one per area.
    pub lock_walls: Vec<ambition_platformer2d_world::rooms::EncounterLockWallSpec>,
    /// A `Switch`'s authored `on_activate` line. Most switches emit none.
    pub switch_commands: Vec<ambition_platformer2d_world::rooms::SwitchCommandSpec>,
    /// A `CutsceneTrigger`'s volume and script.
    pub cutscene_triggers: Vec<ambition_platformer2d_world::rooms::CutsceneTriggerSpec>,
    pub ignored: bool,
}

impl RoomEmission {
    pub fn ignored() -> Self {
        Self {
            ignored: true,
            ..Self::default()
        }
    }

    pub fn spawn(value: ae::Vec2) -> Self {
        Self {
            spawn: Some(value),
            ..Self::default()
        }
    }

    pub fn zone(zone: LoadingZone) -> Self {
        Self {
            zones: vec![zone],
            ..Self::default()
        }
    }

    pub fn chain(chain: ae::SurfaceChain) -> Self {
        Self {
            chains: vec![chain],
            ..Self::default()
        }
    }

    pub fn water_region(region: ae::WaterRegion) -> Self {
        Self {
            water_regions: vec![region],
            ..Self::default()
        }
    }

    pub fn moving_platform(
        spec: ambition_platformer2d_world::platforms::MovingPlatformSpec,
    ) -> Self {
        Self {
            moving_platforms: vec![spec],
            ..Self::default()
        }
    }

    pub fn camera_zone(zone: CameraZoneSpec) -> Self {
        Self {
            camera_zones: vec![zone],
            ..Self::default()
        }
    }

    pub fn prop(spec: PropSpec) -> Self {
        Self {
            props: vec![spec],
            ..Self::default()
        }
    }

    pub fn ground_item(spec: ambition_platformer2d_world::rooms::GroundItemSpec) -> Self {
        Self {
            ground_items: vec![spec],
            ..Self::default()
        }
    }

    pub fn shrine(spec: ambition_platformer2d_world::rooms::ShrineSpec) -> Self {
        Self {
            shrines: vec![spec],
            ..Self::default()
        }
    }

    pub fn gravity_zone(spec: ambition_platformer2d_world::rooms::GravityZoneSpec) -> Self {
        Self {
            gravity_zones: vec![spec],
            ..Self::default()
        }
    }

    pub fn kinematic_path(spec: KinematicPathSpec) -> Self {
        Self {
            kinematic_paths: vec![spec],
            ..Self::default()
        }
    }

    /// Emit one authored placement record (the [W-b] channel). Families moved off
    /// their typed `RoomSpec` list (interactables) emit only through here.
    pub fn placement(record: ambition_platformer2d_world::placements::PlacementRecord) -> Self {
        Self {
            placements: vec![record],
            ..Self::default()
        }
    }

    pub fn from_compiled(compiled: SurfaceCompiled) -> Self {
        // Breakables go through the `placements` channel. The surface compiler gives
        // typed `Authored<BreakableSpec>`; convert each to a placement record here.
        let placements = compiled
            .breakables
            .into_iter()
            .map(|authored| {
                let mut record = ambition_platformer2d_world::placements::PlacementRecord::new(
                    authored.id,
                    ambition_entity_catalog::placements::PlacementSchema::Breakable(
                        authored.payload,
                    ),
                    authored.aabb,
                );
                record.name = authored.name;
                record
            })
            .collect();
        Self {
            blocks: compiled.blocks,
            placements,
            ..Self::default()
        }
    }

    pub fn enemy_spawn(
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::EnemySpawnSpec,
        >,
    ) -> Self {
        Self {
            enemy_spawns: vec![authored],
            ..Self::default()
        }
    }

    pub fn boss_spawn(
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::rooms::BossSpawnSpec,
        >,
    ) -> Self {
        Self {
            boss_spawns: vec![authored],
            ..Self::default()
        }
    }

    pub fn debug_label(
        authored: ambition_platformer2d_world::rooms::Authored<
            ambition_platformer2d_world::debug_label::DebugLabel,
        >,
    ) -> Self {
        Self {
            debug_labels: vec![authored],
            ..Self::default()
        }
    }
}

fn entity_min_size(entity: &LdtkEntityInstance, offset: ae::Vec2) -> (ae::Vec2, ae::Vec2) {
    (
        ae::Vec2::new(entity.px[0] as f32, entity.px[1] as f32) + offset,
        ae::Vec2::new(entity.width as f32, entity.height as f32),
    )
}

fn object_aabb(min: ae::Vec2, size: ae::Vec2) -> ae::Aabb {
    ae::aabb_from_min_size(min, size)
}

fn offset_points(points: Vec<ae::Vec2>, offset: ae::Vec2) -> Vec<ae::Vec2> {
    points.into_iter().map(|point| point + offset).collect()
}

/// The stable lookup id of a `KinematicPath`: its authored `id` field, else the
/// slug of its display name, else the LDtk iid.
///
/// Public so that a validator reading raw LDtk JSON asks for the id instead of
/// deriving it again. This function is the only owner of the rule.
pub fn kinematic_path_lookup_id(entity: &LdtkEntityInstance, name: &str) -> String {
    field_string(entity, "id")
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .or_else(|| ambition_platformer2d_world::rooms::kinematic_path_name_slug(name))
        .unwrap_or_else(|| entity.iid.clone())
}

/// An entity's display name: its authored `name`, else the LDtk identifier.
///
/// The per-entity context and the `KinematicPath` pre-pass both use it. Both
/// feed [`kinematic_path_lookup_id`], so one rule gives one lookup id.
fn entity_display_name(entity: &LdtkEntityInstance) -> String {
    field_string(entity, "name").unwrap_or_else(|| entity.identifier.clone())
}

/// Every `KinematicPath` in an active area, by LDtk `iid` → the lookup id its
/// [`KinematicPathSpec`] will carry.
///
/// An `EntityRef` stores the target's `iid`, but the room's path table is keyed
/// by lookup id. A per-entity converter does not have the target, so the area
/// builds this index once. The scope is the area, the same as the runtime lookup
/// table. A ref to a path in another area is not found, and the converter
/// refuses it.
fn kinematic_path_ids_by_iid(levels: &[&LdtkLevel]) -> BTreeMap<String, String> {
    levels
        .iter()
        .copied()
        .flat_map(|level| level.all_entity_instances())
        .filter(|entity| entity.identifier == "KinematicPath")
        .map(|entity| {
            let name = entity_display_name(entity);
            (entity.iid.clone(), kinematic_path_lookup_id(entity, &name))
        })
        .collect()
}

/// This active area's `BossSpawn`s, by iid → the placement id each one is
/// known by ([`crate::fields::boss_placement_id`]). A `wakes_after` ref names
/// its predecessor by iid; the successor waits on that placement's id.
fn boss_placement_ids_by_iid(levels: &[&LdtkLevel]) -> BTreeMap<String, String> {
    levels
        .iter()
        .copied()
        .flat_map(|level| level.all_entity_instances())
        .filter(|entity| entity.identifier == "BossSpawn")
        .map(|entity| (entity.iid.clone(), crate::fields::boss_placement_id(entity)))
        .collect()
}

fn authored_triple(
    entity: &LdtkEntityInstance,
    name: String,
    min: ae::Vec2,
    size: ae::Vec2,
) -> (String, String, ae::Aabb) {
    (entity.iid.clone(), name, object_aabb(min, size))
}

/// Everything a converter receives about one LDtk entity instance,
/// pre-resolved into active-area-local coordinates.
pub struct LdtkEntityCtx<'a> {
    pub entity: &'a LdtkEntityInstance,
    /// Resolved display name (the `name` field, else the LDtk identifier).
    pub name: String,
    /// Active-area-local top-left corner (the level offset is applied).
    pub min: ae::Vec2,
    pub size: ae::Vec2,
    /// The level's active-area offset. Apply it to any additional points parsed
    /// from entity fields (for example path points). `min` has it applied.
    pub offset: ae::Vec2,
    /// This active area's `KinematicPath`s, by iid → the lookup id each one's
    /// spec carries. Read through [`Self::kinematic_path_ref`], never directly.
    pub kinematic_path_ids: &'a BTreeMap<String, String>,
}

impl LdtkEntityCtx<'_> {
    /// The `(entity, name, min, size)` tuple most converters consume.
    pub fn parts(&self) -> (&LdtkEntityInstance, String, ae::Vec2, ae::Vec2) {
        (self.entity, self.name.clone(), self.min, self.size)
    }

    /// Resolve a native `EntityRef` field that names a `KinematicPath` into its
    /// lookup id.
    ///
    /// `Ok(None)`: the field is unset. `Err`: the ref names no path in this area
    /// (dangling or wrong link). It is refused, not dropped, because a lost path
    /// ref makes the body stand still with no error.
    ///
    /// The id comes from [`kinematic_path_lookup_id`], the same call that makes the
    /// spec's own id, so the ref and the target always agree.
    pub fn kinematic_path_ref(&self, field: &str) -> Result<Option<String>, String> {
        let Some(target) = field_entity_ref(self.entity, field) else {
            return Ok(None);
        };
        match self.kinematic_path_ids.get(&target) {
            Some(id) => Ok(Some(id.clone())),
            None => Err(format!(
                "`{field}` references entity `{target}`, which is not a \
                 KinematicPath in this active area"
            )),
        }
    }
}

/// One LDtk entity converter: `identifier → emission`. Pure `fn`. Content
/// registers more with [`install_ldtk_entity_converters`]. A converter reads
/// only the entity's authored fields (the ctx), never ambient state.
pub type LdtkEntityConverter = fn(&LdtkEntityCtx<'_>) -> Result<RoomEmission, String>;

/// The LDtk nouns one conversion understands: the engine's standard
/// vocabulary, plus the caller's game additions.
///
/// Conversion runs from non-system code (`to_room_set`, validators, tools) with
/// no `World`, so the vocabulary is a parameter, not a global or a `Resource`.
#[derive(Clone, Default)]
pub struct LdtkVocabulary {
    extensions: BTreeMap<String, LdtkEntityConverter>,
}

impl LdtkVocabulary {
    /// The engine's vocabulary and nothing else — the right answer for the
    /// sandbox, for tools, and for any game that authors only standard nouns.
    pub fn engine() -> Self {
        Self::default()
    }

    /// The engine's vocabulary plus a game's own converters.
    ///
    /// A game cannot override a standard identifier: the engine's table wins on
    /// lookup, so `Solid` always means `Solid`.
    pub fn extended_by<I>(converters: I) -> Self
    where
        I: IntoIterator<Item = (String, LdtkEntityConverter)>,
    {
        Self {
            extensions: converters.into_iter().collect(),
        }
    }

    /// Resolve the converter for an identifier: engine vocabulary first, then this
    /// game's extensions. `None` is an unknown entity, which is a validation error.
    pub(super) fn converter_for(&self, identifier: &str) -> Option<LdtkEntityConverter> {
        standard_converters()
            .get(identifier)
            .or_else(|| self.extensions.get(identifier))
            .copied()
    }

    /// Every identifier this vocabulary can convert, in canonical order.
    pub fn identifiers(&self) -> impl Iterator<Item = &str> {
        standard_converters()
            .keys()
            .copied()
            .chain(self.extensions.keys().map(String::as_str))
    }
}

impl std::fmt::Debug for LdtkVocabulary {
    /// Function pointers have no useful `Debug`; print the identifiers.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LdtkVocabulary")
            .field("extensions", &self.extensions.keys().collect::<Vec<_>>())
            .finish()
    }
}

/// The engine's standard LDtk vocabulary, registered through the same registry
/// shape that content extensions use.
///
/// `contract/prover.rs` checks `ldtk_entity_contract.json` against these
/// converters in both directions.
/// Entities that only present the room and own no place in it: their box
/// may lie outside the level (a mountain range behind the valley).
pub const PRESENTATION_ENTITIES: &[&str] = &["SceneryCard"];

fn standard_converters() -> &'static BTreeMap<&'static str, LdtkEntityConverter> {
    static STANDARD: OnceLock<BTreeMap<&'static str, LdtkEntityConverter>> = OnceLock::new();
    STANDARD.get_or_init(|| {
        let mut map: BTreeMap<&'static str, LdtkEntityConverter> = BTreeMap::new();
        // Surface-shaped identifiers (one typed parse → compile pipeline).
        for identifier in SURFACE_LIKE_IDENTIFIERS {
            map.insert(identifier, convert_surface as LdtkEntityConverter);
        }
        map.insert("PlayerStart", convert_player_start);
        map.insert("LoadingZone", convert_loading_zone);
        map.insert("DamageVolume", convert_damage_volume);
        map.insert("KinematicPath", convert_kinematic_path);
        map.insert("SurfaceChain", convert_surface_chain);
        map.insert("SurfaceLoop", convert_surface_loop);
        map.insert("SurfaceRamp", convert_surface_ramp);
        map.insert("Prop", convert_prop);
        map.insert("SceneryCard", convert_scenery_card);
        map.insert("NpcSpawn", convert_npc_spawn);
        map.insert("PickupSpawn", convert_pickup_spawn);
        map.insert("GroundItem", convert_ground_item);
        // The portal gun is an ordinary ground item, in any build.
        map.insert("PortalGunSpawn", convert_portal_gun_spawn);
        // Under `portal_ldtk` this is the real converter. Otherwise it is a
        // converter that fails with an error; it does not drop the entity.
        map.insert("Portal", convert_portal);
        map.insert("ShrineSpawn", convert_shrine);
        map.insert("GravityZone", convert_gravity_zone);
        map.insert("ChestSpawn", convert_chest_spawn);
        map.insert("EnemySpawn", convert_enemy_spawn);
        map.insert("BossSpawn", convert_boss_spawn);
        map.insert("DebugLabel", convert_debug_label);
        map.insert("SoundSource", convert_sound_source);
        map.insert("LightSource", convert_light_source);
        map.insert("WaterVolume", convert_water_volume);
        map.insert("Cabin", convert_cabin);
        map.insert("MovingPlatform", convert_moving_platform);
        map.insert("CameraZone", convert_camera_zone);
        map.insert("LookZone", convert_look_zone);
        map.insert("Switch", convert_switch);
        map.insert("EncounterTrigger", convert_encounter_trigger);
        map.insert("CutsceneTrigger", convert_cutscene_trigger);
        map.insert("LockWall", convert_lock_wall);
        map.insert(super::objects::OBJECT_ENTITY, super::objects::convert_object);
        // Read by its own consumer from the raw LdtkProject; not in the emission stream.
        map.insert("StitchedBoundary", convert_consumed_elsewhere);
        map
    })
}

pub(super) fn entity_to_runtime(
    entity: &LdtkEntityInstance,
    offset: ae::Vec2,
    vocabulary: &LdtkVocabulary,
    kinematic_path_ids: &BTreeMap<String, String>,
) -> Result<RoomEmission, String> {
    let (min, size) = entity_min_size(entity, offset);
    let ctx = LdtkEntityCtx {
        entity,
        name: entity_display_name(entity),
        min,
        size,
        offset,
        kinematic_path_ids,
    };
    let Some(converter) = vocabulary.converter_for(&entity.identifier) else {
        return Err(format!(
            "unsupported entity identifier '{}'",
            entity.identifier
        ));
    };
    converter(&ctx)
}

mod entity_converters;
use entity_converters::*;

/// Parse an authored block colour, `#RRGGBB` or `#RRGGBBAA`, into sRGB
/// channels in `0.0..=1.0`.
fn parse_block_color(text: &str) -> Option<[f32; 4]> {
    let hex = text.strip_prefix('#')?;
    if !(hex.len() == 6 || hex.len() == 8) || !hex.is_ascii() {
        return None;
    }
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok().map(|value| f32::from(value) / 255.0);
    let alpha = if hex.len() == 8 { channel(6)? } else { 1.0 };
    Some([channel(0)?, channel(2)?, channel(4)?, alpha])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{LdtkFieldInstance, LdtkLayerInstance, LdtkLevel, LdtkProject};
    use ambition_asset_manager::AssetId;
    use ambition_platformer2d_world::world_manifest::{WorldManifest, WorldSource};
    use serde_json::Value;

    fn test_fixture_manifest() -> WorldManifest {
        let worlds_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../game/ambition_content/assets/worlds");
        let source = |id: &str, file: &str, required: bool| WorldSource {
            id: AssetId::new(id),
            map_title: None, map_place: None, map_when_found: false, map_art: None,
            asset_path: format!("game://worlds/{file}"),
            loose_path: Some(worlds_dir.join(file)),
            embedded_text: None,
            embedded_scenery: None,
            embedded_bevy_path: None,
            required,
        };
        WorldManifest {
            entry_room: "central_hub_complex".to_string(),
            ron_rooms: Vec::new(),
            object_templates: ambition_platformer2d_world::object_templates::ObjectTemplates::from_ron(
                &std::fs::read_to_string(worlds_dir.join("../data/object_templates.ron")).expect("sandbox object source"),
            ).expect("sandbox object templates"),
            worlds: vec![
                source("world.sandbox_ldtk", "sandbox.ldtk", true),
                source("world.intro_ldtk", "intro.ldtk", false),
                source(
                    "world.hall_of_bosses_ldtk",
                    "hall_of_bosses.ldtk",
                    false,
                ),
                source("world.hall_ldtk", "hall_of_characters.ldtk", false),
                source("world.math_ldtk", "math.ldtk", false),
                source("world.evil_ldtk", "evil.ldtk", false),
            ],
        }
    }

    // Ruled-contract tests: [W-b] dual emission, the §3.6 tile GeoId determinism
    // contract, the sanic IR proof, record display name, and inline-motion hazards
    // staying legacy-only.

    fn entity_at(
        identifier: &str,
        px: [i32; 2],
        size: [i32; 2],
        fields: &[(&str, Value)],
    ) -> crate::project::LdtkEntityInstance {
        crate::project::LdtkEntityInstance {
            iid: format!("{identifier}-test-{}-{}", px[0], px[1]),
            identifier: identifier.to_string(),
            pivot: vec![0.0, 0.0],
            px,
            width: size[0],
            height: size[1],
            field_instances: fields
                .iter()
                .map(|(name, value)| LdtkFieldInstance {
                    identifier: name.to_string(),
                    value: value.clone(),
                })
                .collect(),
        }
    }

    fn synthetic_level(entities: Vec<crate::project::LdtkEntityInstance>) -> LdtkProject {
        let mut instances = vec![entity_at("PlayerStart", [32, 400], [16, 32], &[])];
        instances.extend(entities);
        LdtkProject {
            defs: Default::default(),
            objects: Default::default(),
            json_version: "1.5.3".into(),
            levels: vec![LdtkLevel {
                iid: "level-iid".into(),
                world_source: String::new(),
                identifier: "registry_lab".into(),
                world_x: 0,
                world_y: 0,
                px_wid: 640,
                px_hei: 480,
                field_instances: vec![LdtkFieldInstance {
                    identifier: "activeArea".into(),
                    value: Value::String("registry_lab".into()),
                }],
                layer_instances: vec![LdtkLayerInstance {
                    identifier: "Ambition".into(),
                    layer_type: "Entities".into(),
                    c_wid: 40,
                    c_hei: 30,
                    grid_size: 16,
                    entity_instances: instances,
                    int_grid_csv: Vec::new(),
                    ..Default::default()
                }],
            }],
        }
    }

    #[test]
    fn a_props_authored_base_fits_both_directions_of_grade() {
        for (points, origin, grade) in [("128,352;512,160", 352.0, -0.5), ("128,160;512,352", 160.0, 0.5)] {
            let rock = entity_at("Prop", [288, 144], [64, 80], &[
                ("kind", Value::from("rock")),
                ("support_surface", Value::from("road")),
                ("support_base", Value::from("0.2,0.8;0.8,0.9")),
            ]);
            let slope = entity_at("SurfaceChain", [128, 160], [16, 16], &[
                ("name", Value::from("road")), ("points", Value::from(points)),
            ]);
            let room = synthetic_level(vec![rock, slope])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine()).unwrap();
            let rock = &room.rooms()[0].props[0];
            let turn = ae::Vec2::from_angle(rock.rotation_radians);
            let [a, b] = [ae::Vec2::new(0.2, 0.8), ae::Vec2::new(0.8, 0.9)]
                .map(|p| rock.pos + turn.rotate((p - ae::Vec2::splat(0.5)) * rock.size));
            for point in [a, b] {
                assert!((point.y - (origin + (point.x - 128.0) * grade)).abs() < 0.001, "{point:?}");
            }
            assert!(((a.x + b.x) * 0.5 - 320.0).abs() < 0.001);
            assert!(room.rooms()[0].world.blocks.is_empty());
        }
    }

    #[test]
    fn a_props_base_cannot_bridge_a_crease_or_name_an_unknown_surface() {
        let slope = entity_at("SurfaceChain", [128, 160], [16, 16], &[
            ("name", Value::from("road")), ("points", Value::from("128,352;320,160;512,352")),
        ]);
        for (surface, expected) in [("road", "fits the entire base"), ("missing", "does not name a surface")] {
            let rock = entity_at("Prop", [288, 120], [64, 80], &[
                ("kind", Value::from("rock")), ("support_surface", Value::from(surface)),
            ]);
            let Err(errors) = synthetic_level(vec![rock, slope.clone()])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine()) else {
                panic!("an unseated rock must refuse the room");
            };
            assert!(errors.iter().any(|error| error.contains(expected)), "{errors:?}");
        }
    }

    #[test]
    fn a_props_base_can_find_a_painted_floor() {
        let rock = entity_at("Prop", [288, 240], [64, 64], &[
            ("kind", Value::from("rock")), ("support_base", Value::from("0.25,1;0.75,1")),
        ]);
        let mut project = synthetic_level(vec![rock]);
        let level = &mut project.levels[0];
        let mut csv = vec![0; 40 * 30];
        for y in 20..30 {
            csv[y * 40 + 4..y * 40 + 36].fill(1);
        }
        level.layer_instances.push(LdtkLayerInstance {
            identifier: "Terrain".into(), layer_type: "IntGrid".into(),
            c_wid: 40, c_hei: 30, grid_size: 16, int_grid_csv: csv,
            entity_instances: vec![], ..Default::default()
        });
        let room = project.to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine()).unwrap();
        let rock = &room.rooms()[0].props[0];
        assert!((rock.pos - ae::Vec2::new(320.0, 288.0)).length() < 0.001);
        assert!(rock.rotation_radians.abs() < 1.0e-6);
    }

    #[test]
    fn enabling_a_prop_keeps_its_appearance_and_the_order_of_the_next_prop() {
        use ambition_entity_catalog::placements::{HazardRespawn, PlacementSchema};
        use ambition_platformer2d_core::AabbExt;
        let build = |breakable| {
            let prop = entity_at("Prop", [112, 100], [48, 60], &[
                ("kind", Value::from("fixture")),
                ("breakable", Value::from(breakable)),
                ("flip_y", Value::from(true)),
                ("draw", Value::from("Enclosure")),
                ("max_hp", Value::from(3)),
                ("respawn", Value::from("OnRoomReload")),
                ("material", Value::from("wood")),
            ]);
            let neighbor = entity_at("Prop", [120, 100], [48, 60], &[("kind", Value::from("neighbor"))]);
            synthetic_level(vec![prop, neighbor])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .unwrap()
        };
        let inert = build(false);
        let enabled = build(true);
        let inert = &inert.rooms()[0];
        let enabled = &enabled.rooms()[0];
        assert_eq!(inert.props.len(), 2);
        assert_eq!(enabled.props.len(), 1);
        assert!(inert.placements.is_empty());
        assert_eq!(enabled.placements.len(), 1);
        let record = &enabled.placements[0];
        let PlacementSchema::Breakable(spec) = &record.schema else {
            panic!("the prop has no breakable capability");
        };
        assert_eq!(inert.props[0].id, record.id.as_str());
        assert_eq!(inert.props[0].pos, record.aabb.center());
        assert_eq!(&inert.props[0].appearance(0), spec.appearance.as_ref().unwrap());
        assert_eq!(inert.props[1].appearance(1), enabled.props[0].appearance(0));
        assert_eq!(spec.health_max, 3);
        assert_eq!(spec.respawn, HazardRespawn::OnRoomReload);
        assert_eq!(spec.material.as_ref().unwrap().as_str(), "wood");
    }

    /// A level field the same synthetic project can carry, so the round-trip
    /// under test is level metadata rather than an entity.
    fn level_field(name: &str, value: Value) -> LdtkFieldInstance {
        LdtkFieldInstance {
            identifier: name.to_string(),
            value,
        }
    }

    /// A level authors its enemy ZONE's respawn once; a placement can still say
    /// its own.
    ///
    /// Jon: the choice of whether a zone's enemies come back "should be
    /// deliberately authored, so we can toggle something and then dead stays dead
    /// for them" — "as long as individual actors are able to override the default
    /// for the zone". The zone value is lowered onto every placement that states
    /// none; a placement's own `respawn` wins.
    #[test]
    fn a_level_authors_its_enemy_zones_respawn_and_a_placement_can_override_it() {
        use ambition_entity_catalog::placements::RespawnPolicy;
        let enemy = |px: [i32; 2], respawn: Option<&str>| {
            let mut fields = vec![("character_id", Value::String("npc_pirate_raider".into()))];
            if let Some(respawn) = respawn {
                fields.push(("respawn", Value::String(respawn.into())));
            }
            entity_at("EnemySpawn", px, [32, 48], &fields)
        };
        let project = |zone: Option<&str>| {
            let mut project = synthetic_level(vec![enemy([160, 200], None), enemy([320, 200], Some("OnRest"))]);
            if let Some(zone) = zone {
                project.levels[0].field_instances.push(level_field("enemy_respawn", Value::String(zone.into())));
            }
            project
        };
        let policies = |zone: Option<&str>| {
            let room_set = project(zone)
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .expect("the project composes");
            let mut spawns: Vec<_> = room_set.rooms()[0].enemy_spawns.iter().map(|s| (s.aabb.min.x, s.payload.respawn)).collect();
            spawns.sort_by(|a, b| a.0.total_cmp(&b.0));
            spawns.into_iter().map(|(_, respawn)| respawn).collect::<Vec<_>>()
        };
        assert_eq!(
            policies(Some("DeadStaysDead")),
            [Some(RespawnPolicy::DeadStaysDead), Some(RespawnPolicy::OnRest)],
            "the zone fills the placement that states nothing; the one that states OnRest keeps it"
        );
        assert_eq!(policies(None), [None, Some(RespawnPolicy::OnRest)], "no zone: each placement as authored");
        let refused = project(Some("DeadStaysDaed")).to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine());
        assert!(
            refused.is_err_and(|error| format!("{error:?}").contains("enemy_respawn")),
            "a misspelled zone policy is refused, not read as no policy"
        );
    }

    /// A placed enemy says what it leaves, in the words of a chest's reward.
    #[test]
    fn an_enemy_placement_authors_its_reward() {
        use ambition_platformer2d_world::rooms::PickupKind;
        let reward = |value: Option<&str>| {
            let mut fields = vec![("character_id", Value::String("npc_pirate_raider".into()))];
            if let Some(value) = value {
                fields.push(("reward", Value::String(value.into())));
            }
            synthetic_level(vec![entity_at("EnemySpawn", [160, 200], [32, 48], &fields)])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .map(|rooms| rooms.rooms()[0].enemy_spawns[0].payload.reward.clone())
        };
        assert_eq!(reward(None).unwrap(), None);
        assert_eq!(reward(Some("")).unwrap(), None);
        assert_eq!(reward(Some("item:shuriken")).unwrap(), Some(PickupKind::Item { item_id: "shuriken".into() }));
        assert_eq!(reward(Some("currency:50")).unwrap(), Some(PickupKind::Currency { amount: 50 }));
        assert_eq!(reward(Some("health:2")).unwrap(), Some(PickupKind::Health { amount: 2 }));
        for wrong in ["shuriken", "item:", "currency:0", "flag:beaten"] {
            assert!(reward(Some(wrong)).is_err_and(|error| format!("{error:?}").contains("reward")), "`{wrong}` is refused");
        }
        // An encounter's chest is said the same way, and can hold a flag.
        let chest = |value: &str| {
            synthetic_level(vec![entity_at("EncounterTrigger", [160, 200], [64, 64], &[("reward", Value::String(value.into()))])])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .map(|rooms| rooms.rooms()[0].encounter_triggers[0].reward.clone())
        };
        assert_eq!(chest("item:shuriken").unwrap(), Some(PickupKind::Item { item_id: "shuriken".into() }));
        assert_eq!(chest("flag:beaten").unwrap(), Some(PickupKind::StoryFlag { flag: "beaten".into() }));
        assert_eq!(chest("").unwrap(), None);
        assert!(chest("shuriken").is_err());
    }

    /// A level authors the colour its blocks are drawn in (`block_color`).
    /// Mary-O's 1-2 cavern is cut from one stone, and that colour was the one
    /// datum of the level written in Rust. Without the field, a block has no
    /// colour; a value that is not a colour is refused, not read as none.
    #[test]
    fn a_level_authors_the_colour_of_its_blocks() {
        let project = |color: Option<&str>| {
            let mut project = synthetic_level(vec![
                entity_at("Solid", [160, 400], [64, 16], &[]),
                entity_at("Solid", [320, 400], [64, 16], &[]),
            ]);
            if let Some(color) = color {
                project.levels[0].field_instances.push(level_field("block_color", Value::String(color.into())));
            }
            project
        };
        let colors = |color: Option<&str>| {
            let room_set = project(color)
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .expect("the project composes");
            room_set.rooms()[0].world.blocks.iter().map(|block| block.art_color).collect::<Vec<_>>()
        };
        assert_eq!(
            colors(Some("#336699")),
            vec![Some([0.2, 0.4, 0.6, 1.0]); 2],
            "every block of the level is drawn in its authored colour"
        );
        assert_eq!(colors(Some("#33669980"))[0].map(|color| color[3]), Some(128.0 / 255.0), "an alpha is read");
        assert_eq!(colors(None), vec![None; 2], "no field: no colour");
        let refused = project(Some("purple")).to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine());
        assert!(
            refused.is_err_and(|error| format!("{error:?}").contains("block_color")),
            "a value that is not a colour is refused, not read as no colour"
        );
    }

    /// `belt_speed` makes a ledge a conveyor belt, and is refused on what is not one.
    #[test]
    fn a_ledge_authors_the_speed_of_its_belt() {
        let drag = |kind: &str, speed: Value| {
            synthetic_level(vec![entity_at(kind, [160, 400], [64, 16], &[("belt_speed", speed)])])
                .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
                .map(|rooms| rooms.rooms()[0].world.blocks[0].drag)
        };
        assert_eq!(drag("OneWayPlatform", serde_json::json!(-100.0)).unwrap(), ae::Vec2::new(-100.0, 0.0));
        assert_eq!(drag("Solid", Value::Null).unwrap(), ae::Vec2::ZERO);
        assert!(drag("HazardBlock", serde_json::json!(100.0)).is_err_and(|error| format!("{error:?}").contains("belt_speed")));
    }

    /// A stage authors where it ends.
    ///
    /// `WorldEdgeMargins::fall` must be authorable per stage: a platform fighter's
    /// blast zone is a per-stage value. Rust rooms use `with_fall_out_margin`; this
    /// is the LDtk side.
    #[test]
    fn a_level_authors_its_own_fall_out_margin() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("fall_out_margin", Value::Number(64.into())));
        let room_set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(
            room_set.rooms()[0].world.edges.fall, 64.0,
            "the level authored a 64px fall-out margin and the composed world did \
             not take it — the field is declared, read, and dropped"
        );
        assert_eq!(
            room_set.rooms()[0].metadata.fall_out_margin,
            Some(64),
            "the metadata channel must carry it too; the world is downstream of it"
        );
    }

    /// Adding an authoring channel must not change rooms that do not use it.
    #[test]
    fn a_level_that_authors_no_margin_keeps_the_engine_default() {
        let room_set = synthetic_level(Vec::new())
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(
            room_set.rooms()[0].world.edges.fall,
            ae::World::DEFAULT_FALL_OUT_MARGIN
        );
        assert_eq!(room_set.rooms()[0].metadata.fall_out_margin, None);
    }

    /// A level authors where finishing it leads.
    ///
    /// The id is not resolved here. Only the loaded `RoomSet` knows which rooms a
    /// session holds, and the successor can be in another world file. The consumer
    /// warns about an unknown id.
    #[test]
    fn a_level_authors_where_finishing_it_leads() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("next_room", Value::String("cinder_ferry".into())));
        let room_set = project
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(
            room_set.rooms()[0].metadata.next_room.as_deref(),
            Some("cinder_ferry"),
            "the level named its successor and the composed room dropped it — \
             the field is declared and read but never lands, which is the `mode` \
             bug wearing a new name"
        );
    }

    /// A level authors the title a player is shown for it.
    #[test]
    fn a_level_authors_its_title() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("title", Value::String("WORLD 1-2".into())));
        let room_set = project
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(room_set.rooms()[0].metadata.title.as_deref(), Some("WORLD 1-2"));
        let untitled = synthetic_level(Vec::new())
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(untitled.rooms()[0].metadata.title, None);
    }

    /// A level that names no successor has none (the arcade loop). An empty string
    /// is the same as an unset field: clearing the box in the editor retires an exit.
    #[test]
    fn a_level_that_names_no_successor_has_none() {
        let room_set = synthetic_level(Vec::new())
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(room_set.rooms()[0].metadata.next_room, None);

        let mut cleared = synthetic_level(Vec::new());
        cleared.levels[0]
            .field_instances
            .push(level_field("next_room", Value::String("   ".into())));
        let room_set = cleared
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(
            room_set.rooms()[0].metadata.next_room, None,
            "a blank `next_room` is 'no successor', not a room whose id is spaces"
        );
    }

    /// A negative margin puts the kill line inside the room, so every body is out of
    /// bounds on the floor. The reader rejects it and does not clamp it, so the
    /// authoring mistake is visible.
    #[test]
    fn a_negative_out_margin_is_refused_rather_than_clamped() {
        // All three margins, because they share one `take_px` closure.
        let mut project = synthetic_level(Vec::new());
        for name in ["fall_out_margin", "side_out_margin", "rise_out_margin"] {
            project.levels[0]
                .field_instances
                .push(level_field(name, Value::Number((-32).into())));
        }
        let set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        let room = &set.rooms()[0];
        assert_eq!(room.metadata.fall_out_margin, None);
        assert_eq!(room.metadata.side_out_margin, None);
        assert_eq!(room.metadata.rise_out_margin, None);
        assert_eq!(room.world.edges.fall, ae::World::DEFAULT_FALL_OUT_MARGIN);
        assert_eq!(room.world.edges.side, None);
        assert_eq!(room.world.edges.rise, None);
    }

    /// Zero is not "unset": it means "out as soon as you cross my edge". The
    /// refusal must not reject it (`filter(>= 0)`, not `filter(> 0)`).
    #[test]
    fn a_zero_margin_is_authored_and_not_mistaken_for_absence() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("fall_out_margin", Value::Number(0.into())));
        project.levels[0]
            .field_instances
            .push(level_field("side_out_margin", Value::Number(0.into())));
        let set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        let room = &set.rooms()[0];
        assert_eq!(room.metadata.fall_out_margin, Some(0));
        assert_eq!(room.world.edges.fall, 0.0);
        assert_eq!(room.world.edges.side, Some(0.0));
    }

    /// A stage can make its sides a blast zone, and a corridor can decline. The fall
    /// direction always kills. The sides mean opposite things in the two genres, so
    /// they are `Option` and absent by default.
    #[test]
    fn a_level_authors_its_optional_out_margins() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("side_out_margin", Value::Number(48.into())));
        project.levels[0].field_instances.push(level_field(
            "rise_out_margin",
            Value::Number(96.into()),
        ));
        let set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        let room = &set.rooms()[0];
        assert_eq!(room.world.edges.side, Some(48.0));
        assert_eq!(room.world.edges.rise, Some(96.0));
        assert_eq!(room.metadata.side_out_margin, Some(48));
        assert_eq!(room.metadata.rise_out_margin, Some(96));
    }

    /// A room that says nothing has no side or ceiling blast zone. This protects
    /// every existing corridor: walking off a room's left edge must not kill.
    #[test]
    fn a_level_that_declines_the_optional_zones_has_none() {
        let set = synthetic_level(Vec::new())
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        let room = &set.rooms()[0];
        assert_eq!(room.world.edges.side, None);
        assert_eq!(room.world.edges.rise, None);
    }

    /// A level can declare its game mode through the level string field `mode`
    /// (see `RoomMetadata::mode`).
    #[test]
    fn a_level_authors_its_own_game_mode() {
        let mut project = synthetic_level(Vec::new());
        project.levels[0]
            .field_instances
            .push(level_field("mode", Value::String("sanic".into())));
        let room_set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("the project composes");
        assert_eq!(
            room_set.rooms()[0].metadata.mode.as_deref(),
            Some("sanic"),
            "a level that declares its mode must reach the rules gate that reads it"
        );
    }

    /// [W-b]: a `DamageVolume` emits one `PlacementRecord` (the only channel; no
    /// typed hazard Vec) with the authored display name, not the iid.
    #[test]
    fn damage_volume_emits_a_named_hazard_placement_record() {
        use ambition_entity_catalog::placements::{DamageKind, DamageTeam, PlacementSchema};
        let project = synthetic_level(vec![entity_at(
            "DamageVolume",
            [96, 416],
            [64, 32],
            &[
                ("damage", Value::Number(3.into())),
                ("name", Value::String("Spike Run".into())),
                ("path_id", Value::String("spike_run".into())),
                ("look", Value::String(" fixture_hazard ".into())),
            ],
        )]);
        let room_set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("hazard project composes");
        let room = &room_set.rooms()[0];
        assert_eq!(
            room.placements.len(),
            1,
            "the placements channel is the only hazard spawn path"
        );
        let record = &room.placements[0];
        assert_eq!(
            record.name, "Spike Run",
            "authored display name rides the record"
        );
        let PlacementSchema::Hazard(spec) = &record.schema else {
            panic!("expected a hazard placement schema");
        };
        assert_eq!(spec.damage, 3);
        assert_eq!(spec.kind, DamageKind::Hazard);
        assert_eq!(spec.team, DamageTeam::Environment);
        assert_eq!(spec.path_id.as_deref(), Some("spike_run"));
        assert_eq!(spec.look.as_deref(), Some("fixture_hazard"));
    }

    /// A `PickupSpawn` can author an optional animated sprite sheet. The reward stays
    /// on `kind`; the override goes in `PickupSpec.sprite` (drawn as a looping
    /// character sheet). Absent field gives `None` and the static per-kind sprite.
    #[test]
    fn pickup_spawn_carries_an_optional_animated_sprite() {
        use ambition_entity_catalog::placements::PlacementSchema;
        use ambition_entity_catalog::PickupKind;
        let project = synthetic_level(vec![
            entity_at(
                "PickupSpawn",
                [64, 320],
                [30, 30],
                &[
                    ("name", Value::String("ring".into())),
                    ("kind", Value::String("currency:1".into())),
                    ("sprite", Value::String("sanic_ring_prop".into())),
                ],
            ),
            entity_at(
                "PickupSpawn",
                [128, 320],
                [24, 24],
                &[
                    ("name", Value::String("coin".into())),
                    ("kind", Value::String("currency:1".into())),
                ],
            ),
        ]);
        let room_set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("pickup project composes");
        let room = &room_set.rooms()[0];
        let sprite_of = |name: &str| {
            room.placements
                .iter()
                .find(|r| r.name == name)
                .and_then(|r| match &r.schema {
                    PlacementSchema::Pickup(p) => Some((p.kind.clone(), p.sprite.clone())),
                    _ => None,
                })
                .expect("pickup lowered")
        };
        let (ring_kind, ring_sprite) = sprite_of("ring");
        assert!(matches!(ring_kind, PickupKind::Currency { amount: 1 }));
        assert_eq!(
            ring_sprite.as_deref(),
            Some("sanic_ring_prop"),
            "the authored sprite field rides the pickup spec"
        );
        assert_eq!(
            sprite_of("coin").1,
            None,
            "a pickup without a sprite field stays on the static per-kind art"
        );
    }

    /// An inline-motion hazard is lifted to a room-level `KinematicPath` at
    /// conversion. It emits a normal hazard placement whose `path_id` names the
    /// synthesized path, so lowering resolves the motion.
    #[test]
    fn inline_motion_hazards_lift_to_a_room_kinematic_path() {
        use ambition_entity_catalog::placements::PlacementSchema;
        let project = synthetic_level(vec![entity_at(
            "DamageVolume",
            [96, 416],
            [64, 32],
            &[
                ("id", Value::String("spikes".into())),
                ("damage", Value::Number(2.into())),
                ("path_points", Value::String("0,0; 100,0".into())),
            ],
        )]);
        let room_set = project
            .to_room_set_with_entry("central_hub_complex", &LdtkVocabulary::engine())
            .expect("composes");
        let room = &room_set.rooms()[0];
        // Exactly one hazard placement, and no typed hazard Vec.
        assert_eq!(
            room.placements.len(),
            1,
            "inline-motion hazard emits a record"
        );
        let PlacementSchema::Hazard(spec) = &room.placements[0].schema else {
            panic!("expected a hazard placement schema");
        };
        assert!(spec.look.is_none(), "hazards without a look retain the default art");
        let path_id = spec
            .path_id
            .as_deref()
            .expect("inline motion lifted to a path_id reference");
        // The synthesized room-level KinematicPath exists and is what path_id
        // points at, so `new_with_paths` will resolve the motion.
        assert!(
            room.kinematic_paths.iter().any(|p| p.id == path_id),
            "the lifted room KinematicPath '{path_id}' is present in the room"
        );
    }

    #[test]
    fn the_sanic_area_round_trips_as_a_ron_room() {
        let manifest = test_fixture_manifest();
        let project =
            LdtkProject::load_default_for_dev(&manifest).expect("sandbox LDtk should load");
        let room_set = project.with_objects(&manifest.object_templates)
            .to_room_set(&manifest, &LdtkVocabulary::engine())
            .expect("sandbox composes");
        let sanic = room_set
            .rooms()
            .iter()
            .find(|room| room.id == "sanic_sandbox")
            .expect("the sanic area exists in the sandbox world");
        assert!(
            !sanic.world.chains.is_empty(),
            "fixture: the sanic area exercises the chains channel"
        );
        let doc = ambition_platformer2d_world::ron_room::RonRoomDoc {
            spec: sanic.clone(),
            links: Vec::new(),
        };
        let baked = ambition_platformer2d_world::ron_room::room_doc_to_ron(&doc).expect("bakes");
        let reloaded =
            ambition_platformer2d_world::ron_room::room_doc_from_ron(&baked).expect("parses");
        let rebaked =
            ambition_platformer2d_world::ron_room::room_doc_to_ron(&reloaded).expect("re-bakes");
        assert_eq!(baked, rebaked, "serialize∘parse is a fixed point");
        let twin_set = ambition_platformer2d_world::rooms::RoomSet::from_parts_or_panic(
            reloaded.spec.id.clone(),
            vec![reloaded.spec],
            reloaded.links,
        );
        assert_eq!(twin_set.activation_spec().id, "sanic_sandbox");
    }

    /// An author can name a moving platform; otherwise it gets the iid.
    ///
    /// This matches `LoadingZone`, `CameraZone`, `Portal` and `ShrineSpawn`, which
    /// read `field_string(entity, "id")` first. Both cases are tested: existing
    /// platforms have no `id` and must keep their iid.
    #[test]
    fn a_moving_platform_takes_the_authored_id_and_falls_back_to_its_iid() {
        use crate::project::{LdtkEntityInstance, LdtkFieldInstance};

        let platform = |fields: Vec<LdtkFieldInstance>| LdtkEntityInstance {
            iid: "MovingPlatform-4242".into(),
            identifier: "MovingPlatform".into(),
            pivot: Vec::new(),
            px: [64, 96],
            width: 96,
            height: 16,
            field_instances: fields,
        };
        let named = |identifier: &str, value: &str| LdtkFieldInstance {
            identifier: identifier.into(),
            value: serde_json::Value::String(value.into()),
        };
        let no_paths = BTreeMap::new();
        let convert = |entity: &LdtkEntityInstance| {
            let ctx = LdtkEntityCtx {
                entity,
                name: "Underground Ferry".to_string(),
                min: ae::Vec2::new(64.0, 96.0),
                size: ae::Vec2::new(96.0, 16.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            super::entity_converters::convert_moving_platform(&ctx)
                .expect("a MovingPlatform converts")
                .moving_platforms
                .remove(0)
        };

        let authored = platform(vec![named("id", "mary_o_1_2_ferry")]);
        assert_eq!(
            convert(&authored).id,
            "mary_o_1_2_ferry",
            "the authored id wins, so a room can address the platform it means"
        );

        let anonymous = platform(Vec::new());
        assert_eq!(
            convert(&anonymous).id,
            "MovingPlatform-4242",
            "and a platform that names nothing keeps its iid — every world \
             authored before this field existed depends on that"
        );
    }

    /// A prop's authored `scenery_depth` becomes its `PropSpec.scenery_depth`,
    /// and a prop without the field keeps `None` so its depth stays derived.
    #[test]
    fn a_prop_carries_its_authored_scenery_depth() {
        use crate::project::{LdtkEntityInstance, LdtkFieldInstance};

        let prop = |fields: Vec<LdtkFieldInstance>| LdtkEntityInstance {
            iid: "Prop-760".into(),
            identifier: "Prop".into(),
            pivot: Vec::new(),
            px: [160, 240],
            width: 115,
            height: 304,
            field_instances: fields,
        };
        let field = |identifier: &str, value: serde_json::Value| LdtkFieldInstance {
            identifier: identifier.into(),
            value,
        };
        let no_paths = BTreeMap::new();
        let convert = |entity: &LdtkEntityInstance| {
            let ctx = LdtkEntityCtx {
                entity,
                name: "tower".to_string(),
                min: ae::Vec2::new(160.0, 240.0),
                size: ae::Vec2::new(115.0, 304.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            super::entity_converters::convert_prop(&ctx)
                .expect("a Prop converts")
                .props
                .remove(0)
        };

        let deep = convert(&prop(vec![
            field("kind", serde_json::json!("hill_village_watch_tower")),
            field("scenery_depth", serde_json::json!(-760.0)),
        ]));
        assert_eq!(deep.scenery_depth, Some(-760.0));

        let plain = convert(&prop(vec![field("kind", serde_json::json!("fence"))]));
        assert_eq!(plain.scenery_depth, None, "no authored depth keeps the derived one");
    }

    /// An enemy's behaviour and its art are authored separately. Test both cases.
    ///
    /// Worlds authored before the field existed name no `character_id`, so the
    /// absent case matters most. The fallback is asserted to be the name.
    #[test]
    fn an_enemy_authors_its_art_identity_and_falls_back_to_its_name() {
        let enemy = |fields: Vec<LdtkFieldInstance>| LdtkEntityInstance {
            iid: "EnemySpawn-8080".into(),
            identifier: "EnemySpawn".into(),
            pivot: Vec::new(),
            px: [32, 48],
            width: 16,
            height: 16,
            field_instances: fields,
        };
        let named = |identifier: &str, value: &str| LdtkFieldInstance {
            identifier: identifier.into(),
            value: serde_json::Value::String(value.into()),
        };
        let no_paths = BTreeMap::new();
        let convert = |entity: &LdtkEntityInstance| {
            let ctx = LdtkEntityCtx {
                entity,
                name: "Solid Snake".to_string(),
                min: ae::Vec2::new(32.0, 48.0),
                size: ae::Vec2::new(16.0, 16.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            super::entity_converters::convert_enemy_spawn(&ctx)
                .expect("an EnemySpawn converts")
                .enemy_spawns
                .remove(0)
        };
        let convert_err = |entity: &LdtkEntityInstance| {
            let ctx = LdtkEntityCtx {
                entity,
                name: "Solid Snake".to_string(),
                min: ae::Vec2::new(32.0, 48.0),
                size: ae::Vec2::new(16.0, 16.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            super::entity_converters::convert_enemy_spawn(&ctx)
                .expect_err("an EnemySpawn with no character must be refused")
        };

        let authored = convert(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
        ]));
        assert_eq!(
            authored.payload.character_id.as_str(),
            "solid_snake",
            "the authored identity did not survive conversion"
        );
        assert_eq!(
            authored.payload.presentation_identity(),
            "solid_snake",
            "one field answers art and gameplay alike; a rename cannot un-art the \
             level and cannot swap the creature either"
        );
        assert_eq!(
            authored.name, "Solid Snake",
            "the label is still the label; the id did not swallow it"
        );
        assert_eq!(
            authored.payload.facing,
            ambition_platformer2d_world::rooms::SpawnFacing::Right,
            "an older placement with no facing field keeps the historical +1/right default"
        );

        let left = convert(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
            named("facing", "Left"),
        ]));
        assert_eq!(
            left.payload.facing,
            ambition_platformer2d_world::rooms::SpawnFacing::Left,
            "initial orientation is authored by this occurrence, not by its character or brain"
        );

        let bad_facing = convert_err(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
            named("facing", "West-ish"),
        ]));
        assert!(
            bad_facing.contains("not one of Left / Right"),
            "a misspelled orientation must refuse rather than silently choose a direction: {bad_facing}"
        );

        use ambition_platformer2d_world::rooms::SpawnGrounding;
        assert_eq!(
            authored.payload.grounding,
            SpawnGrounding::Auto,
            "a placement with no grounding field lets its character decide"
        );
        for (written, read) in [
            ("Auto", SpawnGrounding::Auto),
            ("Ground", SpawnGrounding::Ground),
            ("Exact", SpawnGrounding::Exact),
            ("Ceiling", SpawnGrounding::Ceiling),
        ] {
            let placed = convert(&enemy(vec![
                named("brain", "mary_o_snake"),
                named("character_id", "solid_snake"),
                named("grounding", written),
            ]));
            assert_eq!(placed.payload.grounding, read, "grounding `{written}`");
        }
        let bad_grounding = convert_err(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
            named("grounding", "Floor"),
        ]));
        assert!(
            bad_grounding.contains("not one of Auto / Ground / Exact / Ceiling"),
            "a misspelled grounding must be refused: {bad_grounding}"
        );

        assert_eq!(
            authored.payload.plane,
            ambition_platformer2d_world::rooms::SpawnPlane::Playable,
            "a placement with no depth_plane stands where the fight happens"
        );
        let behind = convert(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
            named("depth_plane", "Behind"),
        ]));
        assert_eq!(
            behind.payload.plane,
            ambition_platformer2d_world::rooms::SpawnPlane::Behind,
            "the depth plane is authored by this occurrence, not by its character"
        );
        let bad_plane = convert_err(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "solid_snake"),
            named("depth_plane", "Back"),
        ]));
        assert!(
            bad_plane.contains("not one of Playable / Behind"),
            "a misspelled plane must refuse rather than put a body in the fight: {bad_plane}"
        );

        // The display-name fallback is refused. With the field required, an entity
        // that names no creature cannot be lowered, and the error names the entity.
        let missing = convert_err(&enemy(vec![named("brain", "mary_o_snake")]));
        assert!(
            missing.contains("authors no `character_id`"),
            "a placement naming no creature must be refused by name: {missing}"
        );

        // The LDtk editor writes a blank field when a user tabs through it. Blank
        // reads as absent, so it is also refused.
        let blank = convert_err(&enemy(vec![
            named("brain", "mary_o_snake"),
            named("character_id", "   "),
        ]));
        assert!(
            blank.contains("authors no `character_id`"),
            "a whitespace-only field must refuse exactly as an absent one does: {blank}"
        );
    }

    /// A derived path id must be one the resolvers accept. Assert
    /// agreement, not a literal: a second copy of the rule would also match a
    /// literal.
    #[test]
    fn a_derived_path_id_is_a_spelling_the_resolvers_accept() {
        use crate::project::{LdtkEntityInstance, LdtkFieldInstance};

        let path = |fields: Vec<LdtkFieldInstance>| LdtkEntityInstance {
            iid: "KinematicPath-0139".into(),
            identifier: "KinematicPath".into(),
            pivot: Vec::new(),
            px: [0, 0],
            width: 8,
            height: 8,
            field_instances: fields,
        };

        // Sandbox's shipped basement path: no authored `id`, display name
        // `enemy patrol path A`, referenced as `Patrol:enemy_patrol_path_a`.
        let name = "enemy patrol path A";
        let derived = kinematic_path_lookup_id(&path(Vec::new()), name);
        assert!(
            ambition_platformer2d_world::rooms::kinematic_path_aliases(&derived, name)
                .any(|alias| alias == derived),
            "conversion minted `{derived}`, which the resolvers do not accept — \
             a path nothing can reference is a patrol that never moves"
        );
        assert_ne!(
            derived, "enemy_patrol_a",
            "`enemy_patrol_a` is what the DELETED second slug rule minted for \
             this name; if it is back, so is the second authority"
        );

        // An authored id wins. An unnameable path falls back to the iid, not to an
        // empty key.
        let authored = path(vec![LdtkFieldInstance {
            identifier: "id".into(),
            value: serde_json::Value::String("lab_patrol_line".into()),
        }]);
        assert_eq!(kinematic_path_lookup_id(&authored, name), "lab_patrol_line");
        assert_eq!(
            kinematic_path_lookup_id(&path(Vec::new()), "  !! "),
            "KinematicPath-0139"
        );
    }

    /// `EnemySpawn` at `px`, patrolling the `KinematicPath` with the given iid.
    fn patroller(path_iid: Option<&str>, brain: Option<&str>) -> Vec<LdtkFieldInstance> {
        let mut fields = vec![LdtkFieldInstance {
            identifier: "character_id".into(),
            value: Value::String("goblin".into()),
        }];
        if let Some(iid) = path_iid {
            fields.push(LdtkFieldInstance {
                identifier: "path_ref".into(),
                // LDtk's canonical EntityRef shape. `field_entity_ref` reads only this key.
                value: serde_json::json!({ "entityIid": iid }),
            });
        }
        if let Some(brain) = brain {
            fields.push(LdtkFieldInstance {
                identifier: "brain".into(),
                value: Value::String(brain.into()),
            });
        }
        fields
    }

    /// Where `patrol_project` puts its path. `synthetic_level` is 640x480, and the
    /// converter rejects an out-of-bounds placement before it reads any field.
    const PATROL_PATH_PX: [i32; 2] = [120, 400];

    /// The iid `entity_at` makes for that path. Derived, so a moved fixture keeps
    /// the reference valid.
    fn patrol_path_iid() -> String {
        format!(
            "KinematicPath-test-{}-{}",
            PATROL_PATH_PX[0], PATROL_PATH_PX[1]
        )
    }

    fn patrol_project(path_iid: Option<&str>, brain: Option<&str>) -> LdtkProject {
        let mut spawn = entity_at("EnemySpawn", [160, 380], [44, 58], &[]);
        spawn.field_instances = patroller(path_iid, brain);
        synthetic_level(vec![
            // Sandbox's shipped basement path: no authored `id`, so its lookup id comes
            // from the display name. The reference must resolve through the target.
            entity_at(
                "KinematicPath",
                PATROL_PATH_PX,
                [360, 12],
                &[
                    ("name", Value::String("enemy patrol path A".into())),
                    ("points", Value::String("140,420;460,420".into())),
                    ("speed", Value::from(95.0)),
                ],
            ),
            spawn,
        ])
    }

    /// A native `path_ref` names the path the room built.
    ///
    /// Conversion resolves an `EntityRef` through the same `kinematic_path_lookup_id`
    /// that made the target's id. Assert agreement with the room's path table, not
    /// a literal id.
    #[test]
    fn a_native_path_ref_resolves_to_the_id_the_room_built_for_that_path() {
        let set = patrol_project(Some(&patrol_path_iid()), None)
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect("the project composes");
        let room = &set.rooms()[0];

        let path_spec = room
            .kinematic_paths
            .first()
            .expect("precondition: the room built the KinematicPath");
        let brain = &room
            .enemy_spawns
            .first()
            .expect("precondition: the room built the EnemySpawn")
            .payload
            .brain;
        let ambition_entity_catalog::placements::CharacterBrain::Patrol { path_id } = brain else {
            panic!("a `path_ref` IS the patrol brain, and this is {brain:?}");
        };
        let path_id = path_id.as_deref().expect("a resolved ref names a path");
        assert_eq!(
            path_id, path_spec.id,
            "the reference resolved to `{path_id}`, and the room built the path \
             as `{}` — a reference nothing can resolve is a patrol that never moves",
            path_spec.id
        );
        // The lookup table that lowering builds comes from the spec, and the body
        // uses that table.
        assert!(
            ambition_platformer2d_world::rooms::kinematic_path_lookup(&room.kinematic_paths)
                .iter()
                .any(|(spelling, _)| spelling.as_str() == path_id),
            "`{path_id}` is not a spelling the runtime lookup table answers to"
        );
    }

    /// A dangling native ref is LDtk's own referential integrity error.
    #[test]
    fn a_path_ref_at_something_that_is_not_a_path_is_refused_by_name() {
        let errors = patrol_project(Some("KinematicPath-nobody-minted-this"), None)
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect_err("a dangling path_ref must not compose");
        assert!(
            errors
                .iter()
                .any(|error| error.contains("KinematicPath-nobody-minted-this")),
            "the refusal must name the target an author can search for: {errors:?}"
        );
    }

    /// The old string form is refused. Without that, an unmigrated placement parses
    /// as `CharacterBrain::Custom("Patrol:…")` and looks valid.
    #[test]
    fn the_retired_patrol_string_is_refused_out_loud() {
        let errors = patrol_project(None, Some("Patrol:enemy_patrol_path_a"))
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect_err("a `Patrol:` brain must not compose");
        assert!(
            errors.iter().any(|error| error.contains("path_ref")),
            "the refusal must say what to author instead: {errors:?}"
        );
        // And the other half: a placement may not say it twice.
        let both = patrol_project(Some(&patrol_path_iid()), Some("Guard:96"))
            .to_room_set_with_entry("registry_lab", &LdtkVocabulary::engine())
            .expect_err("`path_ref` beside a brain is two answers to one question");
        assert!(
            both.iter().any(|error| error.contains("Guard:96")),
            "the refusal must name the contradicting brain: {both:?}"
        );
    }

    fn zone(x: i32, fields: &[(&str, Value)]) -> crate::project::LdtkEntityInstance {
        entity_at("LoadingZone", [x, 400], [32, 64], fields)
    }

    fn text(value: &str) -> Value {
        Value::String(value.to_string())
    }

    /// AUTHORED-INTERACTABLE-STATE (Q63, Q105): an LDtk author writes a chest
    /// that starts opened and an NPC or switch that a body must face. Each
    /// field reaches its spec; the control is the same entity without it.
    #[test]
    fn an_author_writes_an_opened_chest_and_a_facing_gate() {
        use ambition_entity_catalog::placements::PlacementSchema;
        let convert = |identifier: &str, fields: &[(&str, Value)]| {
            let entity = entity_at(identifier, [96, 400], [16, 32], fields);
            let no_paths = BTreeMap::new();
            let ctx = LdtkEntityCtx {
                entity: &entity,
                name: identifier.to_string(),
                min: ae::Vec2::new(96.0, 400.0),
                size: ae::Vec2::new(16.0, 32.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            let converter = match identifier {
                "ChestSpawn" => super::entity_converters::convert_chest_spawn,
                "NpcSpawn" => super::entity_converters::convert_npc_spawn,
                _ => super::entity_converters::convert_switch,
            };
            match converter(&ctx).expect("the entity converts").placements.remove(0).schema {
                PlacementSchema::Chest(chest) => chest.opened,
                PlacementSchema::Interactable(interactable) => interactable.requires_facing,
                other => panic!("{identifier} converted to {other:?}"),
            }
        };
        let set = |name: &'static str| vec![(name, Value::Bool(true))];
        assert_eq!(
            (
                convert("ChestSpawn", &set("opened")),
                convert("NpcSpawn", &set("requires_facing")),
                convert("Switch", &set("requires_facing")),
            ),
            (true, true, true),
            "(chest opened, NPC gated, switch gated): the authored field reached the spec"
        );
        assert_eq!(
            (convert("ChestSpawn", &[]), convert("NpcSpawn", &[]), convert("Switch", &[])),
            (false, false, false),
            "control: without the field, the chest is closed and nothing is gated"
        );
    }

    /// An area is one room, and its levels fold into one metadata. The LDtk
    /// owner refuses two levels of one area that set one field to two values,
    /// which the fold would keep one of with no message.
    #[test]
    fn two_levels_of_one_area_cannot_give_it_two_entry_cutscenes() {
        let errors_of = |first: &str, second: &str| {
            let mut project = synthetic_level(vec![]);
            let mut east = project.levels[0].clone();
            east.iid = "east-iid".into();
            east.identifier = "registry_lab_east".into();
            east.world_x = 640;
            east.layer_instances[0].entity_instances.clear();
            project.levels[0].field_instances.push(level_field("entry_cutscene", text(first)));
            east.field_instances.push(level_field("entry_cutscene", text(second)));
            east.field_instances.push(level_field("camera_policy", text("follow")));
            let mut area = project.levels[0].level_metadata();
            area.merge(east.level_metadata());
            assert_eq!(area.camera_policy.as_deref(), Some("follow"));
            project.levels.push(east);
            project.validate(&LdtkVocabulary::engine()).errors
        };

        let two = errors_of("intro", "second");
        assert_eq!(
            two.iter().filter(|error| error.contains("sets `entry_cutscene`")).collect::<Vec<_>>(),
            vec![
                "active area 'registry_lab' sets `entry_cutscene` to \"intro\" in an earlier level \
                 and to \"second\" in level 'registry_lab_east'; the room keeps the first and \
                 drops the second, so set it on one level only"
            ],
            "all errors: {two:?}"
        );

        // Control: the same value twice is one value; the area is accepted.
        let same = errors_of("intro", "intro");
        assert!(same.is_empty(), "one value on two levels was refused: {same:?}");
    }

    /// A zone is found by its id in its room. The LDtk owner refuses a blank
    /// id, which names nothing, and a second zone of the area with the same
    /// id, which is never found.
    #[test]
    fn a_blank_zone_id_and_a_second_zone_with_one_id_are_refused() {
        let errors_of = |zones: Vec<crate::project::LdtkEntityInstance>| {
            synthetic_level(zones)
                .validate(&LdtkVocabulary::engine())
                .errors
        };

        let blank = errors_of(vec![zone(96, &[("id", text("  "))])]);
        assert!(
            blank.iter().any(|error| error.contains("with a blank id")),
            "a zone with a blank id was accepted: {blank:?}"
        );

        let twice = errors_of(vec![
            zone(96, &[("id", text("east"))]),
            zone(200, &[("id", text("east"))]),
        ]);
        assert!(
            twice
                .iter()
                .any(|error| error.contains("duplicate LoadingZone id 'east'")),
            "two zones of one area with one id were accepted: {twice:?}"
        );

        // Control: two zones with two ids give neither error.
        let two = errors_of(vec![
            zone(96, &[("id", text("east"))]),
            zone(200, &[("id", text("west"))]),
        ]);
        assert!(
            !two.iter().any(|error| error.contains("blank id") || error.contains("duplicate")),
            "two zones with two ids were refused: {two:?}"
        );
    }

    /// The ids that an `NpcSpawn` carries are read by the one text rule
    /// (`field_text`). The content validator judges the trimmed ids. A
    /// converter that kept a space would give the runtime a character, a brain
    /// preset or a dialogue that the validator never looked up: an unknown
    /// character is a body with no identity, and an unknown preset is a panic
    /// when the room loads.
    #[test]
    fn an_npc_spawn_carries_its_trimmed_ids() {
        use ambition_platformer2d_world::rooms::InteractionKindSpec;
        use ambition_entity_catalog::placements::PlacementSchema;
        let npc = |fields: &[(&str, Value)]| {
            let entity = entity_at("NpcSpawn", [96, 400], [16, 32], fields);
            let no_paths = BTreeMap::new();
            let ctx = LdtkEntityCtx {
                entity: &entity,
                name: "NpcSpawn".to_string(),
                min: ae::Vec2::new(96.0, 400.0),
                size: ae::Vec2::new(16.0, 32.0),
                offset: ae::Vec2::ZERO,
                kinematic_path_ids: &no_paths,
            };
            let record = super::entity_converters::convert_npc_spawn(&ctx)
                .expect("an NpcSpawn converts")
                .placements
                .remove(0);
            let PlacementSchema::Interactable(interactable) = record.schema else {
                panic!("an NpcSpawn is an interactable placement");
            };
            let InteractionKindSpec::Npc {
                character_id,
                dialogue_id,
                brain_override,
                ..
            } = interactable.kind
            else {
                panic!("an NpcSpawn is an NPC interaction");
            };
            (character_id, dialogue_id, brain_override)
        };

        assert_eq!(
            npc(&[
                ("character_id", text("npc_ai_slop ")),
                ("dialogue_id", text(" slop_intro")),
                ("brain_override", text(" guard ")),
            ]),
            (
                Some("npc_ai_slop".to_string()),
                Some("slop_intro".to_string()),
                Some("guard".to_string()),
            ),
            "each id is its trimmed value"
        );
        assert_eq!(
            npc(&[
                ("character_id", text("  ")),
                ("dialogue_id", text("")),
                ("brain_override", text("   ")),
            ]),
            (None, None, None),
            "a blank id is no id"
        );
    }

    /// A link is built by the rule that `validate` judges a target by: a blank
    /// target is no target, and a target is its trimmed value. A converter
    /// that kept the space would build a link to a room that does not exist,
    /// for a target that the validator accepted.
    #[test]
    fn a_link_names_the_trimmed_target_and_a_blank_target_gives_no_link() {
        let project = synthetic_level(vec![
            zone(
                96,
                &[
                    ("id", text("east")),
                    ("target_room", text("scroll_lab ")),
                    ("target_zone", text(" west_exit")),
                ],
            ),
            zone(
                200,
                &[
                    ("id", text("pad")),
                    ("target_room", text("  ")),
                    ("target_zone", text("")),
                ],
            ),
        ]);
        let links = project.collect_room_links();
        assert_eq!(links.len(), 1, "a blank target is no target: {links:?}");
        assert_eq!(
            (links[0].from_zone.as_str(), links[0].to_room.as_str(), links[0].to_zone.as_str()),
            ("east", "scroll_lab", "west_exit"),
            "the link names the trimmed target"
        );
    }
}

/// The painted-terrain chain whose floor passes under `(x, y)` nearest below
/// it: a left→right segment (a floor, in the chains' winding) spanning `x`.
fn painted_floor_under(world: &ae::World, x: f32, y: f32) -> Option<String> {
    world
        .chains
        .iter()
        .filter(|chain| {
            chain.name.starts_with(super::terrain::TERRAIN_CHAIN_PREFIX)
                || chain.name.starts_with(super::terrain::TRACK_CHAIN_PREFIX)
        })
        .flat_map(|chain| {
            chain.points.windows(2).filter_map(move |pair| {
                let (a, b) = (pair[0], pair[1]);
                (a.x < x && x < b.x).then(|| {
                    let floor_y = a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
                    (floor_y, &chain.name)
                })
            })
        })
        .filter(|(floor_y, _)| *floor_y >= y)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, name)| name.clone())
}

mod level_fields;
