//! LDtk authoring adapter for the platformer world IR.
//!
//! Gameplay and world concepts stay typed in Rust. LDtk is one backend that
//! validates authored entities and lowers them into
//! `ambition_platformer2d_world`. Format-independent world manifests stay in
//! the world crate.
//!
//! The game draws rooms from that world IR, never from the LDtk file.

use std::collections::{BTreeMap, BTreeSet};

use ambition_platformer2d_core as ae;

pub mod contract;
mod index;
pub use index::{LdtkAreaBounds, LdtkRuntimeIndex};
mod conversion;
mod fields;
mod intgrid;
mod loading;
mod objects;
mod paint;
mod project;
pub mod scenery_file;
mod surfaces;
mod terrain;

// The LDtk entity-converter registry (ADR 0009): content registers game
// converters at plugin-build time; the engine's standard vocabulary uses the
// same registry.
pub use conversion::{
    kinematic_path_lookup_id, LdtkEntityConverter, LdtkEntityCtx, LdtkVocabulary, PropGrounding, RoomEmission,
};
// World manifests are format-independent and are not re-exported here;
// callers name `ambition_platformer2d_world` directly.
pub use ambition_platformer2d_world::ron_room::{
    load_ron_rooms, room_doc_from_ron, room_doc_to_ron, RonRoomDoc,
};
pub use objects::{emission_of, PlacedObjects, OBJECT_ENTITY};
pub use paint::{LdtkDefs, LdtkLayerDef, LdtkTile, LdtkTilesetDef, ResolvedPaint};
pub use project::{
    ActiveLdtkProject, LdtkEntityInstance, LdtkFieldInstance, LdtkLayerInstance, LdtkLevel,
    LdtkProject,
};
pub use surfaces::{
    compile_surface, LdtkSurfaceSpec, SurfaceBreakability, SurfaceCollision, SurfaceCompiled,
    SurfaceContact, SurfaceRespawn,
};

// Field accessors used by entity converters.
pub use fields::{boss_placement_id, field_bool, field_f32, field_i32, field_string, field_text};

use fields::{
    edge_exit_step_up_px, entity_rect, entity_touches_level_edge, loading_zone_id,
    pivot_is_top_left, rects_strict_intersect,
};
use intgrid::{AMBITION_LAYER, GRID};
use surfaces::{is_surface_like_identifier, parse_surface_spec};

#[derive(Clone, Debug, Default)]
pub struct LdtkValidationReport {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

impl LdtkValidationReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn print_to_stderr(&self) {
        for warning in &self.warnings {
            eprintln!("LDtk validation warning: {warning}");
        }
        for error in &self.errors {
            eprintln!("LDtk validation error: {error}");
        }
    }
}

