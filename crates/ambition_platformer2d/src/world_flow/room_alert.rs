//! The alert of each live room, for the songs that follow it
//! (`RoomMusicBinding::alert_states`).
//!
//! Presentation only: it reads the guards and writes no simulation state. The
//! level goes up at once. It comes down one level at a time, after the room has
//! been that calm for [`HOLD_S`], so a guard that loses the player for a moment
//! does not make the music flicker.

use std::collections::BTreeMap;

use bevy::prelude::*;

use crate::actors::body::watch::{alert_in_room, Alert};
use crate::audio::cue_spec::RoomAlert;
use crate::audio::music::{AdaptiveMusicCatalogRegistry, RoomAlerts};
use crate::audio::selection::ActiveAudioSelection;
use crate::platformer::lifecycle::{LiveRoomInstance, RoomInstanceRoot};
use crate::world::rooms::LiveRoomDefinition;

/// Seconds a room must be calmer before its song is.
pub const HOLD_S: f32 = 3.0;

/// `held` after `dt` seconds with the guards at `now`. `calmer_for` is how
/// long they have been under `held`.
fn settle(held: RoomAlert, now: RoomAlert, calmer_for: &mut f32, dt: f32) -> RoomAlert {
    if now >= held {
        *calmer_for = 0.0;
        return now;
    }
    *calmer_for += dt;
    if *calmer_for < HOLD_S {
        return held;
    }
    *calmer_for = 0.0;
    match held {
        RoomAlert::Alarmed => now.max(RoomAlert::Suspicious),
        _ => now,
    }
}

/// The live rooms whose song follows their guards.
pub(super) fn rooms_with_alert_songs(
    rooms: Query<(&LiveRoomInstance, &LiveRoomDefinition), With<RoomInstanceRoot>>,
    selection: Option<Res<ActiveAudioSelection>>,
    catalogs: Option<Res<AdaptiveMusicCatalogRegistry>>,
) -> Vec<LiveRoomInstance> {
    let Some(catalog) = selection
        .as_deref()
        .and_then(ActiveAudioSelection::provider_id)
        .zip(catalogs.as_deref())
        .and_then(|(provider, catalogs)| catalogs.catalog_for(provider))
    else {
        return Vec::new();
    };
    rooms
        .iter()
        .filter(|(_, definition)| {
            catalog.binding_for_room(&definition.spec().id).is_some_and(|binding| binding.alert_states.is_some())
        })
        .map(|(room, _)| *room)
        .collect()
}

/// Read the guards of `rooms`.
pub(super) fn follow_room_alerts(
    In(rooms): In<Vec<LiveRoomInstance>>,
    world: &mut World,
    mut calmer_for: Local<BTreeMap<u32, f32>>,
) {
    let dt = world.get_resource::<Time<Real>>().map_or(0.0, |time| time.delta_secs());
    let held = world.get_resource::<RoomAlerts>().map(|alerts| alerts.0.clone()).unwrap_or_default();
    if rooms.is_empty() && held.is_empty() {
        return;
    }
    let mut next = BTreeMap::new();
    for room in rooms {
        let now = match alert_in_room(world, room) {
            Alert::Calm => RoomAlert::Calm,
            Alert::Suspicious => RoomAlert::Suspicious,
            Alert::Alarmed => RoomAlert::Alarmed,
        };
        let key = room.ordinal();
        let level = settle(held.get(&key).copied().unwrap_or_default(), now, calmer_for.entry(key).or_default(), dt);
        next.insert(key, level);
    }
    calmer_for.retain(|room, _| next.contains_key(room));
    if next != held {
        world.insert_resource(RoomAlerts(next));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alarm_is_at_once_and_calm_comes_back_in_steps() {
        let mut calmer_for = 0.0;
        let mut level = settle(RoomAlert::Calm, RoomAlert::Alarmed, &mut calmer_for, 0.1);
        assert_eq!(level, RoomAlert::Alarmed);
        level = settle(level, RoomAlert::Calm, &mut calmer_for, HOLD_S - 0.5);
        assert_eq!(level, RoomAlert::Alarmed, "a moment out of sight is not calm");
        level = settle(level, RoomAlert::Calm, &mut calmer_for, 1.0);
        assert_eq!(level, RoomAlert::Suspicious);
        level = settle(level, RoomAlert::Calm, &mut calmer_for, HOLD_S);
        assert_eq!(level, RoomAlert::Calm);
    }
}
