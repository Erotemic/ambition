//! The engine's default look of a door lock (`docs/planning/engine/door-locks.md`):
//! drawn from the lock's phase, never deciding it.
//!
//! - **Bars**: iron bars across the opening. They slide up into the lintel as
//!   the lock opens and drop back as it closes, with `world.gate.rise` /
//!   `world.gate.fall`.
//! - **A key lock**: two chains crossed in an X with a padlock at the middle.
//!   As it opens the chains draw back to the corners and the padlock drops
//!   away, with `world.door.padlock_fall` (the press that opened it played
//!   `world.lock.open`).
//!
//! Plain shapes, so an engine default needs no game's art; a game's own look
//! replaces it per lock kind (DL5).

use ambition_platformer2d_core as ae;
use ambition_platformer2d_core::config::world_to_bevy;
use ambition_platformer2d_core::AabbExt;
use ambition_platformer2d_shared_tangle::lifecycle::{
    ActiveSessionScope, LiveRoomInstance, RoomInstanceRoot, RoomVisual, SessionSpawnScope, SpawnSessionScopedExt,
    WorldSprite,
};
use ambition_platformer2d_world::rooms::{DoorLockKind, DoorLockPhase, DoorLockPhases, DoorLockRegistry};
use bevy::prelude::*;

use super::sprite_frame::{PreparedSpriteFrame, WorldSpriteRaster};

/// In front of the door's own picture.
pub(super) const DOOR_LOCK_Z: f32 = super::world::SCENERY_Z_FRONT + 0.03;
/// The gap between two bars, and a bar's width, in world units.
const BAR_PITCH: f32 = 14.0;
const BAR_WIDTH: f32 = 4.0;
const CHAIN_WIDTH: f32 = 3.0;
const PADLOCK_SIZE: f32 = 12.0;
const IRON: Color = Color::srgb(0.22, 0.22, 0.25);
const CHAIN: Color = Color::srgb(0.48, 0.46, 0.42);
const BRASS: Color = Color::srgb(0.78, 0.62, 0.24);