impl LdtkProject {
    pub fn validate(&self, vocabulary: &conversion::LdtkVocabulary) -> LdtkValidationReport {
        let mut report = LdtkValidationReport::default();
        if self.json_version.trim().is_empty() {
            report
                .errors
                .push("project jsonVersion is empty".to_string());
        }
        report.errors.extend(self.objects.problems.iter().cloned());
        if self.objects.problems.is_empty() {
            for level in &self.levels {
                for object in level.all_entity_instances().filter(|entity| entity.identifier == objects::OBJECT_ENTITY) {
                    report.errors.push(format!(
                        "level '{}' has the Object {}, and the map was read with no templates (`LdtkProject::with_objects`)",
                        level.identifier, object.iid
                    ));
                }
            }
        }
        if self.levels.is_empty() {
            report.errors.push("project has no levels".to_string());
            return report;
        }

        let mut level_ids = BTreeSet::new();
        let mut player_starts_by_area: BTreeMap<String, usize> = BTreeMap::new();
        let mut level_count_by_area: BTreeMap<String, usize> = BTreeMap::new();
        // Zones that name no target: the landing-pad end of a one-way trip.
        // `(area, zone id, iid)`. See the `LoadingZone` arm.
        let mut landing_pads: Vec<(String, String, String)> = Vec::new();
        // The zone ids of each area. A zone is found by its id in its room, so
        // two zones of one area with one id make the second one unreachable.
        let mut zone_ids_by_area: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

        for level in &self.levels {
            if !level_ids.insert(level.identifier.clone()) {
                report.errors.push(format!(
                    "duplicate LDtk level identifier '{}'",
                    level.identifier
                ));
            }
            if level.px_wid <= 0 || level.px_hei <= 0 {
                report.errors.push(format!(
                    "level '{}' has non-positive dimensions {}x{}",
                    level.identifier, level.px_wid, level.px_hei
                ));
            }
            if level.world_x % GRID != 0 || level.world_y % GRID != 0 {
                report.warnings.push(format!(
                    "level '{}' world origin ({}, {}) is not aligned to {}px grid",
                    level.identifier, level.world_x, level.world_y, GRID
                ));
            }
            if let Some(withheld) = level.level_metadata().withheld_verbs {
                if let Err(error) = ambition_platformer2d_core::AbilitySet::all_but_listed(&withheld) {
                    report.errors.push(format!(
                        "level '{}' field `withheld_verbs` is {withheld:?}: {error}",
                        level.identifier
                    ));
                }
            }
            let active_area = level.active_area();
            if level
                .raw_active_area()
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                report.errors.push(format!(
                    "level '{}' has a blank activeArea level field; LDtk editor round-trips must preserve this field",
                    level.identifier
                ));
            }
            *level_count_by_area.entry(active_area.clone()).or_default() += 1;

            let Some(layer) = level.ambition_layer() else {
                report.errors.push(format!(
                    "level '{}' is missing '{AMBITION_LAYER}' entity layer",
                    level.identifier
                ));
                continue;
            };

            let solids = layer
                .entity_instances
                .iter()
                .filter(|entity| entity.identifier == "Solid")
                .collect::<Vec<_>>();

            for entity in &layer.entity_instances {
                if vocabulary.converter_for(&entity.identifier).is_none() {
                    report.errors.push(format!(
                        "level '{}' has unsupported Ambition entity '{}' ({})",
                        level.identifier, entity.identifier, entity.iid
                    ));
                }
                if entity.width <= 0 || entity.height <= 0 {
                    report.errors.push(format!(
                        "level '{}' entity '{}' ({}) has non-positive dimensions {}x{}",
                        level.identifier,
                        entity.identifier,
                        entity.iid,
                        entity.width,
                        entity.height
                    ));
                }
                // A presentation-only entity (a scenery card) is not a place in
                // the room: a mountain range behind it is wider than the room.
                let presentation = conversion::PRESENTATION_ENTITIES.contains(&entity.identifier.as_str());
                if !presentation && (entity.px[0] < 0
                    || entity.px[1] < 0
                    || entity.px[0] + entity.width > level.px_wid
                    || entity.px[1] + entity.height > level.px_hei)
                {
                    report.errors.push(format!(
                        "level '{}' entity '{}' ({}) is outside level bounds",
                        level.identifier, entity.identifier, entity.iid
                    ));
                }
                if !pivot_is_top_left(entity) {
                    report.errors.push(format!(
                        "level '{}' entity '{}' ({}) must use top-left pivot [0, 0] for Ambition conversion",
                        level.identifier, entity.identifier, entity.iid
                    ));
                }
                match entity.identifier.as_str() {
                    "PlayerStart" => {
                        *player_starts_by_area
                            .entry(active_area.clone())
                            .or_default() += 1;
                    }
                    "LoadingZone" => {
                        if field_string(entity, "id").is_none() {
                            report.errors.push(format!(
                                "LoadingZone {} is missing string field 'id'",
                                entity.iid
                            ));
                        }
                        // The id is the name that a link arrives by. A blank id
                        // names nothing, and a second zone with the same id in
                        // the area is never found.
                        let zone_id = loading_zone_id(entity);
                        if zone_id.trim().is_empty() {
                            report.errors.push(format!(
                                "level '{}' has LoadingZone '{}' with a blank id",
                                level.identifier, entity.iid
                            ));
                        } else if !zone_ids_by_area
                            .entry(active_area.clone())
                            .or_default()
                            .insert(zone_id.clone())
                        {
                            report.errors.push(format!(
                                "active area '{active_area}' has duplicate LoadingZone id '{zone_id}'"
                            ));
                        }
                        // A zone with no target is legal: it adds no `RoomLink`, and
                        // `transition_from_zone` fires only on a zone with an outgoing edge. It is the
                        // arrival end of a one-way trip.
                        //
                        // A landing pad must not name a target. The body arrives inside the zone
                        // (`door_arrival` = zone centre, 26px off its floor), so when the transition
                        // cooldown ends the zone fires and sends it back.
                        // `field_text` is also the rule that `collect_room_links`
                        // builds a link by, so a target that is judged here is the
                        // target that the room graph gets.
                        let has_target_room = field_text(entity, "target_room").is_some();
                        let has_target_zone = field_text(entity, "target_zone").is_some();
                        // A pad with its level's own name is the arrival of that
                        // part of a long room: scenes come to it by name.
                        if !has_target_room && !has_target_zone {
                            if zone_id != level.identifier {
                                landing_pads.push((active_area.clone(), zone_id, entity.iid.clone()));
                            }
                        } else if !(has_target_room && has_target_zone) {
                            report.errors.push(format!(
                                "LoadingZone {} names half a target; an exit needs both \
                                 target_room and target_zone, a landing pad needs neither",
                                entity.iid
                            ));
                        }
                        // Parse with `LoadingZoneActivation::from_authored`, the same parser the
                        // converter uses. An unknown value is reported below, not treated as a Door.
                        let authored = field_string(entity, "activation")
                            .unwrap_or_else(|| "Door".to_string());
                        let activation =
                            ambition_platformer2d_world::rooms::LoadingZoneActivation::from_authored(
                                &authored,
                            );
                        if activation.is_none() {
                            report.errors.push(format!(
                                "LoadingZone {} in level '{}' has activation '{authored}', which is not one of {:?}",
                                entity.iid,
                                level.identifier,
                                ambition_platformer2d_world::rooms::LoadingZoneActivation::AUTHORED_SPELLINGS
                            ));
                        }
                        if activation
                            == Some(
                                ambition_platformer2d_world::rooms::LoadingZoneActivation::EdgeExit,
                            )
                        {
                            if !entity_touches_level_edge(entity, level) {
                                report.errors.push(format!(
                                    "EdgeExit LoadingZone {} in level '{}' must touch a level edge",
                                    entity.iid, level.identifier
                                ));
                            }
                            for solid in &solids {
                                if rects_strict_intersect(entity_rect(entity), entity_rect(solid)) {
                                    report.errors.push(format!(
                                        "EdgeExit LoadingZone {} in level '{}' overlaps solid {} ({}); split the wall or move the zone so the exit is physically reachable",
                                        entity.iid, level.identifier, solid.identifier, solid.iid
                                    ));
                                }
                            }
                            // Also check the Collision IntGrid, which is what a body collides with. The
                            // rule above scans only `Solid` entities, but these levels paint floors and
                            // walls into the IntGrid.
                            //
                            // Do not warn on any solid cell inside the zone: the zone's bottom row is
                            // often the floor itself, and that is correct authoring. The question is
                            // whether the ground inside is higher than the ground you walk in from (see
                            // `edge_exit_step_up_px`). It is 0 for every authored EdgeExit, so this can
                            // become an error.
                            let step = edge_exit_step_up_px(level, entity_rect(entity));
                            if step > 0 {
                                report.warnings.push(format!(
                                    "EdgeExit LoadingZone {} in level '{}' sits {step}px above the ground it is entered from; a walking body stalls against the sill and the exit can only be entered by jumping",
                                    entity.iid, level.identifier
                                ));
                            }
                        }
                    }
                    "DebugLabel" if field_string(entity, "text").is_none() => {
                        report
                            .errors
                            .push(format!("DebugLabel {} requires text field", entity.iid));
                    }
                    _ => {}
                }
                // Validate Surface-shaped entities by parsing into `LdtkSurfaceSpec` and
                // running the compile path that makes runtime data. This is the single source
                // of truth for field combinations of `Surface` and its legacy aliases.
                if is_surface_like_identifier(&entity.identifier)
                    && entity.width > 0
                    && entity.height > 0
                {
                    let placeholder_min = ae::Vec2::ZERO;
                    let placeholder_size = ae::Vec2::new(entity.width as f32, entity.height as f32);
                    let name =
                        field_string(entity, "name").unwrap_or_else(|| entity.identifier.clone());
                    match parse_surface_spec(entity, placeholder_min, placeholder_size, name)
                        .and_then(|spec| compile_surface(&spec))
                    {
                        Ok(_) => {}
                        Err(error) => report
                            .errors
                            .push(format!("{} {}: {error}", entity.identifier, entity.iid)),
                    }
                }
                // Do not warn on empty `realEditorValues`. LDtk 1.5.3 writes that shape for
                // fields that inherit from the entity-def `defaultOverride`, and a file the
                // LDtk editor writes must run unchanged.
            }
        }

