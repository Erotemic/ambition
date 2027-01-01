//! Map-state hydration systems that feed `MapMenuState`: `track_room_visits`
//! records the active room (and persists a `room_visited_<id>` save flag),
//! `sync_map_from_save` replays those flags into the visited set on load, and
//! `populate_map_rooms` fills room geometry from the LDtk project levels.

use bevy::prelude::*;

use super::MapMenuState;
// Only `populate_map_rooms` builds one, and it is behind `ldtk`.
#[cfg(feature = "ldtk")]
use super::MapRoomNode;

/// The one spelling of "the player has been in this room", as a save flag.
///
/// The writer (`track_room_visits`) and reader (`sync_map_from_save`) share
/// this prefix, so renaming it cannot make them disagree.
pub const ROOM_VISITED_FLAG_PREFIX: &str = "room_visited_";

/// The save flag id that records a visit to `room_id`.
pub fn room_visited_flag(room_id: &str) -> String {
    format!("{ROOM_VISITED_FLAG_PREFIX}{room_id}")
}

/// The room a visit flag names, or `None` for any other flag.
pub fn room_from_visited_flag(flag_id: &str) -> Option<&str> {
    flag_id.strip_prefix(ROOM_VISITED_FLAG_PREFIX)
}

/// Record each live authored room on the save, once per room per save.
///
/// Every live room (OW1 Cut C): a room is live while a player is in it, so
/// each player's own room is a visit. The sole live room was read, so while
/// two rooms were live no visit was recorded.
///
/// The edge comes from the save ("is this room flagged"), not a `Local`, so
/// it has the save's lifetime and re-derives after a new game, a rewind, or a
/// second session.
///
/// Writes only on the edge and otherwise reads through `Deref`: a `ResMut`
/// deref-mut marks the save changed for every reader, including autosave.
pub fn track_room_visits(
    rooms: ambition_platformer2d_world::rooms::LiveRoomSpecs,
    mut save: ResMut<ambition_persistence::save::AmbitionGameSave>,
) {
    // Authored rooms only. A room a source resolves from its address has no
    // map node, and one flag per address visited would grow the save with
    // every visit that changed nothing.
    let mut active: Vec<&str> = rooms.live_definitions()
        .filter(|definition| definition.catalog_index().is_some())
        .map(|definition| definition.id()).collect();
    active.sort_unstable();
    active.dedup();
    if save.data().room_visits.active().iter().map(String::as_str).eq(active.iter().copied()) {
        return;
    }
    for id in &active {
        let flag = room_visited_flag(id);
        if !save.data().flag(&flag) { save.data_mut().set_flag(flag, true); }
    }
    save.data_mut().room_visits.enter(active.into_iter().map(str::to_owned).collect());
}

/// Read visits and survey marks from the active save. A new save must
/// clear both sets. Update the map only when one of the sets changes.
pub fn sync_map_from_save(
    save: Res<ambition_persistence::save::AmbitionGameSave>,
    mut map: ResMut<MapMenuState>,
) {
    if !save.is_changed() {
        return;
    }
    let visited: std::collections::BTreeSet<String> = save
        .data()
        .flags()
        .iter()
        .filter_map(|flag| room_from_visited_flag(&flag.id).map(str::to_string))
        .collect();
    let survey = save
        .data()
        .flags()
        .iter()
        .filter_map(|flag| flag.id.strip_prefix("map_survey.").map(str::to_owned))
        .collect();
    let reported: std::collections::BTreeSet<String> = save
        .data()
        .flags()
        .iter()
        .filter(|flag| flag.on)
        .filter_map(|flag| flag.id.strip_prefix(REPORT_PREFIX).map(str::to_owned))
        .collect();
    if map.survey != survey || map.reported != reported {
        map.survey = survey;
        map.reported = reported;
        apply_survey(&mut map);
    }
    if map.recent != save.data().room_visits.recent() {
        map.recent = save.data().room_visits.recent().to_vec();
    }
    if map.visited != visited {
        map.visited = visited;
    }
}

/// The prefix of a reported place's flag: `map_report.<room>.<landmark>`
/// (story mechanics SM16). A report marks the place; it charts no room.
pub const REPORT_PREFIX: &str = "map_report.";

/// A survey names rooms and optional destinations in those rooms; a report
/// names a destination only.
/// Resolve positions from the level each time the survey or geometry changes.
fn apply_survey(map: &mut MapMenuState) {
    use super::view::{MapPin, MapPinKind};
    for room in &mut map.rooms {
        room.charted = map.survey.contains(&room.id);
        room.pins.retain(|pin| !matches!(pin.kind, MapPinKind::Survey | MapPinKind::Reported));
        for mark in &map.reported {
            let Some((id, key)) = mark.split_once('.') else { continue };
            if id == room.id {
                if let Some(&at) = room.landmarks.get(key) {
                    room.pins.push(MapPin { at, kind: MapPinKind::Reported });
                }
            }
        }
        for mark in &map.survey {
            let Some((id, key)) = mark.split_once('.') else { continue };
            if id != room.id {
                continue;
            }
            if let Some(&at) = room.landmarks.get(key) {
                room.charted = true;
                room.pins.push(MapPin { at, kind: MapPinKind::Survey });
            }
        }
    }
}

#[cfg(feature = "ldtk")]
pub fn world_hierarchy(worlds: &ambition_platformer2d_world::world_manifest::WorldManifest) -> super::browser::MapHierarchy {
    let mut hierarchy = Default::default();
    add_worlds(&mut hierarchy, worlds);
    hierarchy
}