/// One drawn part of one lock in one live room.
#[derive(Component, Clone, Debug)]
pub struct DoorLockVisual {
    room: LiveRoomInstance,
    zone: String,
    part: DoorLockPart,
    /// The phase this lock was drawn in last (the bar sounds play on a change).
    last: DoorLockPhase,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum DoorLockPart {
    Bar(u8),
    /// One half of a chain, from a corner to the middle.
    Chain(u8),
    Padlock,
}

/// How far open a lock looks, from 0 (shut) to 1 (open).
fn openness(phase: DoorLockPhase, kind: &DoorLockKind) -> f32 {
    use ambition_platformer2d_world::rooms::{BARS_DROP_SECS, BARS_RISE_SECS, KEY_LOCK_OPEN_SECS};
    let rise = match kind {
        DoorLockKind::Bars { .. } => BARS_RISE_SECS,
        DoorLockKind::Key { .. } => KEY_LOCK_OPEN_SECS,
    };
    match phase {
        DoorLockPhase::Locked => 0.0,
        DoorLockPhase::Open => 1.0,
        DoorLockPhase::Opening { elapsed } => (elapsed / rise).clamp(0.0, 1.0),
        DoorLockPhase::Closing { elapsed } => 1.0 - (elapsed / BARS_DROP_SECS).clamp(0.0, 1.0),
    }
}

fn parts_of(kind: &DoorLockKind, zone: ae::Aabb) -> Vec<DoorLockPart> {
    match kind {
        DoorLockKind::Bars { .. } => {
            let width = zone.half_size().x * 2.0;
            let bars = ((width / BAR_PITCH).floor() as u8).max(2);
            (0..bars).map(DoorLockPart::Bar).collect()
        }
        DoorLockKind::Key { .. } => (0..4).map(DoorLockPart::Chain).chain([DoorLockPart::Padlock]).collect(),
    }
}

/// Where a part is drawn at `open`, in world units: its centre, its size, its
/// turn (radians, world frame) and its alpha. `None` when it is not drawn.
fn place(part: DoorLockPart, zone: ae::Aabb, open: f32) -> Option<(ae::Vec2, ae::Vec2, f32, f32)> {
    let size = zone.half_size() * 2.0;
    let centre = zone.center();
    match part {
        DoorLockPart::Bar(index) => {
            let bars = ((size.x / BAR_PITCH).floor()).max(2.0);
            let pitch = size.x / bars;
            let x = zone.min.x + pitch * (f32::from(index) + 0.5);
            // The bars slide up into the lintel: their tops stay at the top
            // of the opening and their feet rise.
            let height = size.y * (1.0 - open);
            (height > 0.5).then(|| (ae::Vec2::new(x, zone.min.y + height * 0.5), ae::Vec2::new(BAR_WIDTH, height), 0.0, 1.0))
        }
        DoorLockPart::Chain(index) => {
            let corners = [zone.min, ae::Vec2::new(zone.max.x, zone.min.y), zone.max, ae::Vec2::new(zone.min.x, zone.max.y)];
            let corner = corners[usize::from(index)];
            // Each half draws back from the middle toward its corner.
            let reach = (centre - corner) * (1.0 - open);
            let length = reach.length();
            (length > 0.5).then(|| (corner + reach * 0.5, ae::Vec2::new(length, CHAIN_WIDTH), reach.y.atan2(reach.x), 1.0))
        }
        DoorLockPart::Padlock => {
            // It holds for the first half of the opening, then drops away
            // and fades.
            let fall = ((open - 0.5) * 2.0).clamp(0.0, 1.0);
            (open < 1.0).then(|| {
                (centre + ae::Vec2::new(0.0, fall * size.y * 0.5), ae::Vec2::splat(PADLOCK_SIZE), 0.0, 1.0 - fall)
            })
        }
    }
}

fn colour(part: DoorLockPart) -> Color {
    match part {
        DoorLockPart::Bar(_) => IRON,
        DoorLockPart::Chain(_) => CHAIN,
        DoorLockPart::Padlock => BRASS,
    }
}

/// Draw each lock on a door of a live room, from its phase.
pub fn sync_door_lock_visuals(
    mut commands: Commands,
    mut sfx: Option<ambition_sfx::SfxWriter>,
    active_session: Option<Res<ActiveSessionScope>>,
    locks: Option<Res<DoorLockRegistry>>,
    phases: Option<Res<DoorLockPhases>>,
    specs: Option<ambition_platformer2d_world::rooms::LiveRoomSpecs>,
    rooms: Query<(&LiveRoomInstance, &ambition_platformer2d_core::RoomGeometry), With<RoomInstanceRoot>>,
    mut drawn: Query<(Entity, &mut DoorLockVisual, WorldSpriteRaster, &mut Transform, &mut Visibility)>,
) {
    let (Some(locks), Some(specs)) = (locks, specs) else { return };
    if locks.iter().next().is_none() && drawn.is_empty() {
        return;
    }
    let no_phases = DoorLockPhases::default();
    let phases = phases.as_deref().unwrap_or(&no_phases);
    // Every lock on a zone of a live room: (room, zone id, kind, zone box).
    let mut wanted: Vec<(LiveRoomInstance, String, DoorLockKind, ae::Aabb)> = Vec::new();
    for (room, definition) in specs.live_rooms() {
        for zone in &specs.rooms().spec(definition).loading_zones {
            if let Some(kind) = locks.lock(&zone.id) {
                wanted.push((room, zone.id.clone(), kind.clone(), zone.aabb));
            }
        }
    }
    let geometry = |room: LiveRoomInstance| rooms.iter().find(|(live, _)| **live == room).map(|(_, geometry)| geometry);
    let mut present: std::collections::HashSet<(LiveRoomInstance, String, DoorLockPart)> = Default::default();
    for (entity, mut visual, mut art, mut transform, mut visibility) in &mut drawn {
        let found = wanted.iter().find(|(room, zone, ..)| *room == visual.room && *zone == visual.zone);
        let (Some((_, _, kind, aabb)), Some(geometry)) = (found, geometry(visual.room)) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if !parts_of(kind, *aabb).contains(&visual.part) {
            commands.entity(entity).try_despawn();
            continue;
        }
        present.insert((visual.room, visual.zone.clone(), visual.part));
        let phase = phases.phase(&visual.zone);
        // A lock is heard as it starts to move, once per lock (by its first
        // part): bars rise and drop, and a key lock's chains and padlock fall.
        if matches!(visual.part, DoorLockPart::Bar(0) | DoorLockPart::Padlock) {
            let key = matches!(kind, DoorLockKind::Key { .. });
            let started = match (visual.last, phase) {
                (DoorLockPhase::Locked | DoorLockPhase::Closing { .. }, DoorLockPhase::Opening { .. }) => {
                    Some(if key { ambition_sfx::ids::WORLD_DOOR_PADLOCK_FALL } else { ambition_sfx::ids::WORLD_GATE_RISE })
                }
                (DoorLockPhase::Open | DoorLockPhase::Opening { .. }, DoorLockPhase::Closing { .. }) => Some(ambition_sfx::ids::WORLD_GATE_FALL),
                _ => None,
            };
            if let (Some(id), Some(sfx)) = (started, sfx.as_mut()) {
                sfx.in_space(ambition_vfx::sfx_space(Some(visual.room)))
                    .write(ambition_sfx::SfxMessage::Play { id, emitter: aabb.center().into() });
            }
        }
        visual.last = phase;
        match place(visual.part, *aabb, openness(phase, kind)) {
            Some((centre, size, turn, alpha)) => {
                *visibility = Visibility::Inherited;
                art.set_size_and_color(Vec2::new(size.x, size.y), colour(visual.part).with_alpha(alpha));
                transform.translation = world_to_bevy(&geometry.0, centre, DOOR_LOCK_Z);
                // World +y is down, so a turn in the world is the opposite turn on screen.
                transform.rotation = Quat::from_rotation_z(-turn);
            }
            None => *visibility = Visibility::Hidden,
        }
    }
    let Some(session_scope) = SessionSpawnScope::for_optional_active_session(active_session.as_deref()) else {
        return;
    };
    for (room, zone, kind, aabb) in &wanted {
        let Some(geometry) = geometry(*room) else { continue };
        let phase = phases.phase(zone);
        for part in parts_of(kind, *aabb) {
            if present.contains(&(*room, zone.clone(), part)) {
                continue;
            }
            let placed = place(part, *aabb, openness(phase, kind));
            let (centre, size, turn, alpha) = placed.unwrap_or((aabb.center(), ae::Vec2::ONE, 0.0, 0.0));
            commands.spawn_session_scoped(
                session_scope.in_room(Some(*room)),
                (
                    PreparedSpriteFrame::colored(colour(part).with_alpha(alpha), Vec2::new(size.x, size.y)).with_plane(),
                    Transform::from_translation(world_to_bevy(&geometry.0, centre, DOOR_LOCK_Z))
                        .with_rotation(Quat::from_rotation_z(-turn)),
                    if placed.is_some() { Visibility::Inherited } else { Visibility::Hidden },
                    Name::new(format!("DoorLock: {zone} {part:?}")),
                    WorldSprite,
                    RoomVisual,
                    DoorLockVisual { room: *room, zone: zone.clone(), part, last: phase },
                ),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The bars shorten into the lintel as the lock opens, and the padlock
    /// holds, then drops away and is gone once open.
    #[test]
    fn the_bars_rise_and_the_padlock_drops_with_the_opening() {
        let zone = ae::Aabb { min: ae::Vec2::new(0.0, 0.0), max: ae::Vec2::new(48.0, 64.0) };
        let shut = place(DoorLockPart::Bar(0), zone, 0.0).unwrap();
        let half = place(DoorLockPart::Bar(0), zone, 0.5).unwrap();
        assert_eq!((shut.1.y, half.1.y), (64.0, 32.0));
        assert_eq!(half.0.y - half.1.y * 0.5, 0.0, "the bar's top stays at the lintel");
        assert!(place(DoorLockPart::Bar(0), zone, 1.0).is_none());
        assert_eq!(place(DoorLockPart::Padlock, zone, 0.4).unwrap().0, zone.center());
        assert!(place(DoorLockPart::Padlock, zone, 0.9).unwrap().0.y > zone.center().y, "it falls (world +y is down)");
        assert!(place(DoorLockPart::Padlock, zone, 1.0).is_none());
    }
}