        // A landing pad that nothing arrives through is dead geometry, and it looks
        // the same as an exit whose target fields were never filled in.
        //
        // A WARNING, not an error: this project is ONE composition, and the
        // door that arrives through a pad can be in another one. The wake room
        // of the intro world is arrived at from the hub of the sandbox world
        // (a one-way door), and the intro world must compose alone too
        // (`world_manifest_parameterization`). In that composition the pad is
        // dead and harms nothing. The tool that sees every world file refuses a
        // pad that no world arrives through (`ambition_ldtk_tools.validate`).
        if !landing_pads.is_empty() {
            let arrivals: BTreeSet<(String, String)> = self
                .collect_room_links()
                .into_iter()
                .map(|link| (link.to_room, link.to_zone))
                .collect();
            for (area, zone_id, iid) in landing_pads {
                if !zone_id.starts_with(ambition_platformer2d_world::rooms::WAY_OUT_ZONE_PREFIX)
                    && !arrivals.contains(&(area.clone(), zone_id.clone()))
                {
                    report.warnings.push(format!(
                        "LoadingZone {iid} ('{zone_id}' in area '{area}') names no target and \
                         nothing in this composition arrives through it; if it is an exit, give \
                         it a target_room/target_zone"
                    ));
                }
            }
        }

        for (area, count) in player_starts_by_area {
            if count != 1 {
                report.errors.push(format!(
                    "active area '{area}' has {count} PlayerStart entities; expected exactly 1"
                ));
            }
        }
        for area in level_count_by_area.keys() {
            if !self.area_has_player_start(area) {
                report
                    .errors
                    .push(format!("active area '{area}' has no PlayerStart"));
            }
        }

