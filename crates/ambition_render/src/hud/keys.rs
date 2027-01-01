//! A pickup is a key when its flag opens a wall in the same biome.
use super::*;
use ambition_entity_catalog::{PickupKind, placements::PlacementSchema};
use ambition_platformer2d_world::rooms::{LiveRoomSpecs, RoomSet};
use ambition_sim_view::presented_pose::PresentedPose;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Component)]
pub struct KeysLabel;

#[derive(Default)]
pub struct KeyNames(BTreeMap<String, BTreeMap<String, String>>);

impl KeyNames {
    fn from_rooms(rooms: &RoomSet) -> Self {
        let mut gates = BTreeSet::new();
        for room in rooms.rooms().iter() {
            let Some(biome) = room.metadata.biome.as_deref() else { continue };
            for wall in &room.lock_walls {
                if let Some(flag) = wall.gated_by.as_deref() {
                    gates.insert((biome, flag));
                }
            }
        }
        let mut names = Self::default();
        if gates.is_empty() { return names; }
        for room in rooms.rooms().iter() {
            let Some(biome) = room.metadata.biome.as_deref() else { continue };
            for item in &room.placements {
                let PlacementSchema::Pickup(pickup) = &item.schema else { continue };
                let PickupKind::StoryFlag { flag } = &pickup.kind else { continue };
                if !item.name.is_empty() && gates.contains(&(biome, flag.as_str())) {
                    names.0.entry(biome.to_owned()).or_default().insert(flag.clone(), item.name.clone());
                }
            }
        }
        names
    }
}

/// Each seat sees its own door and the keys of the current area.
pub fn update_keys(
    rooms: LiveRoomSpecs,
    save: Option<Res<ambition_persistence::save::AmbitionGameSave>>,
    mut names: Local<Option<KeyNames>>,
    views: Query<(&ViewHudFacts, Option<&SharedViewHudFacts>)>,
    poses: Query<&PresentedPose>,
    mut labels: Query<(&HudOfView, Option<&HudOfSeat>, &mut Text, &mut Node), With<KeysLabel>>,
) {
    if rooms.set_is_changed() { *names = None; }
    let names = names.get_or_insert_with(|| KeyNames::from_rooms(rooms.rooms()));
    let held = |flag: &str| save.as_ref().is_some_and(|s| s.data().flag(flag));
    let readout = |of: &HudOfView, seat: Option<&HudOfSeat>| {
        let (own, shared) = views.get(of.0).ok()?;
        let facts = match seat {
            None => &own.0,
            Some(seat) => &shared?.0.iter().find(|(slot, _)| *slot == seat.0)?.1,
        };
        let body = facts.body?;
        let room = rooms.spec_of(body)?;
        let keys = names.0.get(room.metadata.biome.as_deref()?)?;
        let mut words = String::new();
        if let Ok(pose) = poses.get(body) {
            for wall in &room.lock_walls {
                let Some(flag) = &wall.gated_by else { continue };
                let Some(name) = keys.get(flag) else { continue };
                let gap = (pose.presented() - wall.min - wall.size * 0.5).abs() - (pose.size() + wall.size) * 0.5;
                if gap.max_element() <= 12.0 && !held(flag) {
                    words = format!("Need {name}");
                    break;
                }
            }
        }
        for (flag, name) in keys {
            if held(flag) {
                if !words.is_empty() { words.push('\n'); }
                words.push_str(name);
            }
        }
        Some(words)
    };
    for (of, seat, mut text, mut node) in &mut labels {
        let words = readout(of, seat).unwrap_or_default();
        let display = if words.is_empty() { Display::None } else { Display::Flex };
        if node.display != display { node.display = display; }
        set_text_if_changed(&mut text, words);
    }
}