#[cfg(feature = "ldtk")]
fn add_worlds(
    hierarchy: &mut super::browser::MapHierarchy,
    worlds: &ambition_platformer2d_world::world_manifest::WorldManifest,
) {
    use ambition_platformer2d_world::world_manifest::WorldMapPlace;
    // Show the group of the boot world last.
    for world in worlds.worlds.iter().skip(1).chain(worlds.worlds.first()) {
        let id = world.id.as_str();
        if let Some(title) = &world.map_title {
            hierarchy.world_titles.entry(id.into()).or_insert_with(|| title.clone());
        }
        if let Some(place) = &world.map_place {
            let place = hierarchy.world_places.entry(id.into()).or_insert_with(|| place.clone());
            if let WorldMapPlace::Under(card) = place {
                if !hierarchy.cards.contains(card) { hierarchy.cards.push(card.clone()); }
            }
        }
        if let Some(art) = &world.map_art {
            hierarchy.world_art.entry(id.into()).or_insert_with(|| art.clone());
        }
        if world.map_when_found { hierarchy.found_worlds.insert(id.into()); }
    }
}

/// Fill room geometry from the LDtk project levels, and each room's title,
/// edge exits and doors (the joins the Map page draws regions by:
/// `view::region`). Behind `ldtk`: the map draws without a backend; only the
/// room rectangles need one.
#[cfg(feature = "ldtk")]
pub fn populate_map_rooms(
    project: Res<ambition_platformer2d_ldtk::ActiveLdtkProject>,
    worlds: Option<Res<ambition_platformer2d_world::world_manifest::WorldManifest>>,
    mut map: ResMut<MapMenuState>,
    mut hierarchy: ResMut<super::browser::MapHierarchy>,
) {
    if let Some(worlds) = worlds {
        add_worlds(&mut hierarchy, &worlds);
    }
    map.rooms = project.0.levels.iter().map(map_room_node).collect();
    apply_survey(&mut map);
}

/// One level as the map knows it.
#[cfg(feature = "ldtk")]
pub fn map_room_node(level: &ambition_platformer2d_ldtk::LdtkLevel) -> MapRoomNode {
    fn text<'a>(fields: &'a [ambition_platformer2d_ldtk::LdtkFieldInstance], name: &str) -> Option<&'a str> {
        fields.iter().find(|f| f.identifier == name).and_then(|f| f.value.as_str()).filter(|s| !s.is_empty())
    }
    // The room's title label, or (the castle's generator) its room label.
    let title_label = format!("{}_title", level.identifier);
    let room_label = format!("{}_label", level.identifier);
    let mut title = None;
    let mut label = None;
    let mut edge_exits = Vec::new();
    let mut doors = Vec::new();
    let mut pins = Vec::new();
    let mut landmarks = std::collections::BTreeMap::new();
    let middle = |entity: &ambition_platformer2d_ldtk::LdtkEntityInstance| {
        Vec2::new(
            entity.px[0] as f32 + entity.width as f32 * 0.5,
            entity.px[1] as f32 + entity.height as f32 * 0.5,
        )
    };
    let pin = |entity, kind| super::view::MapPin { at: middle(entity), kind };
    for entity in level.all_entity_instances() {
        let fields = &entity.field_instances;
        match entity.identifier.as_str() {
            "DebugLabel" if text(fields, "name") == Some(title_label.as_str()) => {
                title = text(fields, "text").map(str::to_string);
            }
            "DebugLabel" if text(fields, "name") == Some(room_label.as_str()) => {
                label = text(fields, "text").map(str::to_string);
            }
            "LoadingZone" => {
                let Some(target) = text(fields, "target_room") else { continue };
                let zone = text(fields, "id").unwrap_or(&entity.iid);
                landmarks.insert(zone.to_owned(), middle(entity));
                let mut exit = super::view::MapDoor {
                    zone: zone.to_string(),
                    target_zone: text(fields, "target_zone").unwrap_or_default().to_string(),
                    target_room: target.to_string(),
                    secret: zone.starts_with(ambition_platformer2d_world::rooms::SECRET_ZONE_PREFIX),
                    at: middle(entity),
                };
                match text(fields, "activation") {
                    Some("EdgeExit") => {
                        if entity.height >= entity.width {
                            exit.at.y += entity.height as f32 * 0.5;
                        }
                        edge_exits.push(exit);
                    }
                    Some("Door") => doors.push(exit),
                    _ => {}
                }
            }
            // Someone with something to say; a sign or a prop that talks has
            // no character.
            "NpcSpawn" if text(fields, "dialogue_id").is_some() => {
                let Some(id) = text(fields, "character_id") else { continue };
                landmarks.insert(id.to_owned(), middle(entity));
                pins.push(pin(entity, super::view::MapPinKind::Resident));
            }
            "ShrineSpawn" => pins.push(pin(entity, super::view::MapPinKind::Shrine)),
            _ => {}
        }
    }
    MapRoomNode {
        id: level.identifier.clone(),
        area: level.active_area(),
        title: title.or(label).unwrap_or_else(|| super::view::title_from_id(&level.identifier)),
        group_path: text(&level.field_instances, "map_path")
            .into_iter()
            .flat_map(|path| path.split('/'))
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        world: level.world_source.clone(),
        world_min: Vec2::new(level.world_x as f32, level.world_y as f32),
        world_size: Vec2::new(level.px_wid as f32, level.px_hei as f32),
        edge_exits,
        doors,
        pins,
        landmarks,
        charted: false,
    }
}