        // An area is one room, so its levels give it one value for each field.
        // The merge in the composer keeps the first and drops the others, so
        // two values here would give a room that plays one of them, with no
        // message. Fold in the composer's order (file order) and refuse each
        // disagreement.
        let mut area_metadata: BTreeMap<String, ambition_platformer2d_world::rooms::RoomMetadata> =
            BTreeMap::new();
        for level in &self.levels {
            let next = level.level_metadata();
            let Some(merged) = area_metadata.get_mut(&level.active_area()) else {
                area_metadata.insert(level.active_area(), next);
                continue;
            };
            for (field, kept, dropped) in merged.conflicts(&next) {
                report.errors.push(format!(
                    "active area '{}' sets `{field}` to {kept} in an earlier level and to \
                     {dropped} in level '{}'; the room keeps the first and drops the second, \
                     so set it on one level only",
                    level.active_area(),
                    level.identifier
                ));
            }
            merged.merge(next);
        }

        report
    }

    /// Check level `music_track` and `fight_music_track` fields against the audio track ids from
    /// `Platformer2dGameplayDefaults`. Returns one warning per (level, unknown_id)
    /// pair, so all typos show in one startup pass.
    ///
    /// Not part of `validate()`: the LDtk validator must stay self-contained, and
    /// the audio catalog is known only after `Platformer2dGameplayDefaults` loads.
    /// Callers (the visible binary's `init_sandbox_resources`, headless tests)
    /// connect both.
    pub fn music_track_warnings<'a, I>(&self, valid_track_ids: I) -> Vec<String>
    where
        I: IntoIterator<Item = &'a str>,
    {
        let valid: BTreeSet<&str> = valid_track_ids.into_iter().collect();
        let mut warnings = Vec::new();
        for level in &self.levels {
            for field in ["music_track", "fight_music_track"] {
                let Some(track) = level.field_string(field) else {
                    continue;
                };
                let trimmed = track.trim();
                if trimmed.is_empty() {
                    continue;
                }
                if !valid.contains(trimmed) {
                    warnings.push(format!(
                        "level '{}' references unknown {field} '{}' — add it to the audio music_tracks catalog or fix the typo",
                        level.identifier, trimmed
                    ));
                }
            }
        }
        warnings
    }
}

// Domain-owned rollback declaration; the host supplies the backend registrar.
